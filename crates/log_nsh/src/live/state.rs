//! Live state: the spaces kept on the UI thread, `Live`, `Info` and the questions asked of them.

use crate::devices::FollowIn;
use crate::devices::sign_in_ask::SignIn;
use crate::kit::os_words::shown_device_here;
use crate::live::android;
use crate::live::edit;
use crate::live::follow_browser;
use crate::live::logcat_edit;
use crate::live::picker;
use crate::live::sources;
use crate::live::terminal_panel;
use log_core::device::Follow;
use log_core::device;
use log_core::live_space::SpaceFlags;
use log_core::row_order::RowOrder;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::MutexGuard;
use std::sync::Weak;
use super::anchors::Anchored;
use super::held::Limits;
use super::held::LiveSpace;
use super::held::Top;
use crate::ws::*;
use nsh_core::prelude::*;

/// A Live Log Space, shared with the worker that pumps and builds it.
pub(super) type Shared = Arc<Mutex<LiveSpace>>;

pub(super) fn lock(ls: &Shared) -> MutexGuard<'_, LiveSpace> {
    ls.lock().unwrap_or_else(|e| e.into_inner())
}

thread_local! {
    /// The Live Log Spaces, by space id (the UI thread keeps them; a worker
    /// locks one while it pumps and builds it).
    pub(super) static SPACES: RefCell<HashMap<u64, Shared>> = RefCell::new(HashMap::new());
    /// The [`SpaceFlags`] of each space, and the space they are of ([`flags`]).
    static FLAGS: RefCell<HashMap<u64, (Weak<Mutex<LiveSpace>>, Arc<SpaceFlags>)>> = RefCell::new(HashMap::new());
    /// The spaces a worker pumps now: the next tick passes them over.
    pub(super) static BUSY: RefCell<HashSet<u64>> = RefCell::new(HashSet::new());
    /// Each Live Log Space's count of stops: a Live Glob watch started
    /// before the last stop ends (the space may be live again since).
    pub(super) static STOPS: RefCell<HashMap<u64, u64>> = RefCell::new(HashMap::new());
    /// The Bookmarks of each Dormant Live Log Space whose lines stay in its
    /// Remote Caches (decision 7), as they were anchored when it went
    /// Dormant: put back on their rows by its first build when it wakes.
    pub(super) static SLEEPING_MARKS: RefCell<HashMap<u64, Vec<Anchored>>> = RefCell::new(HashMap::new());
    /// Ticks since the window started, to keep the latest URL of each Browser Console tab now and then.
    pub(super) static SYNC_TICKS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// How many times the Live Log Space `id` stopped reading.
pub(crate) fn stops(id: u64) -> u64 {
    STOPS.with(|s| s.borrow().get(&id).copied().unwrap_or(0))
}

pub(super) fn shared(id: u64) -> Option<Shared> {
    SPACES.with(|s| s.borrow().get(&id).cloned())
}

/// Whether the Live Log Space `id` is hidden or Dormant, read without its
/// lock, which a worker may hold (but for the first time it is asked).
pub(super) fn flags(id: u64) -> Option<Arc<SpaceFlags>> {
    let ls = shared(id)?;
    let known = FLAGS.with(|m| m.borrow().get(&id).filter(|(of, _)| std::ptr::eq(of.as_ptr(), Arc::as_ptr(&ls))).map(|(_, f)| f.clone()));
    if known.is_some() {
        return known;
    }
    let flags = lock(&ls).flags.clone();
    FLAGS.with(|m| m.borrow_mut().insert(id, (Arc::downgrade(&ls), flags.clone())));
    Some(flags)
}

/// Changes the Live Log Space `id` on the UI thread: a build a worker
/// prepared before is not taken in.
pub(super) fn with_space<T>(id: u64, f: impl FnOnce(&mut LiveSpace) -> T) -> Option<T> {
    let ls = shared(id)?;
    let mut ls = lock(&ls);
    ls.version += 1;
    Some(f(&mut ls))
}

/// The Scope of the Live Log Space `id` is now `scope`. `widen`: it may keep
/// lines it did not, so the files that can be read again start again on a
/// new source (their Remote Cache and Live Window go, as with Edit…); a
/// stream only takes the new Scope, as every file does when it narrows.
/// Returns how many lines held lie outside it, for the toast and the chip.
pub(crate) fn apply_scope(w: Ws, id: u64, scope: &log_core::scope::Scope, widen: bool) -> u64 {
    let test = std::sync::Arc::new(scope.compile());
    let window = limits(w).window;
    let starts: Vec<(String, String, Option<String>)> = w
        .spaces
        .with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| e.sources.clone()))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|s| match s {
            crate::spaces::entry::SourceSpec::RemoteFile { device, path, starting_time } => Some((device, path, starting_time)),
            _ => None,
        })
        .collect();
    with_space(id, |ls| {
        if widen {
            ls.widen_scope(test, |f| {
                let d = w.dev.get(&f.device)?;
                let path = match &f.what {
                    Follow::File(p) => p.clone(),
                    _ => return None,
                };
                let start = starts.iter().find(|(dev, p, _)| *dev == f.device && *p == path).and_then(|(.., s)| s.clone());
                device::remote().need_follows(&d).and_then(|r| r.follow_from(&d, &f.what, window, start.as_deref(), None)).ok()
            });
        } else {
            ls.set_scope(test);
        }
        ls.held_outside()
    })
    .unwrap_or(0)
}

