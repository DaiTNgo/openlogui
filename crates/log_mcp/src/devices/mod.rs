//! Saved SSH and ADB Devices (`--devices`, ADR-0051): the app's permission,
//! read from disk before each connection, and nobody there to answer. Nothing
//! is written, no saved password is read, and no question is waited for.

mod guard;
#[cfg(test)]
mod tests;

use crate::follow::Follower;
use log_core::device::agent_gate;
use log_core::device::{ConnEvent, Device, FileEntry, Follow, Kind, LogcatSpec, Remote, Router, Store, glob_picks, is_glob};
use log_core::live::{SourceCommand, SourceStatus};
use log_core::live_space::{LiveFile, LiveSpace, Limits};
use log_core::log_format::{FormatChoice, LogFormat};
use log_core::prefs::{self, Prefs};
use log_core::remote::{Gate, MemorySecrets};
use log_core::remote_command::LOGCAT_BUFFERS;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The newest lines read of each file.
const DEFAULT_LAST: usize = 10_000;
const MAX_LAST: usize = 100_000;
/// The most files one `open` follows.
const MAX_FILES: usize = 10;
const DEFAULT_ENTRIES: usize = 50;
const MAX_ENTRIES: usize = 500;
/// How long a Device gets to connect, and then to give its first lines.
const WITHIN: Duration = Duration::from_secs(60);
/// No more lines for this long: the first ones are in.
const QUIET: Duration = Duration::from_millis(1500);
/// A log that never goes quiet (a busy Logcat) is answered after this long.
const BUSY: Duration = Duration::from_secs(10);
const STEP: Duration = Duration::from_millis(20);
const STOPPED: &str = "stopped";

/// What `open` asks of a Device.
#[derive(Default)]
pub struct DeviceAsk {
    pub device: String,
    pub paths: Vec<String>,
    pub logcat: bool,
    pub packages: Vec<String>,
    pub buffers: Vec<String>,
    pub last_lines: Option<usize>,
    pub log_format: Option<String>,
}

/// A log of a Device, followed.
pub struct Opened {
    pub follower: Arc<Follower>,
    /// Whether it may still be answered: asked at each later call.
    pub gate: Gate,
    /// What `open` says after the log's id.
    pub said: String,
}

pub struct Devices {
    /// Tests: every connection goes to this.
    fixed: Option<Arc<dyn Remote>>,
}

/// Text from a Device or a file name, with nothing that could make a line of its own.
pub(crate) fn clean(s: &str) -> String {
    s.chars().take(300).map(|c| if c.is_control() { ' ' } else { c }).collect()
}

fn adb_port() -> Option<u16> {
    let p = Prefs::load();
    p.is_changed(prefs::ADB_PORT).then(|| p.number(prefs::ADB_PORT)).and_then(|n| u16::try_from(n).ok()).filter(|p| *p != 0)
}

fn adb_program() -> Option<PathBuf> {
    let p = Prefs::load().choice(prefs::ADB_PROGRAM);
    (!p.trim().is_empty()).then(|| PathBuf::from(p.trim()))
}

/// Whether connecting `d` would run a command on this computer: its own Route, or that of the
/// SSH Device its adb server is on.
fn no_command(devices: &[Device], d: &Device) -> Result<(), String> {
    agent_gate::command_refusal(devices, &d.name, false)?;
    if d.kind == Kind::Adb
        && let Some(ssh) = d.adb_server.ssh_device()
    {
        agent_gate::command_refusal(devices, ssh, false)?;
    }
    Ok(())
}

/// The Device `name`, if the Settings and Devices on disk now let an agent connect it.
fn permit(name: &str) -> Result<Device, String> {
    let settings = Prefs::load();
    let devices = Store::load().devices();
    agent_gate::check_devices(&settings, Some(name), &devices)?;
    let d = devices.iter().find(|d| d.name == name).ok_or_else(|| format!("there is no Device \"{}\"", clean(name)))?;
    no_command(&devices, d)?;
    if !matches!(d.kind, Kind::Ssh | Kind::Adb) {
        return Err(format!("{} is a {} Device: only SSH and ADB Devices are read here", d.name, d.kind.label()));
    }
    Ok(d.clone())
}

