//! The Command contract: [`Command`], where it runs ([`Scope`]), what it runs on ([`ctx`]), what it takes ([`args`]) and what it needs over MCP ([`Level`]).
//! [`Here`] and [`available`] say where one can run. Every feature's `cmds.rs` builds `Command`s from this (R5, R11); the palette and `mcp/` only adapt it.

pub mod args;
pub mod ctx;

use crate::ws::*;
use self::args::Arg;
use self::ctx::Ctx;
use log_core::keymap;
use nsh_core::prelude::*;
use serde_json::Value;
use std::rc::Rc;

/// What a call over MCP needs turned on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash)]
pub enum Level {
    /// MCP Server on: read only (`get_state`, `read_rows`…).
    Read,
    /// Allow control: open and close Agent Tabs, run Commands.
    Control,
    /// Allow devices: connect a Device, Transfer, Terminal Commands, a Live
    /// Log Space on a Device; only on Devices marked for agents.
    Devices,
}

impl Level {
    /// As `list_commands` writes it in `needs`.
    pub fn word(self) -> &'static str {
        match self {
            Level::Read => "read",
            Level::Control => "control",
            Level::Devices => "devices",
        }
    }
}

/// What a Command does when it runs: on a [`Ctx`] (the window, the View it
/// acts on, its `args`), giving what it did (`Null`: nothing to say) or why
/// it could not.
pub type Run = Rc<dyn Fn(&Ctx) -> Result<Value, String>>;

/// What a Command acts on, so it is known where it can run (see [`Here::allows`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// The View of its [`Ctx`] (or what every View shares: a setting, a
    /// Log Space's Bookmarks, a dock of the window): runs on an Agent Tab
    /// in the background too.
    View,
    /// What only the View shown has (its panels, the Bottom View, a field,
    /// a picker, the tab bar's tab): runs only on the View shown.
    Window,
}

/// Something the palette runs. `group` and `title` make the row's name
/// ("Group: Title", the group fainter). It owns its names and its action, so a
/// command made at run time (a Terminal Command's) carries what it runs.
#[derive(Clone)]
pub struct Command {
    /// Never changes: Recently used and the Keymap page know it by this.
    pub id: SharedString,
    pub group: SharedString,
    pub title: SharedString,
    /// Its shortcut as nsh writes keystrokes (`mod+alt+b`, `ctrl+g`), or "".
    /// Ignored when `keymap` is set: the Keymap gives it.
    pub key: SharedString,
    /// The Keymap's command for it, when log_core's Keymap has one.
    pub keymap: Option<keymap::Command>,
    /// Works only on a Log Space's tab (hidden on Settings, a Device, a Log Format).
    pub log_only: bool,
    /// A command that switches something on and off: whether it is on now (the row says On or Off).
    pub on: Option<fn(Ws) -> bool>,
    /// What it takes instead of asking (MCP's `run_command`; `list_commands`
    /// shows them as a JSON schema, `cmd_args::schema`).
    pub args: &'static [Arg],
    /// Run from a Shortcut, it asks: opens a dialog, a picker or a field
    /// to type in. Such a Command must take `args` (a test sees to it).
    pub asks: bool,
    /// What it needs turned on to run over MCP (Settings › Agents).
    pub needs: Level,
    /// Listed in the Command Palette (false: only for agents, it means
    /// nothing without `args`).
    pub palette: bool,
    /// The argument that names the Device it acts on (`device`), when it
    /// acts on one: the MCP layer gives its value to `mcp::gate` with
    /// `needs` (Allow devices, and that Device's "Agents may use this
    /// Device" box).
    pub device_arg: Option<&'static str>,
    pub scope: Scope,
    pub run: Run,
}

/// Commands compare by id (the registry is a signal).
impl PartialEq for Command {
    fn eq(&self, o: &Self) -> bool {
        self.id == o.id
    }
}

/// `run` acts on the window: only on the View shown.
fn on_window(run: impl Fn(Ws) + 'static) -> Run {
    Rc::new(move |cx: &Ctx| -> Result<Value, String> {
        run(cx.window()?);
        Ok(Value::Null)
    })
}

impl Command {
    /// A Command with no shortcut, listed on every tab, not an on/off one,
    /// no `args`, needing Allow control over MCP: set the other fields with
    /// `Command { .., ..Command::view(..) }`.
    pub fn view(id: impl Into<SharedString>, group: impl Into<SharedString>, title: impl Into<SharedString>, run: impl Fn(&Ctx) -> Result<Value, String> + 'static) -> Self {
        Command {
            id: id.into(),
            group: group.into(),
            title: title.into(),
            key: SharedString::default(),
            keymap: None,
            log_only: false,
            on: None,
            args: &[],
            asks: false,
            needs: Level::Control,
            palette: true,
            device_arg: None,
            scope: Scope::View,
            run: Rc::new(run),
        }
    }

