//! The picker's memory: Since, the Picker's own signals and the Options.

use log_core::device::SignIn;
use nsh_core::prelude::*;
use std::path::PathBuf;

/// Where Follow starts reading a Remote File.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Since {
    Newest,
    Hour,
    Day,
    /// A time typed in Options (`10:00`, `2026-12-12 09:30`).
    Time,
}

impl Since {
    pub fn label(self, at: &str) -> String {
        match self {
            Since::Newest => "the newest lines".into(),
            Since::Hour => "the last hour".into(),
            Since::Day => "the last 24 h".into(),
            Since::Time if at.trim().is_empty() => "a time…".into(),
            Since::Time => at.trim().to_string(),
        }
    }

    /// The Starting Time it reads from (None: the newest lines).
    pub fn start(self, at: &str) -> Option<String> {
        match self {
            Since::Newest => None,
            Since::Hour => Some("1h".into()),
            Since::Day => Some("24h".into()),
            Since::Time => Some(at.trim().to_string()).filter(|t| !t.is_empty()),
        }
    }
}

/// What the start list shows: everything, or the one section the Open menu asked for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    All,
    Recent,
    /// Devices and Quick Connect.
    Servers,
    Android,
}

/// The Open picker (⌘O): open, what is typed, the files ticked, where they go
/// (None: a new Static Log Space), its field, the Name fields and its choices.
#[derive(Clone, Copy)]
pub struct Picker {
    pub(in crate::files) open: Signal<bool>,
    pub(in crate::files) q: Signal<String>,
    pub(in crate::files) ticked: Signal<Vec<PathBuf>>,
    pub(in crate::files) into: Signal<Option<u64>>,
    pub(in crate::files) field: ElementRef,
    /// The Name fields (a new Log Space's, each file's).
    pub(in crate::files) names: PkNames,
    /// Open or Follow, from when, Options shown, ….
    pub(in crate::files) opt: PkOpts,
    /// Recently used: what the Open picker lists first (written by `files::picker::actions`).
    pub(in crate::files) recent: Signal<Vec<crate::files::paths::Recent>>,
    /// The Open menu of the Log Spaces head shows.
    pub(in crate::files) open_menu: Signal<bool>,
    /// The start list's section.
    pub(in crate::files) section: Signal<Section>,
}

impl Picker {
    pub fn recent(self) -> ReadSignal<Vec<crate::files::paths::Recent>> {
        self.recent.read_only()
    }

    pub fn open_menu(self) -> ReadSignal<bool> {
        self.open_menu.read_only()
    }

    pub fn section(self) -> ReadSignal<Section> {
        self.section.read_only()
    }

    pub fn into(self) -> ReadSignal<Option<u64>> {
        self.into.read_only()
    }

    pub fn open(self) -> ReadSignal<bool> {
        self.open.read_only()
    }

    pub fn q(self) -> ReadSignal<String> {
        self.q.read_only()
    }

    pub fn ticked(self) -> ReadSignal<Vec<PathBuf>> {
        self.ticked.read_only()
    }

    /// The text field (to focus it, or to bind an input to it).
    pub fn field(self) -> ElementRef {
        self.field
    }

    pub fn names(self) -> PkNames {
        self.names
    }

    pub fn opt(self) -> PkOpts {
        self.opt
    }

    /// What the dialog changes of the picker: one intent per field ([`Pick`]).
    pub fn apply(self, p: Pick) {
        match p {
            Pick::Q(q) => self.q.set(q),
            Pick::Ticked(t) => self.ticked.set(t),
            Pick::Into(id) => self.into.set(id),
            Pick::Section(s) => self.section.set(s),
        }
    }
}

/// What the dialog changes in the [`Picker`] itself.
#[derive(Clone)]
pub enum Pick {
    /// What is typed in the field.
    Q(String),
    /// The files ticked.
    Ticked(Vec<PathBuf>),
    /// Where the files go: the Log Space `id`, None for a new one.
    Into(Option<u64>),
    /// Which section the start list shows.
    Section(Section),
}

impl Picker {
    pub fn new() -> Self {
        Picker { open: signal(false), q: signal(String::new()), ticked: signal(Vec::new()), into: signal(None), field: element_ref(), names: PkNames::new(), opt: PkOpts::new(), recent: signal(crate::files::paths::load_recent()), open_menu: signal(false), section: signal(Section::All) }
    }
}

