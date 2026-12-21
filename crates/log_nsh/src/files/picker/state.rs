//! The picker's memory: Since, the Picker's own signals and the Options.

use log_core::device::SignIn;
use crate::kit::*;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::path::PathBuf;
use super::*;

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

/// The Open picker (⌘O): open, what is typed, the files ticked, where they go
/// (None: a new Static Log Space), its field, the Name fields and its choices.
#[derive(Clone, Copy)]
pub struct Picker {
    pub open: Signal<bool>,
    pub q: Signal<String>,
    pub ticked: Signal<Vec<PathBuf>>,
    pub into: Signal<Option<u64>>,
    pub field: ElementRef,
    /// The Name fields (a new Log Space's, each file's).
    pub names: PkNames,
    /// Open or Follow, from when, Options shown, ….
    pub opt: PkOpts,
    /// Recently used: what the Open picker lists first (written by `files::picker::actions`).
    pub(in crate::files) recent: Signal<Vec<crate::files::paths::Recent>>,
    /// The Open menu of the Log Spaces head shows.
    pub(in crate::files) open_menu: Signal<bool>,
}

impl Picker {
    pub fn recent(self) -> ReadSignal<Vec<crate::files::paths::Recent>> {
        self.recent.read_only()
    }

    pub fn open_menu(self) -> ReadSignal<bool> {
        self.open_menu.read_only()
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
}

impl Picker {
    pub fn new() -> Self {
        Picker { open: signal(false), q: signal(String::new()), ticked: signal(Vec::new()), into: signal(None), field: element_ref(), names: PkNames::new(), opt: PkOpts::new(), recent: signal(crate::files::paths::load_recent()), open_menu: signal(false) }
    }
}

/// The picker's choices besides where the files go (`pk.into`, `live.pk.into`).
#[derive(Clone, Copy)]
pub struct PkOpts {
    /// Options (⌘.) shows.
    pub adv: Signal<bool>,
    /// Files of this Mac are followed as they grow (Live), not opened as they are.
    pub follow_local: Signal<bool>,
    /// Files of a Device are copied whole once (Static), not followed.
    pub copy: Signal<bool>,
    pub since: Signal<Since>,
    pub at: Signal<String>,
    /// Copy whole also copies the Rotated Files.
    pub rot: Signal<bool>,
    /// The choice of the sentence whose menu is open.
    pub pop: Signal<Option<&'static str>>,
    /// Quick Connect: how to sign in, and through which Jump Server.
    pub sign_in: Signal<SignIn>,
    pub jump: Signal<Option<String>>,
    /// Quick Connect… was picked: the list shows how to type a server and
    /// how to sign in to it, before anything is typed.
    pub quick: Signal<bool>,
    /// Archives opened in the list, with their files (None while reading off UI thread).
    pub zips: Signal<Vec<(PathBuf, Option<Result<Vec<(String, u64)>, String>>)>>,
    /// Files inside Archives ticked one by one: the Archive and the entry.
    pub entries: Signal<Vec<(PathBuf, String)>>,
    /// Every Device shows in the start list, not the first few.
    pub more_devs: Signal<bool>,
    /// The name typed for a new Live Log Space of a Device.
    pub live_name: Signal<Option<String>>,
    /// What was typed before each step into a folder, a Device or Quick
    /// Connect, newest last: Back goes to it (the start list when empty).
    pub back: Signal<Vec<String>>,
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
    pub space: Signal<Option<String>>,
    pub files: Signal<Vec<(PathBuf, String)>>,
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

    pub fn reset(self) {
        self.space.set(None);
        self.files.set(Vec::new());
    }
}