/// Drop, in the Live Log Space `id`: the lines held outside its Scope go.
pub(crate) fn drop_outside(id: u64) -> u64 {
    with_space(id, |ls| ls.drop_outside()).unwrap_or(0)
}

/// How many lines of the Live Log Space `id` lie outside its Scope, how many its files dropped, and the kinds of source it has.
pub(crate) fn scope_counts(id: u64) -> Option<(u64, u64, Vec<log_core::scope::SourceKind>)> {
    read_space(id, |ls| (ls.held_outside(), ls.dropped(), ls.source_kinds()))
}

/// The new lines each file of the Live Log Space `id` has waiting while Paused, in [`Info::files`]' order
/// (not in `Info`: nothing on screen shows them by file).
pub(crate) fn waiting_by_file(id: u64) -> Vec<usize> {
    read_space(id, |ls| ls.files.iter().map(|f| f.waiting).collect()).unwrap_or_default()
}

/// Changes what the Live Log Space `id` shows of its files' sign-ins only:
/// not what a build is made of.
pub(super) fn sign_ins<T>(id: u64, f: impl FnOnce(&mut LiveSpace) -> T) -> Option<T> {
    let ls = shared(id)?;
    let mut ls = lock(&ls);
    Some(f(&mut ls))
}

/// Reads the Live Log Space `id`.
pub(super) fn read_space<T>(id: u64, f: impl FnOnce(&LiveSpace) -> T) -> Option<T> {
    let ls = shared(id)?;
    let ls = lock(&ls);
    Some(f(&ls))
}

/// The Device of the file row `row` of the Live Log Space `id` is from (of
/// file `part` alone, when the tab shows one file): None when it is no Live
/// Log Space, the row is not in its last build, or its file was removed.
/// A file of this Mac gives [`crate::kit::os_words::LOCAL_DEVICE`].
pub(crate) fn device_of_row(id: u64, row: usize, part: Option<usize>) -> Option<String> {
    read_space(id, |ls| {
        let (i, _, _) = ls.line_at(row, part)?;
        ls.files.get(i).map(|f| f.device.clone())
    })
    .flatten()
}