/// The picker's choices besides where the files go (`pk.into`, `live.pk.into`).
#[derive(Clone, Copy)]
pub struct PkOpts {
    /// Options (⌘.) shows.
    pub(in crate::files) adv: Signal<bool>,
    /// Files of this Mac are followed as they grow (Live), not opened as they are.
    pub(in crate::files) follow_local: Signal<bool>,
    /// Files of a Device are copied whole once (Static), not followed.
    pub(in crate::files) copy: Signal<bool>,
    pub(in crate::files) since: Signal<Since>,
    pub(in crate::files) at: Signal<String>,
    /// Copy whole also copies the Rotated Files.
    pub(in crate::files) rot: Signal<bool>,
    /// The choice of the sentence whose menu is open.
    pub(in crate::files) pop: Signal<Option<&'static str>>,
    /// Quick Connect: how to sign in, and through which Jump Server.
    pub(in crate::files) sign_in: Signal<SignIn>,
    pub(in crate::files) jump: Signal<Option<String>>,
    /// Quick Connect… was picked: the list shows how to type a server and
    /// how to sign in to it, before anything is typed.
    pub(in crate::files) quick: Signal<bool>,
    /// Archives opened in the list, with their files (None while reading off UI thread).
    pub(in crate::files) zips: Signal<Vec<(PathBuf, Option<Result<Vec<(String, u64)>, String>>)>>,
    /// Files inside Archives ticked one by one: the Archive and the entry.
    pub(in crate::files) entries: Signal<Vec<(PathBuf, String)>>,
    /// Every Device shows in the start list, not the first few.
    pub(in crate::files) more_devs: Signal<bool>,
    /// The name typed for a new Live Log Space of a Device.
    pub(in crate::files) live_name: Signal<Option<String>>,
    /// What was typed before each step into a folder, a Device or Quick
    /// Connect, newest last: Back goes to it (the start list when empty).
    pub(in crate::files) back: Signal<Vec<String>>,
    /// The text was put there by a choice (a row, a menu, Back), not typed: a Device's name alone is then the Device.
    pub(in crate::files) chosen: Signal<bool>,
}

impl PkOpts {
    pub fn new() -> Self {
        PkOpts {
            adv: signal(false),
            follow_local: signal(false),
            copy: signal(false),
            since: signal(Since::Newest),
            at: signal(String::new()),
            rot: signal(false),
            pop: signal(None),
            sign_in: signal(SignIn::Agent),
            jump: signal(None),
            quick: signal(false),
            zips: signal(Vec::new()),
            entries: signal(Vec::new()),
            more_devs: signal(false),
            live_name: signal(None),
            back: signal(Vec::new()),
            chosen: signal(false),
        }
    }

    pub fn reset(self) {
        self.adv.set(false);
        self.follow_local.set(false);
        self.copy.set(false);
        self.since.set(Since::Newest);
        self.at.set(String::new());
        self.rot.set(false);
        self.pop.set(None);
        self.sign_in.set(SignIn::Agent);
        self.jump.set(None);
        self.quick.set(false);
        self.zips.set(Vec::new());
        self.entries.set(Vec::new());
        self.more_devs.set(false);
        self.live_name.set(None);
        self.back.set(Vec::new());
        self.chosen.set(false);
    }
}

/// A choice the dialog makes: what [`PkOpts::apply`] writes.
#[derive(Clone)]
pub enum Choice {
    /// Options (⌘.) shows or hides.
    Adv(bool),
    /// Files of this Mac are followed as they grow (Live), not opened as they are.
    FollowLocal(bool),
    /// Files of a Device are copied whole once (Static), not followed.
    Copy(bool),
    Since(Since),
    At(String),
    /// Copy whole also copies the Rotated Files.
    Rot(bool),
    /// The sentence whose menu is open.
    Pop(Option<&'static str>),
    SignIn(SignIn),
    Jump(Option<String>),
    /// Quick Connect… shows its list.
    Quick(bool),
    Zips(Vec<(PathBuf, Option<Result<Vec<(String, u64)>, String>>)>),
    Entries(Vec<(PathBuf, String)>),
    /// Every Device shows in the start list.
    MoreDevs(bool),
    LiveName(Option<String>),
    /// The text was put there by a choice, not typed.
    Chosen(bool),
}

impl PkOpts {
    /// The dialog makes one choice.
    pub fn apply(self, c: Choice) {
        match c {
            Choice::Adv(v) => self.adv.set(v),
            Choice::FollowLocal(v) => self.follow_local.set(v),
            Choice::Copy(v) => self.copy.set(v),
            Choice::Since(v) => self.since.set(v),
            Choice::At(v) => self.at.set(v),
            Choice::Rot(v) => self.rot.set(v),
            Choice::Pop(v) => self.pop.set(v),
            Choice::SignIn(v) => self.sign_in.set(v),
            Choice::Jump(v) => self.jump.set(v),
            Choice::Quick(v) => self.quick.set(v),
            Choice::Zips(v) => self.zips.set(v),
            Choice::Entries(v) => self.entries.set(v),
            Choice::MoreDevs(v) => self.more_devs.set(v),
            Choice::LiveName(v) => self.live_name.set(v),
            Choice::Chosen(v) => self.chosen.set(v),
        }
    }

