//! ADB through the adb server on this computer (`crate::adb`, ADR-0033).
//!
//! An ADB Device reads its Logcat and Remote Commands, runs Terminal
//! Commands (`exec`), and has Device Files (`sync:` list, push and pull;
//! mkdir and delete are short commands whose names are always quoted),
//! Transfers, Install APK… (a streamed `pm install`), a Device Shell and the
//! Terminal's own shell (`pipe`), each on a pseudo-terminal, and Remote Files
//! followed with `tail -F`.

use super::*;
use super::remote::{PIPE_COLS, PIPE_ROWS, no_commands};
use crate::adb::{self, AdbExec, AdbPlace, AdbServer, AdbSession, Found, Target};
use crate::live::{LineSource, SourceHandle};
use crate::adb::sync::{ListError, SyncEntry};
use crate::remote::{ExecEvent, PresetFields, shell_quote};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use crate::files::picker::now_ms;
use tokio::sync::mpsc;

/// How often a running [`Exec::exec`] looks at its `stop` while the
/// command prints nothing.
const STOP_LOOK: Duration = Duration::from_millis(200);

/// How many times, and how far apart, a paired device is looked up by mDNS for its connect port.
const MDNS_LOOKS: u32 = 5;
const MDNS_WAIT: Duration = Duration::from_millis(800);

/// What was read of a device once, when it connected.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AdbInfo {
    /// `16`, from `ro.build.version.release`.
    pub android: String,
    /// The device's clock minus this computer's, in ms, when read.
    pub clock_ahead_ms: Option<i64>,
    /// "USB", "Wi-Fi" or "Emulator".
    pub reach: String,
    /// The device speaks shell protocol v2 (stdout and stderr apart, an exit status).
    pub v2: bool,
    /// Whether the device has a kernel buffer (`logcat -g -b kernel`): None
    /// when not read. Many phones sold to the public keep none (`ro.logd.kernel`).
    pub kernel_buffer: Option<bool>,
    /// "Pixel 7 (R58N123ABC)": the phone an "any USB device" / "any emulator" Device reached.
    pub phone: Option<String>,
}

/// The note Sources makes under a Logcat that reads the kernel buffer of a
/// device that has none.
pub fn no_kernel_note(device: &str) -> String {
    format!("{device} keeps no kernel log: this build does not fill the kernel buffer (ro.logd.kernel is off), so it is left out")
}

/// What Sources says when a last boot's log ends: `lines` it brought.
pub fn last_boot_end(device: &str, lines: usize) -> String {
    if lines == 0 { format!("{device} kept no log of its last boot") } else { "last boot's log read".to_string() }
}

/// The ADB side of [`Router`]: one ready device per Device, by name.
pub struct AdbRemote {
    rt: tokio::runtime::Runtime,
    /// SSH Devices: an ADB Device that goes through one connects it first and dials over its session.
    ssh: Arc<SshRemote>,
    sessions: Arc<Mutex<HashMap<String, Arc<AdbSession>>>>,
    info: Arc<Mutex<HashMap<String, AdbInfo>>>,
    /// What each device says it can do (`ls_v2`, `abb_exec`, …), read once
    /// when it connected, by Device.
    features: Arc<Mutex<HashMap<String, Vec<String>>>>,
    /// The serial picked at "Which one?" for each "any" Device, until it disconnects.
    chosen: Arc<Mutex<HashMap<String, String>>>,
    /// Given to each adb server client, asked before a device is reached.
    gate: crate::remote::Gate,
}

impl AdbRemote {
    pub fn new(ssh: Arc<SshRemote>) -> Self {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("adb")
            .enable_all()
            .build()
            .expect("the adb runtime starts");
        AdbRemote { rt, ssh, sessions: Arc::default(), info: Arc::default(), features: Arc::default(), chosen: Arc::default(), gate: Default::default() }
    }

    /// As [`Self::new`], `gate` asked before each time a device is reached.
    pub fn guarded(ssh: Arc<SshRemote>, gate: crate::remote::Gate) -> Self {
        AdbRemote { gate, ..Self::new(ssh) }
    }

    pub fn handle(&self) -> tokio::runtime::Handle {
        self.rt.handle().clone()
    }

    /// The adb server `on` names, as a client: This Computer's (by the port order of Settings ›
    /// ADB), the one at an address, or the one of an SSH Device's machine, dialed over whichever
    /// session that Device has when a connection is made.
    pub fn server_of(&self, on: &AdbHost) -> AdbServer {
        let mut server = match on {
            AdbHost::Local => AdbServer::local(port_setting()),
            AdbHost::Address { host, port } => AdbServer::at(host, *port),
            AdbHost::Ssh { device } => {
                let ssh = Store::load().devices().into_iter().find(|s| s.kind == Kind::Ssh && s.name == *device);
                let port = ssh.as_ref().and_then(|s| s.var("adb_port")).and_then(|p| p.trim().parse().ok()).unwrap_or(5037);
                let adb = ssh.as_ref().and_then(|s| s.var("adb")).map(str::to_string);
                crate::adb::SshDialer::server(self.ssh.sessions_of(device), port, device, adb)
            }
        };
        server.gate = self.gate.clone();
        server
    }

    /// Runs `f` on the adb runtime and waits (call it off the UI thread).
    pub(super) fn rt_block<T>(&self, f: impl std::future::Future<Output = T>) -> T {
        self.rt.block_on(f)
    }

    pub(super) fn ssh_sessions(&self, name: &str) -> Arc<dyn crate::adb::SessionSource> {
        self.ssh.sessions_of(name)
    }

    fn server(&self, d: &Device) -> AdbServer {
        self.server_of(&d.adb_server)
    }

    fn place(&self, d: &Device) -> AdbPlace {
        let mut target = target_of(d);
        target.chosen = self.chosen.lock().unwrap().get(&d.name).cloned();
        AdbPlace { name: d.name.clone(), target, program: program_setting() }
    }

    /// The ready device of `d`, when it is connected and not lost since.
    fn session(&self, d: &Device) -> Result<Arc<AdbSession>, String> {
        let s = self.sessions.lock().unwrap().get(&d.name).cloned();
        match s {
            Some(s) if !s.is_closed() => Ok(s),
            _ => Err(format!("{} is not connected", d.name)),
        }
    }

    /// What was read of `d` when it connected.
    pub fn info(&self, d: &Device) -> Option<AdbInfo> {
        self.info.lock().unwrap().get(&d.name).cloned()
    }

    /// What `d` said it can do when it connected (empty when not known).
    fn features(&self, d: &Device) -> Vec<String> {
        self.features.lock().unwrap().get(&d.name).cloned().unwrap_or_default()
    }

    /// Runs `command` (a short one, its names quoted) on `d` and checks it: a
    /// failure is the device's own words.
    fn run_checked(&self, d: &Device, command: &str) -> Result<(), String> {
        let s = self.session(d)?;
        let out = self.rt.block_on(adb::shell::run(&s.server, &s.serial, command, s.v2)).map_err(|e| e.to_string())?;
        command_result(&out)
    }
}

