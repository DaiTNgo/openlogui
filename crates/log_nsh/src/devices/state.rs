//! Devices: the signals ([`Devs`]), what each Device is doing ([`Rt`]) and the thread-local `Side`.

use nsh_core::prelude::*;
use log_core::device::Device;
use log_core::device::FileEntry;
use log_core::device::ShellIn;
use log_core::device::Store;
use nsh_base::Terminal;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicU32;
use super::adb_app;
use super::browser;
use super::bugreport;
use super::edit;
use super::files_view;
use super::xfer;
use tokio::sync::mpsc;
use tokio::sync::oneshot;

/// Where a Device's connection is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Conn {
    #[default]
    Off,
    Connecting,
    On,
    /// Lost: what is tried next is in [`Retry`].
    Lost,
}

/// What a lost connection does next.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Retry {
    /// It tries by itself in a moment.
    #[default]
    Waiting,
    /// It tries now.
    Trying,
    /// It tries no more by itself: the last retry failed, or the Device asks questions when signing in.
    Stopped,
}

/// What the status bar says of `d` while its connection is lost.
pub(crate) fn lost_words(d: &Device, retry: Retry) -> String {
    match retry {
        Retry::Stopped if d.asks => "Connection lost · waits for you".to_string(),
        Retry::Stopped => "Connection lost · stopped retrying".to_string(),
        Retry::Waiting | Retry::Trying => d.lost_words(),
    }
}

/// What the middle of a Device tab shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum View {
    #[default]
    Shell,
    Settings,
}

/// A panel of the Device tab's right dock.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum DPanel {
    #[default]
    Files,
    Transfers,
}

/// A line the form of a Device says about a refusal ("Enter an address").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormError {
    /// The form it is said for: a saved Device's name, or `settings::ADDING`.
    pub key: String,
    /// What is wrong, one entry per field (its id), in the order the form shows the fields; an
    /// entry with no field is about the whole form. Never empty.
    pub problems: Vec<log_core::device::Invalid>,
}

impl FormError {
    /// A refusal about no field in particular.
    pub fn line(key: &str, text: String) -> Self {
        FormError { key: key.to_string(), problems: vec![log_core::device::Invalid { field: None, message: text }] }
    }

    /// What is wrong with the field `id`.
    pub fn of(&self, id: &str) -> Option<&str> {
        self.problems.iter().find(|p| p.field == Some(id)).map(|p| p.message.as_str())
    }
}

/// An upload or a download: one file, or a folder's files together.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Transfer {
    pub id: u64,
    pub up: bool,
    /// `build.tar.gz → prod-2:/var/log/api/`
    pub what: String,
    pub done: u64,
    pub total: u64,
    pub finished: bool,
    pub error: Option<String>,
    /// Where a download was saved.
    pub saved: Option<PathBuf>,
    /// When it started (ms since the epoch): its speed.
    pub started_ms: u64,
    /// A folder: its files ended so far, and how many it has.
    pub files: Option<(usize, usize)>,
    /// A folder: its files that failed.
    pub failed: usize,
    /// Its turn has not come yet (`XFER_AT_ONCE` run at once).
    pub waiting: bool,
    pub cancelled: bool,
    /// An Edit… in progress (`edit`): a row that stays while the file is edited,
    /// with Stop instead of Cancel; `what` is "Editing config.yaml · saved 14:02".
    pub editing: bool,
    /// An Install APK… (ADB): `what` is "Install shop.apk"; it ends "Installed" or the device's reason.
    pub install: bool,
    /// An Editing row's state line (empty: its saves are uploaded as they come).
    pub note: String,
    /// The path on the Device it writes (up) or reads (down), a folder's ending in `/`: the row of
    /// Files it shows on. Empty for an install and an Edit….
    pub remote: String,
    /// The upload (one drop or one dialog) it came with, 0 for none: many show as one Transfer Row.
    pub batch: u64,
    /// Ended well a moment ago: its Transfer Row still shows the check.
    pub fresh: bool,
}