/// What one file of a Live Log Space shows.
#[derive(Clone, PartialEq, Debug)]
pub struct FileInfo {
    pub name: String,
    pub device: String,
    /// `prod-2:/var/log/api/app.log`, or `prod-2$ kubectl logs -f worker`.
    pub label: String,
    pub what: Follow,
    pub live: bool,
    pub status: String,
    /// What its source says about the connection (`status` is its text).
    pub state: log_core::live::SourceStatus,
    pub top: Top,
    /// Lost since, the next try, and the seconds until it.
    pub lost: Option<(String, u32, u64)>,
    /// Why the last try to connect failed, while it is lost.
    pub why: Option<String>,
    pub held: usize,
    /// New lines with a LEVEL of ERROR or above since it was followed
    /// (`held::LiveFile::errors`).
    pub errors: u64,
    /// The Clock Offset its rows have now, in milliseconds: its Device's, or
    /// 0 while "Giờ như trong file" is on (`held::LiveSpace::offset_for_row`).
    pub offset_ms: i64,
    /// Its lines have no time of their own: each shows the time the app read
    /// it (Arrival Time), in muted italics.
    pub arrival: bool,
    /// A Logcat of apps: its running processes, `(pid, full name)` by pid
    /// (`held::LiveFile::processes`).
    pub processes: Vec<(u32, String)>,
    /// A Log Terminal: where its shell stands, for the panel and the button.
    pub terminal: Option<log_core::terminal::TerminalState>,
}

/// What a Live Log Space shows, for the top bar, the Breaks and the status bar.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Info {
    pub paused: Option<String>,
    pub waiting: usize,
    /// Lines that came while Paused and left the Live Window already.
    pub left: usize,
    pub files: Vec<FileInfo>,
    /// The Clock Offset of each Device (this computer's files under
    /// [`LOCAL_DEVICE`]) the Log Space follows files on, as set (also while
    /// `raw_time` is on), and "Giờ như trong file" (Sources).
    pub offsets: Vec<(String, i64)>,
    pub raw_time: bool,
    /// How its rows are ordered ([`held::LiveSpace::order`]); None until it is known.
    /// Clock Offsets and "Giờ như trong file" show and apply in Time only.
    pub order: Option<RowOrder>,
    /// Breaks drawn above rows of the merged view, by row.
    pub breaks: Arc<BTreeMap<usize, String>>,
    /// Breaks below the last row.
    pub trailing: Vec<String>,
    pub can_load_more: bool,
    pub limits: Limits,
}

/// The Live part of the window's state (one field on `Ws`).
#[derive(Clone, Copy)]
pub struct Live {
    /// Every Live Log Space, by id.
    pub(in crate::live) info: Signal<HashMap<u64, Info>>,
    /// The view shows its newest row (Follow is on).
    pub(in crate::live) at_end: Signal<bool>,
    /// Rows added while the view was scrolled up.
    pub(in crate::live) unseen: Signal<usize>,
    /// The first and last row the Main View shows (as it last said): what a
    /// build keeps in place while Follow is off (live-keep-place). Read untracked.
    pub(in crate::live) view_rows: Signal<Option<(usize, usize)>>,
    /// Where the Main View's list is read ([`crate::kit::read_at`]).
    pub(in crate::live) read_at: crate::kit::read_at::ReadAt,
    /// After rows moved, for one frame: how many rows of the build of this lineage the Main View's
    /// list has ([`super::pump::hold_list`]).
    pub(in crate::live) held_list: Signal<Option<(u64, usize)>>,
    /// The Live Log Space the keys moved up in while it followed: it does not follow again
    /// until its end is out of sight (from then the view's place says it) or Follow is pressed.
    pub(in crate::live) left_end: Signal<Option<u64>>,
    /// The Follow part of the Open picker: `files/picker` resets and fills it (R3 gap: ticket 09 Comments).
    pub pk: picker::PkState,
    /// "Android devices" in the Open picker.
    pub(in crate::live) android: android::AndroidState,
    /// Edit… on a Logcat.
    pub(in crate::live) logcat_edit: logcat_edit::LogcatEdit,
    /// Edit… on a Remote File or a Live Glob.
    pub(in crate::live) edit: edit::EditState,
    pub(super) running: Signal<bool>,
    /// The Device being signed in to, and who asked for it: its questions
    /// (password, host key) show as a dialog over the window while it asks. The
    /// dialog belongs to its owner and goes with it ([`install_sign_in_owner`]).
    pub(in crate::live) signin: Signal<Option<SignIn>>,
    /// For each tab (its Log Space, file and View), the ERROR lines its Log
    /// Space had when it last showed or was left (`watch::new_errors`).
    pub(crate) seen: Signal<HashMap<(u64, Option<usize>, ViewId), u64>>,
    /// The Live Log Spaces whose tabs show the New Lines Sign: their files
    /// changed since they were left (`new_lines`).
    pub(crate) new_lines: Signal<HashSet<u64>>,
    /// The Sources panel of the log tab's top bar (`sources`).
    pub(in crate::live) sources: sources::SourcesState,
    /// The Log Terminal's panel and button (`terminal_panel`).
    pub(in crate::live) terminal: terminal_panel::TerminalUi,
    /// The "Follow a browser…" card (`follow_browser`).
    pub(in crate::live) fb: follow_browser::Fb,
    /// Counts each Scope change and drop: the Main View's rows are
    /// drawn again, a line held outside the Scope now muted (or not) at once.
    pub(in crate::live) scope_epoch: Signal<u64>,
    /// Counts each change to the library of Saved Scopes, which is no signal itself.
    pub(in crate::live) saved_epoch: Signal<u64>,
}

