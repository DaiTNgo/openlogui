//! A Device in memory, for tests (feature `testing`).

use super::*;
use crate::live::source::{EarlierFile, EarlierStart};
use crate::breaks::BreakKind;
use crate::live::{SourceCommand, SourceEvent, SourceHandle, SourceStatus};
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::{mpsc, oneshot};

/// Where a fake Shell's output goes, and why it ended; emptied, the Shell ends.
type ShellSlot = Arc<Mutex<Option<(OutputSender, oneshot::Sender<ShellEnd>)>>>;

/// Ends the Shell of `slot`, saying why.
fn end_shell(slot: &ShellSlot, why: ShellEnd) {
    if let Some((_, end)) = slot.lock().unwrap().take() {
        let _ = end.send(why);
    }
}

/// A Device in memory, for tests and demos: folders and files are whatever
/// [`FakeRemote::put`] adds; a host with `ask` in it asks a verification
/// code, one with `pw` a password (files cannot be read before it is given), one with `down` cannot be reached,
/// one with `newkey` shows a host key never seen (until trusted); the Shell echoes what is typed,
/// `exit` (or `exit 3`) ends it and [`FakeRemote::drop_shells`] loses the connection.
#[derive(Default)]
pub struct FakeRemote {
    files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    dirs: Arc<Mutex<Vec<String>>>,
    shells: Mutex<Vec<ShellSlot>>,
    /// The columns and rows each Shell was opened with, then each change of them.
    pub shell_sizes: Arc<Mutex<Vec<(u32, u32)>>>,
    cwd: Mutex<String>,
    /// What runs in the Shells ([`FakeRemote::run_in_shells`]), and how long asking takes, in ms.
    foreground: Mutex<Foreground>,
    foreground_ms: std::sync::atomic::AtomicU64,
    pub downloads: Mutex<Vec<String>>,
    /// The network is down: nothing connects or lists.
    down: std::sync::atomic::AtomicBool,
    /// How long an upload takes, in ms.
    upload_ms: std::sync::atomic::AtomicU64,
    /// Every command [`Exec::exec`] ran, oldest first.
    pub ran: Arc<Mutex<Vec<String>>>,
    /// Every command [`Exec::exec`] ended because its `stop` was turned
    /// on (it was still running), oldest first.
    pub cancelled: Arc<Mutex<Vec<String>>>,
    /// The files and commands followed, newest last.
    follows: Mutex<Vec<FakeFollow>>,
    /// The Devices whose connection was ended ([`Connection::disconnect`]), in order.
    pub disconnected: Mutex<Vec<String>>,
    /// The connections up (not ADB), by Device name, with the settings each was made with.
    sessions: Arc<Mutex<HashMap<String, Device>>>,
    /// The Port Forward rules on, by Device name and rule id.
    forwards_on: Mutex<std::collections::BTreeMap<(String, String), crate::remote::RuleState>>,
    /// Listening ports something else uses: a rule on one of them stays off ("Port N is in use").
    busy_ports: Mutex<std::collections::HashSet<u16>>,
    /// Each file or command followed, with the Starting Time asked, oldest first.
    pub starts: Mutex<Vec<(String, Option<String>)>>,
    /// The Devices signed in to (a host with `pw` in it asks a password the first time).
    signed: Arc<Mutex<std::collections::HashSet<String>>>,
    /// The Devices whose host key was trusted (a host with `newkey` in it asks until then).
    trusted: Arc<Mutex<std::collections::HashSet<String>>>,
    /// The Keychain: each Device name and secret kept by [`Connection::remember_secret`].
    pub remembered: Mutex<Vec<(String, String)>>,
    /// The connection drops halfway through every file read.
    cut: std::sync::atomic::AtomicBool,
    /// Called when half of a file has been read.
    halfway: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    /// When each file last changed: a clock that ticks once per write
    /// ([`FakeRemote::put`], [`FakeRemote::grow`], [`FakeRemote::rotate`]).
    mtimes: Mutex<HashMap<String, u64>>,
    clock: std::sync::atomic::AtomicU64,
    /// Every [`Files::stat_many`] asked: its Device and the paths, oldest first.
    pub stats: Mutex<Vec<(String, Vec<String>)>>,
    /// A file followed from now on reads on into its Rotated Files on Load
    /// more ([`FakeRemote::read_rotated`]).
    rotated: AtomicBool,
    /// Permission bits set by [`Files::chmod`] (others: 644 files, 755 folders).
    perms: Mutex<HashMap<String, u32>>,
    /// Symlinks, by their path (no `/` at the end), to what they point at.
    links: Mutex<HashMap<String, String>>,
    /// Files and folders [`Files::delete`], [`Files::chmod`] and [`Files::upload`] refuse ("Permission denied").
    refused: Mutex<std::collections::HashSet<String>>,
    /// Files [`Files::upload`] writes in place ([`Wrote::InPlace`]), as when
    /// no `.part` file can be made next to them.
    in_place: Mutex<std::collections::HashSet<String>>,
    /// Upload fails ("Connection lost") once this many bytes are written.
    upload_cut: Mutex<Option<u64>>,
    /// The Terminal's own shells ([`Exec::pipe`]) running now.
    pipes: Arc<Mutex<Vec<FakePipe>>>,
    /// How many Terminal shells were started, ever.
    pub pipes_started: Arc<std::sync::atomic::AtomicUsize>,
    /// The login shell of every Device (`bash` when empty); `fish` is one
    /// the Terminal's own shell does not run on.
    pub login_shell: Arc<Mutex<String>>,
    /// The rc file never ends: a Terminal shell never says it is ready.
    pub rc_hangs: Arc<AtomicBool>,
    /// Folders gone from every Device: `cd` there fails.
    pub gone: Arc<Mutex<std::collections::HashSet<String>>>,
    /// The Android side ([`FakeRemote::adb_found`] and the rest).
    adb: FakeAdb,
    /// Each file's inode: a new one after [`FakeRemote::rotate`].
    inodes: Mutex<HashMap<String, u64>>,
    /// Each file followed with a place to read on from (`resume`), and
    /// whether it was still the same file, oldest first.
    pub resumed: Mutex<Vec<(String, bool)>>,
    /// Every Device [`Connection::probe`] tested, as the form held it, oldest first.
    pub probed: Mutex<Vec<Device>>,
    /// Every `address` and `code` [`AdbServers::pair`] was asked to pair with, oldest first.
    pub paired: Mutex<Vec<(String, String)>>,
    /// Every adb server [`AdbServers::restart_adb_server`] restarted, with whether it was the verbose
    /// restart, oldest first. Cancel in the question leaves it empty.
    pub restarted: Mutex<Vec<(AdbHost, bool)>>,
    /// Every adb server [`AdbServers::discover`] was asked about, oldest first.
    pub discovered: Mutex<Vec<AdbHost>>,
    /// What [`Connection::probe`] says for a host (an ADB Device: its serial, or its `host:port`), set
    /// by [`FakeRemote::probe_says`]; the others are told as `host` and `serial` words say.
    probe_says: Mutex<HashMap<String, Result<String, String>>>,
}

/// What a [`FakeRemote`] says as adb. An ADB Device connects by its serial:
/// one with `unauth` in it waits for "Allow" and one with `offline` waits
/// for its device to come back (both until [`FakeRemote::allow`]), one with
/// `gone` is not plugged in; any other connects at once.
#[derive(Default)]
struct FakeAdb {
    /// What adb sees now (None: no adb); every `discover` hears each change.
    found: Mutex<Option<Result<Vec<crate::adb::Found>, String>>>,
    finders: Mutex<Vec<mpsc::UnboundedSender<Result<Vec<crate::adb::Found>, String>>>>,
    /// The apps every ADB Device lists.
    apps: Mutex<Vec<String>>,
    /// The serials allowed (or back) since they waited.
    allowed: Arc<Mutex<std::collections::HashSet<String>>>,
    /// What each ADB Device was read to be when it connected, by Device.
    info: Arc<Mutex<HashMap<String, AdbInfo>>>,
    /// The Devices that have no kernel buffer ([`FakeRemote::adb_no_kernel`]).
    no_kernel: Mutex<std::collections::HashSet<String>>,
    /// The Logcats of the last boot followed, oldest first.
    last_boots: Mutex<Vec<LogcatSpec>>,
    /// The Logcats a followed Logcat was told to read instead, oldest first.
    replaced: Mutex<Vec<LogcatSpec>>,
    /// The hosts that pair, with the connect endpoint mDNS finds for each ([`FakeRemote::adb_pairs`]).
    pairing: Mutex<HashMap<String, Option<(String, u16)>>>,
    /// What `install` answers, by Device (none set: `Ok("Installed")`).
    install_answers: Mutex<HashMap<String, Result<String, String>>>,
    /// Every `install` asked: the Device and the NAME of the local file, oldest first.
    installs: Mutex<Vec<(String, String)>>,
    /// What `bug_report` answers, by Device (none set: the zip `/bugreports/bugreport-<device>.zip`).
    bug_answers: Mutex<HashMap<String, Result<String, String>>>,
    /// The Devices a bug report was taken on, oldest first.
    bug_reports: Mutex<Vec<String>>,
    /// Folders adb is not let read (`Android/data`), as `list` is asked for them.
    unreadable: Mutex<std::collections::HashSet<String>>,
    /// The phone that scans the QR code next, as (host, pairing port) ([`FakeRemote::adb_scans`]).
    scan: Mutex<Option<(String, u16)>>,
    /// The text of every QR code shown, oldest first.
    qr_texts: Mutex<Vec<String>>,
    /// How long a QR code waits for a scan, in ms (the real one waits two minutes).
    scan_wait_ms: Mutex<Option<u64>>,
    /// What Switch to Wi-Fi finds, by Device name: the Wi-Fi address, or why not (none set: 192.168.1.20).
    wifi: Mutex<HashMap<String, Result<String, String>>>,
    /// The Devices switched to Wi-Fi, oldest first.
    switched: Mutex<Vec<String>>,
    /// The adb server's mDNS is off.
    mdns_off: Mutex<bool>,
}