impl Transfer {
    /// Copying now or waiting its turn: an Editing row only waits for saves.
    pub fn running(&self) -> bool {
        !self.finished && !self.editing
    }
    /// Bytes a second so far, once it has run a moment.
    pub fn speed(&self, now_ms: u64) -> Option<u64> {
        let ms = now_ms.saturating_sub(self.started_ms);
        (ms >= 500 && self.done > 0).then(|| self.done * 1000 / ms)
    }

    pub fn pct(&self) -> u64 {
        if self.finished && self.error.is_none() && !self.cancelled {
            100
        } else if self.total == 0 {
            // A folder of empty files: by its files.
            self.files.map_or(0, |(d, n)| if n == 0 { 0 } else { (d * 100 / n) as u64 })
        } else {
            (self.done * 100 / self.total).min(100)
        }
    }
}

/// A question the Device asks while signing in.
#[derive(Clone, PartialEq, Debug)]
pub struct Ask {
    pub title: String,
    pub prompts: Vec<(String, bool)>,
}

/// The running or last Test of a form's draft (`settings::test_foot`).
#[derive(Clone, PartialEq)]
pub(crate) struct Tested {
    /// The form: a saved Device's name, or `settings::ADDING`.
    pub key: String,
    /// Which run it is: what an older one still says is dropped.
    pub run: u64,
    pub status: super::browser::Note,
    /// The draft it tried: what a failure points at is outlined while the form still says this.
    pub tried: log_core::device::Device,
}

/// What a running Test asks, in a small dialog over the form.
#[derive(Clone, PartialEq)]
pub(crate) enum TestAsk {
    /// A host key never seen, or (`was`: the trusted one) a changed one: whose, and its fingerprint.
    HostKey { at: String, fingerprint: String, was: Option<String> },
    /// A password, passphrase or code. `again`: what was answered last time, which was not
    /// taken. `keep`: it may be kept in the Keychain (the user ticks it).
    Secret { title: String, prompt: String, shown: bool, again: Option<String>, keep: bool },
}

/// The "Name this Device" dialog (Add), or the name edited in the head of Device Settings (`name_dialog`).
#[derive(Clone, PartialEq)]
pub(crate) struct Naming {
    /// The saved Device being renamed; None: the Device being added.
    pub rename: Option<String>,
    /// What the field was filled with.
    pub initial: String,
}

/// What a name typed on a row of Files makes.
#[derive(Clone, PartialEq, Debug)]
pub enum EditKind {
    /// Rename the file or folder at this full path (a folder's without `/`).
    Rename(String),
    NewFolder,
    NewFile,
}

/// A name being typed on a row of Files: why the last try was refused, and
/// whether one is being made now.
#[derive(Clone, PartialEq, Debug)]
pub struct Edit {
    pub kind: EditKind,
    pub error: Option<String>,
    pub busy: bool,
}