impl Live {
    /// The Log Terminal's panel state.
    pub fn terminal(self) -> terminal_panel::TerminalUi {
        self.terminal
    }

    /// Asks a Device's questions in the sign-in dialog (None: closes it).
    pub fn sign_in(self, who: Option<SignIn>) {
        self.signin.set(who);
    }

    /// The first and last row the Main View shows. Not tracked.
    pub fn view_rows(self) -> Option<(usize, usize)> {
        self.view_rows.get_untracked()
    }

    /// Where the Main View's list is read.
    pub(crate) fn read_at(self) -> crate::kit::read_at::ReadAt {
        self.read_at
    }

    /// How many of the `len` rows of the build `lineage` the Main View's list has now (tracked):
    /// all, but for the frame after a trim.
    pub(crate) fn list_rows(self, lineage: u64, len: usize) -> usize {
        self.held_list.get().filter(|h| h.0 == lineage).map_or(len, |h| h.1.min(len))
    }

    pub fn scope_epoch(self) -> ReadSignal<u64> {
        self.scope_epoch.read_only()
    }

    pub fn at_end(self) -> ReadSignal<bool> {
        self.at_end.read_only()
    }

    /// Rows added while the view was scrolled up (the Follow chip's "new").
    pub fn unseen(self) -> ReadSignal<usize> {
        self.unseen.read_only()
    }

    pub fn info(self) -> ReadSignal<HashMap<u64, Info>> {
        self.info.read_only()
    }

    pub fn signin(self) -> ReadSignal<Option<SignIn>> {
        self.signin.read_only()
    }
}

impl Default for Live {
    fn default() -> Self {
        Self::new()
    }
}

impl Live {
    pub fn new() -> Self {
        Live { info: signal(HashMap::new()), at_end: signal(true), unseen: signal(0), view_rows: signal(None), held_list: signal(None), read_at: crate::kit::read_at::ReadAt::new(), left_end: signal(None), pk: picker::PkState::new(), android: android::AndroidState::new(), logcat_edit: logcat_edit::LogcatEdit::new(), edit: edit::EditState::new(), running: signal(false), signin: signal(None), seen: signal(HashMap::new()), new_lines: signal(HashSet::new()), sources: sources::SourcesState::new(), terminal: terminal_panel::TerminalUi::new(), fb: follow_browser::Fb::new(), scope_epoch: signal(0), saved_epoch: signal(0) }
    }
}

/// The settings Live files read by.
pub fn limits(w: Ws) -> Limits {
    w.set.prefs().with_untracked(|p| Limits {
        window: p.live_window(),
        step: log_core::live::load_more_step(),
        full: p.number("fullRead").max(1) as usize,
    })
}

/// The Live Log Space shown (its id and what it shows), if the tab shows one.
pub fn shown(w: Ws) -> Option<(u64, Option<usize>, Info)> {
    let (id, part) = crate::spaces::show::view_key_tracked(w)?;
    w.live.info.with(|m| m.get(&id).cloned()).map(|i| (id, part, i))
}

