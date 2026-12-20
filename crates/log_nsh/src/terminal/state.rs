//! Where the Terminal is (Device, prompt), its lines, its commands and their reload.

use crate::commands::model::{Loaded, TermCmd, builtins, load, project_file, set_files, stamp, user_file};
use log_core::device::Device;
use crate::kit::*;
use crate::ws::{SharedSpace, Ws};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;
use super::{PREFIX, register};

/// How long after a command ends its lines are counted (a Live space's
/// lines come a little after what caused them).
pub(super) const SETTLE: Duration = Duration::from_millis(600);
/// How often the `commands.toml` files are looked at again.
pub(super) const RELOAD: Duration = Duration::from_secs(2);

// ----- where the Terminal is -----------------------------------------------------

/// What the Terminal says where it cannot run anything.
pub const NO_DEVICE: &str = "This Log Space has no Device to run commands on";

/// The name of the Device `!` runs on, in the Log Space shown: a Live Log
/// Space follows files on several Devices (and on this Mac), so it is
///
/// - with one Device that has a Shell: that one, without asking (files of
///   this Mac do not count);
/// - with several: the Device of the selected row; with no row selected, or
///   one of a file of this Mac, the one chosen when the Terminal asked
///   ([`which_row`]), until a row of another Device is selected;
/// - none (`None`) when a space has no Device with a Shell, or while it has
///   several and none is chosen yet (the Terminal asks when a command runs).
///
/// The Devices come from a memo: a Live batch sets `file` and the Live info,
/// but the Devices stay the same, so what reads them is not made again. The
/// selected row is read only when there are several.
pub fn device_name(w: Ws) -> Option<String> {
    match pick(w) {
        log_core::live::sources::TermPick::Run(d) => Some(d),
        _ => None,
    }
}

/// What the Terminal does about the Device now (see [`device_name`]).
pub(super) fn pick(w: Ws) -> log_core::live::sources::TermPick {
    let shell = w.term.shell.get();
    let selected = if shell.len() > 1 { selected_device(w) } else { None };
    log_core::live::sources::terminal_pick(&shell, selected.as_deref(), w.term.chosen.get().as_deref())
}

/// The Device of the file the selected row is from (None: no row is
/// selected, or the Log Space shown is not a Live one). A file of this Mac
/// gives its own name, which no Terminal Device is.
pub(super) fn selected_device(w: Ws) -> Option<String> {
    let row = w.selected.get()?;
    let sp = w.file.get_untracked()?;
    crate::live::device_of_row(sp.id, row, sp.part)
}

/// The Devices the Terminal can run on in the Log Space shown, once each, in
/// order: those its files are on that have a Shell, from the shown space,
/// the Live info and the saved Devices. A space of files of this Mac only has none.
fn shell_devices(file: Signal<Option<SharedSpace>>, info: Signal<HashMap<u64, crate::live::Info>>, devices: Signal<Vec<Device>>) -> Vec<String> {
    let Some(id) = file.with(|f| f.as_ref().map(|f| f.id)) else { return Vec::new() };
    let names: Vec<String> = info.with(|m| m.get(&id).map(|i| i.files.iter().map(|f| f.device.clone()).collect()).unwrap_or_default());
    devices.with(|l| log_core::live::sources::distinct(&names).into_iter().filter_map(|n| shell_device(&n, l)).collect())
}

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