/// What one Device is doing.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Rt {
    pub conn: Conn,
    /// What the connection uses: the Device as saved when the last connect started, or as it was
    /// when the connection that connect used again was made (Device Settings says when a change waits for the next one).
    pub connected_with: Option<Arc<Device>>,
    pub steps: Vec<String>,
    pub ask: Option<Ask>,
    pub answer: String,
    /// A host key never seen, waiting for Trust.
    pub host_key: Option<String>,
    /// The tab shows its Shell from the start of a connection: the steps,
    /// the questions and why it failed are printed there, as `ssh` does,
    /// and answers are typed there.
    pub log: bool,
    /// Why the last connection failed.
    pub error: String,
    /// The last round trip measured, in ms; `None` until there is one.
    pub latency: Option<u64>,
    pub lost_at: String,
    /// The tries that failed since the connection was lost: it only goes up until the Device is
    /// connected again (a command that waits for the Device sees a failed try by it).
    pub retries: u32,
    /// What a lost connection does next.
    pub retry: Retry,
    /// Failed Transfers the user has seen in the Transfers panel: the status bar says them no more.
    pub fails_seen: Vec<u64>,
    pub view: View,
    /// The right dock shows (else the Shell takes the whole tab).
    pub dock: bool,
    pub panel: DPanel,
    /// The Files path: a folder (ending in `/`), a file or a glob.
    pub path: String,
    /// The folder listed, and what it holds (or why not).
    pub dir: String,
    pub entries: Option<Result<Arc<Vec<FileEntry>>, String>>,
    /// Full paths ticked.
    pub ticks: Vec<String>,
    /// The Logcat row of an ADB Device's Files is ticked (it has no path: it is not in `ticks`).
    pub logcat_tick: bool,
    /// The file whose menu is open (its full path, a folder's without `/`).
    pub menu: Option<String>,
    /// Where that menu opens: at the pointer (a right click), else under the row's ⋯.
    pub menu_at: Option<Point<Points>>,
    /// The menu of the folder shown (a right click on the list's empty space), at the pointer.
    pub dir_menu: Option<Point<Points>>,
    /// The quick Filter: Some while its field shows.
    pub filter: Option<String>,
    /// The row the keys move (a full path), and where a Shift-click range starts.
    pub cursor: Option<String>,
    pub anchor: Option<String>,
    /// Files whose name is taken where they go, asked about one by one.
    pub clashes: Vec<xfer::ClashItem>,
    /// A recursive Delete running: (done, of).
    pub deleting: Option<(usize, usize)>,
    /// Delete… asks about these (`(full path, is folder)`).
    pub asking: Option<Vec<(String, bool)>>,
    /// A name typed on a row of the list: a new name, or a new folder's or file's.
    pub edit: Option<Edit>,
    /// The folders shown before, and those Back left (this run of the app only).
    pub back: Vec<String>,
    pub fwd: Vec<String>,
    /// The folder just left: selected once the folder listed holds it.
    pub left: Option<String>,
    /// Folders "Follow logs in it" waits on: no `.log` file in them yet.
    pub waiting_logs: Vec<String>,
    /// Those of them whose files join the open Live Log Space of the Device.
    pub join_logs: Vec<String>,
    /// Files are dragged over the list.
    pub dropping: bool,
    /// Files follows the Shell's folder.
    pub follow_cwd: bool,
    pub transfers: Vec<Transfer>,
    /// What Edit… asks, oldest first: a file changed on the Device, changes not uploaded.
    pub edit_asks: Vec<edit::EditAsk>,
    /// A file too big to Edit, asked about: (its full path, its size).
    pub big: Option<(String, u64)>,
    /// The Shell's right-click menu.
    pub shell_menu: bool,
    /// There is no Shell: it ended (exit) or could not start. Enter or New Shell starts another.
    pub shell_ended: bool,
    /// A paste whose lines would run at once: the tab asks first.
    pub(super) paste: Option<super::paste::Pasted>,
    /// The user ends the Shell (closes the tab, …): what runs in it is looked at, or asked about.
    pub(super) ending: Option<super::ending::Ending>,
    /// Where the menu of the Shell was last asked for, in the window.
    pub(super) shell_menu_at: (f32, f32),
    /// The Shell's folder when last asked: Files moves when it changes.
    pub shell_cwd: Option<String>,
    /// A Device Browser: the tabs its hub lists, what is ticked and typed.
    pub browser: browser::BrowserRt,
    /// An ADB Device: its Logcat and command as chosen in its tab.
    pub adb: adb_app::AdbRt,
    /// Take bug report: Some while one is being taken or downloaded.
    pub bug: Option<bugreport::Bug>,
    /// Port Forward rules that are on, and what each is doing (read from the manager).
    pub rules: Vec<(String, log_core::remote::RuleState)>,
    /// Rules switched on that wait for the connection.
    pub rules_pending: Vec<String>,
    /// Why a rule is off (a port in use, a connection that failed), until it is switched on again.
    pub rules_error: BTreeMap<String, String>,
}

impl Rt {
    pub(super) fn new(d: &Device) -> Self {
        let home = d.home();
        Rt { dock: true, path: home.clone(), dir: home, follow_cwd: true, ..Rt::default() }
    }
    pub fn running(&self) -> usize {
        self.transfers.iter().filter(|t| t.running()).count()
    }
}