/// How long the end of an old `shell:` waits for adb's list to say that the device is gone: the
/// list may change a moment after the socket closes.
const LIST_WITHIN: Duration = Duration::from_secs(1);

/// A terminal on a device joined to the app: what it prints, what it is sent, why it ended.
struct Joined {
    output: OutputReceiver,
    input: mpsc::UnboundedSender<ShellIn>,
    ended: tokio::sync::oneshot::Receiver<ShellEnd>,
}

/// Runs the two halves of `exec`, a command on a terminal of the device of `session`, each in a
/// task. They end together, so the socket closes at once: when the command ends, on
/// `ShellIn::Close`, and when the app let go of `input` or `output`.
fn join_pty(rt: &tokio::runtime::Handle, exec: AdbExec, session: &Arc<AdbSession>) -> Joined {
    let (mut reader, mut writer) = exec.split();
    let (printed, output) = output();
    let (itx, mut input) = mpsc::unbounded_channel::<ShellIn>();
    let (end, ended) = tokio::sync::oneshot::channel();
    // Either task ending tells the other.
    let (read_done, mut read_ended) = tokio::sync::oneshot::channel::<()>();
    let (write_done, mut write_ended) = tokio::sync::oneshot::channel::<()>();
    let v2 = session.v2;
    let on = Arc::downgrade(session);
    rt.spawn(async move {
        let exited = |status| ShellEnd::Exited { status, signal: None };
        // None: the old `shell:`, which has no exit packet, closed.
        let why = loop {
            tokio::select! {
                ev = reader.next() => match ev {
                    Some(ExecEvent::Stdout(b)) | Some(ExecEvent::Stderr(b)) => {
                        // Without room the socket is not read: the device slows down.
                        let wanted = tokio::select! {
                            sent = printed.send(&b) => sent,
                            _ = &mut write_ended => false,
                        };
                        if !wanted {
                            break Some(exited(None));
                        }
                    }
                    Some(ExecEvent::Exited(Some(status))) => break Some(exited(Some(status))),
                    // Shell v2 always says that a command ended: the device or the server is gone.
                    Some(ExecEvent::Exited(None)) | None if v2 => break Some(ShellEnd::Lost),
                    Some(ExecEvent::Exited(None)) | None => break None,
                },
                _ = &mut write_ended => break Some(exited(None)),
            }
        };
        let _ = read_done.send(());
        drop((reader, printed));
        let why = match why {
            Some(why) => why,
            None if left_the_list(&on).await => ShellEnd::Lost,
            None => exited(None),
        };
        let _ = end.send(why);
    });
    rt.spawn(async move {
        loop {
            tokio::select! {
                m = input.recv() => match m {
                    // A write that fails ends nothing here: the reader may still have the last
                    // output and the exit status to read, and then sees the socket closed.
                    Some(ShellIn::Data(b)) => {
                        let _ = writer.write_stdin(&b).await;
                    }
                    Some(ShellIn::Resize(c, r)) => {
                        let _ = writer.resize(c, r).await;
                    }
                    Some(ShellIn::Close) => {
                        let _ = writer.close_stdin().await;
                        break;
                    }
                    None => break,
                },
                _ = &mut read_ended => break,
            }
        }
        let _ = write_done.send(());
    });
    Joined { output, input: itx, ended }
}

