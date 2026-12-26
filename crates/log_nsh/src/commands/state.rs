//! The Commands area's memory: the dock's and the tab's signals.

use nsh_core::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use crate::commands::load_pins;
use super::run::Run;

use super::model::{CmdSet, Loaded, TermCmd, args_for};
use super::store::CmdText;

/// The open New Command dialog (its Script and Name, as typed, are in [`Cmds`]).
#[derive(Clone, PartialEq, Debug)]
pub struct NewForm {
    /// The Name was typed in: it no longer follows the Script.
    pub named: bool,
    /// The Set it goes in, by file.
    pub set: PathBuf,
}

/// The open Set dialog, as it opened (what is typed and ticked is in [`Cmds`]).
#[derive(Clone, PartialEq, Debug)]
pub enum SetForm {
    /// New Set, and the command that moves into it once it is made.
    New { then_move: Option<TermCmd> },
    /// Edit Set, of this one.
    Edit(CmdSet),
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
/// fields as typed. The file is the truth: only while `waits` (typed a moment ago)
/// or `bad` (it could not be written) does this hold text that is in no file.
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
    /// Typed since the file was written: written soon ([`write_waiting`](super::write_waiting)).
    pub waits: bool,
    /// Why the file could not be written.
    pub bad: String,
    /// Goes up when the fields are taken from the file again: the form is made anew.
    pub rev: u64,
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

impl Draft {
    /// The fields of `c`, as its file holds it.
    pub fn of(c: &TermCmd) -> Self {
        Draft {
            file: c.from.file().map(Path::to_path_buf),
            name: c.name.clone(),
            about: c.about.clone(),
            script: c.run.join("\n"),
            args: c.args.clone(),
            key: c.key.clone(),
            types: c.types.clone(),
            ask: c.ask,
            ..Draft::default()
        }
    }

    /// The command as typed.
    pub fn text(&self) -> CmdText {
        CmdText {
            name: self.name.clone(),
            args: args_for(&self.script, &self.args),
            about: self.about.clone(),
            run: self.script.lines().map(str::to_string).collect(),
            key: self.key.clone(),
            types: self.types.clone(),
            ask: self.ask,
        }
    }

    /// Whether the fields say what `x` says (a blank line of a script is in no file).
    pub fn same_text(&self, x: &Draft) -> bool {
        let steps = |d: &Draft| d.script.lines().filter(|l| !l.trim().is_empty()).map(str::to_string).collect::<Vec<_>>();
        steps(self) == steps(x) && self.about == x.about && self.args == x.args && self.key == x.key && self.types == x.types && self.ask == x.ask
    }

    /// Takes the fields of `x`; what belongs to the tab stays.
    pub fn take_text(&mut self, x: Draft) {
        *self = Draft {
            rev: self.rev + 1,
            view: self.view,
            dev: self.dev.take(),
            picking: self.picking.take(),
            asking: self.asking.take(),
            confirm: self.confirm.take(),
            last_args: std::mem::take(&mut self.last_args),
            last_spec: std::mem::take(&mut self.last_spec),
            opened: std::mem::take(&mut self.opened),
            ..x
        };
    }
}

/// The row "Save as command" opened under a line of the Terminal.
#[derive(Clone, PartialEq, Debug)]
pub struct Saving {
    /// The line's number, which stays while older lines go.
    pub line: u64,
    /// The command it was saved as: its Set file and name. `None`: it is being named.
    pub saved: Option<(PathBuf, String)>,
}

/// The Commands dock's state, one field of `Ws`.
#[derive(Clone, Copy)]
pub struct Cmds {
    pub(in crate::commands) q: Signal<String>,
    /// The Sets folded in the dock, by file (`None`: Built in); kept while the app runs.
    pub(in crate::commands) folded: Signal<BTreeSet<Option<PathBuf>>>,
    /// The New Command dialog, and its Script and Name as typed.
    pub(in crate::commands) new_form: Signal<Option<NewForm>>,
    pub(in crate::commands) new_script: Signal<String>,
    pub(in crate::commands) new_name: Signal<String>,
    /// The Device Variables dialog, and the Device it is on.
    pub(in crate::commands) vars_of: Signal<Option<String>>,
    /// The New Set / Edit Set dialog, and what it holds: the new Set's name, "Only these", the
    /// Devices ticked, the Projects ticked, why it was refused.
    pub(in crate::commands) set_form: Signal<Option<SetForm>>,
    pub(in crate::commands) set_name: Signal<String>,
    pub(in crate::commands) set_only: Signal<bool>,
    pub(in crate::commands) set_devs: Signal<Vec<String>>,
    pub(in crate::commands) set_projects: Signal<Vec<PathBuf>>,
    pub(in crate::commands) set_bad: Signal<Option<String>>,
    /// The commands pinned above the Terminal's prompt, by name.
    pub(in crate::commands) pins: Signal<Vec<String>>,
    /// The Commands tabs, by the name in their page.
    pub(in crate::commands) drafts: Signal<BTreeMap<String, Draft>>,
    /// Goes up at each key typed in a form, so that only the last one's timer writes.
    pub(in crate::commands) keys: Signal<u64>,
    /// The Terminal line whose row "Save as command" is open, the name typed there and why it was refused.
    pub(in crate::commands) saving: Signal<Option<Saving>>,
    pub(in crate::commands) saving_name: Signal<String>,
    pub(in crate::commands) saving_bad: Signal<Option<String>>,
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
    /// The page's window the Rename or Set dialog was asked for in (`Ws::windows`); None: the main one.
    pub(in crate::commands) asked_in: Signal<Option<u32>>,
    pub(in crate::commands) rename_text: Signal<String>,
    pub(in crate::commands) rename_bad: Signal<Option<String>>,
}

impl Cmds {
    /// The row "Save as command" opened, naming its line or saying what it was saved as. The saved one
    /// goes with its command (Undo, Delete, Rename).
    pub fn saving(self) -> Option<Saving> {
        self.saving.get().filter(|s| s.saved.as_ref().is_none_or(|(f, n)| self.loaded.with(|l| l.command_at(Some(f.as_path()), n).is_some())))
    }

    /// The name typed in that row, and why it was refused.
    pub fn saving_name(self) -> Signal<String> {
        self.saving_name
    }

    pub fn saving_bad(self) -> Signal<Option<String>> {
        self.saving_bad
    }

    /// Closes that row: nothing is written.
    pub fn close_saving(self) {
        self.saving.set(None);
        self.saving_bad.set(None);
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
            folded: signal(BTreeSet::new()),
            new_form: signal(None),
            new_script: signal(String::new()),
            new_name: signal(String::new()),
            vars_of: signal(None),
            set_form: signal(None),
            set_name: signal(String::new()),
            set_only: signal(false),
            set_devs: signal(Vec::new()),
            set_projects: signal(Vec::new()),
            set_bad: signal(None),
            pins: signal(load_pins()),
            drafts: signal(BTreeMap::new()),
            keys: signal(0),
            saving: signal(None),
            saving_name: signal(String::new()),
            saving_bad: signal(None),
            runs: signal(BTreeMap::new()),
            loaded: signal(Loaded::default()),
            pressed_on: signal(None),
            renaming: signal(None),
            asked_in: signal(None),
            rename_text: signal(String::new()),
            rename_bad: signal(None),
        }
    }
}