/// What a Device holds that cannot sit in a signal.
#[derive(Default)]
pub(super) struct Side {
    pub(super) ask_reply: Option<oneshot::Sender<Option<Vec<String>>>>,
    pub(super) key_reply: Option<oneshot::Sender<bool>>,
    pub(super) shell: Option<mpsc::UnboundedSender<ShellIn>>,
    /// A Shell is being opened: Enter does not start a second one.
    pub(super) starting: bool,
    pub(super) pid: Option<Arc<AtomicU32>>,
    /// Which Shell is current: output of an older one is dropped.
    pub(super) shell_gen: u64,
    /// The Shell's output so far, written again into a new Terminal (back from Settings or another tab).
    pub(super) transcript: Vec<u8>,
    pub(super) term: Option<ComponentRef<Terminal>>,
    /// The Terminal's columns and rows as last said (it may say so before there is a Shell).
    pub(super) term_size: Option<(u32, u32)>,
    /// The tab was closed (or Cancel pressed): a Shell that ends is not a lost connection.
    pub(super) leaving: bool,
    /// Which connect is current: events of an older one are not shown.
    pub(super) conn_gen: u64,
    /// The automatic tries since the connection was lost, or since the user last tried.
    pub(super) waits: u32,
    /// The Shell said that nothing is tried any more: once per loss.
    pub(super) said_stopped: bool,
    /// The Files path field has the focus. Kept here, not in the panel: the
    /// panel is built again while the field keeps its focus.
    pub(super) path_focus: bool,
    /// Letters typed in the list to go to a name, and when the last came.
    pub(super) typed: (String, u64),
    /// What is typed in the name field of a row (Rename, New), and the name
    /// last refused: the field is made again with it, and losing the focus
    /// does not try it again.
    pub(super) edit_text: String,
    pub(super) edit_failed: Option<String>,
    /// The open dialog's main button and its Cancel: Enter and Esc.
    pub(super) dialog: Option<(std::rc::Rc<dyn Fn()>, std::rc::Rc<dyn Fn()>)>,
    /// When a row was last pressed: the list's empty space does not take that press too.
    pub(super) row_press_ms: u64,
    /// The height of the Files list's viewport, as last laid out: a page of PageUp and PageDown.
    pub(super) list_h: f32,
    /// The rows of Files as last made, and what from ([`super::list::lines`]).
    pub(super) lines: Option<(super::list::LinesOf, super::list::Lines)>,
}

/// The Files list of `name` was laid out `h` high.
pub(crate) fn set_list_height(name: &str, h: f32) {
    side(name, |s| s.list_h = h);
}

/// The open dialog of `name` (Delete?, a name taken): what
/// Enter and Esc do while it shows.
pub(crate) fn set_dialog(name: &str, ok: impl Fn() + 'static, cancel: impl Fn() + 'static) {
    side(name, |s| s.dialog = Some((std::rc::Rc::new(ok), std::rc::Rc::new(cancel))));
}

/// The typed name of the row being edited.
pub(crate) fn edit_text(name: &str) -> String {
    side(name, |s| s.edit_text.clone())
}

pub(crate) fn set_edit_text(name: &str, t: &str) {
    side(name, |s| s.edit_text = t.to_string());
}

thread_local! {
    pub(super) static SIDE: RefCell<HashMap<String, Side>> = RefCell::new(HashMap::new());
}

/// The Files list of `name` was the last thing pressed (`on`), or a press
/// in its Shell or a field ended that: the list's keys act only then.
pub(crate) fn set_list_focus(devs: Devs, name: &str, on: bool) {
    let now = devs.list_on.with_untracked(|o| o.as_deref() == Some(name));
    if on && !now {
        devs.list_on.set(Some(name.to_string()));
    } else if !on && now {
        devs.list_on.set(None);
    }
}

/// The user pressed the Files list of `name`: its keys act from now on. The keyboard leaves what had it, the Shell or
/// a field: on macOS a press moves no focus, so what is typed next would go there, to the Device's shell.
pub(super) fn list_pressed(devs: Devs, name: &str) {
    set_list_focus(devs, name, true);
    dismiss_keyboard();
}

pub(crate) fn list_focus(devs: Devs, name: &str) -> bool {
    devs.list_on.with_untracked(|o| o.as_deref() == Some(name))
}

pub(crate) fn set_path_focus(name: &str, on: bool) {
    side(name, |s| s.path_focus = on);
}

pub(crate) fn path_focus(name: &str) -> bool {
    side(name, |s| s.path_focus)
}