    /// A Command on the window ([`Scope::Window`]): only on the View shown.
    pub fn window(id: impl Into<SharedString>, group: impl Into<SharedString>, title: impl Into<SharedString>, run: impl Fn(Ws) + 'static) -> Self {
        Command { scope: Scope::Window, run: on_window(run), ..Command::view(id, group, title, |_| Ok(Value::Null)) }
    }

    /// A Command on what every View shares (a setting): runs whatever the
    /// View of its [`Ctx`].
    pub fn shared(id: impl Into<SharedString>, group: impl Into<SharedString>, title: impl Into<SharedString>, run: impl Fn(Ws) + 'static) -> Self {
        Command::view(id, group, title, move |cx: &Ctx| -> Result<Value, String> {
            run(cx.w);
            Ok(Value::Null)
        })
    }

    pub fn name(&self) -> String {
        format!("{}: {}", self.group, self.title)
    }

    /// Runs it on `cx`. The caller checked where (`available`) and, over
    /// MCP, the `args` (`cmd_args::check`).
    pub fn call(&self, cx: &Ctx) -> Result<Value, String> {
        (self.run)(cx)
    }
}

/// Every Command of `cmds` that asks but takes no `args` (an agent could not
/// run it without the dialog): their ids. Kept empty (task 4.8's test,
/// `tests/command_args.rs`, over the whole registry).
pub fn asking_without_args(cmds: &[Command]) -> Vec<String> {
    cmds.iter().filter(|c| c.asks && c.args.is_empty()).map(|c| c.id.to_string()).collect()
}

/// Commands the palette lists only on a Live Log Space's tab (a Static one has no Breaks).
const LIVE_ONLY: &[&str] = &["navigate.next_break", "navigate.prev_break"];

/// What a View offers a Command: see [`available`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Here {
    /// The View is the one the window shows (a Command on the window can run).
    pub shown: bool,
    /// A log tab (not Settings or another page).
    pub in_log: bool,
    /// A Live Log Space's tab.
    pub live: bool,
    /// The tab has a Terminal (a Live Log Space that follows a Device).
    pub term: bool,
    /// The tab is a Terminal Log Space (its Log Terminal's own Commands; never for an agent).
    pub log_terminal: bool,
}

impl Here {
    /// What View `view` offers: the View shown is a log tab while no page
    /// covers it; an Agent Tab in the background always is (tracked: the
    /// palette's list follows it).
    pub fn of(w: Ws, view: ViewId) -> Self {
        let shown = w.shown.get() == view;
        if shown {
            let in_log = w.page.with(|p| p.is_none());
            let live = in_log && crate::view::nav::shows_live(w);
            // The Terminal's commands only where there is a Terminal.
            let term = in_log && crate::terminal::has_terminal(w);
            let log_terminal = in_log && crate::live::terminal_panel::is_here(w);
            return Here { shown, in_log, live, term, log_terminal };
        }
        // The user's View while an Agent Tab shows: kept in its Log Space, nothing runs on it.
        let Some(v) = w.view(view).filter(|_| !view.is_user()) else { return Here::default() };
        let Some((id, part)) = v.file.with(|f| f.as_ref().map(|f| (f.id, f.part))) else { return Here { in_log: true, ..Here::default() } };
        let live = part.is_none() && crate::live::is_live(w, id);
        let term = crate::live::devices_of(w, id).iter().any(|d| w.dev.list.with(|l| crate::terminal::shell_device(d, l)).is_some());
        Here { shown, in_log: true, live, term, log_terminal: false }
    }

    /// Whether `c` can run here; `Err` says why not, in a few English words.
    pub fn allows(self, c: &Command) -> Result<(), &'static str> {
        if c.id == "command_palette.toggle" {
            return Err("opens the Command Palette itself");
        }
        if !self.shown && c.scope == Scope::Window {
            return Err(ctx::OFF_SCREEN);
        }
        if c.log_only && !self.in_log {
            return Err("only in a log tab");
        }
        if !self.live && LIVE_ONLY.contains(&c.id.as_str()) {
            return Err("only in a Live Log Space");
        }
        if !self.log_terminal && crate::live::terminal::is_log_terminal_command(&c.id) {
            return Err("only in a Terminal Log Space");
        }
        if !self.term && crate::terminal::needs_terminal(&c.id) {
            return Err("needs a Terminal (a Live Log Space that follows a Device)");
        }
        Ok(())
    }
}

/// Whether Command `c` can run on View `view` (the one shown, or an Agent
/// Tab's): the Command Palette lists only these on the View shown, and
/// MCP's `run_command` refuses the others with the reason.
pub fn available(w: Ws, view: ViewId, c: &Command) -> Result<(), &'static str> {
    Here::of(w, view).allows(c)
}