/// The Terminal is there (its tab, ⌃`, its commands in the Command Palette)
/// only on a Live Log Space that follows a Device with a Shell (SSH or ADB):
/// one that follows files of this Mac only has none ([`NO_DEVICE`] says so).
pub fn has_terminal(w: Ws) -> bool {
    w.term.shell.with(|v| !v.is_empty())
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

/// The connection to the Device is lost: its Live files are reconnecting, or its tab lost it.
pub(super) fn offline(w: Ws, name: &str) -> bool {
    w.dev.rt_of(name).conn == crate::devices::Conn::Lost || crate::live::shown(w).is_some_and(|(_, _, i)| i.files.iter().any(|f| f.device == name && f.lost.is_some()))
}

/// "prod-2 ›", and whether the connection is lost (the prompt is faint then,
/// and the hint on the right says "prod-2 is offline"). The prompt's text never
/// changes with the connection, so the field and what is typed in it hold still.
pub(super) fn prompt_text(w: Ws) -> (String, bool) {
    // While a `!` line runs, what is typed goes to it: the prompt names it.
    if let Some(p) = w.term.feeding.get() {
        return (format!("{p} ›"), false);
    }
    match device_name(w) {
        Some(n) => {
            let off = offline(w, &n);
            // Offline too: the text stays, so the field does not move.
            match shell_dir(w, &n) {
                Some((dir, home)) => (format!("{} {} ›", prompt_name(&n), prompt_dir(&dir, &home)), off),
                None => (format!("{} ›", prompt_name(&n)), off),
            }
        }
        None => ("›".to_string(), false),
    }
}

/// What is typed for a command running, as it is sent: a `!` the Terminal's
/// habit puts first is dropped (`!ls` to a shell the command opened is
/// `ls`); `!!` sends one `!`.
pub(crate) fn as_input(typed: &str) -> String {
    typed.strip_prefix('!').unwrap_or(typed).to_string()
}

/// The folder and home of the Terminal's own shell on `device`, in the Log
/// Space shown (`term_shell`), once a `!` line ran there.
fn shell_dir(w: Ws, device: &str) -> Option<(String, String)> {
    let space = w.file.with(|f| f.as_ref().map(|f| f.id))?;
    w.term.cwd.with(|m| m.get(&(space, device.to_string())).cloned())
}

/// The full folder of the shell the prompt names, for its tooltip.
pub(super) fn prompt_tip(w: Ws) -> Option<String> {
    let n = device_name(w)?;
    shell_dir(w, &n).map(|(dir, _)| dir)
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
    pub open: Signal<bool>,
    /// What is typed.
    pub q: Signal<String>,
    /// The picked row of the `/` list.
    pub sel: Signal<usize>,
    pub lines: Signal<Vec<Line>>,
    pub loaded: Signal<Loaded>,
    pub caused: Signal<Option<Caused>>,
    /// Lines typed before (oldest first), and where ↑ is among them: in
    /// memory for this run of the app only, never written to a file.
    pub history: Signal<Vec<String>>,
    pub hist_at: Signal<Option<usize>>,
    /// A command is running: what is typed waits.
    pub busy: Signal<bool>,
    /// The command running is a `!` line in the Terminal's own shell, the
    /// program it starts named so ("docker"): Enter sends what is typed to
    /// it as its input ([`term_shell::input`]), and the prompt names it.
    pub feeding: Signal<Option<String>>,
    pub focused: Signal<bool>,
    /// The console's text selected now (empty: none).
    pub selected: Signal<String>,
    pub field: ElementRef,
    pub scroller: ElementRef,
    /// The Devices of the Log Space shown that have a Shell (see [`device_name`]).
    pub(super) shell: Memo<Vec<String>>,
    /// The Device the user chose when the Terminal asked, kept until a row of
    /// another Device is selected or another Log Space shows.
    pub(super) chosen: Signal<Option<String>>,
    /// A line waiting for "Run on which Device?" to be answered.
    pub which: Signal<Option<String>>,
    /// A line waiting for "Run /restart on prod-2?" to be answered.
    pub confirm: Signal<Option<String>>,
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
    pub cwd: Signal<HashMap<(u64, String), (String, String)>>,
    /// The names a Tab on a `!` line offered (more than one), and where the
    /// word they complete starts in the line.
    pub comp: Signal<Option<(usize, Vec<String>)>>,
    /// Moved on by each Tab: an answer for an older one is dropped.
    pub(super) comp_gen: Signal<u64>,
}

impl Term {
    /// Made once with the window's state, from its shown space and its Live info.
    pub fn new(file: Signal<Option<SharedSpace>>, info: Signal<HashMap<u64, crate::live::Info>>, devices: Signal<Vec<Device>>) -> Self {
        Term {
            shell: computed(move || shell_devices(file, info, devices)),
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

/// Every command: the built-ins, then the project's and the user's.
pub fn all(w: Ws) -> Vec<TermCmd> {
    let mut v = builtins();
    v.extend(w.term.loaded.with(|l| l.cmds.clone()));
    v
}

/// The project's `commands.toml` for the shown Log Space: the one of its first
/// file's folder. A Live Log Space's files are on its Device, so it takes the
/// project of the first Log Space open from this Mac, else of the folder the
/// app was started in. With it, this Project's folder: where `.logviewer/`
/// is, else the folder looked from.
fn project_of(w: Ws) -> (Option<PathBuf>, Option<PathBuf>) {
    fn local_dir(s: &SharedSpace) -> Option<PathBuf> {
        let d = s.space.files.first()?.path.parent()?.to_path_buf();
        (d.is_absolute() && d.is_dir()).then_some(d)
    }
    let shown = w.file.with(|f| f.as_ref().map(|f| (f.id, local_dir(f))));
    let dir = match &shown {
        Some((_, Some(d))) => Some(d.clone()),
        _ => w.loaded().iter().filter(|s| shown.as_ref().map(|x| x.0) != Some(s.id)).find_map(local_dir).or_else(|| std::env::current_dir().ok()),
    };
    let Some(dir) = dir else { return (None, None) };
    let file = project_file(&dir);
    let root = file.as_ref().and_then(|f| f.parent()?.parent().map(Path::to_path_buf)).unwrap_or(dir);
    (Some(root), file)
}

/// This Project's name: its folder's.
pub fn project_name(w: Ws) -> String {
    w.term.loaded.with(|l| l.root.as_ref().and_then(|r| r.file_name()).map(|n| n.to_string_lossy().to_string())).unwrap_or_else(|| "this Project".to_string())
}

/// Reads the files again when they changed (or the shown space's project did);
/// the shortcuts are bound again.
pub fn reload(w: Ws) {
    refresh(w, false);
}

/// Reads the files again now (after the app wrote one).
pub fn reload_now(w: Ws) {
    refresh(w, true);
}

/// Reads the files (`force`: even when none changed) and writes `loaded` only
/// when what was read differs, so a read that finds the same does not wake
/// every reader. The shortcuts are bound again only when a name or a key moved:
/// a keystroke in a Script changes neither.
fn refresh(w: Ws, force: bool) {
    let (root, project) = project_of(w);
    if !force {
        let user = user_file();
        let mut stamps = vec![project.as_deref().and_then(stamp), stamp(&user)];
        stamps.extend(set_files().iter().map(|f| stamp(f)));
        let fresh = w.term.loaded.with(|l| l.project == project && l.root == root && l.user == user && l.stamp == stamps);
        if fresh && w.term.loaded.with(|l| !l.stamp.is_empty()) {
            return;
        }
    }
    let now = load(root, project);
    fn keys(l: &Loaded) -> Vec<(&str, &str)> {
        l.cmds.iter().map(|c| (c.name.as_str(), c.key.as_str())).collect()
    }
    let (same, same_keys) = w.term.loaded.with_untracked(|old| (*old == now, !old.stamp.is_empty() && keys(old) == keys(&now)));
    if same {
        return;
    }
    w.term.loaded.set(now);
    if !same_keys {
        register(w);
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
