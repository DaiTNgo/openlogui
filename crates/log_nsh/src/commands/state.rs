//! The Commands area's memory: the dock's and the tab's signals.

use nsh_core::prelude::*;
use std::collections::BTreeMap;
use std::path::PathBuf;
use crate::commands::load_pins;
use super::run::Run;

use super::model::{CmdSet, Loaded, TermCmd};

/// The open New Set or Edit Set dialog, as it opened (what is typed and ticked is in [`Cmds`]).
#[derive(Clone, PartialEq, Debug)]
pub struct SetForm {
    /// The Set edited (`None`: a new one).
    pub edit: Option<CmdSet>,
    /// The command that moves into the new Set once it is made.
    pub for_cmd: Option<String>,
}

/// The banner over the dock's list: what was just added, with Undo and OK.
#[derive(Clone, PartialEq, Debug)]
pub struct Banner {
    pub text: String,
    pub warn: String,
    pub undo: Vec<(PathBuf, Option<String>)>,
    pub undo_note: String,
    /// The Commands tab Undo closes (a new command's).
    pub close: Option<String>,
}

/// What a Commands tab shows: the form that edits the command, or what it
/// printed when it ran from here.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CmdView {
    #[default]
    Edit,
    Result,
}

/// What a Commands tab is editing: the command's file and saved name, and the
/// fields as typed.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Draft {
    pub file: Option<PathBuf>,
    pub name: String,
    pub about: String,
    pub script: String,
    pub args: String,
    pub key: String,
    /// The Connection Types it runs on (none ticked: every type).
    pub types: Vec<log_core::device::Kind>,
    /// "Ask before running" is ticked.
    pub ask: bool,
    /// Why the file could not be written.
    pub bad: String,
    pub view: CmdView,
    /// The Device it runs on from this tab, once chosen (for this run of the app).
    pub dev: Option<String>,
    /// "Run on" lists the Devices to choose from; `true`: the one chosen runs it.
    pub picking: Option<bool>,
    /// The values it takes are asked: what is typed so far.
    pub asking: Option<String>,
    /// "Run /name on <device>?" is asked: the values it runs with when the answer is Run.
    pub confirm: Option<String>,
    /// The values typed last: Run again uses them.
    pub last_args: String,
    /// What it took when `last_args` were typed (a `<package>` may since be asked, or not).
    pub last_spec: String,
    /// The Devices this tab connected to run it: let go when it closes.
    pub opened: Vec<String>,
}

/// The Commands dock's state, one field of `Ws`.
#[derive(Clone, Copy)]
pub struct Cmds {
    pub(in crate::commands) q: Signal<String>,
    pub(in crate::commands) banner: Signal<Option<Banner>>,
    /// The Set whose menu shows (by file).
    pub(in crate::commands) set_menu: Signal<Option<PathBuf>>,
    /// + Add Set: open, the new Set's name, the Devices ticked, the command that goes in it.
    pub(in crate::commands) add_open: Signal<bool>,
    pub(in crate::commands) add_name: Signal<String>,
    pub(in crate::commands) add_devs: Signal<Vec<String>>,
    pub(in crate::commands) add_for: Signal<Option<String>>,
    /// The New Command dialog: open, its Script and Name, whether the Name was typed in, its Set (by file).
    pub(in crate::commands) new_open: Signal<bool>,
    pub(in crate::commands) new_script: Signal<String>,
    pub(in crate::commands) new_name: Signal<String>,
    pub(in crate::commands) new_named: Signal<bool>,
    pub(in crate::commands) new_set: Signal<PathBuf>,
    /// The New Set / Edit Set dialog, and what it holds: the new Set's name, "Only these", the
    /// Devices ticked, the Projects ticked.
    pub(in crate::commands) set_form: Signal<Option<SetForm>>,
    pub(in crate::commands) set_name: Signal<String>,
    pub(in crate::commands) set_only: Signal<bool>,
    pub(in crate::commands) set_devs: Signal<Vec<String>>,
    pub(in crate::commands) set_projects: Signal<Vec<PathBuf>>,
    /// The commands pinned above the Terminal's prompt, by name.
    pub(in crate::commands) pins: Signal<Vec<String>>,
    /// The Commands tabs, by the name in their page.
    pub(in crate::commands) drafts: Signal<BTreeMap<String, Draft>>,
    /// The Terminal line being saved as a command: its place and the name typed.
    pub(in crate::commands) saving: Signal<Option<(usize, String)>>,
    /// What each Commands tab printed when it last ran, by the name in its page.
    pub(in crate::commands) runs: Signal<BTreeMap<String, Run>>,
    /// The Terminal Commands read from the files now (`loaded::refresh` writes it, the Terminal and the dock read it).
    pub(in crate::commands) loaded: Signal<Loaded>,
    /// The apps of the open Logcats, by Device name (made in `ws/`).
    pub(in crate::commands) apps: Memo<BTreeMap<String, Vec<String>>>,
    /// The Device tab shown at a dock row's first press (its edit opens the
    /// Commands tab, so the second press, the double click, cannot read it).
    pub(in crate::commands) pressed_on: Signal<Option<String>>,
    /// The command "Rename Command" is open for, the name typed there and why it was refused.
    pub(in crate::commands) renaming: Signal<Option<TermCmd>>,
    pub(in crate::commands) rename_text: Signal<String>,
    pub(in crate::commands) rename_bad: Signal<Option<String>>,
}

impl Cmds {
    /// Opens (`Some((line, name))`) or closes the "Save this line as a command" form of the Terminal.
    pub fn save_line(self, v: Option<(usize, String)>) {
        self.saving.set(v);
    }

    pub fn saving(self) -> ReadSignal<Option<(usize, String)>> {
        self.saving.read_only()
    }

    pub fn loaded(self) -> ReadSignal<Loaded> {
        self.loaded.read_only()
    }
}

impl Cmds {
    pub fn new(apps: Memo<BTreeMap<String, Vec<String>>>) -> Self {
        Cmds {
            apps,
            q: signal(String::new()),
            banner: signal(None),
            set_menu: signal(None),
            add_open: signal(false),
            add_name: signal(String::new()),
            add_devs: signal(Vec::new()),
            add_for: signal(None),
            new_open: signal(false),
            new_script: signal(String::new()),
            new_name: signal(String::new()),
            new_named: signal(false),
            new_set: signal(PathBuf::new()),
            set_form: signal(None),
            set_name: signal(String::new()),
            set_only: signal(false),
            set_devs: signal(Vec::new()),
            set_projects: signal(Vec::new()),
            pins: signal(load_pins()),
            drafts: signal(BTreeMap::new()),
            saving: signal(None),
            runs: signal(BTreeMap::new()),
            loaded: signal(Loaded::default()),
            pressed_on: signal(None),
            renaming: signal(None),
            rename_text: signal(String::new()),
            rename_bad: signal(None),
        }
    }
}