/// Whether the device of a session left adb's list, now or within [`LIST_WITHIN`]; a session
/// already let go of (connected again since) counts as gone.
async fn left_the_list(session: &std::sync::Weak<AdbSession>) -> bool {
    let deadline = tokio::time::Instant::now() + LIST_WITHIN;
    loop {
        if session.upgrade().is_none_or(|s| s.is_closed()) {
            return true;
        }
        if tokio::time::Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// `mkdir -p -- '<path>'`: every part of the name quoted, none run as a command.
fn mkdir_command(path: &str) -> String {
    format!("mkdir -p -- {}", shell_quote(trim_slash(path)))
}

/// `rm -f -- '<path>'` for a file, `rmdir -- '<path>'` for a folder (which
/// the device deletes only when it is empty).
fn delete_command(path: &str, is_dir: bool) -> String {
    format!("{} -- {}", if is_dir { "rmdir" } else { "rm -f" }, shell_quote(trim_slash(path)))
}

/// `path` without the `/` at its end (`/` itself stays).
fn trim_slash(path: &str) -> &str {
    let t = path.trim_end_matches('/');
    if t.is_empty() { path } else { t }
}

/// What a command that prints nothing when it works says of itself: Ok, or
/// the device's own words (its stderr, else its stdout when stderr is mixed
/// into it, else `exit N`).
fn command_result(out: &adb::Output) -> Result<(), String> {
    let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    let (err, plain) = (text(&out.stderr), text(&out.stdout));
    let words = if err.is_empty() { plain } else { err };
    match out.status {
        Some(0) => Ok(()),
        Some(n) if words.is_empty() => Err(format!("exit {n}")),
        // Without shell v2 there is no exit status: anything printed is the refusal.
        None if words.is_empty() => Ok(()),
        _ => Err(words),
    }
}

/// A folder's entry as Files shows it. A link's target is not known over
/// `sync:` (`link` stays None); its kind is what the device said.
fn file_entry(e: &SyncEntry) -> FileEntry {
    FileEntry {
        name: e.name.clone(),
        is_dir: e.is_dir(),
        size: e.size,
        modified: (e.mtime != 0).then_some(e.mtime as u64),
        perm: Some(e.mode & 0o7777),
        ..FileEntry::default()
    }
}

/// The words for a folder that could not be listed.
fn list_error(device: &str, dir: &str, e: ListError) -> String {
    match e {
        ListError::NotReadable => not_readable(device, dir),
        ListError::NotFound => format!("No such folder: {dir}"),
        ListError::NotADirectory => format!("{dir} is not a folder"),
        ListError::Adb(e) => e.to_string(),
    }
}

/// What Files says of a folder the device does not let adb read
/// (`/sdcard/Android/data`).
pub fn not_readable(device: &str, dir: &str) -> String {
    format!("{device} does not let adb read {dir}")
}

/// Where an ADB Device is: its serial, and over Wi-Fi its address.
pub fn target_of(d: &Device) -> Target {
    Target { serial: d.adb_serial.trim().to_string(), host: d.host.trim().to_string(), port: d.port, any: d.adb_any, chosen: None }
}

/// The Logcat a Live Log Space follows on an ADB Device.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct LogcatSpec {
    /// `main`, `system`, `crash`…; empty: those three.
    pub buffers: Vec<String>,
    /// The apps (`com.example.shop`, …); empty: every app.
    pub packages: Vec<String>,
    /// The Advanced options (filter on the device, time, layout, extra
    /// arguments); all defaults: a plain Logcat.
    pub advanced: crate::adb::advanced::LogcatAdvanced,
}

/// The buffers a Logcat reads when none are chosen.
pub const DEFAULT_BUFFERS: [&str; 3] = ["main", "system", "crash"];

impl LogcatSpec {
    /// The buffers as logcat takes them: `main,system,crash`.
    pub fn buffers_arg(&self) -> String {
        let b: Vec<&str> = self.buffers.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
        if b.is_empty() { DEFAULT_BUFFERS.join(",") } else { b.join(",") }
    }

    /// Its name in Sources and tabs: `pixel-7:logcat`, with the app
    /// (`pixel-7:logcat · com.example.shop`), with the first of several and
    /// how many more (`pixel-7:logcat · com.example.shop +2`), and `advanced`
    /// last when an Advanced option is set (`pixel-7:logcat · advanced`;
    /// its options are in the tooltip). A Logcat with every Advanced option at
    /// its default keeps the names it always had.
    pub fn name(&self, device: &str) -> String {
        let all = self.apps();
        let name = match all.as_slice() {
            [] => format!("{device}:logcat"),
            [one] => format!("{device}:logcat · {one}"),
            [first, rest @ ..] => format!("{device}:logcat · {first} +{}", rest.len()),
        };
        if self.advanced.is_default() { name } else { format!("{name} · advanced") }
    }

    /// The name of the Logcat of the last boot made from it (decision 16):
    /// `pixel-7:logcat (last boot)`, with its apps as [`Self::name`] says them
    /// (`pixel-7:logcat (last boot) · com.example.shop`). Advanced options do
    /// not apply to it, so none is said.
    pub fn last_boot_name(&self, device: &str) -> String {
        let all = self.apps();
        match all.as_slice() {
            [] => format!("{device}:logcat (last boot)"),
            [one] => format!("{device}:logcat (last boot) · {one}"),
            [first, rest @ ..] => format!("{device}:logcat (last boot) · {first} +{}", rest.len()),
        }
    }

    /// Whether it reads the kernel buffer.
    pub fn reads_kernel(&self) -> bool {
        self.buffers.iter().any(|b| b.trim() == "kernel")
    }

    /// The buffers as a list, the defaults when none are chosen.
    pub fn buffer_list(&self) -> Vec<String> {
        self.buffers_arg().split(',').map(str::to_string).collect()
    }

    /// The apps without blanks and repeats.
    pub fn apps(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for p in self.packages.iter().map(|p| p.trim()).filter(|p| !p.is_empty()) {
            if !out.iter().any(|o| o == p) {
                out.push(p.to_string());
            }
        }
        out
    }

    /// Its tooltip: every app, one per line (empty: every app of the device),
    /// then, when an Advanced option is set, `Advanced` and each option on a
    /// line of its own.
    pub fn tooltip(&self, device: &str) -> String {
        let all = self.apps();
        let mut text = if all.is_empty() { format!("{device}: every app") } else { format!("{device}: {}", all.join("\n")) };
        let options = self.advanced.summary();
        if !options.is_empty() {
            text.push_str("\nAdvanced\n");
            text.push_str(&options);
        }
        text
    }

    /// What Sources says under the Logcat's row, apart from its name and
    /// tooltip: that its lines have no dates (they are ordered by the time
    /// the app read them), and that lines are left out on the device. The
    /// device filter's note stays whatever the app's Filter holds, since
    /// clearing the Filter cannot bring those lines back.
    pub fn notes(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !crate::adb::advanced::LogcatShape::of(&self.advanced).date {
            out.push(NO_DATES_NOTE.to_string());
        }
        if self.advanced.filters_on_device() {
            out.push(DEVICE_FILTER_NOTE.to_string());
        }
        out
    }

    /// The Break text where Edit… made the Logcat read something else:
    /// `now reads main, system, crash · filtered on the device: OkHttp:D *:S`
    /// (the apps, a layout and a time other than the default come after the
    /// buffers, when set).
    pub fn now_reads(&self) -> String {
        use crate::adb::advanced::{LogcatLayout, LogcatTime};
        let mut text = format!("now reads {}", self.buffers_arg().split(',').collect::<Vec<_>>().join(", "));
        let apps = self.apps();
        if !apps.is_empty() {
            text.push_str(&format!(" · apps {}", apps.join(", ")));
        }
        let a = &self.advanced;
        if a.layout != LogcatLayout::default() {
            text.push_str(&format!(" · layout {}", a.layout.word()));
        }
        match a.time {
            LogcatTime::Ms => {}
            LogcatTime::Us => text.push_str(" · time µs"),
            LogcatTime::Ns => text.push_str(" · time ns"),
            LogcatTime::SinceBoot => text.push_str(" · time since boot"),
        }
        let on_device = device_filter_text(a);
        if !on_device.is_empty() {
            text.push_str(&format!(" · {}: {on_device}", DEVICE_FILTER_WORDS));
        }
        text
    }
}

/// Sources' note under a Logcat with a filter on the device.
pub const DEVICE_FILTER_NOTE: &str = "filtered on the device: lines left out there cannot be shown";
/// What comes before the filter itself in the Break of an edited Logcat.
const DEVICE_FILTER_WORDS: &str = "filtered on the device";
/// Sources' note under a Logcat whose lines have no date.
pub const NO_DATES_NOTE: &str = "no dates on these lines: ordered by the time they arrived";

/// What the device is asked to leave out, as typed: the filter specs, `--pid`,
/// `-e` and the extra arguments (`OkHttp:D *:S --pid 4127`); empty when
/// nothing is.
pub fn device_filter_text(a: &crate::adb::advanced::LogcatAdvanced) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !a.device_filter.trim().is_empty() {
        parts.push(a.device_filter.trim().to_string());
    }
    if let Some(pid) = a.pid {
        parts.push(format!("--pid {pid}"));
    }
    if !a.regex.trim().is_empty() {
        parts.push(format!("-e {}", a.regex.trim()));
    }
    if !a.extra.trim().is_empty() {
        parts.push(a.extra.trim().to_string());
    }
    parts.join(" ")
}

/// The apps in a text typed or stored as one: separated by commas, spaces or
/// line breaks (`com.a, com.b`); no blanks, no repeats.
pub fn parse_packages(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in text.split(|c: char| c == ',' || c == ';' || c.is_whitespace()).map(str::trim).filter(|p| !p.is_empty()) {
        if !out.iter().any(|o| o == p) {
            out.push(p.to_string());
        }
    }
    out
}