    /// The press of a segment or a row that makes `c`.
    pub fn pick(self, c: Choice) -> std::rc::Rc<dyn Fn()> {
        std::rc::Rc::new(move || self.apply(c.clone()))
    }
}

/// Reads of the choices.
impl PkOpts {
    pub fn adv(self) -> ReadSignal<bool> {
        self.adv.read_only()
    }

    pub fn follow_local(self) -> ReadSignal<bool> {
        self.follow_local.read_only()
    }

    pub fn copy(self) -> ReadSignal<bool> {
        self.copy.read_only()
    }

    pub fn since(self) -> ReadSignal<Since> {
        self.since.read_only()
    }

    pub fn at(self) -> ReadSignal<String> {
        self.at.read_only()
    }

    pub fn rot(self) -> ReadSignal<bool> {
        self.rot.read_only()
    }

    pub fn pop(self) -> ReadSignal<Option<&'static str>> {
        self.pop.read_only()
    }

    pub fn sign_in(self) -> ReadSignal<SignIn> {
        self.sign_in.read_only()
    }

    pub fn jump(self) -> ReadSignal<Option<String>> {
        self.jump.read_only()
    }

    pub fn quick(self) -> ReadSignal<bool> {
        self.quick.read_only()
    }

    pub fn zips(self) -> ReadSignal<Vec<(PathBuf, Option<Result<Vec<(String, u64)>, String>>)>> {
        self.zips.read_only()
    }

    pub fn entries(self) -> ReadSignal<Vec<(PathBuf, String)>> {
        self.entries.read_only()
    }

    pub fn more_devs(self) -> ReadSignal<bool> {
        self.more_devs.read_only()
    }

    pub fn live_name(self) -> ReadSignal<Option<String>> {
        self.live_name.read_only()
    }

    pub fn chosen(self) -> ReadSignal<bool> {
        self.chosen.read_only()
    }

    pub fn back(self) -> ReadSignal<Vec<String>> {
        self.back.read_only()
    }

    /// The entries of the Archive `path` were read (`None` slot: still reading).
    pub fn set_zip_entries(self, path: &PathBuf, res: Result<Vec<(String, u64)>, String>) {
        self.zips.update(|z| {
            if let Some(slot) = z.iter_mut().find(|(p, r)| p == path && r.is_none()) {
                slot.1 = Some(res);
            }
        });
    }
}

impl Default for PkOpts {
    fn default() -> Self {
        Self::new()
    }
}

/// The picker's Name fields: what the user typed over the suggested names
/// (a new Log Space's; each file's, by path). Untouched fields show the
/// suggestion, numbered when the name is taken.
#[derive(Clone, Copy)]
pub struct PkNames {
    pub(in crate::files) space: Signal<Option<String>>,
    pub(in crate::files) files: Signal<Vec<(PathBuf, String)>>,
}

/// A Name field as it shows: its text, the small note beside it, and whether
/// the name is taken (the field turns red and Open is off).
pub struct NameField {
    pub value: String,
    pub note: String,
    pub bad: bool,
}

impl PkNames {
    pub fn new() -> Self {
        PkNames { space: signal(None), files: signal(Vec::new()) }
    }

    pub fn space(self) -> ReadSignal<Option<String>> {
        self.space.read_only()
    }

    pub fn files(self) -> ReadSignal<Vec<(PathBuf, String)>> {
        self.files.read_only()
    }

    pub fn set_space(self, v: Option<String>) {
        self.space.set(v);
    }

    /// The name typed over the suggestion for the file `path`.
    pub fn set_file_name(self, path: &PathBuf, name: String) {
        self.files.update(|e| match e.iter_mut().find(|(q, _)| q == path) {
            Some(x) => x.1 = name,
            None => e.push((path.clone(), name)),
        });
    }

    pub fn reset(self) {
        self.space.set(None);
        self.files.set(Vec::new());
    }
}