fn gate_of(name: &str) -> Gate {
    let name = name.to_string();
    Gate::new(move || permit(&name).map(drop))
}

fn would_ask(device: &str) -> String {
    format!(
        "{device}: signing in would ask something only the user can answer (a password, a key's passphrase, a one-time code, or which phone), and nobody is here. \
Saved passwords are not read: use a key without a passphrase or ssh-agent, or read it in the app"
    )
}

fn host_key(device: &str) -> String {
    format!("{device}: the host key (of it or of a Jump Server) is unknown or changed. Nothing was trusted or saved: the user connects it once in the app and checks the fingerprint")
}

/// Why `device` did not connect or read, without the text of a failed sign-in.
fn failed(device: &str, why: &str) -> String {
    let sign_in = ["Authentication failed", "Sign-in", "Password needed", "Cancelled", "Waiting to connect"];
    if why.contains("Host key") {
        host_key(device)
    } else if sign_in.iter().any(|s| why.starts_with(s)) {
        format!("{device}: sign-in failed. Keys and ssh-agent only (saved passwords are not read): check that it connects in the app without asking")
    } else {
        format!("{device}: {}", clean(why))
    }
}

/// One Device connected for one call or one open log: disconnected when dropped.
struct Conn {
    remote: Option<Arc<dyn Remote>>,
    device: Device,
}

impl Conn {
    fn remote(&self) -> &dyn Remote {
        self.remote.as_deref().expect("taken on drop only")
    }

    /// Connects, refusing at once whatever would be asked.
    fn connect(&self, stop: &AtomicBool) -> Result<(), String> {
        let name = &self.device.name;
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        self.remote().need_connection(&self.device).map(|c| c.connect(&self.device, tx)).map_err(|e| failed(name, &e))?;
        let start = Instant::now();
        let mut refused = None;
        loop {
            match rx.try_recv() {
                Ok(ConnEvent::Ready(_)) => return Ok(()),
                Ok(ConnEvent::Failed(why)) => return Err(refused.unwrap_or_else(|| failed(name, &why))),
                Ok(ConnEvent::HostKey { reply, .. } | ConnEvent::HostKeyChanged { reply, .. }) => {
                    let _ = reply.send(false);
                    refused = Some(host_key(name));
                }
                Ok(ConnEvent::Ask { reply, .. }) => {
                    let _ = reply.send(None);
                    refused = Some(would_ask(name));
                }
                Ok(ConnEvent::Step(_)) => {}
                Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => return Err(refused.unwrap_or_else(|| format!("{name}: did not connect"))),
                Err(tokio::sync::mpsc::error::TryRecvError::Empty) => {
                    if stop.load(Ordering::Relaxed) {
                        return Err(STOPPED.into());
                    }
                    if start.elapsed() > WITHIN {
                        return Err(format!("{name}: no answer in {} s (an ssh-agent that waits for an approval does this)", WITHIN.as_secs()));
                    }
                    std::thread::sleep(STEP);
                }
            }
        }
    }
}

impl Drop for Conn {
    fn drop(&mut self) {
        // On a thread of its own: disconnecting blocks, and so does dropping the clients' runtimes.
        if let Some(remote) = self.remote.take() {
            let device = self.device.clone();
            std::thread::spawn(move || remote.connection(&device).map(|c| c.disconnect(&device)));
        }
    }
}

/// An absolute path with no control character.
fn absolute(path: &str) -> Result<(), String> {
    if !path.starts_with('/') || path.chars().any(char::is_control) {
        return Err(format!("\"{}\": give an absolute path on the Device", clean(path)));
    }
    Ok(())
}