/// One Terminal shell a [`FakeRemote`] runs: its pid, and whether it was
/// killed (`kill -KILL <pid>`). A ⌃C comes on its input.
struct FakePipe {
    pid: u32,
    kill: Arc<AtomicBool>,
}

/// One file or command a [`FakeRemote`] follows: what it sends and what the app told it.
struct FakeFollow {
    /// The Device it was followed on.
    device: String,
    what: Follow,
    events: async_channel::Sender<SourceEvent>,
    told: Arc<Mutex<Vec<SourceCommand>>>,
    /// While the app has it Paused (`SourceCommand::Pause`), what it would
    /// have read waits here, as a real source leaves it in the file and
    /// reads it on Resume; None: it reads.
    held: Held,
}

/// What a paused [`FakeFollow`] has not read yet.
type Held = Arc<Mutex<Option<Vec<SourceEvent>>>>;

impl FakeAdb {
    fn info_handle(&self) -> Arc<Mutex<HashMap<String, AdbInfo>>> {
        self.info.clone()
    }
}

impl FakeRemote {
    pub fn new() -> Arc<Self> {
        let f = FakeRemote::default();
        *f.cwd.lock().unwrap() = "/var/log/".to_string();
        f.upload_ms.store(150, Ordering::SeqCst);
        Arc::new(f)
    }

    /// Adds a file (and its folders); one there already is written over
    /// (truncated to `content`).
    /// A file of any bytes (a zip) on the Device.
    pub fn put_bytes(&self, path: &str, bytes: &[u8]) {
        self.put(path, "");
        self.files.lock().unwrap().insert(path.to_string(), bytes.to_vec());
    }

    pub fn put(&self, path: &str, content: &str) {
        self.files.lock().unwrap().insert(path.to_string(), content.as_bytes().to_vec());
        self.touch(path);
        let mut dirs = self.dirs.lock().unwrap();
        let mut d = dir_of(path);
        while d.len() > 1 {
            if !dirs.contains(&d) {
                dirs.push(d.clone());
            }
            d = dir_of(&d[..d.len() - 1]);
        }
    }

    /// Adds a symlink at `path` pointing at `target` (absolute, or relative to the link's folder).
    pub fn link(&self, path: &str, target: &str) {
        self.links.lock().unwrap().insert(path.trim_end_matches('/').to_string(), target.to_string());
    }

    /// Whether a file, a folder (`path` ending in `/`) or a link is at `path`.
    pub fn has(&self, path: &str) -> bool {
        let p = path.trim_end_matches('/');
        self.files.lock().unwrap().contains_key(p) || self.dirs.lock().unwrap().contains(&format!("{p}/")) || self.links.lock().unwrap().contains_key(p)
    }

    /// What the file `path` holds.
    pub fn content(&self, path: &str) -> Option<String> {
        self.files.lock().unwrap().get(path).map(|b| String::from_utf8_lossy(b).into_owned())
    }

    /// The permission bits of `path` as [`Files::list`] gives them.
    pub fn perm_of(&self, path: &str) -> u32 {
        let p = path.trim_end_matches('/');
        let dir = self.dirs.lock().unwrap().contains(&format!("{p}/"));
        self.perms.lock().unwrap().get(p).copied().unwrap_or(if dir { 0o755 } else { 0o644 })
    }

    /// [`Files::delete`], [`Files::chmod`] and [`Files::upload`] of `path` fail from now on.
    pub fn refuse(&self, path: &str) {
        self.refused.lock().unwrap().insert(path.trim_end_matches('/').to_string());
    }

    /// Uploads of `path` are written in place from now on ([`Wrote::InPlace`]).
    pub fn write_in_place(&self, path: &str) {
        self.in_place.lock().unwrap().insert(path.to_string());
    }

    /// Every upload loses its connection halfway (`true`), or not.
    pub fn cut_uploads(&self, cut: bool) {
        *self.upload_cut.lock().unwrap() = cut.then_some(0);
    }

    /// Sets the permission bits of `path`, as a `chmod` on the Device would.
    pub fn set_perm(&self, path: &str, mode: u32) {
        self.perms.lock().unwrap().insert(path.trim_end_matches('/').to_string(), mode & 0o7777);
    }

    /// When the file `path` last changed (seconds since the epoch).
    pub fn mtime_of(&self, path: &str) -> Option<u64> {
        self.mtimes.lock().unwrap().get(path).copied()
    }

    /// Deletes a file (its folders stay).
    pub fn remove(&self, path: &str) {
        self.files.lock().unwrap().remove(path);
        self.mtimes.lock().unwrap().remove(path);
    }

    /// The file `path` changed now (its time moves on by one).
    fn touch(&self, path: &str) {
        let now = 1_796_800_000 + self.clock.fetch_add(1, Ordering::SeqCst) + 1;
        self.mtimes.lock().unwrap().insert(path.to_string(), now);
    }

    /// How many times [`Files::stat_many`] asked the Device `device`.
    pub fn stat_calls(&self, device: &str) -> usize {
        self.stats.lock().unwrap().iter().filter(|(d, _)| d == device).count()
    }

    /// The folder the Shell says it is in.
    pub fn set_cwd(&self, dir: &str) {
        *self.cwd.lock().unwrap() = dir.to_string();
    }

    /// What every SSH Shell says it runs from now on; asking takes `ms`.
    pub fn run_in_shells(&self, what: Foreground, ms: u64) {
        *self.foreground.lock().unwrap() = what;
        self.foreground_ms.store(ms, Ordering::SeqCst);
    }

    /// Ends every Shell, as a lost connection does.
    pub fn drop_shells(&self) {
        for slot in self.shells.lock().unwrap().drain(..) {
            end_shell(&slot, ShellEnd::Lost);
        }
        for p in self.pipes.lock().unwrap().drain(..) {
            p.kill.store(true, Ordering::SeqCst);
        }
    }

    /// Ends every Device Shell as `exit` does; the connection stays.
    pub fn exit_shells(&self, status: u32) {
        for slot in self.shells.lock().unwrap().drain(..) {
            end_shell(&slot, ShellEnd::Exited { status: Some(status), signal: None });
        }
    }

    /// Takes the network down (or brings it back).
    pub fn set_down(&self, down: bool) {
        self.down.store(down, Ordering::SeqCst);
        if down {
            self.sessions.lock().unwrap().clear();
        }
    }

    /// From now on the connection drops halfway through every file read
    /// (Download, Open in full, Open a copy), or no more.
    pub fn cut_reads(&self, cut: bool) {
        self.cut.store(cut, Ordering::SeqCst);
    }

    /// Calls `f` each time half of a file has been read (None: no more).
    pub fn at_half_read(&self, f: Option<Arc<dyn Fn() + Send + Sync>>) {
        *self.halfway.lock().unwrap() = f;
    }

    /// From now on (or no more) a file followed reads on into its Rotated
    /// Files as earlier Generations, as log_core's Remote File source does:
    /// once the file is held from its first line, the next Rotated File is
    /// offered (`SourceEvent::EarlierAvailable`), and Load more reads its
    /// lines above (`SourceEvent::Earlier`), newest Rotated File first, in
    /// part when the window is full. Its Rotated Files are the files [`FakeRemote::put`]
    /// in its folder as of when it is followed, by name (`app.log.1`, …).
    pub fn read_rotated(&self, on: bool) {
        self.rotated.store(on, Ordering::SeqCst);
    }

    /// The Rotated Files of `path` now, newest first, with their lines (empty ones left out).
    fn rotated_of(&self, path: &str) -> VecDeque<(String, Vec<String>)> {
        let dir = dir_of(path);
        let base = &path[dir.len()..];
        let files = self.files.lock().unwrap();
        let here = files.iter().filter(|(p, _)| dir_of(p) == dir).map(|(p, b)| (p[dir.len()..].to_string(), b.len() as u64, None));
        crate::remote::rotated::order_rotated(base, here)
            .into_iter()
            .filter_map(|r| {
                let lines: Vec<String> = String::from_utf8_lossy(files.get(&format!("{dir}{}", r.name))?).lines().map(str::to_string).collect();
                (!lines.is_empty()).then_some((r.name, lines))
            })
            .collect()
    }

    pub fn set_upload_ms(&self, ms: u64) {
        self.upload_ms.store(ms, Ordering::SeqCst);
    }

    /// Sends `event` to every source following `path` (or the command `path`).
    /// The inode of the file `path` now.
    fn inode_of(&self, path: &str) -> u64 {
        *self.inodes.lock().unwrap().entry(path.to_string()).or_insert(1)
    }

    /// Where the file `path` stands, as the real source tells it after what
    /// it read: its end, its inode, and the hashes of its first 4 KiB and of
    /// the 4 KiB before its end.
    fn checkpoint_of(&self, path: &str) -> SourceEvent {
        let inode = self.inode_of(path);
        let bytes = self.files.lock().unwrap().get(path).cloned().unwrap_or_default();
        let (head, tail) = hashes(&bytes, bytes.len());
        SourceEvent::Checkpoint { generation: 0, inode: Some(inode), server_end: bytes.len() as u64, head_hash: head, tail_hash: tail }
    }

    fn send(&self, path: &str, event: SourceEvent) {
        for f in self.follows.lock().unwrap().iter() {
            let on = f.what.key() == path;
            if on {
                match f.held.lock().unwrap().as_mut() {
                    Some(waiting) => waiting.push(event.clone()),
                    None => {
                        let _ = f.events.try_send(event.clone());
                    }
                }
            }
        }
    }

    /// Whether a source follows `path` (or the command `path`) and reads
    /// now: not closed, and not Paused by the app.
    pub fn reading(&self, path: &str) -> bool {
        self.follows.lock().unwrap().iter().any(|f| {
            f.what.key() == path
                && !f.events.is_closed()
                && !f.told.lock().unwrap().contains(&SourceCommand::Close)
                && f.held.lock().unwrap().is_none()
        })
    }

