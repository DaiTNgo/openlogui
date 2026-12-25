//! Command — Command.
//! Belongs here: the Command contract every feature's `cmds.rs` builds: [`Command`], where it runs ([`Here`]), what it runs on ([`ctx`]), what it takes ([`args`]) and what it needs over MCP ([`Level`]). A low folder of shared vocabulary above `ws/` and below the features: it imports no feature (ADR 0048 R13).
//! Not here: the ⌘K card, its ranking and what a View offers now (`palette::here`) → `palette/`; the MCP gate that checks a [`Level`] → `mcp/`; a Command's logic → the feature's `cmds.rs`.
//!
//! [`Here`] says where a Command can run; `palette::here` makes it from the window and `Here::allows` checks one Command against it.

pub(crate) mod args;
pub(crate) mod ctx;

use crate::ws::*;
use self::args::Arg;
use self::ctx::Ctx;
use log_core::keymap;
use nsh_core::prelude::*;
use serde_json::Value;
use std::rc::Rc;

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
    /// Why it has nothing to do now, if so: the Command Palette stays open and says it there (ADR-0054).
    pub refuses: Option<fn(Ws) -> Option<Refusal>>,
    /// What it takes instead of asking (MCP's `run_command`; `list_commands`
    /// shows them as a JSON schema, `cmd_args::schema`).
    pub args: &'static [Arg],
    /// Run from a Shortcut, it asks: opens a dialog, a picker or a field
    /// to type in. Such a Command must take `args` (a test sees to it).
    pub asks: bool,
    /// What it needs turned on to run over MCP (Settings › Agents).
    pub needs: Level,
    /// Listed in the Command Palette (false: only for agents: it means
    /// nothing without `args`, it only reads, or it acts on what the user
    /// does by hand elsewhere: a menu, a drag, a key in a field).
    pub palette: bool,
    /// The argument that names the Device it acts on (`device`), when it
    /// acts on one: the MCP layer gives its value to `mcp::gate` with
    /// `needs` (Allow devices, and that Device's "Agents may use this
    /// Device" box).
    pub device_arg: Option<&'static str>,
    pub scope: Scope,
    pub run: Run,
}

/// Why a Command has nothing to do now, and the next step when there is one.
pub struct Refusal {
    pub why: String,
    /// The label of its button, and what that runs.
    pub next: Option<(&'static str, fn(Ws))>,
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
            refuses: None,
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
#[cfg(any(test, feature = "testing"))]
pub fn asking_without_args(cmds: &[Command]) -> Vec<String> {
    cmds.iter().filter(|c| c.asks && c.args.is_empty()).map(|c| c.id.to_string()).collect()
}

/// What a call over MCP needs turned on (Settings › Agents); the gate that checks it is `mcp::gate`.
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

/// The id prefix of a Log Terminal's own Commands (a Terminal Log Space's).
pub const LOG_TERMINAL_PREFIX: &str = "log_terminal.";

/// Whether Command `id` is one of a Terminal Log Space's own Commands.
pub fn is_log_terminal_command(id: &str) -> bool {
    id.starts_with(LOG_TERMINAL_PREFIX)
}

/// Whether Command `id` is one of the Terminal's own (needs a Live Log Space that follows a Device).
pub fn needs_terminal(id: &str) -> bool {
    id.starts_with("terminal.") || id.starts_with("bottom_view.terminal_")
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
        if !self.log_terminal && is_log_terminal_command(&c.id) {
            return Err("only in a Terminal Log Space");
        }
        if !self.term && needs_terminal(&c.id) {
            return Err("needs a Terminal (a Live Log Space that follows a Device)");
        }
        Ok(())
    }
}