/// The newest first.
fn by_time(entries: &mut [FileEntry]) {
    entries.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.name.cmp(&b.name)));
}

/// A folder's entries as a table, the newest first: what `list` answers, of a
/// Device and of this computer. `place` says whose they are.
pub(crate) fn table(mut entries: Vec<FileEntry>, place: &str, limit: Option<usize>) -> String {
    by_time(&mut entries);
    let limit = limit.unwrap_or(DEFAULT_ENTRIES).clamp(1, MAX_ENTRIES);
    let mut out = vec![format!("{} entries in {place}", entries.len()), "name\tsize\tmodified".to_string()];
    for e in entries.iter().take(limit) {
        let time = e
            .modified
            .and_then(|s| chrono::DateTime::from_timestamp(i64::try_from(s).ok()?, 0))
            .map(|t| t.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S").to_string())
            .unwrap_or_default();
        out.push(format!("{}{}\t{}\t{time}", clean(&e.name), if e.is_dir { "/" } else { "" }, e.size));
    }
    if entries.len() > limit {
        out.push(format!("{} more left out: raise limit", entries.len() - limit));
    }
    out.join("\n")
}

/// The files `paths` name on the Device, globs (in the last part only) newest first, and how
/// many more than [`MAX_FILES`] there were.
fn files(conn: &Conn, paths: &[String]) -> Result<(Vec<String>, usize), String> {
    let mut out: Vec<String> = Vec::new();
    for path in paths {
        absolute(path)?;
        if !is_glob(path) {
            out.push(path.clone());
            continue;
        }
        let cut = path.rfind('/').map_or(0, |i| i + 1);
        let (dir, name) = path.split_at(cut);
        if is_glob(dir) {
            return Err(format!("\"{}\": a glob may only be in the file's name", clean(path)));
        }
        permit(&conn.device.name)?;
        let mut entries = conn.remote().need_files(&conn.device).and_then(|r| r.list(&conn.device, dir)).map_err(|e| failed(&conn.device.name, &e))?;
        by_time(&mut entries);
        // A file of exactly this name is itself, `[` and `*` and all.
        let picked = if entries.iter().any(|e| !e.is_dir && e.name == name) { vec![name.to_string()] } else { glob_picks(path, &entries) };
        if picked.is_empty() {
            return Err(format!("\"{}\": no file matches", clean(path)));
        }
        out.extend(picked.into_iter().map(|n| format!("{dir}{n}")));
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|p| seen.insert(p.clone()));
    let more = out.len().saturating_sub(MAX_FILES);
    out.truncate(MAX_FILES);
    Ok((out, more))
}

/// The Logcat asked for. Its buffers and apps go into a command on the phone, so only what
/// they can be is taken.
fn logcat(d: &Device, ask: &DeviceAsk) -> Result<LogcatSpec, String> {
    if let Some(bad) = ask.buffers.iter().find(|b| !LOGCAT_BUFFERS.contains(&b.as_str())) {
        return Err(format!("unknown buffer \"{}\": use {}", clean(bad), LOGCAT_BUFFERS.join(", ")));
    }
    let app = |p: &&String| p.is_empty() || !p.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_');
    if let Some(bad) = ask.packages.iter().find(app) {
        return Err(format!("\"{}\" is not a package name", clean(bad)));
    }
    let buffers = if ask.buffers.is_empty() { d.logcat_buffers.clone() } else { ask.buffers.clone() };
    Ok(LogcatSpec { buffers, packages: ask.packages.clone(), advanced: Default::default() })
}

/// Takes the first lines in: until every file reads and no more come.
fn settle(live: &mut LiveSpace, device: &str, gate: &Gate, stop: &AtomicBool) -> Result<(), String> {
    let start = Instant::now();
    let mut last = Instant::now();
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err(STOPPED.into());
        }
        if live.pump() {
            last = Instant::now();
        }
        let mut reading = true;
        for f in &live.files {
            match &f.status {
                SourceStatus::Live | SourceStatus::Exited(_) => {}
                SourceStatus::Connecting | SourceStatus::Reconnecting => reading = false,
                SourceStatus::NeedsSecret | SourceStatus::AuthFailed | SourceStatus::SignInRequired(_) => return Err(would_ask(device)),
                SourceStatus::WaitingForFile | SourceStatus::Gone => return Err(format!("{device}: {}: no such file", clean(&f.name))),
                SourceStatus::Error(why) => {
                    gate.check()?;
                    return Err(failed(device, why));
                }
                other => return Err(failed(device, &other.label())),
            }
        }
        if reading && (last.elapsed() >= QUIET || start.elapsed() >= BUSY) {
            return Ok(());
        }
        if start.elapsed() > WITHIN {
            return Err(format!("{device}: gave no lines in {} s", WITHIN.as_secs()));
        }
        std::thread::sleep(STEP);
    }
}