/// The Devices a Live Log Space follows files on (a Log Space follows several,
/// `multi-device-live-space`), each once, in the order its files first name
/// them; its files on this computer are [`LOCAL_DEVICE`].
pub fn devices_of(w: Ws, id: u64) -> Vec<String> {
    w.live.info.with(|m| m.get(&id).map(|i| log_core::live::sources::distinct(&i.files.iter().map(|f| f.device.clone()).collect::<Vec<_>>())).unwrap_or_default())
}

/// Whether the Live Log Space `id` follows something on the Device `device`.
pub fn follows_on(w: Ws, id: u64, device: &str) -> bool {
    w.live.info.with(|m| m.get(&id).is_some_and(|i| i.files.iter().any(|f| f.device == device)))
}

/// The Live Log Space a Follow on the Device `name` joins: None (a new one),
/// or for [`FollowIn::Open`] the newest one with a tab open that follows
/// something on this Device; a new one too when there is none.
pub fn follow_into(w: Ws, name: &str, choice: FollowIn) -> Option<u64> {
    if choice == FollowIn::New {
        return None;
    }
    spaces(w).into_iter().map(|(id, _)| id).filter(|id| follows_on(w, *id, name) && crate::spaces::show::loaded_space_untracked(w, *id).is_some()).max()
}

/// Each Device a Live Log Space follows files on, in the order its files
/// first name them, with how its connection stands: the worst of its files'
/// states (a sign-in or an error it waits on, Disconnected, Reconnecting,
/// Connecting), else Live. A file that waits for its file, ran out or is Gone
/// says nothing of the connection. One Device dropping does not touch another's
/// state: each Device has its own connection (the hub shares one per Device).
pub fn device_states_of(info: &Info) -> Vec<(String, log_core::live::SourceStatus)> {
    use log_core::live::SourceStatus as S;
    // How much a state needs attention: the worst one stands for its Device.
    fn rank(s: &S) -> u8 {
        match s {
            S::NeedsSecret | S::AuthFailed | S::SignInRequired(_) | S::Error(_) => 4,
            S::Disconnected => 3,
            S::Reconnecting => 2,
            S::Connecting => 1,
            S::Live | S::WaitingForFile | S::Exited(_) | S::Gone | S::Utf16 => 0,
        }
    }
    let mut out: Vec<(String, S)> = Vec::new();
    for f in &info.files {
        // A file lost shows as Reconnecting whatever its last status says.
        let state = if f.lost.is_some() { S::Reconnecting } else { f.state.clone() };
        match out.iter_mut().find(|(d, _)| *d == f.device) {
            Some((_, s)) => {
                let better = rank(&state) > rank(s) || (rank(&state) == 0 && rank(s) == 0 && state == S::Live);
                if better {
                    *s = state;
                }
            }
            None => out.push((f.device.clone(), state)),
        }
    }
    out
}

/// The Devices of `info` whose connection is lost, in order, with the
/// least of its tries and the seconds to the next one (for "Reconnecting
/// prod-2 · try 3 in 4 s"). Only a lost Device's files: the others read on.
pub fn lost_devices(info: &Info) -> Vec<(String, u32, u64)> {
    let mut out: Vec<(String, u32, u64)> = Vec::new();
    for f in &info.files {
        let Some((_, tries, secs)) = f.lost.clone() else { continue };
        match out.iter_mut().find(|(d, _, _)| *d == f.device) {
            Some((_, t, s)) => {
                *t = (*t).min(tries);
                *s = (*s).min(secs);
            }
            None => out.push((f.device.clone(), tries, secs)),
        }
    }
    out
}

/// The paths a Live Log Space follows on the Device `device` (not its
/// commands): the same path on another Device is another file.
pub fn followed_files_on(w: Ws, id: u64, device: &str) -> Vec<String> {
    w.live.info.with_untracked(|m| {
        m.get(&id)
            .map(|i| i.files.iter().filter(|f| f.device == device).filter_map(|f| if let Follow::File(p) = &f.what { Some(p.clone()) } else { None }).collect())
            .unwrap_or_default()
    })
}

pub fn is_live(w: Ws, id: u64) -> bool {
    w.live.info.with(|m| m.contains_key(&id))
}