    /// `text` is written at the end of the file `path` (or printed by the
    /// command): its whole lines go to the sources that follow it.
    pub fn grow(&self, path: &str, text: &str) {
        self.files.lock().unwrap().entry(path.to_string()).or_default().extend_from_slice(text.as_bytes());
        self.touch(path);
        let lines: Vec<String> = text.lines().map(str::to_string).collect();
        let bytes = lines.iter().map(|l| l.len() as u32 + 1).collect();
        self.send(path, SourceEvent::Append { lines, bytes, streams: None, arrival_ms: None });
        // As the real source: where the file stands, after the lines it read.
        self.send(path, self.checkpoint_of(path));
    }

    /// The running processes of the Logcat `path` (`"logcat"`) now: `(pid,
    /// full process name)`, as the real source says them
    /// (`SourceEvent::Processes`, sorted by pid). Call it again to change them
    /// (a process starts or dies).
    pub fn processes(&self, path: &str, list: Vec<(u32, &str)>) {
        let mut list: Vec<(u32, String)> = list.into_iter().map(|(pid, name)| (pid, name.to_string())).collect();
        list.sort();
        self.send(path, SourceEvent::Processes(list));
    }

    /// The connection of the sources that follow `path` drops: they reconnect.
    pub fn lose(&self, path: &str) {
        self.send(path, SourceEvent::Break { kind: BreakKind::Disconnected });
        self.send(path, SourceEvent::Status(SourceStatus::Reconnecting));
    }

    /// Sends `event` to every source followed on the Device `device`, whatever it follows.
    fn send_device(&self, device: &str, event: SourceEvent) {
        for f in self.follows.lock().unwrap().iter().filter(|f| f.device == device) {
            match f.held.lock().unwrap().as_mut() {
                Some(waiting) => waiting.push(event.clone()),
                None => {
                    let _ = f.events.try_send(event.clone());
                }
            }
        }
    }

    /// The connection to the Device `device` drops: every source on it (and no
    /// source on another Device) reconnects.
    pub fn lose_device(&self, device: &str) {
        self.send_device(device, SourceEvent::Break { kind: BreakKind::Disconnected });
        self.send_device(device, SourceEvent::Status(SourceStatus::Reconnecting));
    }

    /// Another try to reconnect to the Device `device` failed.
    pub fn retry_device_fails(&self, device: &str) {
        self.send_device(device, SourceEvent::Status(SourceStatus::Reconnecting));
    }

    /// The connection to the Device `device` is back: its sources read on where they stopped.
    pub fn restore_device(&self, device: &str) {
        self.send_device(device, SourceEvent::Status(SourceStatus::Live));
    }

    /// Another try to reconnect failed.
    pub fn retry_fails(&self, path: &str) {
        self.send(path, SourceEvent::Status(SourceStatus::Reconnecting));
    }

    /// The connection is back: the sources read on where they stopped.
    pub fn restore(&self, path: &str) {
        self.send(path, SourceEvent::Status(SourceStatus::Live));
    }

    /// The file was rotated: `text` is the start of the new file at `path`.
    pub fn rotate(&self, path: &str, text: &str) {
        self.files.lock().unwrap().insert(path.to_string(), Vec::new());
        *self.inodes.lock().unwrap().entry(path.to_string()).or_insert(1) += 1;
        self.touch(path);
        self.send(path, SourceEvent::Break { kind: BreakKind::Rotated });
        self.grow(path, text);
    }

    /// What the app told the sources that follow `path`, oldest first.
    pub fn told(&self, path: &str) -> Vec<SourceCommand> {
        self.follows
            .lock()
            .unwrap()
            .iter()
            .filter(|f| f.what.key() == path)
            .flat_map(|f| f.told.lock().unwrap().clone())
            .collect()
    }

    /// How many sources follow something now (closed ones left out).
    pub fn following(&self) -> usize {
        self.follows.lock().unwrap().iter().filter(|f| !f.events.is_closed() && !f.told.lock().unwrap().contains(&SourceCommand::Close)).count()
    }

    /// [`Follows::follow`] from the Starting Time `start` (None: the last `window` lines).
    fn follow_since(&self, d: &Device, what: &Follow, window: usize, start: Option<&str>, resume: Option<ResumeFrom>) -> Result<SourceHandle, String> {
        if self.down.load(Ordering::SeqCst) {
            return Err("Network is unreachable".into());
        }
        let (events, event_rx) = async_channel::unbounded();
        let (commands, command_rx) = async_channel::unbounded::<SourceCommand>();
        let all: Vec<String> = match what {
            Follow::File(p) => self.files.lock().unwrap().get(p).map(|b| String::from_utf8_lossy(b).lines().map(str::to_string).collect()).unwrap_or_default(),
            // A Logcat reads the fake file "logcat" (`grow("logcat", …)`).
            Follow::Logcat(_) => self.files.lock().unwrap().get(crate::live::LOGCAT_KEY).map(|b| String::from_utf8_lossy(b).lines().map(str::to_string).collect()).unwrap_or_default(),
            // The last boot's log reads the fake file "logcat-last-boot" (`put`; none: it kept no log).
            Follow::LastBoot(spec) => {
                self.adb.last_boots.lock().unwrap().push(spec.clone());
                self.files.lock().unwrap().get(what.key()).map(|b| String::from_utf8_lossy(b).lines().map(str::to_string).collect()).unwrap_or_default()
            }
            Follow::Command(_) | Follow::Tab(_) | Follow::UrlPattern(_) | Follow::Terminal => Vec::new(),
        };
        // A Device not signed in yet cannot be read: it says so, and reads on Reconnect.
        let (device, locked) = (d.name.clone(), d.host.contains("pw") && !self.signed.lock().unwrap().contains(&d.name));
        let signed = self.signed.clone();
        if locked {
            let _ = events.try_send(SourceEvent::Status(SourceStatus::NeedsSecret));
        } else {
            let _ = events.try_send(SourceEvent::Status(SourceStatus::Live));
        }
        // From the Starting Time (no Load more reads above it), else the last `window` lines.
        let mut floor = match (what, start) {
            (Follow::File(_), Some(t)) => first_since(&all, t).unwrap_or(0),
            _ => 0,
        };
        // The oldest line sent so far.
        let mut first = all.len().saturating_sub(window).max(floor);
        let tail: Vec<String> = all[first..].to_vec();
        let bytes: Vec<u32> = tail.iter().map(|l| l.len() as u32 + 1).collect();
        let end: u64 = bytes.iter().map(|b| *b as u64).sum();
        // Read on from where the app's lines end, when it is the same file.
        let mut resumed = false;
        if let (Some(from), Follow::File(p), false) = (&resume, what, locked) {
            let text = self.files.lock().unwrap().get(p).cloned().unwrap_or_default();
            let end = from.server_end() as usize;
            let same_inode = from.inode().is_none_or(|i| i == self.inode_of(p));
            let same = same_inode && text.len() >= end && hashes(&text, end) == from.hashes();
            self.resumed.lock().unwrap().push((p.clone(), same));
            if same {
                resumed = true;
                let after: Vec<String> = String::from_utf8_lossy(&text[end..]).lines().map(str::to_string).collect();
                if !after.is_empty() {
                    let bytes = after.iter().map(|l| l.len() as u32 + 1).collect();
                    let _ = events.try_send(SourceEvent::Append { lines: after, bytes, streams: None, arrival_ms: None });
                }
                // Load more reads on above the oldest line kept; none above
                // a Starting Time, or when that line is of an earlier file.
                match from.held_start().filter(|_| start.is_none()) {
                    Some(at) => first = text[..(at as usize).min(text.len())].iter().filter(|&&b| b == b'\n').count(),
                    None => {
                        first = all.len();
                        floor = first;
                    }
                }
            } else {
                let kind = if same_inode { BreakKind::Truncated } else { BreakKind::Rotated };
                let _ = events.try_send(SourceEvent::Break { kind });
            }
        }
        if !locked && !resumed {
            let _ = events.try_send(SourceEvent::Tail { lines: tail.clone(), generation: 0, bytes: bytes.clone(), end_offset: end });
        }
        if first > floor && !locked && !resumed {
            let _ = events.try_send(SourceEvent::Break { kind: BreakKind::LeftWindow });
        }
        // The last boot's log is read once: its command ends.
        if matches!(what, Follow::LastBoot(_)) && !locked {
            let _ = events.try_send(SourceEvent::Status(SourceStatus::Exited(Some(0))));
        }
        if let (Follow::File(p), false) = (what, locked) {
            let _ = events.try_send(self.checkpoint_of(p));
        }
        // Its Rotated Files, newest first, when they are read (not from a Starting Time).
        let rotated = match what {
            Follow::File(p) if start.is_none() && self.rotated.load(Ordering::SeqCst) => Some(self.rotated_of(p)),
            _ => None,
        };
        // Held from its first line: the newest Rotated File is offered.
        if let Some(left) = rotated.as_ref().filter(|_| first == 0 && !locked) {
            let _ = events.try_send(SourceEvent::EarlierAvailable(offer(left)));
        }
        let told: Arc<Mutex<Vec<SourceCommand>>> = Arc::default();
        let held: Held = Arc::default();
        let (t2, tx, h2) = (told.clone(), events.clone(), held.clone());
        std::thread::spawn(move || {
            let mut cleared = false;
            let mut locked = locked;
            // The Rotated Files not read yet, and the one read in part (its
            // name, lines, and how many of them are still above those sent).
            let mut rotated = rotated;
            let mut reading: Option<(String, Vec<String>, usize)> = None;
            // Lines of Rotated Files sent.
            let mut earlier = 0usize;
            while let Ok(c) = command_rx.recv_blocking() {
                t2.lock().unwrap().push(c.clone());
                match c {
                    SourceCommand::Close => return,
                    // Paused, it reads nothing; resumed, it reads what was written meanwhile.
                    SourceCommand::Pause => {
                        h2.lock().unwrap().get_or_insert_with(Vec::new);
                    }
                    SourceCommand::Resume => {
                        // Sent under the lock: a line written now comes after them.
                        let mut held = h2.lock().unwrap();
                        for ev in held.take().unwrap_or_default() {
                            let _ = tx.try_send(ev);
                        }
                    }
                    SourceCommand::Reconnect if locked => {
                        if signed.lock().unwrap().contains(&device) {
                            locked = false;
                            let _ = tx.try_send(SourceEvent::Status(SourceStatus::Live));
                            let _ = tx.try_send(SourceEvent::Tail { lines: tail.clone(), generation: 0, bytes: bytes.clone(), end_offset: end });
                        } else {
                            let _ = tx.try_send(SourceEvent::Status(SourceStatus::NeedsSecret));
                        }
                    }
                    SourceCommand::Clear => cleared = true,
                    // A bigger window: older lines, newest of them first sent last.
                    SourceCommand::SetWindow(n) if !cleared && first > floor => {
                        let held = all.len() - first;
                        let want = n.saturating_sub(held).min(first - floor);
                        if want > 0 {
                            let older: Vec<String> = all[first - want..first].to_vec();
                            first -= want;
                            let bytes = older.iter().map(|l| l.len() as u32 + 1).collect();
                            let _ = tx.try_send(SourceEvent::Backfill { lines: older, generation: 0, bytes });
                        }
                        // Held from its first line now: the newest Rotated File is offered.
                        if let Some(left) = rotated.as_ref().filter(|_| first == 0) {
                            let _ = tx.try_send(SourceEvent::EarlierAvailable(offer(left)));
                        }
                    }
                    // Held from its first line: on into the Rotated Files,
                    // each an earlier Generation above those held.
                    SourceCommand::SetWindow(n) if !cleared && first == 0 && rotated.is_some() => {
                        let left = rotated.as_mut().expect("checked");
                        let mut room = n.saturating_sub(all.len() + earlier);
                        while room > 0 {
                            if reading.is_none() {
                                let Some((name, lines)) = left.pop_front() else { break };
                                let above = lines.len();
                                reading = Some((name, lines, above));
                            }
                            let Some((name, lines, above)) = reading.as_mut() else { break };
                            let take = room.min(*above);
                            // Its first batch begins its Generation.
                            let start = (*above == lines.len()).then(|| EarlierStart::new(name.clone(), None));
                            let last_line_no = start.as_ref().map(|_| lines.len());
                            let batch: Vec<String> = lines[*above - take..*above].to_vec();
                            *above -= take;
                            room -= take;
                            earlier += take;
                            let reached_start = *above == 0;
                            let bytes = batch.iter().map(|l| l.len() as u32 + 1).collect();
                            let _ = tx.try_send(SourceEvent::Earlier { start, lines: batch, bytes, last_line_no, reached_start });
                            if reached_start {
                                reading = None;
                            }
                        }
                        // The next Rotated File, or none while one is read in part.
                        let next = if reading.is_some() { None } else { offer(left) };
                        let _ = tx.try_send(SourceEvent::EarlierAvailable(next));
                    }
                    _ => {}
                }
            }
        });
        self.follows.lock().unwrap().push(FakeFollow { device: d.name.clone(), what: what.clone(), events, told, held });
        Ok(SourceHandle { events: event_rx, commands })
    }
}