pub(super) fn side<R>(name: &str, f: impl FnOnce(&mut Side) -> R) -> R {
    SIDE.with(|s| f(s.borrow_mut().entry(name.to_string()).or_default()))
}

/// The lines a Shell's Terminal keeps above its screen.
pub(super) const SHELL_LINES: u32 = 10_000;

/// The most of a Shell's output kept for a Terminal made again: [`SHELL_LINES`] lines of about 100 bytes.
pub(super) const TRANSCRIPT_MAX: usize = 1024 * 1024;

/// The Add Device dialog while it shows: the Device its form started as (the empty SSH one, or
/// the copy Duplicate offers), so "changed" is a draft that differs from it.
#[derive(Clone, PartialEq)]
pub struct Adding {
    pub seed: Device,
    /// The Device being duplicated: the copy keeps its Server settings the form does not show.
    pub from: Option<String>,
}

/// Every signal of the Devices: one field of `Ws`.
#[derive(Clone, Copy)]
pub struct Devs {
    /// Saved Devices, sorted by name.
    pub(in crate::devices) list: Signal<Vec<Device>>,
    /// The dock's filter.
    pub(in crate::devices) q: Signal<String>,
    pub(in crate::devices) rt: Signal<BTreeMap<String, Rt>>,
    /// Quick Connect's field in the dock: `None` while closed.
    pub(in crate::devices) quick: Signal<Option<String>>,
    /// Device Settings forms being edited, by the Device's saved name.
    pub(in crate::devices) drafts: Signal<BTreeMap<String, Device>>,
    pub(in crate::devices) next_transfer: Signal<u64>,
    /// How Files sorts a listing and which columns it shows, for every Device.
    pub(in crate::devices) fview: Signal<files_view::FilesView>,
    /// The Device whose row in the dock asks "Delete …?" (its menu's Delete Device…).
    pub(in crate::devices) deleting: Signal<Option<String>>,
    /// The same, asked from the menu of its tab.
    pub(crate) deleting_tab: Signal<Option<String>>,
    /// The form whose Jump Server menu is open (a saved Device's name, or `settings::ADDING`).
    pub(in crate::devices) route_menu: Signal<Option<String>>,
    /// Whether the `~/.ssh/config` suggestions are open under Host (the Add Device dialog).
    pub(in crate::devices) host_menu: Signal<bool>,
    /// The form whose "New Jump Server" panel is open (see `jump_new`).
    pub(in crate::devices) jump_new: Signal<Option<String>>,
    /// The Add Device dialog: `Some` while it shows. Its draft is `drafts[settings::ADDING]`;
    /// nothing of it is in `list` or in the files until Add.
    pub(in crate::devices) adding: Signal<Option<Adding>>,
    /// Why the last Save (Device Settings), Add (the dialog) or Test failed; an edit of that
    /// draft clears it.
    pub(in crate::devices) form_error: Signal<Option<FormError>>,
    pub(in crate::devices) test: Signal<Option<Tested>>,
    pub(in crate::devices) test_ask: Signal<Option<TestAsk>>,
    /// The window the Test was run in, whose questions show there (`PageWindows::host`).
    pub(in crate::devices) test_in: Signal<Option<u32>>,
    /// Whether the Test's Details popover is open.
    pub(in crate::devices) test_details: Signal<bool>,
    pub(in crate::devices) naming: Signal<Option<Naming>>,
    /// The Device whose name was just edited: its Rename… takes the focus back.
    pub(in crate::devices) renamed: Signal<Option<String>>,
    /// What the name dialog's field holds, and why it was not taken (with a free name to use).
    pub(in crate::devices) name_text: Signal<String>,
    pub(in crate::devices) name_error: Signal<Option<(String, Option<String>)>>,
    /// What the name dialog's "Add a tag" field holds (Add only): Back keeps it, Save adds it.
    pub(in crate::devices) tag_text: Signal<String>,
    /// The Device just added: its row in the dock shows an accent for a moment.
    pub(in crate::devices) just_added: Signal<Option<String>>,
    /// The Device whose Files list was the last thing pressed: its keys act.
    pub(in crate::devices) list_on: Signal<Option<String>>,
    /// The Devices a Commands tab connected to run a command and still holds (`commands` writes it
    /// through [`hold_for_commands`](super::hold_for_commands)): a Reload that ends does not let them go.
    pub(in crate::devices) commands_hold: Signal<Vec<String>>,
    /// What a Device screen asked of the Log Spaces and of following, not yet read (see `asks`).
    /// The Devices a Live Log Space uses now, and those of them whose Browser Console it reads
    /// (`live` writes it through [`set_live_use`](super::set_live_use)): a connection nothing
    /// else holds is not ended while one of these.
    pub(in crate::devices) live_use: Signal<(Vec<String>, Vec<String>)>,
    /// The Live Log Spaces, by id and name (what Follow can add to), written by `live` too.
    pub(in crate::devices) live_spaces: Signal<Vec<(u64, String)>>,
    pub(in crate::devices) asks: Signal<Vec<super::Request>>,
}

