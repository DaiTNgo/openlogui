//! Where the Terminal is (Device, prompt), its lines, its commands and their reload.

use crate::commands::model::Loaded;
use log_core::device::Device;
use crate::kit::*;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::collections::HashMap;
use std::time::Duration;
use super::PREFIX;

/// How long after a command ends its lines are counted (a Live space's
/// lines come a little after what caused them).
pub(super) const SETTLE: Duration = Duration::from_millis(600);
/// How often the `commands.toml` files are looked at again.
pub(super) const RELOAD: Duration = Duration::from_secs(2);

// ----- where the Terminal is (what needs the window: `actions.rs`) ---------------------

/// What the Terminal says where it cannot run anything.
pub const NO_DEVICE: &str = "This Log Space has no Device to run commands on";

/// `name` when the Terminal can run on it: a Device of a Connection Type
/// that runs commands (SSH, ADB; [`Kind::runs_commands`]), not this Mac.
/// Serial, Telnet and Browser run none, so a Live Log Space that follows one
/// has no Terminal. A name that is no saved Device (deleted since) keeps its Terminal.
///
/// [`Kind::runs_commands`]: log_core::device::Kind::runs_commands
pub fn shell_device(name: &str, devices: &[Device]) -> Option<String> {
    if name == crate::kit::os_words::LOCAL_DEVICE {
        return None;
    }
    devices.iter().find(|d| d.name == name).is_none_or(|d| d.kind.runs_commands()).then(|| name.to_string())
}

/// The Command Palette's commands that need the Terminal: its own
/// (`terminal.…`, each Terminal Command) and "Move Terminal to…".
pub fn needs_terminal(id: &str) -> bool {
    id.starts_with("terminal.") || id.starts_with("bottom_view.terminal_")
}

/// A Terminal Command: one of the `commands.toml` entries `register` puts in
/// the Command Palette's registry, at runtime, as `terminal./<name>`. Each
/// runs a shell command on the Device (in the Terminal, or in its Commands
/// tab), so MCP's `run_command` never runs one. The Terminal's own commands
/// (`terminal.toggle`, "Move Terminal to…") run nothing on the Device and
/// are not Terminal Commands.
pub fn is_terminal_command(id: &str) -> bool {
    id.starts_with(PREFIX)
}

/// The Device's name as the prompt says it: cut in the middle past 24 characters.
pub fn prompt_name(name: &str) -> String {
    cut_middle(name, 24)
}

/// `s` as it is, or cut in the middle with `…` so that it holds `max` characters.
fn cut_middle(s: &str, max: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max {
        return s.to_string();
    }
    let head = (max - 1) / 2;
    let tail = max - 1 - head;
    let mut out: String = chars[..head].iter().collect();
    out.push('…');
    out.extend(&chars[chars.len() - tail..]);
    out
}

/// What is typed for a command running, as it is sent: a `!` the Terminal's
/// habit puts first is dropped (`!ls` to a shell the command opened is
/// `ls`); `!!` sends one `!`.
pub(crate) fn as_input(typed: &str) -> String {
    typed.strip_prefix('!').unwrap_or(typed).to_string()
}

/// A folder as the prompt says it: the home folder as `~`, cut in the
/// middle past 32 characters.
pub fn prompt_dir(dir: &str, home: &str) -> String {
    let short = if !home.is_empty() && home != "/" && dir == home {
        "~".to_string()
    } else if !home.is_empty() && home != "/" && dir.starts_with(&format!("{home}/")) {
        format!("~{}", &dir[home.len()..])
    } else {
        dir.to_string()
    };
    cut_middle(&short, 32)
}

// ----- the state ---------------------------------------------------------------

/// A line of the console.
#[derive(Clone, PartialEq, Debug)]
pub struct Line {
    pub kind: Kind,
    pub text: String,
    /// A command's result line: the part of `text` saying "12 new lines in
    /// api-prod" (when more than 0), and the lines it means.
    pub link: Option<(std::ops::Range<usize>, Caused)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// What was typed.
    You,
    Out,
    Err,
    /// The app's own words (`runs …`, `▸ Opened …`).
    Note,
    /// How many lines a command caused.
    Caused,
}

/// The lines a command caused in the Live Log Space `id` (file `part`
/// alone, or merged; `space` is the key of that view): each one's file and
/// place among every line it held, so they are found while rows move.
#[derive(Clone, PartialEq, Debug)]
pub struct Caused {
    pub space: u64,
    pub id: u64,
    pub part: Option<usize>,
    pub lines: Vec<(usize, i64)>,
    pub what: String,
}

impl Caused {
    /// The rows of those still held, sorted.
    pub fn rows(&self) -> Vec<usize> {
        crate::live::rows_held(self.id, self.part, &self.lines)
    }
}