/// FNV-1a of the first 4 KiB of `text` and of the 4 KiB before `end`, as
/// the real source hashes a file (`crate::live::remote`).
fn hashes(text: &[u8], end: usize) -> (u64, u64) {
    let end = end.min(text.len());
    let n = 4096.min(end);
    (crate::remote::cache::fnv64(&text[..n]), crate::remote::cache::fnv64(&text[end - n..end]))
}

/// The Rotated File Load more reads next among those `left` (newest first), as offered.
fn offer(left: &VecDeque<(String, Vec<String>)>) -> Option<EarlierFile> {
    left.front().map(|(name, lines)| EarlierFile::new(name.clone(), lines.iter().map(|l| l.len() as u64 + 1).sum(), false))
}

/// Where the Starting Time `start` begins among `lines` (each starting with
/// `YYYY-MM-DD HH:MM:SS`), as the real source reads it: the first line at or
/// after it. A span (`1h`, `30m`, `2d`) counts back from the newest line; a
/// time of day (`09:30`) is on the newest line's day (the day before when
/// later than it); `2026-12-08 09:30` is that time. None: not a time.
fn first_since(lines: &[String], start: &str) -> Option<usize> {
    use chrono::{NaiveDateTime, NaiveTime, TimeDelta};
    let time = |l: &str| l.get(..19).and_then(|t| NaiveDateTime::parse_from_str(t, "%Y-%m-%d %H:%M:%S").ok());
    let newest = lines.iter().rev().find_map(|l| time(l.as_str()))?;
    let t = start.trim();
    let span = t.strip_suffix(|c: char| "dhms".contains(c)).and_then(|n| n.parse::<i64>().ok()).and_then(|n| match t.chars().last()? {
        'd' => Some(TimeDelta::days(n)),
        'h' => Some(TimeDelta::hours(n)),
        'm' => Some(TimeDelta::minutes(n)),
        _ => Some(TimeDelta::seconds(n)),
    });
    let from = match span {
        Some(back) => newest - back,
        None => match NaiveDateTime::parse_from_str(t, "%Y-%m-%d %H:%M") {
            Ok(at) => at,
            Err(_) => {
                let at = newest.date().and_time(NaiveTime::parse_from_str(t, "%H:%M").ok()?);
                if at > newest { at - TimeDelta::days(1) } else { at }
            }
        },
    };
    Some(lines.iter().position(|l| time(l.as_str()).is_some_and(|x| x >= from)).unwrap_or(lines.len()))
}

impl FakeRemote {
    /// adb sees `list` now (`Err`: adb was not found).
    pub fn adb_found(&self, list: Result<Vec<crate::adb::Found>, String>) {
        *self.adb.found.lock().unwrap() = Some(list.clone());
        self.adb.finders.lock().unwrap().retain(|tx| tx.send(list.clone()).is_ok());
    }

    /// A device as adb lists it: `model` as adb writes it (`Pixel_7`).
    pub fn adb_device(serial: &str, model: &str, state: crate::adb::DeviceState) -> crate::adb::Found {
        crate::adb::Found { serial: serial.into(), state, model: Some(model.into()), product: None, transport_id: None, reach: crate::adb::Reach::of_serial(serial) }
    }

    /// The device at `host` pairs (Pair with code), and mDNS then finds `connect` for it (None:
    /// not advertised); any other host fails to pair. Every pairing asked is in [`FakeRemote::paired`].
    pub fn adb_pairs(&self, host: &str, connect: Option<(&str, u16)>) {
        self.adb.pairing.lock().unwrap().insert(host.to_string(), connect.map(|(h, p)| (h.to_string(), p)));
    }

    /// A phone scans the QR code from now on: it advertises its pairing service at `host:port`
    /// (the fake pairs at once with the password of the code, and finds `connect` as [`FakeRemote::adb_pairs`] says).
    pub fn adb_scans(&self, host: &str, port: u16) {
        *self.adb.scan.lock().unwrap() = Some((host.to_string(), port));
    }

    /// The text of every QR code shown, oldest first.
    pub fn qr_texts(&self) -> Vec<String> {
        self.adb.qr_texts.lock().unwrap().clone()
    }

    /// A QR code waits this long for a scan (the real one two minutes).
    pub fn qr_waits(&self, ms: u64) {
        *self.adb.scan_wait_ms.lock().unwrap() = Some(ms);
    }

    /// What Switch to Wi-Fi finds for `device`: its Wi-Fi address, or why it has none.
    pub fn adb_wifi(&self, device: &str, answer: Result<&str, &str>) {
        self.adb.wifi.lock().unwrap().insert(device.to_string(), answer.map(str::to_string).map_err(str::to_string));
    }

    /// The Devices switched to Wi-Fi so far, oldest first.
    pub fn switched(&self) -> Vec<String> {
        self.adb.switched.lock().unwrap().clone()
    }

    /// The adb server's mDNS is off (pairing finds no connect address and says so).
    pub fn adb_mdns_off(&self, off: bool) {
        *self.adb.mdns_off.lock().unwrap() = off;
    }

    /// The apps every ADB Device lists.
    pub fn adb_apps(&self, apps: &[&str]) {
        *self.adb.apps.lock().unwrap() = apps.iter().map(|a| a.to_string()).collect();
    }

    /// The Logcats of the last boot followed so far (`Follow::LastBoot`), oldest first.
    pub fn last_boots(&self) -> Vec<LogcatSpec> {
        self.adb.last_boots.lock().unwrap().clone()
    }

    /// The ADB Device `device` has no kernel buffer (`logcat -g -b kernel` fails): set before it connects.
    pub fn adb_no_kernel(&self, device: &str) {
        self.adb.no_kernel.lock().unwrap().insert(device.to_string());
    }

    /// The Logcats followed so far, oldest first, then those a followed one was told to read instead (Edit…).
    pub fn logcats(&self) -> Vec<LogcatSpec> {
        let mut v: Vec<LogcatSpec> = self.follows.lock().unwrap().iter().filter_map(|f| if let Follow::Logcat(s) = &f.what { Some(s.clone()) } else { None }).collect();
        v.extend(self.adb.replaced.lock().unwrap().iter().cloned());
        v
    }

    /// What a Test of the Device at `host` (an ADB Device: its serial, or `host:port`) says, in
    /// place of what its words say.
    /// A listening port something else uses.
    pub fn port_busy(&self, port: u16) {
        self.busy_ports.lock().unwrap().insert(port);
    }

    /// What a rule is doing now (a reconnect under way, a sign-in waited for).
    pub fn rule_is(&self, device: &str, rule_id: &str, state: crate::remote::RuleState) {
        self.forwards_on.lock().unwrap().insert((device.to_string(), rule_id.to_string()), state);
    }