/// Whether a file of `info` waits to reconnect: it lost its connection, its
/// Device needs a sign-in, or a browser cannot be used. The same files
/// `Reconnect` (`retry_space`) tries at once.
pub fn waits_to_reconnect(info: &Info) -> bool {
    info.files.iter().any(file_waits)
}

/// [`waits_to_reconnect`] for the files of `device` only ("Retry now" in Sources).
pub fn device_waits(info: &Info, device: &str) -> bool {
    info.files.iter().any(|f| f.device == device && file_waits(f))
}

fn file_waits(f: &FileInfo) -> bool {
    use log_core::live::SourceStatus as S;
    f.lost.is_some()
        || matches!(&f.state, S::NeedsSecret | S::AuthFailed | S::SignInRequired(_))
        || matches!(&f.state, S::Error(e) if e.contains("Host key not trusted"))
        || (f.what.is_browser() && matches!(f.state, S::Error(_)))
}

/// Whether a try nobody asked for may run on `info` (the network came back):
/// a file lost its connection or a browser failed, and no file waits for the
/// user. A try resets the asks of a sign-in, so it could bring back a password
/// dialog the user had closed.
pub fn reconnects_unasked(info: &Info) -> bool {
    use log_core::live::SourceStatus as S;
    let asks = |f: &S| matches!(f, S::NeedsSecret | S::AuthFailed | S::SignInRequired(_)) || matches!(f, S::Error(e) if e.contains("Host key not trusted"));
    info.files.iter().any(|f| f.lost.is_some() || (f.what.is_browser() && matches!(f.state, S::Error(_)))) && !info.files.iter().any(|f| asks(&f.state))
}

/// Whether the Live Log Space `id` has a file that waits to reconnect (the
/// "Reconnect" item of its menus shows then).
pub fn can_reconnect(w: Ws, id: u64) -> bool {
    w.live.info.with(|m| m.get(&id).is_some_and(waits_to_reconnect))
}

/// What the Log Spaces sidebar shows of a Live Log Space.
pub struct SidebarInfo {
    /// `paused`, `3/4` files live, or nothing while every file is live.
    pub state: String,
    pub tooltip: String,
    /// Each file's Device.
    pub devices: Vec<String>,
    /// Each file: its lines have no time of their own, so each shows the
    /// time the app read it (the "Arrival time" flag).
    pub arrival: Vec<bool>,
}

pub fn sidebar(w: Ws, id: u64) -> Option<SidebarInfo> {
    let info = w.live.info.with(|m| m.get(&id).cloned())?;
    let total = info.files.len();
    let live = info.files.iter().filter(|f| f.live).count();
    let mut devices: Vec<String> = info.files.iter().map(|f| f.device.clone()).collect();
    // Nothing while every file is live: the green dot says it.
    let state = if info.paused.is_some() { "paused".to_string() } else if live < total { format!("{live}/{total}") } else { String::new() };
    let tooltip = match info.files.as_slice() {
        [one] => one.label.clone(),
        fs => {
            // A Log Space follows several Devices: each named once, wherever its files are in the list.
            let on = log_core::live::sources::distinct(&devices.iter().map(|d| shown_device_here(d)).collect::<Vec<_>>());
            format!("Live Log Space · {} files on {}", fs.len(), on.join(", "))
        }
    };
    devices.truncate(total);
    // A Stopped Live Glob adds no new files: the tooltip says so (its files read on).
    let stopped: Vec<String> = edit::globs(w, id).into_iter().filter(|g| g.stopped).map(|g| g.pat()).collect();
    let tooltip = if stopped.is_empty() { tooltip } else { format!("{tooltip} · stopped watching {}", stopped.join(", ")) };
    let arrival = info.files.iter().map(|f| f.arrival).collect();
    Some(SidebarInfo { state, tooltip, devices, arrival })
}

/// The Live Log Spaces, by id and name (for "Follow … in").
pub fn spaces(w: Ws) -> Vec<(u64, String)> {
    let ids: Vec<u64> = w.live.info.with(|m| m.keys().copied().collect());
    w.spaces.with(|v| v.iter().filter(|e| ids.contains(&e.id)).map(|e| (e.id, e.name.clone())).collect())
}