/// The Terminal's signals: one field of `Ws`.
#[derive(Clone, Copy)]
pub struct Term {
    pub(in crate::terminal) open: Signal<bool>,
    /// What is typed.
    pub(in crate::terminal) q: Signal<String>,
    /// The picked row of the `/` list.
    pub(in crate::terminal) sel: Signal<usize>,
    pub(in crate::terminal) lines: Signal<Vec<Line>>,
    pub(in crate::terminal) loaded: Signal<Loaded>,
    pub(in crate::terminal) caused: Signal<Option<Caused>>,
    /// Lines typed before (oldest first), and where ↑ is among them: in
    /// memory for this run of the app only, never written to a file.
    pub(in crate::terminal) history: Signal<Vec<String>>,
    pub(in crate::terminal) hist_at: Signal<Option<usize>>,
    /// A command is running: what is typed waits.
    pub(in crate::terminal) busy: Signal<bool>,
    /// The command running is a `!` line in the Terminal's own shell, the
    /// program it starts named so ("docker"): Enter sends what is typed to
    /// it as its input ([`term_shell::input`]), and the prompt names it.
    pub(in crate::terminal) feeding: Signal<Option<String>>,
    pub(in crate::terminal) focused: Signal<bool>,
    /// The console's text selected now (empty: none).
    pub(in crate::terminal) selected: Signal<String>,
    pub(in crate::terminal) field: ElementRef,
    pub(in crate::terminal) scroller: ElementRef,
    /// The Devices of the Log Space shown that have a Shell (see [`device_name`]).
    pub(super) shell: Memo<Vec<String>>,
    /// The Device the user chose when the Terminal asked, kept until a row of
    /// another Device is selected or another Log Space shows.
    pub(super) chosen: Signal<Option<String>>,
    /// A line waiting for "Run on which Device?" to be answered.
    pub(in crate::terminal) which: Signal<Option<String>>,
    /// A line waiting for "Run /restart on prod-2?" to be answered.
    pub(in crate::terminal) confirm: Signal<Option<String>>,
    /// The question's Run: it takes the keyboard focus while it is asked.
    pub(super) ask_run: ElementRef,
    /// The question's Run has the keyboard focus: only then do Enter and
    /// Esc answer it.
    pub(super) ask_focused: Signal<bool>,
    /// The field had the focus when the question came: it gets it back after.
    pub(super) ask_back: Signal<bool>,
    /// Which runs are still wanted: Stop moves it on, and every run started
    /// before it is no longer live (its step ends on the Device).
    pub(super) run_gen: Signal<u64>,
    /// The folder and home of each own shell (`term_shell`), by Log Space id
    /// and Device name, for the prompt: in memory only, never in a file.
    pub(in crate::terminal) cwd: Signal<HashMap<(u64, String), (String, String)>>,
    /// The names a Tab on a `!` line offered (more than one), and where the
    /// word they complete starts in the line.
    pub(in crate::terminal) comp: Signal<Option<(usize, Vec<String>)>>,
    /// Moved on by each Tab: an answer for an older one is dropped.
    pub(super) comp_gen: Signal<u64>,
}

impl Term {
    /// The Terminal's own shells of Log Space `id` ended: the folders its prompt showed are forgotten.
    pub fn forget_shells(self, id: u64) {
        self.cwd.update(|m| m.retain(|(space, _), _| *space != id));
    }

    pub fn loaded(self) -> ReadSignal<Loaded> {
        self.loaded.read_only()
    }
}

impl Term {
    /// Made once with the window's state; `shell` is the Devices of the Log Space shown that have a Shell ([`super::shell_devices`]).
    pub fn new(shell: Memo<Vec<String>>) -> Self {
        Term {
            shell,
            chosen: signal(None),
            which: signal(None),
            open: signal(false),
            q: signal(String::new()),
            sel: signal(0),
            lines: signal(Vec::new()),
            loaded: signal(Loaded::default()),
            caused: signal(None),
            history: signal(Vec::new()),
            hist_at: signal(None),
            busy: signal(false),
            feeding: signal(None),
            focused: signal(false),
            selected: signal(String::new()),
            field: element_ref(),
            scroller: element_ref(),
            confirm: signal(None),
            ask_run: element_ref(),
            ask_focused: signal(false),
            ask_back: signal(false),
            run_gen: signal(0),
            cwd: signal(HashMap::new()),
            comp: signal(None),
            comp_gen: signal(0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{in_order};
    use super::*;

    #[test]
    fn input_drops_the_habits_bang() {
        assert_eq!(as_input("!ls -la"), "ls -la");
        assert_eq!(as_input("!!x"), "!x");
        assert_eq!(as_input("yes"), "yes");
        assert_eq!(as_input(""), "");
    }

    #[test]
    fn matches_letters_in_order() {
        assert!(in_order("chk", "checkout"));
        assert!(!in_order("kc", "checkout"));
    }

    #[test]
    fn a_long_device_name_is_cut_in_the_middle() {
        assert_eq!(prompt_name("prod-2"), "prod-2");
        assert_eq!(prompt_name("a".repeat(24).as_str()), "a".repeat(24));
        let cut = prompt_name("payments-eu-west-1-primary-replica-07");
        assert_eq!(cut.chars().count(), 24);
        assert_eq!(cut, "payments-eu…y-replica-07");
        assert!(needs_terminal("terminal.toggle") && needs_terminal("terminal./smoke") && needs_terminal("bottom_view.terminal_split"));
        assert!(!needs_terminal("bottom_view.inspector_split") && !needs_terminal("inspector.toggle"));
        assert!(is_terminal_command("terminal./smoke") && is_terminal_command("terminal./tail-errors"));
        assert!(!is_terminal_command("terminal.toggle") && !is_terminal_command("bottom_view.terminal_split") && !is_terminal_command("commands.new"));
    }

    /// The Terminal is only on a Live Log Space that follows a Device with a Shell.
    #[test]
    fn only_a_device_with_a_shell_has_a_terminal() {
        use log_core::device::Kind;
        let devices: Vec<Device> = [("prod-2", Kind::Ssh), ("tv-box", Kind::Adb), ("board-01", Kind::Serial), ("router-old", Kind::Telnet), ("chrome-dev", Kind::Browser)].iter().map(|(n, k)| Device::new(n, *k)).collect();
        assert_eq!(shell_device("prod-2", &devices).as_deref(), Some("prod-2"));
        assert_eq!(shell_device("tv-box", &devices).as_deref(), Some("tv-box"));
        for n in ["board-01", "router-old", "chrome-dev"] {
            assert_eq!(shell_device(n, &devices), None, "{n}");
        }
        // This Mac has none either.
        assert_eq!(shell_device(crate::kit::os_words::LOCAL_DEVICE, &devices), None);
    }
}