impl Devs {
    /// The saved Devices.
    pub fn list(self) -> ReadSignal<Vec<Device>> {
        self.list.read_only()
    }

    /// What each Device is doing now, by name (connection, transfers).
    pub fn rt(self) -> ReadSignal<BTreeMap<String, Rt>> {
        self.rt.read_only()
    }

    /// The Device form being filled in, if one is.
    pub fn adding(self) -> ReadSignal<Option<Adding>> {
        self.adding.read_only()
    }

    /// The id the next Transfer gets.
    pub fn next_transfer(self) -> ReadSignal<u64> {
        self.next_transfer.read_only()
    }

    pub fn new() -> Self {
        Devs {
            list: signal(Store::load().devices()),
            q: signal(String::new()),
            rt: signal(BTreeMap::new()),
            quick: signal(None),
            drafts: signal(BTreeMap::new()),
            next_transfer: signal(1),
            fview: signal(files_view::FilesView::load()),
            deleting: signal(None),
            deleting_tab: signal(None),
            route_menu: signal(None),
            host_menu: signal(false),
            jump_new: signal(None),
            adding: signal(None),
            form_error: signal(None),
            test: signal(None),
            test_ask: signal(None),
            test_in: signal(None),
            test_details: signal(false),
            naming: signal(None),
            renamed: signal(None),
            name_text: signal(String::new()),
            name_error: signal(None),
            tag_text: signal(String::new()),
            just_added: signal(None),
            list_on: signal(None),
            commands_hold: signal(Vec::new()),
            live_use: signal((Vec::new(), Vec::new())),
            live_spaces: signal(Vec::new()),
            asks: signal(Vec::new()),
        }
    }

    pub fn reload(self) {
        self.list.set(Store::load().devices());
    }

    pub fn get(self, name: &str) -> Option<Device> {
        self.list.with(|l| l.iter().find(|d| d.name == name).cloned())
    }

    /// What `name` is doing (a fresh one for a Device never opened).
    pub fn rt_of(self, name: &str) -> Rt {
        self.rt.with(|m| m.get(name).cloned()).or_else(|| self.get(name).map(|d| Rt::new(&d))).unwrap_or_default()
    }

    /// `f` of what `name` is doing, read in place: the Device's `Rt` is not cloned (its listing
    /// and transfers are not), so a condition or a memo that needs a field or two takes only those.
    /// Subscribes to the whole map all the same: put it in a `computed` to wake only on a change.
    pub fn rt_with<R>(self, name: &str, f: impl FnOnce(&Rt) -> R) -> R {
        let mut f = Some(f);
        let found = self.rt.with(|m| m.get(name).map(|r| (f.take().expect("taken once"))(r)));
        found.unwrap_or_else(|| (f.take().expect("not taken when absent"))(&self.get(name).map(|d| Rt::new(&d)).unwrap_or_default()))
    }

    pub fn update(self, name: &str, f: impl FnOnce(&mut Rt)) {
        let d = self.get(name);
        self.rt.update(|m| {
            let rt = m.entry(name.to_string()).or_insert_with(|| d.as_ref().map(Rt::new).unwrap_or_default());
            f(rt);
        });
    }
}

impl Default for Devs {
    fn default() -> Self {
        Self::new()
    }
}