    pub fn probe_says(&self, host: &str, result: Result<String, String>) {
        self.probe_says.lock().unwrap().insert(host.to_string(), result);
    }

    /// The Test of an ADB Device: as its serial says (see [`FakeAdb`]), naming the model adb lists.
    fn probe_adb(&self, d: &Device) -> Result<String, String> {
        let key = if d.adb_serial.trim().is_empty() { format!("{}:{}", d.host.trim(), d.port) } else { d.adb_serial.trim().to_string() };
        if key.contains("gone") {
            return Err("Not plugged in, or USB debugging is off (Settings › Developer options)".into());
        }
        let ready = self.adb.allowed.lock().unwrap().contains(&key);
        if key.contains("unauth") && !ready {
            return Err("unauthorized: accept the prompt on the phone".into());
        }
        if key.contains("offline") && !ready {
            return Err("offline: unplug it and plug it back, or restart Wireless debugging".into());
        }
        let model = self.adb.found.lock().unwrap().as_ref().and_then(|r| r.as_ref().ok()).and_then(|l| l.iter().find(|f| f.serial == key).map(|f| f.display_model())).unwrap_or(key);
        Ok(format!("{model} · device"))
    }

    /// What [`Android::install`] answers on the Device `device` from now on:
    /// `Ok("Installed")` (the default) or `Err` with the device's reason
    /// (`INSTALL_FAILED_VERSION_DOWNGRADE: …`).
    pub fn set_install(&self, device: &str, answer: Result<String, String>) {
        self.adb.install_answers.lock().unwrap().insert(device.to_string(), answer);
    }

    /// What [`Android::bug_report`] answers on `device` from now on: the path
    /// of the zip on the Device (the default is `/bugreports/bugreport-<device>.zip`)
    /// or the words of a failure.
    pub fn set_bug_report(&self, device: &str, answer: Result<String, String>) {
        self.adb.bug_answers.lock().unwrap().insert(device.to_string(), answer);
    }

    /// The Devices a bug report was started on, oldest first.
    pub fn bug_reports(&self) -> Vec<String> {
        self.adb.bug_reports.lock().unwrap().clone()
    }

    /// Every [`Android::install`] asked so far, oldest first: the Device's
    /// name and the name of the local file (not its folder).
    pub fn installs(&self) -> Vec<(String, String)> {
        self.adb.installs.lock().unwrap().clone()
    }

    /// [`Files::list`] of the folder `dir` fails from now on: on an ADB
    /// Device with "<device> does not let adb read <dir>" (the folder need
    /// not exist), on another with "Permission denied".
    pub fn unreadable(&self, dir: &str) {
        let dir = if dir.ends_with('/') { dir.to_string() } else { format!("{dir}/") };
        self.adb.unreadable.lock().unwrap().insert(dir);
    }

    /// The device of `serial` is allowed (USB debugging) or back from offline.
    pub fn allow(&self, serial: &str) {
        self.adb.allowed.lock().unwrap().insert(serial.to_string());
    }