impl Devices {
    /// With `--devices` only.
    pub fn new() -> Devices {
        // Settings › Devices › ADB, as the app reads them.
        log_core::device::adb::set_settings(adb_port, adb_program);
        Devices { fixed: None }
    }

    #[cfg(test)]
    pub fn with_remote(remote: Arc<dyn Remote>) -> Devices {
        Devices { fixed: Some(remote) }
    }

    /// Clients of its own, with no saved password: nothing is shared between calls.
    fn conn(&self, device: Device, gate: &Gate) -> Conn {
        let remote = match &self.fixed {
            Some(r) => r.clone(),
            None => Arc::new(Router::guarded(Arc::new(MemorySecrets::default()), gate.clone())),
        };
        Conn { remote: Some(remote), device }
    }

    /// Connects the Device and follows what is asked (blocking).
    pub fn open(&self, ask: &DeviceAsk, stop: &AtomicBool) -> Result<Opened, String> {
        let d = permit(&ask.device)?;
        let spec = if ask.logcat {
            if d.kind != Kind::Adb {
                return Err(format!("{} is not an Android device: logcat is read from an ADB Device", d.name));
            }
            if !ask.paths.is_empty() {
                return Err("give paths or logcat, not both".into());
            }
            Some(logcat(&d, ask)?)
        } else {
            if ask.paths.is_empty() {
                return Err("give paths, or logcat on an ADB Device".into());
            }
            if !ask.packages.is_empty() || !ask.buffers.is_empty() {
                return Err("packages and buffers go with logcat".into());
            }
            ask.paths.iter().try_for_each(|p| absolute(p))?;
            None
        };
        let lib = log_core::formats::library();
        let chosen: Option<&LogFormat> = match &ask.log_format {
            Some(wanted) => {
                let found = lib.iter().find(|f| f.id == *wanted).or_else(|| lib.iter().find(|f| f.name.eq_ignore_ascii_case(wanted)));
                Some(found.ok_or_else(|| format!("there is no Log Format \"{}\"", clean(wanted)))?)
            }
            None => None,
        };

        let gate = gate_of(&d.name);
        let conn = Arc::new(self.conn(d.clone(), &gate));
        conn.connect(stop)?;
        let (follows, more) = match spec {
            Some(spec) => (vec![Follow::Logcat(spec)], 0),
            None => {
                let (paths, more) = files(&conn, &ask.paths)?;
                (paths.into_iter().map(Follow::File).collect(), more)
            }
        };

        let window = ask.last_lines.unwrap_or(DEFAULT_LAST).clamp(1, MAX_LAST);
        let mut live = LiveSpace::new(d.name.clone(), Limits { window, ..Limits::default() });
        live.format = chosen.map(|f| FormatChoice::Format(f.id.clone()));
        let mut taken: Vec<(String, String)> = Vec::new();
        for what in follows {
            permit(&d.name)?;
            let base = match &what {
                Follow::File(p) => p.rsplit('/').next().unwrap_or(p).to_string(),
                Follow::Logcat(spec) => spec.name("").trim_start_matches(':').to_string(),
                _ => unreachable!("only files and a Logcat are asked for"),
            };
            let handle = conn.remote().need_follows(&d).and_then(|r| r.follow_from(&d, &what, window, None, None)).map_err(|e| failed(&d.name, &e))?;
            // An SSH file shows its last thousand lines; the rest of the window is asked for.
            if matches!(what, Follow::File(_)) {
                handle.send(SourceCommand::SetWindow(window));
            }
            let handle = guard::guarded(handle, conn.clone(), gate.clone());
            let key = if matches!(what, Follow::Logcat(_)) { log_core::live::LOGCAT_KEY } else { base.as_str() };
            let own = chosen.cloned().or_else(|| log_core::formats::format_for(&lib, Path::new(key)));
            let options = log_core::formats::options_of(own.as_ref());
            let name = log_core::live::sources::suggest_name(&base, &d.name, &taken);
            taken.push((name.clone(), d.name.clone()));
            live.add(LiveFile::new(name, d.name.clone(), what, handle, options, window).with_own(own));
        }
        settle(&mut live, &d.name, &gate, stop)?;
        permit(&d.name)?;

        let names: Vec<&str> = taken.iter().map(|(n, _)| n.as_str()).collect();
        let mut notes = vec![format!(
            "note: only the newest {window} lines of each file were read from {}; older lines there were not read, so a count is not of the whole log",
            d.name
        )];
        if more > 0 {
            notes.push(format!("note: {more} more files matched and were not read: only {MAX_FILES} are followed"));
        }
        let follower = Follower::start(live, notes);
        let view = follower.view();
        let mut said = vec![format!("{} rows from {}", view.space.len(), d.name), format!("files: {}", clean(&names.join(", ")))];
        match &view.space.reading.format {
            Some(f) => said.push(format!("Log Format: {}", f.name)),
            None => said.push("no Log Format given: read by Auto-detect".into()),
        }
        if !view.fields.is_empty() {
            said.push(format!("fields: {}", clean(&view.fields.join(", "))));
        }
        said.push("followed: new lines are added as they come".into());
        said.extend(view.notes);
        said.push(format!("cursor: {}", follower.cursor()));
        Ok(Opened { follower, gate, said: said.join("\n") })
    }