/// The apps as the one text a field shows: `com.a, com.b`.
pub fn packages_text(packages: &[String]) -> String {
    packages.iter().map(|p| p.trim()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(", ")
}

impl Connection for AdbRemote {
    fn connect(&self, d: &Device, events: mpsc::UnboundedSender<ConnEvent>) {
        let place = self.place(d);
        let server = self.server(d);
        let through = d.adb_server.ssh_device().map(str::to_string);
        let ssh = self.ssh.clone();
        let handle = self.rt.handle().clone();
        let name = d.name.clone();
        let (sessions, info, features, chosen) = (self.sessions.clone(), self.info.clone(), self.features.clone(), self.chosen.clone());
        std::thread::spawn(move || {
            let mut place = place;
            // Through an SSH Device: connect it first, its steps (and questions) shown here.
            if let Some(ssh_name) = through {
                if let Err(e) = connect_ssh_first(&ssh, &ssh_name, &events) {
                    let _ = events.send(ConnEvent::Failed(e));
                    return;
                }
            }
            let tx = events.clone();
            let result = handle.block_on(async {
                let mut step = |s: String| {
                    let _ = tx.send(ConnEvent::Step(s));
                };
                // An "any" Device with several phones plugged in asks which one, for this connection only.
                if place.target.any.is_some() {
                    place.target.chosen = None;
                    chosen.lock().unwrap().remove(&name);
                    if let Some(serial) = which_one(&server, &place, &events).await? {
                        chosen.lock().unwrap().insert(name.clone(), serial.clone());
                        place.target.chosen = Some(serial);
                    }
                }
                let s = adb::live::reach(&server, &place, &mut step).await?;
                // What the device can do (`ls_v2`, `abb_exec`, …); not known: none.
                let feats = adb::transport::features(&server, &s.serial).await.unwrap_or_default();
                // The round trip of a command that does nothing.
                let started = std::time::Instant::now();
                let _ = s.run("true").await;
                let ms = started.elapsed().as_millis() as u64;
                let asked = now_ms();
                let out = s.run("getprop ro.build.version.release; date +%s%3N").await.ok();
                // The device read its clock about halfway through the round trip.
                let mid = (asked + now_ms()) / 2;
                // Whether the device has a kernel buffer (decision 16): its size is told when it does.
                let kernel = s.run("logcat -g -b kernel").await.ok().map(|o| o.has_kernel_buffer());
                Ok::<_, crate::remote::ConnectError>((s, ms, out, mid, feats, kernel))
            });
            match result {
                Ok((s, ms, out, mid, feats, kernel)) => {
                    let mut i = AdbInfo { reach: s.found.reach.label().to_string(), v2: s.v2, phone: s.phone.clone(), ..Default::default() };
                    i.kernel_buffer = kernel;
                    if let Some(out) = out {
                        let text = out.stdout_text();
                        let mut lines = text.lines();
                        i.android = lines.next().unwrap_or("").trim().to_string();
                        i.clock_ahead_ms = lines.next().and_then(|l| l.trim().parse::<i64>().ok()).map(|t| t - mid as i64);
                    }
                    if !i.android.is_empty() {
                        let _ = events.send(ConnEvent::Step(format!("Android {}", i.android)));
                    }
                    if !s.v2 {
                        let _ = events.send(ConnEvent::Step(format!("{name} (Android {}) gives no exit status", i.android)));
                    }
                    sessions.lock().unwrap().insert(name.clone(), Arc::new(s));
                    info.lock().unwrap().insert(name.clone(), i);
                    features.lock().unwrap().insert(name.clone(), feats);
                    let _ = events.send(ConnEvent::Ready(Some(ms)));
                }
                Err(e) => {
                    let _ = events.send(ConnEvent::Failed(e.message()));
                }
            }
        });
    }

    /// Test: what adb says of the device (its serial, or its address after
    /// `adb connect`): `Pixel 7 · device`, `unauthorized: accept the prompt
    /// on the phone`, `offline`. Nothing is waited for, nothing kept.
    fn probe(&self, d: &Device, _events: mpsc::UnboundedSender<ConnEvent>) -> Result<String, String> {
        let place = self.place(d);
        self.rt.block_on(adb::live::probe(&self.server(d), &place))
    }

    /// A connect always makes a new session here, with the settings of `d`; what this says is
    /// whether one is up.
    fn live_settings(&self, d: &Device) -> Option<Device> {
        self.session(d).ok().map(|_| d.clone())
    }

    fn disconnect(&self, d: &Device) {
        self.sessions.lock().unwrap().remove(&d.name);
        self.chosen.lock().unwrap().remove(&d.name);
    }

    /// The device left adb's list or stopped being ready (its session's
    /// watcher on `track-devices-l` closed it); at once when not connected.
    /// Watched on the adb runtime; the future handed back only waits for
    /// its word, so any executor can await it. It never resolves once the
    /// Device is disconnected (or connected again with a new session).
    fn lost_signal(&self, d: &Device) -> Option<std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>> {
        let s = self.sessions.lock().unwrap().get(&d.name).cloned()?;
        let (sessions, name) = (self.sessions.clone(), d.name.clone());
        let (tx, rx) = tokio::sync::oneshot::channel::<()>();
        self.rt.spawn(async move {
            loop {
                let current = sessions.lock().unwrap().get(&name).is_some_and(|c| Arc::ptr_eq(c, &s));
                if !current {
                    return;
                }
                if s.is_closed() {
                    let _ = tx.send(());
                    return;
                }
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
        });
        Some(Box::pin(async move {
            if rx.await.is_err() {
                std::future::pending::<()>().await;
            }
        }))
    }

    /// Measured once, when it connects.
    fn latency(&self, _d: &Device) -> Option<u64> {
        None
    }

    fn remember_secret(&self, name: &str, _secret: &str) -> Result<(), String> {
        Err(format!("{name} keeps no password"))
    }
}

impl Files for AdbRemote {
    /// `sync:` LIST (LIS2 where the device has `ls_v2`).
    fn list(&self, d: &Device, dir: &str) -> Result<Vec<FileEntry>, String> {
        let s = self.session(d)?;
        let features = self.features(d);
        let entries = self.rt.block_on(adb::sync::list(&s.server, &s.serial, &features, dir)).map_err(|e| list_error(&d.name, dir, e))?;
        Ok(entries.iter().map(file_entry).collect())
    }
    fn mkdir(&self, d: &Device, path: &str) -> Result<(), String> {
        self.run_checked(d, &mkdir_command(path))
    }
    fn delete(&self, d: &Device, path: &str, is_dir: bool) -> Result<(), String> {
        self.run_checked(d, &delete_command(path, is_dir))
    }
    fn upload(&self, d: &Device, local: &Path, remote: &str, progress: &(dyn Fn(u64, u64) + Sync), stop: &AtomicBool) -> Result<super::Wrote, String> {
        let s = self.session(d)?;
        // adb push writes straight to the path: no `.part` file beside it.
        self.rt.block_on(adb::sync::push(&s.server, &s.serial, local, remote, progress, stop)).map(|()| super::Wrote::InPlace)
    }
    fn read_file(&self, d: &Device, remote: &str, out: &mut dyn std::io::Write, progress: &(dyn Fn(u64, u64) + Sync)) -> Result<(), String> {
        let s = self.session(d)?;
        self.rt.block_on(adb::sync::pull(&s.server, &s.serial, remote, out, progress))
    }

    // What the app does not do over adb: its own words, said by `Files` of an ADB Device only.
    fn rename(&self, d: &Device, _from: &str, _to: &str) -> Result<(), String> {
        Err(format!("{} cannot rename files", d.name))
    }
    fn stat_many(&self, d: &Device, _paths: &[String]) -> Result<Vec<Option<FileStat>>, String> {
        Err(format!("{} cannot tell the sizes of its files", d.name))
    }
    fn chmod(&self, d: &Device, _path: &str, _mode: u32) -> Result<(), String> {
        Err(format!("{} cannot change permissions", d.name))
    }
    fn set_mtime(&self, d: &Device, _path: &str, _secs: u64) -> Result<(), String> {
        Err(format!("{} cannot set file times", d.name))
    }
    fn create_file(&self, d: &Device, _path: &str) -> Result<(), String> {
        Err(format!("{} cannot make files", d.name))
    }
    fn home_dir(&self, d: &Device) -> Result<String, String> {
        Err(format!("{} does not say where home is", d.name))
    }
}

impl Exec for AdbRemote {
    /// `shell,v2,pty,TERM=xterm-256color:` with the window size; a resize
    /// is a window size packet. Its output is one stream (the terminal's).
    /// The pid stays 0 and the Shell has no folder to follow (`shell_cwd`).
    fn shell(&self, d: &Device, cols: u32, rows: u32) -> Result<Shell, String> {
        let s = self.session(d)?;
        let exec = self.rt.block_on(AdbExec::start_login(&s.server, &s.serial, s.v2, cols, rows)).map_err(|e| e.to_string())?;
        let joined = join_pty(self.rt.handle(), exec, &s);
        Ok(Shell { output: joined.output, input: joined.input, pid: Arc::new(AtomicU32::new(0)), ended: joined.ended })
    }
    fn shell_cwd(&self, _d: &Device, _pid: u32) -> Option<String> {
        None
    }

    /// Only with shell v2: the old `shell:` runs a command with no terminal.
    fn pipe(&self, d: &Device, command: &str) -> Result<Pipe, String> {
        let s = self.session(d)?;
        if !s.v2 {
            return Err(no_commands(d));
        }
        let exec = self.rt.block_on(AdbExec::start_on_pty(&s.server, &s.serial, command, PIPE_COLS, PIPE_ROWS)).map_err(|e| e.to_string())?;
        let joined = join_pty(self.rt.handle(), exec, &s);
        Ok(Pipe { output: joined.output, input: joined.input })
    }

    /// `shell,v2,raw:` (stdout and stderr apart, the exit status); without
    /// v2, `shell:` (both mixed as stdout, no exit status).
    fn exec(&self, d: &Device, command: &str, stop: &AtomicBool, out: &mut dyn FnMut(ExecOut)) -> Result<Option<u32>, String> {
        let s = self.session(d)?;
        self.rt.block_on(async {
            let mut run = AdbExec::start(&s.server, &s.serial, command, s.v2).await.map_err(|e| e.to_string())?;
            loop {
                if stop.load(Ordering::SeqCst) {
                    // Closing the socket hangs the command up on the device.
                    drop(run);
                    return Ok(None);
                }
                let Ok(ev) = tokio::time::timeout(STOP_LOOK, run.next()).await else { continue };
                match ev {
                    Some(ExecEvent::Stdout(b)) => out(ExecOut::Stdout(b)),
                    Some(ExecEvent::Stderr(b)) => out(ExecOut::Stderr(b)),
                    Some(ExecEvent::Exited(code)) => return Ok(code),
                    None => return Ok(None),
                }
            }
        })
    }

    /// adb tells no process id of the shell, so not what runs in it.
    fn shell_foreground(&self, _d: &Device, _pid: u32) -> Option<Foreground> {
        None
    }
}

impl Follows for AdbRemote {
    fn follow_from(&self, d: &Device, what: &Follow, window: usize, _start: Option<&str>, _resume: Option<ResumeFrom>) -> Result<SourceHandle, String> {
        let base = adb::AdbCommandSource {
            rt: self.rt.handle().clone(),
            server: self.server(d),
            place: self.place(d),
            device_id: d.name.clone(),
            command: String::new(),
            preset: None,
            restart_on_exit: false,
            name: String::new(),
            window,
            previous: Vec::new(),
            packages: Vec::new(),
        };
        Ok(match what {
            Follow::Command(command) => adb::AdbCommandSource { command: command.clone(), name: format!("{}$ {command}", d.name), ..base }.spawn(),
            // The source finds the apps' processes itself, on the device (and
            // fails a missing package), before its first Run: nothing here
            // waits for the device.
            Follow::Logcat(spec) => {
                let preset = PresetFields::Logcat { buffers: spec.buffers_arg(), lines: window.min(u32::MAX as usize) as u32, advanced: spec.advanced.clone() };
                let command = preset.first_command().unwrap_or_default();
                adb::AdbCommandSource { command, preset: Some(preset), restart_on_exit: true, name: spec.name(&d.name), packages: spec.apps(), ..base }.spawn()
            }
            // `tail -n <window> -F`, resumed by byte offset after a break.
            Follow::File(path) => {
                adb::live::AdbFileSource { rt: self.rt.handle().clone(), server: self.server(d), place: self.place(d), device_id: d.name.clone(), path: path.clone(), name: format!("{}:{path}", d.name), window }.spawn()
            }
            // Read once and ended: a Run of `logcat -L -d` of the same buffers and apps, never resumed.
            Follow::LastBoot(spec) => {
                let command = crate::remote::command::logcat_last_boot_command(&spec.buffer_list(), &spec.apps());
                adb::AdbCommandSource { command, preset: None, restart_on_exit: false, name: spec.last_boot_name(&d.name), packages: spec.apps(), ..base }.spawn()
            }
            Follow::Tab(_) | Follow::UrlPattern(_) => return Err(format!("{} is not a browser: a tab's console is read from a Device Browser", d.name)),
            Follow::Terminal => return Err("A Log Terminal runs on this computer, not on a Device".to_string()),
        })
    }
}

impl Android for AdbRemote {
    fn install(&self, d: &Device, local: &Path, progress: &(dyn Fn(u64, u64) + Sync), stop: &AtomicBool) -> Result<String, String> {
        let s = self.session(d)?;
        let features = self.features(d);
        self.rt.block_on(adb::install::install(&s.server, &s.serial, &features, local, progress, stop))
    }

    /// `bugreportz -p` (what `adb bugreport` runs); the zip is pulled by the caller.
    fn bug_report(&self, d: &Device, progress: &(dyn Fn(u32) + Sync), stop: &AtomicBool) -> Result<String, String> {
        use adb::bugreport::Failure;
        let s = self.session(d)?;
        let features = self.features(d);
        self.rt.block_on(adb::bugreport::take(&s.server, &s.serial, &features, progress, stop)).map_err(|f| match f {
            Failure::Cancelled => crate::device::CANCELLED.to_string(),
            Failure::Unsupported => format!("{} cannot make a bug report zip (Android 7 or newer is needed)", d.name),
            Failure::Lost => format!("{} was lost while taking the bug report", d.name),
            Failure::Device(reason) => reason,
        })
    }

    fn adb_info(&self, d: &Device) -> Option<AdbInfo> {
        self.info(d)
    }

    fn logcat_replace(&self, d: &Device, spec: &LogcatSpec, window: usize) -> Result<crate::live::SourceCommand, String> {
        // The source works out the apps' processes itself; a missing package
        // fails there ("<pkg> is not installed on <device>").
        self.session(d)?;
        Ok(replace_with(d, spec, window))
    }

    fn switch_to_wifi(&self, d: &Device, step: &(dyn Fn(String) + Sync)) -> Result<WifiSwitch, String> {
        let s = self.session(d)?;
        if s.found.reach != adb::Reach::Usb {
            return Err(format!("{} is not connected over USB", d.name));
        }
        let done = self.rt.block_on(adb::tcpip::switch(&s.server, &s.serial, &d.name, s.v2, |t| step(t.to_string())))?;
        let said = adb::tcpip::result_words(&d.name, &done);
        Ok(WifiSwitch { host: done.host, port: done.port, serial: s.serial.clone(), said })
    }

    fn packages(&self, d: &Device) -> Result<Vec<String>, String> {
        let s = self.session(d)?;
        self.rt.block_on(adb::packages::installed(&s.server, &s.serial, s.v2)).map_err(|e| e.to_string())
    }
}

impl AdbServers for AdbRemote {
    fn discover(&self, on: &AdbHost) -> mpsc::UnboundedReceiver<Result<Vec<Found>, String>> {
        let (tx, rx) = mpsc::unbounded_channel();
        let server = self.server_of(on);
        let program = program_setting();
        let watch_only = !on.is_local();
        self.rt.spawn(async move {
            // This Computer's server is started when none runs; another server is only watched:
            // the picker never starts adb on a machine, nor connects an SSH Device by itself.
            if !watch_only {
                if let Err(e) = adb::live::ensure_server(&server, program).await {
                    let _ = tx.send(Err(e.message()));
                    return;
                }
            }
            loop {
                match adb::Tracker::start(&server).await {
                    Ok(mut t) => loop {
                        match t.next().await {
                            Ok(list) => {
                                if tx.send(Ok(list)).is_err() {
                                    return;
                                }
                            }
                            Err(_) => break,
                        }
                    },
                    Err(e) => {
                        if tx.send(Err(e.to_string())).is_err() {
                            return;
                        }
                    }
                }
                // The server went away: look again in a second.
                tokio::time::sleep(Duration::from_secs(1)).await;
                if tx.is_closed() {
                    return;
                }
            }
        });
        rx
    }

    fn pair(&self, on: &AdbHost, addr: &str, code: &str, sure: bool) -> Result<Paired, PairError> {
        use crate::adb::program::{self, PairCheck, Places};
        let server = self.server_of(on);
        let said = match on {
            AdbHost::Local => {
                let prog = program::find(&Places::from_env(program_setting())).ok_or_else(|| PairError::Failed(program::NOT_FOUND.to_string()))?;
                let protocol = self.rt.block_on(async { tokio::time::timeout(Duration::from_secs(2), server.version()).await.ok()?.ok() });
                match program::pair_check(&prog, protocol) {
                    PairCheck::TooOld(why) => return Err(PairError::Failed(why)),
                    PairCheck::AskFirst { program: p, server: s } if !sure => return Err(PairError::Ask(program::pair_question(p, s))),
                    _ => {}
                }
                program::pair(&prog, addr, code).map_err(PairError::Failed)?
            }
            // On the SSH Device's machine: its adb, compared with its server.
            AdbHost::Ssh { device } => self.pair_over_ssh(device, &server, addr, code, sure)?,
            AdbHost::Address { .. } => return Err(PairError::Failed(PAIR_AT_ADDRESS.to_string())),
        };
        let host = addr.trim().rsplit_once(':').map_or(addr.trim(), |(h, _)| h);
        // The device advertises its connect port a moment after pairing.
        let mut connect = None;
        for i in 0..MDNS_LOOKS {
            if i > 0 {
                std::thread::sleep(MDNS_WAIT);
            }
            if let Ok(services) = self.rt.block_on(adb::transport::mdns_services(&server)) {
                connect = program::connect_endpoint(&services, host);
                if connect.is_some() {
                    break;
                }
            }
        }
        // Not found: the usual cause is adb's mDNS being off.
        let mdns_off = connect.is_none() && self.rt.block_on(adb::status::mdns_check(&server)) == Some(false);
        Ok(Paired { said, connect, mdns_off })
    }

    fn pair_qr(&self, on: &AdbHost, qr: &adb::pair::QrPairing, sure: bool, cancel: &AtomicBool) -> Result<Paired, PairError> {
        use crate::adb::program::{self, PairCheck, Places};
        let server = self.server_of(on);
        // The version check first: it is asked before the code waits for a scan, not after.
        match on {
            AdbHost::Local => {
                let prog = program::find(&Places::from_env(program_setting())).ok_or_else(|| PairError::Failed(program::NOT_FOUND.to_string()))?;
                let protocol = self.rt.block_on(async { tokio::time::timeout(Duration::from_secs(2), server.version()).await.ok()?.ok() });
                match program::pair_check(&prog, protocol) {
                    PairCheck::TooOld(why) => return Err(PairError::Failed(why)),
                    PairCheck::AskFirst { program: p, server: s } if !sure => return Err(PairError::Ask(program::pair_question(p, s))),
                    _ => {}
                }
            }
            AdbHost::Address { .. } => return Err(PairError::Failed(PAIR_AT_ADDRESS.to_string())),
            AdbHost::Ssh { .. } => {}
        }
        let (host, port) = self.rt.block_on(adb::pair::wait_for_scan(&server, qr, adb::pair::SCAN_WAIT, adb::pair::LOOK_EVERY, cancel)).map_err(PairError::Failed)?;
        self.pair(on, &format!("{host}:{port}"), qr.password(), true)
    }

    fn adb_status_line(&self, on: &AdbHost) -> String {
        self.status_line(on)
    }

    /// The method of the same name in `adb_server.rs`.
    fn restart_adb_server(&self, on: &AdbHost, verbose: bool) -> Result<(), String> {
        AdbRemote::restart_adb_server(self, on, verbose)
    }

    /// The method of the same name in `adb_server.rs`.
    fn adb_log_copy(&self, on: &AdbHost) -> Result<PathBuf, String> {
        AdbRemote::adb_log_copy(self, on)
    }
}

/// The Replace that tells a followed Logcat of `d` to read `spec` (its apps)
/// from now on.
pub fn replace_with(d: &Device, spec: &LogcatSpec, window: usize) -> crate::live::SourceCommand {
    let preset = PresetFields::Logcat { buffers: spec.buffers_arg(), lines: window.min(u32::MAX as usize) as u32, advanced: spec.advanced.clone() };
    let command = preset.first_command().unwrap_or_default();
    crate::live::SourceCommand::Replace {
        server_id: d.name.clone(),
        target: crate::workspace::RemoteTarget::Command { command, preset: Some(preset), restart_on_exit: true, packages: spec.apps() },
        name: spec.name(&d.name),
    }
}

/// Said where "Pair with code…" is greyed: a server at an address.
pub const PAIR_AT_ADDRESS: &str = "Pair on the machine that runs the adb server";

impl AdbRemote {
    /// `adb pair` on the machine of the SSH Device `device`, after the same version check as here:
    /// its program found there, compared with its running server.
    fn pair_over_ssh(&self, device: &str, server: &AdbServer, addr: &str, code: &str, _sure: bool) -> Result<String, PairError> {
        let adb = Store::load().devices().into_iter().find(|s| s.kind == Kind::Ssh && s.name == device).and_then(|s| s.var("adb").map(str::to_string));
        let source = self.ssh.sessions_of(device);
        let _ = server;
        self.rt
            .block_on(async move {
                let session = source.session().await?;
                adb::forward::pair_over_ssh(&session, device, adb.as_deref(), addr, code).await
            })
            .map_err(PairError::Failed)
    }
}

/// Connects the SSH Device `name` and waits for it, handing on what it asks (a host key, a
/// password) and its steps to `events`, the ADB Device's own.
fn connect_ssh_first(ssh: &SshRemote, name: &str, events: &mpsc::UnboundedSender<ConnEvent>) -> Result<(), String> {
    let Some(sd) = Store::load().devices().into_iter().find(|d| d.kind == Kind::Ssh && d.name == name) else {
        return Err(format!("{name} is not a saved SSH Device"));
    };
    let (tx, mut rx) = mpsc::unbounded_channel();
    ssh.connect(&sd, tx);
    while let Some(ev) = rx.blocking_recv() {
        match ev {
            ConnEvent::Ready(_) => return Ok(()),
            ConnEvent::Failed(m) => return Err(m),
            other => {
                let _ = events.send(other);
            }
        }
    }
    Err(format!("{name} did not answer"))
}

/// The serial to use for an "any" Device when several devices of its kind are there: ask which
/// (the connect dialog's question, a number typed). `None`: one or none, `reach` says which.
async fn which_one(server: &AdbServer, place: &AdbPlace, events: &mpsc::UnboundedSender<ConnEvent>) -> Result<Option<String>, crate::remote::ConnectError> {
    use crate::remote::ConnectError;
    adb::live::ensure_server(server, place.program.clone()).await?;
    let list = adb::devices::list(server).await.map_err(|e| ConnectError::Network(e.to_string()))?;
    let adb::transport::PickError::Several(many) = (match adb::transport::pick(&place.target, &list) {
        Err(e) => e,
        Ok(_) => return Ok(None),
    }) else {
        return Ok(None);
    };
    let (title, prompt) = which_one_words(&many);
    let (reply, answer) = tokio::sync::oneshot::channel();
    let _ = events.send(ConnEvent::Ask { title, prompts: vec![(prompt, true)], reply });
    let Some(typed) = answer.await.ok().flatten() else {
        return Err(ConnectError::Stopped("No phone was picked".into()));
    };
    pick_answer(&many, typed.first().map(String::as_str).unwrap_or("")).map(Some).ok_or_else(|| ConnectError::Stopped(format!("{} is not one of the phones", typed.first().map(String::as_str).unwrap_or(""))))
}

/// The question "Which one?" and its prompt: a number per phone.
pub fn which_one_words(many: &[Found]) -> (String, String) {
    let rows: Vec<String> = many.iter().enumerate().map(|(i, f)| format!("{} {}", i + 1, adb::devices::named(f))).collect();
    ("Which one?".to_string(), format!("{}. Type its number", rows.join(" · ")))
}

/// The serial of the phone the user answered with: its number (1…), or its serial.
pub fn pick_answer(many: &[Found], typed: &str) -> Option<String> {
    let t = typed.trim();
    t.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).and_then(|i| many.get(i)).or_else(|| many.iter().find(|f| f.serial == t)).map(|f| f.serial.clone())
}

/// Where the app's Settings (Settings › ADB) are read from: set once by the app at start,
/// since the core has no Settings of its own. Unset (tests, other front ends): no setting.
static SETTINGS: std::sync::OnceLock<(fn() -> Option<u16>, fn() -> Option<PathBuf>)> = std::sync::OnceLock::new();

/// Tells the core how to read the ADB port and ADB program settings (each read when needed,
/// so a change shows at once). Only the first call counts.
pub fn set_settings(port: fn() -> Option<u16>, program: fn() -> Option<PathBuf>) {
    let _ = SETTINGS.set((port, program));
}

/// The port of This Computer's adb server that Settings › ADB sets; None: not set.
pub fn port_setting() -> Option<u16> {
    SETTINGS.get().and_then(|(port, _)| port())
}

/// The ADB program setting (Settings › Devices › ADB); None: found on its own.
pub fn program_setting() -> Option<PathBuf> {
    SETTINGS.get().and_then(|(_, program)| program())
}

/// The line under the ADB program setting: the program found (and its
/// version), and whether a server runs now. Blocking.
pub fn found_line() -> String {
    use crate::adb::program::{self, Places};
    let prog = match program::find(&Places::from_env(program_setting())) {
        Some(p) => format!("Found adb {} · {}", p.version.text, p.path.display()),
        None => program::NOT_FOUND.to_string(),
    };
    let server = AdbServer::local(port_setting());
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build();
    let running = rt.ok().and_then(|rt| rt.block_on(async { tokio::time::timeout(Duration::from_secs(2), server.version()).await.ok()?.ok() }));
    match running {
        Some(v) => format!("{prog} · server {} running (protocol {v})", server.addr),
        None => format!("{prog} · no server running now"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logcat_spec_names_and_buffers() {
        let s = LogcatSpec::default();
        assert_eq!(s.buffers_arg(), "main,system,crash");
        assert_eq!(s.name("pixel-7"), "pixel-7:logcat");
        let s = LogcatSpec { buffers: vec!["main".into(), " events ".into(), String::new()], packages: vec!["com.example.shop".into()], advanced: Default::default() };
        assert_eq!(s.buffers_arg(), "main,events");
        assert_eq!(s.name("pixel-7"), "pixel-7:logcat · com.example.shop");
    }

    #[test]
    fn logcat_spec_name_of_several_apps_is_the_first_and_how_many_more() {
        let s = LogcatSpec { buffers: vec![], packages: vec![" com.a ".into(), "com.b".into(), String::new(), "com.c".into(), "com.b".into()], advanced: Default::default() };
        assert_eq!(s.apps(), vec!["com.a", "com.b", "com.c"]);
        assert_eq!(s.name("pixel-7"), "pixel-7:logcat · com.a +2");
        assert_eq!(s.tooltip("pixel-7"), "pixel-7: com.a\ncom.b\ncom.c");
        let none = LogcatSpec { buffers: vec![], packages: vec!["  ".into()], advanced: Default::default() };
        assert_eq!(none.name("pixel-7"), "pixel-7:logcat");
        assert_eq!(none.tooltip("pixel-7"), "pixel-7: every app");
    }

    #[test]
    fn advanced_options_are_said_after_the_name_and_in_the_tooltip() {
        use crate::adb::advanced::{LogcatAdvanced, LogcatLayout, LogcatTime};
        // All defaults: the names and tooltips it always had, no note.
        let plain = LogcatSpec::default();
        assert_eq!(plain.name("pixel-7"), "pixel-7:logcat");
        assert_eq!(plain.tooltip("pixel-7"), "pixel-7: every app");
        assert!(plain.notes().is_empty());
        let spec = |advanced| LogcatSpec { advanced, ..Default::default() };
        let filtered = spec(LogcatAdvanced { device_filter: "OkHttp:D *:S".into(), ..Default::default() });
        assert_eq!(filtered.name("pixel-7"), "pixel-7:logcat · advanced");
        assert_eq!(filtered.tooltip("pixel-7"), "pixel-7: every app\nAdvanced\nfilter on device: OkHttp:D *:S");
        assert_eq!(filtered.notes(), vec![DEVICE_FILTER_NOTE.to_string()]);
        // With apps, "advanced" comes last.
        let apps = LogcatSpec { packages: vec!["com.a".into(), "com.b".into()], advanced: LogcatAdvanced { layout: LogcatLayout::Brief, ..Default::default() }, ..Default::default() };
        assert_eq!(apps.name("pixel-7"), "pixel-7:logcat · com.a +1 · advanced");
        assert_eq!(apps.tooltip("pixel-7"), "pixel-7: com.a\ncom.b\nAdvanced\nlayout: brief");
        // A layout without dates: Arrival Time is said; a device filter is said beside it.
        let both = spec(LogcatAdvanced { layout: LogcatLayout::Brief, regex: "boom".into(), ..Default::default() });
        assert_eq!(both.notes(), vec![NO_DATES_NOTE.to_string(), DEVICE_FILTER_NOTE.to_string()]);
        assert_eq!(spec(LogcatAdvanced { layout: LogcatLayout::Brief, ..Default::default() }).notes(), vec![NO_DATES_NOTE.to_string()]);
        // Time since boot has no dates either; µs and a layout with a date do.
        assert_eq!(spec(LogcatAdvanced { time: LogcatTime::SinceBoot, ..Default::default() }).notes(), vec![NO_DATES_NOTE.to_string()]);
        assert!(spec(LogcatAdvanced { layout: LogcatLayout::Time, time: LogcatTime::Us, ..Default::default() }).notes().is_empty());
        // Extra arguments may hold filter specs too, so they count as a device filter.
        assert_eq!(spec(LogcatAdvanced { extra: "*:W".into(), ..Default::default() }).notes(), vec![DEVICE_FILTER_NOTE.to_string()]);
    }

    #[test]
    fn the_break_of_an_edited_logcat_says_what_it_reads_now() {
        use crate::adb::advanced::{LogcatAdvanced, LogcatLayout, LogcatTime};
        let filtered = LogcatSpec { advanced: LogcatAdvanced { device_filter: "OkHttp:D *:S".into(), ..Default::default() }, ..Default::default() };
        assert_eq!(filtered.now_reads(), "now reads main, system, crash · filtered on the device: OkHttp:D *:S");
        assert_eq!(LogcatSpec::default().now_reads(), "now reads main, system, crash");
        let many = LogcatSpec {
            buffers: vec!["main".into()],
            packages: vec!["com.a".into(), "com.b".into()],
            advanced: LogcatAdvanced { layout: LogcatLayout::Time, time: LogcatTime::Us, pid: Some(4127), regex: "boom".into(), device_filter: "*:W".into(), extra: "-m 5".into() },
        };
        assert_eq!(many.now_reads(), "now reads main · apps com.a, com.b · layout time · time µs · filtered on the device: *:W --pid 4127 -e boom -m 5");
    }

    #[test]
    fn apps_are_parsed_from_commas_spaces_and_lines() {
        assert_eq!(parse_packages("com.a, com.b  com.c\ncom.a;com.d"), vec!["com.a", "com.b", "com.c", "com.d"]);
        assert!(parse_packages("  , ").is_empty());
        assert_eq!(parse_packages("com.a"), vec!["com.a"]);
        assert_eq!(packages_text(&["com.a".to_string(), " ".to_string(), "com.b".to_string()]), "com.a, com.b");
    }

    #[test]
    fn names_are_always_quoted_in_the_commands() {
        let name = "/sdcard/Download/it's; rm -rf x.txt";
        assert_eq!(mkdir_command(name), r"mkdir -p -- '/sdcard/Download/it'\''s; rm -rf x.txt'");
        assert_eq!(delete_command(name, false), r"rm -f -- '/sdcard/Download/it'\''s; rm -rf x.txt'");
        assert_eq!(delete_command(name, true), r"rmdir -- '/sdcard/Download/it'\''s; rm -rf x.txt'");
        // A folder's trailing slash is not part of its name.
        assert_eq!(delete_command("/sdcard/old/", true), "rmdir -- '/sdcard/old'");
        assert_eq!(mkdir_command("/sdcard/new/"), "mkdir -p -- '/sdcard/new'");
        // A name that starts with `-` cannot be an option: `--` comes first.
        assert_eq!(delete_command("-rf", false), "rm -f -- '-rf'");
    }

    #[test]
    fn a_command_that_fails_says_what_the_device_said() {
        let out = |stdout: &str, stderr: &str, status: Option<u32>| adb::Output { stdout: stdout.into(), stderr: stderr.into(), status };
        assert_eq!(command_result(&out("", "", Some(0))), Ok(()));
        assert_eq!(command_result(&out("", "rmdir: failed to remove '/sdcard/x': Directory not empty\n", Some(1))), Err("rmdir: failed to remove '/sdcard/x': Directory not empty".to_string()));
        assert_eq!(command_result(&out("", "", Some(2))), Err("exit 2".to_string()));
        // Without shell v2 stderr comes mixed into stdout and there is no status.
        assert_eq!(command_result(&out("mkdir: Read-only file system\n", "", None)), Err("mkdir: Read-only file system".to_string()));
        assert_eq!(command_result(&out("", "", None)), Ok(()));
    }

    #[test]
    fn a_sync_entry_is_a_file_entry() {
        let e = |name: &str, mode: u32, size: u64, mtime: u32| SyncEntry { name: name.into(), mode, size, mtime, link: false };
        let dir = file_entry(&e("Download", 0o040771, 0, 1_700_000_000));
        assert_eq!((dir.name.as_str(), dir.is_dir, dir.size, dir.modified, dir.perm), ("Download", true, 0, Some(1_700_000_000), Some(0o771)));
        let file = file_entry(&e("a.log", 0o100660, 5_000_000_000, 0));
        assert_eq!((file.is_dir, file.size, file.modified, file.perm), (false, 5_000_000_000, None, Some(0o660)));
        assert_eq!((file.owner, file.group, file.link, file.broken), (None, None, None, false));
        // Only the permission bits (and setuid, setgid, sticky): not the file type.
        assert_eq!(file_entry(&e("t", 0o101777, 1, 1)).perm, Some(0o1777));
    }

    #[test]
    fn an_unreadable_folder_has_its_own_sentence() {
        assert_eq!(list_error("pixel-7", "/sdcard/Android/data/", ListError::NotReadable), "pixel-7 does not let adb read /sdcard/Android/data/");
        assert_eq!(list_error("pixel-7", "/nope/", ListError::NotFound), "No such folder: /nope/");
        assert_eq!(list_error("pixel-7", "/sdcard/a.txt", ListError::NotADirectory), "/sdcard/a.txt is not a folder");
        assert_eq!(list_error("pixel-7", "/", ListError::Adb(crate::adb::AdbError::Fail("device offline".into()))), "device offline");
    }
}