    /// The ADB Device `d` connects: as its serial says (see [`FakeAdb`]). An "any" Device takes the
    /// only USB device (or emulator) adb lists, and asks "Which one?" when there are several.
    fn connect_adb(&self, d: Device, events: mpsc::UnboundedSender<ConnEvent>) {
        let allowed = self.adb.allowed.clone();
        let list = self.adb.found.lock().unwrap().clone().and_then(|r| r.ok()).unwrap_or_default();
        let info = Arc::new(Mutex::new(AdbInfo { android: "16".into(), clock_ahead_ms: Some(0), reach: "USB".into(), v2: true, phone: None, kernel_buffer: Some(!self.adb.no_kernel.lock().unwrap().contains(&d.name)) }));
        self.adb.info.lock().unwrap().insert(d.name.clone(), info.lock().unwrap().clone());
        let store = self.adb.info_handle();
        std::thread::spawn(move || {
            let mut serial = d.adb_serial.clone();
            if let Some(any) = d.adb_any {
                let ours: Vec<_> = list.iter().filter(|f| crate::adb::devices::pick_any(any, std::slice::from_ref(f)).is_ok()).cloned().collect();
                match ours.as_slice() {
                    [] => {
                        let _ = events.send(ConnEvent::Failed(any.none_words().to_string()));
                        return;
                    }
                    [one] => serial = one.serial.clone(),
                    many => {
                        let (title, prompt) = super::adb::which_one_words(many);
                        let (reply, answer) = tokio::sync::oneshot::channel();
                        let _ = events.send(ConnEvent::Ask { title, prompts: vec![(prompt, true)], reply });
                        let Ok(Some(got)) = answer.blocking_recv() else {
                            let _ = events.send(ConnEvent::Failed("No phone was picked".into()));
                            return;
                        };
                        let Some(picked) = super::adb::pick_answer(many, got.first().map(String::as_str).unwrap_or("")) else {
                            let _ = events.send(ConnEvent::Failed("That is not one of the phones".into()));
                            return;
                        };
                        serial = picked;
                    }
                }
                if let Some(f) = list.iter().find(|f| f.serial == serial) {
                    let mut i = info.lock().unwrap();
                    i.phone = Some(crate::adb::devices::named(f));
                    i.reach = f.reach.label().to_string();
                    store.lock().unwrap().insert(d.name.clone(), i.clone());
                }
            }
            let _ = events.send(ConnEvent::Step(format!("Found adb · {serial}")));
            if serial.contains("gone") {
                let _ = events.send(ConnEvent::Failed(format!("{serial} is not plugged in (adb does not see it)")));
                return;
            }
            let waits = if serial.contains("unauth") {
                Some("Allow USB debugging on the phone: unlock it and tap Allow")
            } else if serial.contains("offline") {
                Some("The device is offline: waiting for it to come back")
            } else {
                None
            };
            if let Some(words) = waits {
                let _ = events.send(ConnEvent::Step(words.into()));
                while !allowed.lock().unwrap().contains(&serial) {
                    if events.is_closed() {
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
            }
            let _ = events.send(ConnEvent::Step("Android 16".into()));
            let _ = events.send(ConnEvent::Ready(Some(4)));
        });
    }
}

impl Remote for FakeRemote {
    fn connection(&self, d: &Device) -> Option<&dyn Connection> {
        matches!(d.kind, Kind::Ssh | Kind::Adb).then_some(self as &dyn Connection)
    }

    fn files(&self, d: &Device) -> Option<&dyn Files> {
        d.kind.has_files().then_some(self as &dyn Files)
    }

    fn commands(&self, d: &Device) -> Option<&dyn Exec> {
        d.kind.runs_commands().then_some(self as &dyn Exec)
    }

    fn follows(&self, d: &Device) -> Option<&dyn Follows> {
        matches!(d.kind, Kind::Ssh | Kind::Adb).then_some(self as &dyn Follows)
    }

    fn forwards(&self, d: &Device) -> Option<&dyn Forwards> {
        (d.kind == Kind::Ssh).then_some(self as &dyn Forwards)
    }

    fn android(&self, d: &Device) -> Option<&dyn Android> {
        (d.kind == Kind::Adb).then_some(self as &dyn Android)
    }

    fn adb_servers(&self) -> Option<&dyn AdbServers> {
        Some(self)
    }
}

impl Connection for FakeRemote {
    fn connect(&self, d: &Device, events: mpsc::UnboundedSender<ConnEvent>) {
        if d.kind == Kind::Adb {
            return self.connect_adb(d.clone(), events);
        }
        let d = d.clone();
        let down = self.down.load(Ordering::SeqCst);
        let signed = self.signed.clone();
        let trusted = self.trusted.clone();
        let sessions = self.sessions.clone();
        std::thread::spawn(move || {
            let _ = events.send(ConnEvent::Step(format!("Reached {}:{}", d.host, d.port)));
            if down || d.host.contains("down") {
                let _ = events.send(ConnEvent::Failed("Network is unreachable".into()));
                return;
            }
            // A host key never seen: trusted, it is remembered; else, as log_core says it.
            if d.host.contains("newkey") && !trusted.lock().unwrap().contains(&d.name) {
                let (reply, answer) = oneshot::channel();
                let _ = events.send(ConnEvent::HostKey { server: d.name.clone(), fingerprint: format!("SHA256:fake-{}", d.host), reply });
                if answer.blocking_recv().unwrap_or(false) {
                    trusted.lock().unwrap().insert(d.name.clone());
                } else {
                    let _ = events.send(ConnEvent::Failed("Host key not trusted".into()));
                    return;
                }
            }
            if d.host.contains("pw") {
                let (reply, answer) = oneshot::channel();
                let _ = events.send(ConnEvent::Ask { title: format!("{} asks for a password", d.name), prompts: vec![("Password".into(), false)], reply });
                match answer.blocking_recv().ok().flatten() {
                    Some(v) if v.first().is_some_and(|c| !c.is_empty()) => {
                        signed.lock().unwrap().insert(d.name.clone());
                    }
                    _ => {
                        let _ = events.send(ConnEvent::Failed("Cancelled".into()));
                        return;
                    }
                }
            }
            if d.host.contains("ask") {
                let (reply, answer) = oneshot::channel();
                let _ = events.send(ConnEvent::Ask { title: format!("{} asks a question", d.name), prompts: vec![("Verification code".into(), true)], reply });
                match answer.blocking_recv().ok().flatten() {
                    Some(v) if v.first().is_some_and(|c| !c.is_empty()) => {}
                    _ => {
                        let _ = events.send(ConnEvent::Failed("Cancelled".into()));
                        return;
                    }
                }
            }
            sessions.lock().unwrap().entry(d.name.clone()).or_insert_with(|| d.clone());
            let _ = events.send(ConnEvent::Ready(Some(38)));
        });
    }

    fn remember_secret(&self, name: &str, secret: &str) -> Result<(), String> {
        self.remembered.lock().unwrap().push((name.to_string(), secret.to_string()));
        Ok(())
    }

    fn probe(&self, d: &Device, events: mpsc::UnboundedSender<ConnEvent>) -> Result<String, String> {
        self.probed.lock().unwrap().push(d.clone());
        let key = match d.kind {
            Kind::Adb if !d.adb_serial.trim().is_empty() => d.adb_serial.trim().to_string(),
            Kind::Adb => format!("{}:{}", d.host.trim(), d.port),
            _ => d.host.clone(),
        };
        if let Some(said) = self.probe_says.lock().unwrap().get(&key).cloned() {
            return said;
        }
        if d.kind == Kind::Adb {
            return self.probe_adb(d);
        }
        if self.down.load(Ordering::SeqCst) || d.host.contains("down") {
            return Err(format!("No answer from {}:{}", d.host, d.port));
        }
        if d.host.contains("newkey") && !self.trusted.lock().unwrap().contains(&d.name) {
            let (reply, answer) = oneshot::channel();
            let _ = events.send(ConnEvent::HostKey { server: d.name.clone(), fingerprint: format!("SHA256:fake-{}", d.host), reply });
            if !answer.blocking_recv().unwrap_or(false) {
                return Err("Host key refused".into());
            }
            self.trusted.lock().unwrap().insert(d.name.clone());
        }
        // A host with `oldkey` in it shows another key than the trusted one, until replaced.
        if d.host.contains("oldkey") && !self.trusted.lock().unwrap().contains(&d.host) {
            let (reply, answer) = oneshot::channel();
            let _ = events.send(ConnEvent::HostKeyChanged { server: d.name.clone(), was: format!("SHA256:old-{}", d.host), fingerprint: format!("SHA256:new-{}", d.host), reply });
            if !answer.blocking_recv().unwrap_or(false) {
                return Err("Host key changed".into());
            }
            self.trusted.lock().unwrap().insert(d.host.clone());
        }
        // A host with `otp` in it asks a code until it gets 123456, three times at most.
        if d.host.contains("otp") {
            let mut tries = 0;
            loop {
                let (reply, answer) = oneshot::channel();
                let _ = events.send(ConnEvent::Ask { title: format!("{} asks a question", d.name), prompts: vec![("Verification code".into(), true)], reply });
                let Some(code) = answer.blocking_recv().ok().flatten() else { return Err("Cancelled".into()) };
                if code.first().is_some_and(|c| c == "123456") {
                    break;
                }
                tries += 1;
                if tries == 3 {
                    return Err(format!("Sign-in refused for {}", d.user));
                }
            }
        }
        if d.host.contains("pw") {
            let (reply, answer) = oneshot::channel();
            let what = if d.sign_in == super::SignIn::Key { "Passphrase of the key" } else { "Password" };
            let own = if d.name.trim().is_empty() { d.host.trim() } else { &d.name };
            let _ = events.send(ConnEvent::Ask { title: format!("{own} asks for a {}", what.to_lowercase()), prompts: vec![(what.into(), false)], reply });
            match answer.blocking_recv().ok().flatten() {
                Some(v) if v.first().is_some_and(|c| !c.is_empty()) => {}
                _ => return Err("Cancelled".into()),
            }
        }
        Ok(format!("Signed in as {}", d.user))
    }

    fn disconnect(&self, d: &Device) {
        self.disconnected.lock().unwrap().push(d.name.clone());
        self.sessions.lock().unwrap().remove(&d.name);
        self.drop_shells();
    }

    fn live_settings(&self, d: &Device) -> Option<Device> {
        self.sessions.lock().unwrap().get(&d.name).cloned()
    }

    fn latency(&self, _d: &Device) -> Option<u64> {
        None
    }

    fn lost_signal(&self, _d: &Device) -> Option<std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>> {
        None
    }
}

impl Files for FakeRemote {
    fn list(&self, d: &Device, dir: &str) -> Result<Vec<FileEntry>, String> {
        if self.down.load(Ordering::SeqCst) {
            return Err("Connection lost".into());
        }
        if self.adb.unreadable.lock().unwrap().contains(dir) {
            return Err(if d.kind == Kind::Adb { super::adb::not_readable(&d.name, dir) } else { format!("Permission denied: {dir}") });
        }
        let dirs = self.dirs.lock().unwrap();
        if dir != "/" && !dirs.iter().any(|d| d == dir) {
            return Err(format!("No such folder: {dir}"));
        }
        let mut out: Vec<FileEntry> = Vec::new();
        let files = self.files.lock().unwrap();
        let entry = |path: &str, name: String, is_dir: bool, size: u64, modified: Option<u64>| FileEntry {
            name,
            is_dir,
            size,
            modified,
            perm: Some(self.perms.lock().unwrap().get(path.trim_end_matches('/')).copied().unwrap_or(if is_dir { 0o755 } else { 0o644 })),
            owner: Some("deploy".into()),
            group: Some("adm".into()),
            ..FileEntry::default()
        };
        for d in dirs.iter() {
            if d.len() > dir.len() && d.starts_with(dir) && !d[dir.len()..d.len() - 1].contains('/') {
                out.push(entry(d, d[dir.len()..d.len() - 1].to_string(), true, 0, None));
            }
        }
        for (p, c) in files.iter() {
            if dir_of(p) == dir {
                out.push(entry(p, p[dir.len()..].to_string(), false, c.len() as u64, Some(1_796_800_000)));
            }
        }
        for (p, target) in self.links.lock().unwrap().iter() {
            if dir_of(p) != dir {
                continue;
            }
            let to = if target.starts_with('/') { target.clone() } else { format!("{dir}{target}") };
            let to = to.trim_end_matches('/');
            let mut e = if let Some(c) = files.get(to) {
                entry(p, p[dir.len()..].to_string(), false, c.len() as u64, Some(1_796_800_000))
            } else {
                let mut e = entry(p, p[dir.len()..].to_string(), dirs.contains(&format!("{to}/")), 0, None);
                e.broken = !e.is_dir;
                e
            };
            e.link = Some(target.clone());
            out.push(e);
        }
        out.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then(a.name.cmp(&b.name)));
        Ok(out)
    }

    fn mkdir(&self, _d: &Device, path: &str) -> Result<(), String> {
        let p = if path.ends_with('/') { path.to_string() } else { format!("{path}/") };
        let mut dirs = self.dirs.lock().unwrap();
        if dirs.contains(&p) {
            return Err(format!("{} already exists", p.trim_end_matches('/')));
        }
        dirs.push(p);
        Ok(())
    }

    /// A folder that still holds something is refused, as SFTP's rmdir does.
    fn delete(&self, _d: &Device, path: &str, is_dir: bool) -> Result<(), String> {
        let bare = path.trim_end_matches('/');
        if self.refused.lock().unwrap().contains(bare) {
            return Err("Permission denied".into());
        }
        if self.links.lock().unwrap().remove(bare).is_some() {
            return Ok(());
        }
        if is_dir {
            let p = format!("{bare}/");
            let full = self.files.lock().unwrap().keys().any(|f| f.starts_with(&p))
                || self.dirs.lock().unwrap().iter().any(|d| d.len() > p.len() && d.starts_with(&p))
                || self.links.lock().unwrap().keys().any(|l| l.starts_with(&p));
            if full {
                return Err("Directory not empty".into());
            }
            self.dirs.lock().unwrap().retain(|d| d != &p);
        } else {
            self.files.lock().unwrap().remove(path);
        }
        Ok(())
    }

    fn chmod(&self, _d: &Device, path: &str, mode: u32) -> Result<(), String> {
        let bare = path.trim_end_matches('/');
        if self.refused.lock().unwrap().contains(bare) {
            return Err("Permission denied".into());
        }
        if !self.has(bare) {
            return Err(format!("No such file: {bare}"));
        }
        self.perms.lock().unwrap().insert(bare.to_string(), mode & 0o7777);
        Ok(())
    }

    fn home_dir(&self, d: &Device) -> Result<String, String> {
        Ok(format!("/home/{}/", d.user))
    }

    fn set_mtime(&self, _d: &Device, path: &str, secs: u64) -> Result<(), String> {
        self.mtimes.lock().unwrap().insert(path.to_string(), secs);
        Ok(())
    }

    fn create_file(&self, _d: &Device, path: &str) -> Result<(), String> {
        if self.has(path) {
            return Err(format!("{} already exists", path.rsplit('/').next().unwrap_or(path)));
        }
        self.put(path, "");
        Ok(())
    }

    /// A file, or a folder with all it holds, moves to `to`; a file or
    /// folder already at `to` is an error and both stay as they were.
    fn rename(&self, _d: &Device, from: &str, to: &str) -> Result<(), String> {
        if self.down.load(Ordering::SeqCst) {
            return Err("Connection lost".into());
        }
        let (from, to) = (from.trim_end_matches('/'), to.trim_end_matches('/'));
        let (from_dir, to_dir) = (format!("{from}/"), format!("{to}/"));
        // Folders then files, as `list` takes them.
        let mut dirs = self.dirs.lock().unwrap();
        let mut files = self.files.lock().unwrap();
        if files.contains_key(to) || dirs.contains(&to_dir) {
            return Err(format!("{to} already exists"));
        }
        if let Some(bytes) = files.remove(from) {
            files.insert(to.to_string(), bytes);
            return Ok(());
        }
        if !dirs.contains(&from_dir) {
            return Err(format!("No such file: {from}"));
        }
        // The folder and everything under it.
        for d in dirs.iter_mut() {
            if d.starts_with(&from_dir) {
                *d = format!("{to_dir}{}", &d[from_dir.len()..]);
            }
        }
        let moved: Vec<String> = files.keys().filter(|p| p.starts_with(&from_dir)).cloned().collect();
        for p in moved {
            if let Some(bytes) = files.remove(&p) {
                files.insert(format!("{to_dir}{}", &p[from_dir.len()..]), bytes);
            }
        }
        Ok(())
    }

    /// As [`Files::upload`] on SSH: a file there is replaced only once the
    /// new one is whole (a Cancel or a cut leaves it as it was), the local
    /// file's time is kept, and a new file gets the local file's mode.
    fn upload(&self, _d: &Device, local: &Path, remote: &str, progress: &(dyn Fn(u64, u64) + Sync), stop: &AtomicBool) -> Result<Wrote, String> {
        if self.down.load(Ordering::SeqCst) {
            return Err("Connection lost".into());
        }
        // A file written over keeps its mode and owner (SFTP opens it in place): `perms` stay.
        if self.refused.lock().unwrap().contains(remote.trim_end_matches('/')) {
            return Err("Permission denied".into());
        }
        let bytes = std::fs::read(local).map_err(|e| e.to_string())?;
        let n = bytes.len() as u64;
        progress(n / 2, n);
        if self.upload_cut.lock().unwrap().is_some_and(|at| at <= n) {
            return Err("Connection lost".into());
        }
        // Slept in steps: a Cancel ends it soon, and nothing is written.
        let until = std::time::Instant::now() + std::time::Duration::from_millis(self.upload_ms.load(Ordering::SeqCst));
        while std::time::Instant::now() < until {
            if stop.load(Ordering::SeqCst) {
                return Err(CANCELLED.into());
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let new = !self.files.lock().unwrap().contains_key(remote);
        self.files.lock().unwrap().insert(remote.to_string(), bytes);
        let (mtime, mode) = super::local_meta(local);
        match mtime {
            Some(t) => {
                self.mtimes.lock().unwrap().insert(remote.to_string(), t);
            }
            None => self.touch(remote),
        }
        if let (true, Some(m)) = (new, mode) {
            self.perms.lock().unwrap().insert(remote.to_string(), m & 0o7777);
        }
        progress(n, n);
        Ok(if self.in_place.lock().unwrap().contains(remote) { Wrote::InPlace } else { Wrote::Whole })
    }

    /// Half of the file, then (unless [`FakeRemote::cut_reads`] drops the
    /// connection there) the rest.
    fn read_file(&self, _d: &Device, remote: &str, out: &mut dyn std::io::Write, progress: &(dyn Fn(u64, u64) + Sync)) -> Result<(), String> {
        let bytes = self.files.lock().unwrap().get(remote).cloned().ok_or_else(|| format!("No such file: {remote}"))?;
        let (half, n) = (bytes.len() / 2, bytes.len() as u64);
        out.write_all(&bytes[..half]).and_then(|()| out.flush()).map_err(|e| e.to_string())?;
        progress(half as u64, n);
        let halfway = self.halfway.lock().unwrap().clone();
        if let Some(f) = halfway {
            f();
        }
        if self.cut.load(Ordering::SeqCst) {
            return Err("Connection lost".into());
        }
        out.write_all(&bytes[half..]).map_err(|e| e.to_string())?;
        progress(n, n);
        self.downloads.lock().unwrap().push(remote.to_string());
        Ok(())
    }

    /// Each file's length and the time of its last write, from memory; a
    /// Device that cannot be reached fails. Notes each call ([`FakeRemote::stats`]).
    fn stat_many(&self, d: &Device, paths: &[String]) -> Result<Vec<Option<FileStat>>, String> {
        if self.down.load(Ordering::SeqCst) || d.host.contains("down") {
            return Err("Network is unreachable".into());
        }
        self.stats.lock().unwrap().push((d.name.clone(), paths.to_vec()));
        let (files, mtimes) = (self.files.lock().unwrap(), self.mtimes.lock().unwrap());
        Ok(paths.iter().map(|p| files.get(p).map(|b| (b.len() as u64, mtimes.get(p).copied()))).collect())
    }
}

impl Exec for FakeRemote {
    fn shell(&self, d: &Device, cols: u32, rows: u32) -> Result<Shell, String> {
        let sizes = self.shell_sizes.clone();
        sizes.lock().unwrap().push((cols, rows));
        let (printed, output) = output();
        let (itx, mut irx) = mpsc::unbounded_channel::<ShellIn>();
        let prompt = format!("{}@{}:~$ ", d.user, d.name);
        printed.push(prompt.as_bytes());
        let (end, ended) = oneshot::channel();
        // The output's only sender sits in a slot: emptying it ends the Shell.
        let slot: ShellSlot = Arc::new(Mutex::new(Some((printed, end))));
        self.shells.lock().unwrap().push(slot.clone());
        // Echo each line typed; a line ends with a new prompt, `exit` with the end of the Shell.
        std::thread::spawn(move || {
            let mut line = String::new();
            while let Some(m) = irx.blocking_recv() {
                match m {
                    ShellIn::Data(b) => {
                        let typed = String::from_utf8_lossy(&b).into_owned();
                        let mut exit = None;
                        for c in typed.chars() {
                            if !matches!(c, '\r' | '\n') {
                                line.push(c);
                                continue;
                            }
                            let mut words = line.split_whitespace();
                            if words.next() == Some("exit") {
                                exit = Some(words.next().and_then(|w| w.parse().ok()).unwrap_or(0));
                            }
                            line.clear();
                        }
                        let text = typed.replace('\r', "\r\n");
                        let mut out = text.clone();
                        if text.ends_with('\n') && exit.is_none() {
                            out.push_str(&prompt);
                        }
                        let sent = slot.lock().unwrap().as_ref().is_some_and(|(o, _)| o.push(out.as_bytes()));
                        if exit.is_some() {
                            end_shell(&slot, ShellEnd::Exited { status: exit, signal: None });
                        }
                        if !sent {
                            break;
                        }
                    }
                    ShellIn::Resize(c, r) => sizes.lock().unwrap().push((c, r)),
                    ShellIn::Close => break,
                }
            }
        });
        Ok(Shell { output, input: itx, pid: Arc::new(AtomicU32::new(4242)), ended })
    }

    fn pipe(&self, d: &Device, _command: &str) -> Result<Pipe, String> {
        if self.down.load(Ordering::SeqCst) || d.host.contains("down") {
            return Err("Network is unreachable".into());
        }
        let (printed, output) = output();
        let (itx, irx) = mpsc::unbounded_channel::<ShellIn>();
        let pid = 5000 + self.pipes_started.fetch_add(1, Ordering::SeqCst) as u32;
        let kill = Arc::new(AtomicBool::new(false));
        self.pipes.lock().unwrap().push(FakePipe { pid, kill: kill.clone() });
        let login = self.login_shell.lock().unwrap().clone();
        super::fake_shell::spawn(
            super::fake_shell::Shared {
                ran: self.ran.clone(),
                cancelled: self.cancelled.clone(),
                files: self.files.clone(),
                dirs: self.dirs.clone(),
                gone: self.gone.clone(),
                login,
                rc_hangs: self.rc_hangs.load(Ordering::SeqCst),
                name: d.name.clone(),
                home: format!("/home/{}", d.user),
                pid,
                kill,
            },
            printed,
            irx,
        );
        Ok(Pipe { output, input: itx })
    }

    fn shell_cwd(&self, _d: &Device, _pid: u32) -> Option<String> {
        Some(self.cwd.lock().unwrap().clone())
    }

    fn shell_foreground(&self, d: &Device, _pid: u32) -> Option<Foreground> {
        std::thread::sleep(std::time::Duration::from_millis(self.foreground_ms.load(Ordering::SeqCst)));
        // Not over ADB, as the real one.
        (d.kind != Kind::Adb).then(|| self.foreground.lock().unwrap().clone())
    }

    /// `echo …` prints what follows, `false` or `exit N` fails, `tail -f
    /// <file>` prints `following <file>` and never ends until `stop` (then
    /// [`FakeRemote::cancelled`] notes it), `flood <n>` prints `n` MB of
    /// lines, anything else prints `ran: <command>`; a Device that cannot be
    /// reached fails.
    fn exec(&self, d: &Device, command: &str, stop: &AtomicBool, out: &mut dyn FnMut(ExecOut)) -> Result<Option<u32>, String> {
        if self.down.load(Ordering::SeqCst) || d.host.contains("down") {
            return Err("Network is unreachable".into());
        }
        let c = command.trim();
        // The kill of the Terminal's own shell (a Stop it ignored): told to that shell.
        if let Some(rest) = c.strip_prefix("kill -KILL ") {
            let pid: u32 = rest.split_whitespace().next().and_then(|p| p.parse().ok()).unwrap_or(0);
            if let Some(p) = self.pipes.lock().unwrap().iter().find(|p| p.pid == pid) {
                p.kill.store(true, Ordering::SeqCst);
            }
            return Ok(Some(0));
        }
        self.ran.lock().unwrap().push(command.to_string());
        if let Some(file) = c.strip_prefix("tail -f ") {
            out(ExecOut::Stdout(format!("following {}\n", file.trim()).into_bytes()));
            while !stop.load(Ordering::SeqCst) {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            self.cancelled.lock().unwrap().push(command.to_string());
            return Ok(None);
        }
        // `flood 20`: 20 MB, on stdout; it goes on until `stop` when nobody waits for its end.
        if let Some(mb) = c.strip_prefix("flood ").and_then(|n| n.parse::<usize>().ok()) {
            let piece = super::fake_shell::flood_piece("\n");
            for _ in 0..mb * 1_000_000 / piece.len() {
                if stop.load(Ordering::SeqCst) {
                    self.cancelled.lock().unwrap().push(command.to_string());
                    return Ok(None);
                }
                out(ExecOut::Stdout(piece.clone()));
            }
            return Ok(Some(0));
        }
        if let Some(rest) = c.strip_prefix("echo ") {
            out(ExecOut::Stdout(format!("{}\n", rest.trim_matches(['"', '\''])).into_bytes()));
            return Ok(Some(0));
        }
        if c == "false" {
            return Ok(Some(1));
        }
        if let Some(n) = c.strip_prefix("exit ") {
            out(ExecOut::Stderr(b"exiting\n".to_vec()));
            return Ok(n.trim().parse().ok());
        }
        out(ExecOut::Stdout(format!("ran: {c}\n").into_bytes()));
        Ok(Some(0))
    }
}

impl Follows for FakeRemote {
    /// Like the real sources: the last `window` lines of the file at once,
    /// older ones as the window grows (Load more), new ones as [`FakeRemote::grow`] writes them.
    fn follow(&self, d: &Device, what: &Follow, window: usize) -> Result<SourceHandle, String> {
        self.follow_since(d, what, window, None, None)
    }

    /// Notes the Starting Time asked, then follows as [`Follows::follow`] does,
    /// from the first line since that time ([`first_since`]). With `resume`,
    /// as the real source: the same file reads on from where the app's lines
    /// end, another one gives its Break first.
    fn follow_from(&self, d: &Device, what: &Follow, window: usize, start: Option<&str>, resume: Option<ResumeFrom>) -> Result<SourceHandle, String> {
        let on = what.key().to_string();
        if resume.is_none() {
            self.starts.lock().unwrap().push((on, start.map(str::to_string)));
        }
        self.follow_since(d, what, window, start, resume)
    }
}

impl Forwards for FakeRemote {
    fn forward_on(&self, d: &Device, rule: &crate::remote::server::Forward) -> Result<(), String> {
        if let Some(why) = rule.problem() {
            return Err(why.to_string());
        }
        if self.busy_ports.lock().unwrap().contains(&rule.bind_port) && rule.kind != crate::remote::server::ForwardKind::Remote {
            return Err(format!("Port {} is in use", rule.bind_port));
        }
        self.forwards_on.lock().unwrap().insert((d.name.clone(), rule.id.clone()), crate::remote::RuleState::On);
        Ok(())
    }

    fn forward_off(&self, d: &Device, rule_id: &str) {
        self.forwards_on.lock().unwrap().remove(&(d.name.clone(), rule_id.to_string()));
    }

    fn forward_off_all(&self, d: &Device) {
        self.forwards_on.lock().unwrap().retain(|(n, _), _| n != &d.name);
    }

    fn forward_states(&self, d: &Device) -> Vec<(String, crate::remote::RuleState)> {
        self.forwards_on.lock().unwrap().iter().filter(|((n, _), _)| n == &d.name).map(|((_, r), s)| (r.clone(), s.clone())).collect()
    }
}

impl Android for FakeRemote {
    fn switch_to_wifi(&self, d: &Device, step: &(dyn Fn(String) + Sync)) -> Result<WifiSwitch, String> {
        step(format!("Reading the Wi-Fi address of {}", d.name));
        let answer = self.adb.wifi.lock().unwrap().get(&d.name).cloned().unwrap_or_else(|| Ok("192.168.1.20".to_string()));
        let ip = match answer {
            Ok(ip) => ip,
            Err(_) => return Err(crate::adb::tcpip::no_wifi_words(&d.name)),
        };
        step(format!("Putting {} on TCP port 5555", d.name));
        step(format!("Connecting to {ip}:5555"));
        self.adb.switched.lock().unwrap().push(d.name.clone());
        let serial = if d.adb_serial.trim().is_empty() { self.adb.info.lock().unwrap().get(&d.name).and_then(|i| i.phone.clone()).and_then(|p| p.rsplit_once('(').map(|(_, s)| s.trim_end_matches(')').to_string())).unwrap_or_default() } else { d.adb_serial.trim().to_string() };
        let done = crate::adb::tcpip::Switched { host: ip.clone(), port: 5555 };
        Ok(WifiSwitch { host: ip, port: 5555, serial, said: crate::adb::tcpip::result_words(&d.name, &done) })
    }

    fn packages(&self, d: &Device) -> Result<Vec<String>, String> {
        if d.kind != Kind::Adb {
            return Err(format!("{} has no apps to list", d.name));
        }
        Ok(self.adb.apps.lock().unwrap().clone())
    }

    fn adb_info(&self, d: &Device) -> Option<AdbInfo> {
        self.adb.info.lock().unwrap().get(&d.name).cloned()
    }

    fn logcat_replace(&self, d: &Device, spec: &LogcatSpec, window: usize) -> Result<SourceCommand, String> {
        self.adb.replaced.lock().unwrap().push(spec.clone());
        Ok(super::adb::replace_with(d, spec, window))
    }

    /// Notes the call ([`FakeRemote::installs`]), then calls `progress` with
    /// 0, half and all of the local file's size (at least 1), a pause
    /// between (as long as an upload takes, split in two; a Cancel ends it
    /// soon with "Cancelled"), and answers what [`FakeRemote::set_install`]
    /// said (`Ok("Installed")` when nothing was).
    fn install(&self, d: &Device, local: &Path, progress: &(dyn Fn(u64, u64) + Sync), stop: &AtomicBool) -> Result<String, String> {
        if self.down.load(Ordering::SeqCst) {
            return Err("Connection lost".into());
        }
        let name = local.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.adb.installs.lock().unwrap().push((d.name.clone(), name));
        let total = std::fs::metadata(local).map(|m| m.len()).unwrap_or(0).max(1);
        let pause = std::time::Duration::from_millis(self.upload_ms.load(Ordering::SeqCst) / 2);
        for (i, done) in [0, total / 2, total].into_iter().enumerate() {
            if stop.load(Ordering::SeqCst) {
                return Err(CANCELLED.into());
            }
            progress(done, total);
            if i < 2 {
                let until = std::time::Instant::now() + pause;
                while std::time::Instant::now() < until {
                    if stop.load(Ordering::SeqCst) {
                        return Err(CANCELLED.into());
                    }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            }
        }
        self.adb.install_answers.lock().unwrap().get(&d.name).cloned().unwrap_or_else(|| Ok("Installed".into()))
    }

    /// Notes the call ([`FakeRemote::bug_reports`]), then reports 0, 30, 60
    /// and 100 percent with a pause between (as long as an upload takes, in
    /// three; a Cancel ends it soon with "Cancelled"), and answers what
    /// [`FakeRemote::set_bug_report`] said.
    fn bug_report(&self, d: &Device, progress: &(dyn Fn(u32) + Sync), stop: &AtomicBool) -> Result<String, String> {
        if self.down.load(Ordering::SeqCst) {
            return Err(format!("{} was lost while taking the bug report", d.name));
        }
        self.adb.bug_reports.lock().unwrap().push(d.name.clone());
        let pause = std::time::Duration::from_millis(self.upload_ms.load(Ordering::SeqCst) / 3);
        let answer = self.adb.bug_answers.lock().unwrap().get(&d.name).cloned().unwrap_or_else(|| Ok(format!("/bugreports/bugreport-{}.zip", d.name)));
        for (i, pct) in [0u32, 30, 60, 100].into_iter().enumerate() {
            if stop.load(Ordering::SeqCst) {
                return Err(CANCELLED.into());
            }
            if i == 3 && answer.is_err() {
                break;
            }
            progress(pct);
            if i < 3 {
                let until = std::time::Instant::now() + pause;
                while std::time::Instant::now() < until {
                    if stop.load(Ordering::SeqCst) {
                        return Err(CANCELLED.into());
                    }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            }
        }
        answer
    }
}

impl AdbServers for FakeRemote {
    fn adb_status_line(&self, on: &AdbHost) -> String {
        match on.name() {
            Some(n) => format!("fake adb server on {n}"),
            None => "Found /fake/platform-tools/adb · 1.0.41 · server 1.0.41 running on port 5037 · mDNS on (openscreen)".to_string(),
        }
    }

    fn restart_adb_server(&self, on: &AdbHost, verbose: bool) -> Result<(), String> {
        self.restarted.lock().unwrap().push((on.clone(), verbose));
        Ok(())
    }

    fn discover(&self, on: &AdbHost) -> mpsc::UnboundedReceiver<Result<Vec<crate::adb::Found>, String>> {
        self.discovered.lock().unwrap().push(on.clone());
        let (tx, rx) = mpsc::unbounded_channel();
        if let Some(now) = self.adb.found.lock().unwrap().clone() {
            let _ = tx.send(now);
        }
        self.adb.finders.lock().unwrap().push(tx);
        rx
    }

    fn pair(&self, _on: &AdbHost, addr: &str, code: &str, _sure: bool) -> Result<Paired, PairError> {
        self.paired.lock().unwrap().push((addr.to_string(), code.to_string()));
        let host = addr.trim().rsplit_once(':').map_or(addr.trim(), |(h, _)| h).to_string();
        match self.adb.pairing.lock().unwrap().get(&host) {
            Some(connect) => Ok(Paired { said: format!("Paired with {host}"), connect: connect.clone(), mdns_off: connect.is_none() && *self.adb.mdns_off.lock().unwrap() }),
            None => Err(PairError::Failed(format!("Failed to pair to {addr}: no such device"))),
        }
    }

    fn pair_qr(&self, on: &AdbHost, qr: &crate::adb::pair::QrPairing, sure: bool, cancel: &AtomicBool) -> Result<Paired, PairError> {
        self.adb.qr_texts.lock().unwrap().push(qr.qr_text());
        let waits = std::time::Duration::from_millis(self.adb.scan_wait_ms.lock().unwrap().unwrap_or(120_000));
        let start = std::time::Instant::now();
        loop {
            if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                return Err(PairError::Failed(crate::adb::pair::CANCELLED.to_string()));
            }
            if let Some((host, port)) = self.adb.scan.lock().unwrap().take() {
                return self.pair(on, &format!("{host}:{port}"), qr.password(), sure);
            }
            if start.elapsed() >= waits {
                return Err(PairError::Failed(format!("{} {}.", crate::adb::pair::NOT_SCANNED, crate::adb::pair::HOW_TO_SCAN)));
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    fn adb_log_copy(&self, _on: &AdbHost) -> Result<std::path::PathBuf, String> {
        Err("This has no adb log".into())
    }
}