    /// The Devices agents may use, or the files in `dir` of one, newest first (blocking).
    pub fn list(&self, device: Option<&str>, dir: Option<&str>, limit: Option<usize>, stop: &AtomicBool) -> Result<String, String> {
        let Some(device) = device else {
            if dir.is_some() {
                return Err("dir needs device".into());
            }
            let devices = Store::load().devices();
            agent_gate::check_devices(&Prefs::load(), None, &devices)?;
            // Name and kind only: no address, user or key path.
            let lines: Vec<String> = devices
                .iter()
                .filter(|d| d.agents && matches!(d.kind, Kind::Ssh | Kind::Adb) && no_command(&devices, d).is_ok())
                .map(|d| format!("{}\t{}", clean(&d.name), d.kind.label()))
                .collect();
            return Ok(if lines.is_empty() {
                "no Device can be used: the user ticks \"Agents may use this Device\" in its Settings in the app".into()
            } else {
                format!("device\tkind\n{}", lines.join("\n"))
            });
        };
        let d = permit(device)?;
        let mut dir = dir.map_or_else(|| d.home(), str::to_string);
        absolute(&dir)?;
        if !dir.ends_with('/') {
            dir.push('/');
        }
        let gate = gate_of(&d.name);
        let conn = self.conn(d, &gate);
        conn.connect(stop)?;
        gate.check()?;
        let entries = conn.remote().need_files(&conn.device).and_then(|r| r.list(&conn.device, &dir)).map_err(|e| failed(&conn.device.name, &e))?;
        Ok(table(entries, &format!("{} on {}", clean(&dir), conn.device.name), limit))
    }
}
