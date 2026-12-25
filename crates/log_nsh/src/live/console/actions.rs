//! Running a line: asks, steps, the shell, what a command caused, built-ins.

use crate::spaces::{SharedSpace};
use crate::commands::android::package_of;
use crate::commands::engine::{Step, arg_names, needs_value, run_steps, spec_of, steps_on};
use crate::commands::all;
use crate::terminal::exec::Sink;
use crate::commands::model::{TermCmd, builtins};
use log_core::device::{Device, Follow};
use crate::kit::*;
use crate::kit::key_label;
use crate::ws::{Ws};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use nsh_core::prelude::*;
use std::rc::Rc;
use std::time::Duration;
use super::{Caused, Line, SETTLE, focus, not_here, show};
use crate::terminal::{Kind, prompt_dir, prompt_name, shell_device};

// ----- running -------------------------------------------------------------------

pub(super) fn say(w: Ws, kind: Kind, text: impl Into<String>) {
    say_all(w, kind, vec![text.into()]);
}

/// Says a line as it was typed; a `!` line gives its number ([`super::Typed::id`]).
fn say_typed(w: Ws, line: &str) -> Option<u64> {
    if !line.starts_with('!') {
        say(w, Kind::You, line);
        return None;
    }
    let id = w.term.add_typed(line.to_string());
    to_end(w);
    Some(id)
}

/// The lines of one piece of output: the console changes once for all of them.
fn say_all(w: Ws, kind: Kind, lines: Vec<String>) {
    if lines.is_empty() {
        return;
    }
    w.term.add(kind, lines);
    to_end(w);
}

/// The console shows its newest line.
fn to_end(w: Ws) {
    // A line being named stays in sight, its field too.
    if super::save_row::kept(w) {
        return;
    }
    let s = w.term.scroller;
    set_timeout(Duration::from_millis(20), move || s.scroll_to_end(false));
}

/// What `/name args` (or `!cmd`) runs in the Terminal, on its Device.
fn steps_of(w: Ws, line: &str, depth: usize) -> Result<Vec<Step>, String> {
    steps_on(w, line, server(w).as_ref(), depth)
}

/// Runs a line typed in the Terminal (or a command's shortcut, or a pin): a
/// command that asks before running (or runs one that does) asks first.
pub fn run_line(w: Ws, line: String) {
    // What was just typed in a Commands tab is what runs, and says whether it asks.
    crate::commands::write_waiting(w);
    // Several Devices and none chosen: it asks which first ([`which_row`]),
    // unless it only changes the Terminal (`/clear`, `/help`: no Device).
    if let log_core::live::sources::TermPick::Ask(_) = untracked(|| pick(w)) {
        let own = line.strip_prefix('/').and_then(|r| r.split_whitespace().next()).is_some_and(|n| builtins().iter().any(|b| b.name == n));
        if !own {
            return ask_which(w, line);
        }
    }
    if let Some(name) = line.strip_prefix('/').and_then(|r| r.split_whitespace().next()) {
        // One that cannot run here (another Connection Type…) says why at once instead.
        if w.cmds.loaded().with_untracked(|l| l.asks(name)) && untracked(|| steps_of(w, &line, 0)).is_ok() {
            return ask(w, line);
        }
    }
    run_now(w, line);
}

/// "Run on which Device?" in place of the prompt: the Log Space follows
/// several Devices and no row of one is selected, so a line (a `!` command or
/// a Terminal Command) waits for the answer.
fn ask_which(w: Ws, line: String) {
    show(w);
    let t = w.term;
    t.ask_back.set(t.focused.get_untracked());
    t.focused.set(false);
    t.which.set(Some(line));
}

/// A Device was chosen on "Run on which Device?": the line runs on it (it
/// still asks before running when its command does), and the choice stays
/// until a row of another Device is selected.
pub(super) fn chose_device(w: Ws, device: String) {
    let t = w.term;
    let Some(line) = t.which.get_untracked() else { return };
    t.chosen.set(Some(device));
    t.which.set(None);
    if t.ask_back.get_untracked() {
        focus(w);
    }
    // A bare command that needs a value on this Device (the app of an
    // Android one): the prompt takes it.
    let bare = line.strip_prefix('/').and_then(|n| all(w).into_iter().find(|c| c.name == n));
    if let Some(c) = bare.filter(|c| needs(w, c) && not_here(w, c, untracked(|| server(w)).as_ref()).is_none()) {
        t.q.set(format!("/{} ", c.name));
        return focus(w);
    }
    run_line(w, line);
}

/// Esc (or Cancel) on "Run on which Device?": nothing runs.
pub(super) fn cancelled_which(w: Ws) {
    let t = w.term;
    let Some(line) = t.which.get_untracked() else { return };
    t.which.set(None);
    if t.ask_back.get_untracked() {
        focus(w);
    }
    say(w, Kind::Note, format!("Did not run {}", command_label(&line)));
}

/// "Run /restart on prod-2?" in place of the prompt. Its Run takes the
/// keyboard focus: Enter and Esc answer it only while it has it, so a key
/// meant for the log, a field, a popup or Find never does. The focus goes
/// back to the field after when it was there.
fn ask(w: Ws, line: String) {
    show(w);
    let t = w.term;
    t.ask_back.set(t.focused.get_untracked());
    // The field goes while it is asked: its keys (↑↓ Tab) with it.
    t.focused.set(false);
    t.confirm.set(Some(line));
    // Its Run takes the focus once the row is up (`confirm_row`).
}

/// The question is answered: it goes, and the focus goes back to the field
/// when it was there when it was asked (else off the question: a key
/// pressed then goes where it would have gone without it).
pub(super) fn answered(w: Ws) {
    let t = w.term;
    t.ask_run.blur();
    t.ask_focused.set(false);
    t.confirm.set(None);
    if t.ask_back.get_untracked() {
        focus(w);
    }
}

/// Enter (or Run) on "Run /restart on prod-2?": it runs.
pub(super) fn confirmed(w: Ws) {
    let Some(line) = w.term.confirm.get_untracked() else { return };
    answered(w);
    run_now(w, line);
}

/// Esc (or Cancel) on "Run /restart on prod-2?": nothing runs.
pub(super) fn cancelled(w: Ws) {
    let Some(line) = w.term.confirm.get_untracked() else { return };
    answered(w);
    say(w, Kind::Note, format!("Did not run {}", command_label(&line)));
}

/// Stop (or ⌃C) while a command runs: no run started before is live any
/// more, so its shell step is ended on the Device (`engine::shell`) and
/// nothing more it prints shows; the console says "Stopped" and the prompt
/// takes a line again at once.
pub(crate) fn stop(w: Ws) {
    let t = w.term;
    if !t.busy.get_untracked() {
        return;
    }
    t.run_gen.update(|g| *g += 1);
    t.busy.set(false);
    t.feeding.set(None);
    log::info!("terminal command stopped");
    say(w, Kind::Note, "Stopped");
    if t.confirm.with_untracked(Option::is_none) {
        focus(w);
    }
}

/// Runs `line` now.
fn run_now(w: Ws, line: String) {
    // Again: it may have been typed while it was asked.
    crate::commands::write_waiting(w);
    let typed = say_typed(w, &line);
    let steps = match steps_of(w, &line, 0) {
        Ok(s) => s,
        Err(e) => return say(w, Kind::Err, e),
    };
    // Commands that only change the Terminal cause no lines: no count after them.
    if let [Step::Built(name, args)] = steps.as_slice() {
        return builtin(w, name, args);
    }
    // Each file's place before it runs: the lines after it are the ones it caused.
    let at = w.file.get().and_then(|sp| crate::live::mark(sp.id).map(|m| (sp.key(), sp.id, sp.part, m)));
    let t = w.term;
    t.busy.set(true);
    let dev = server(w);
    let space = w.file.with_untracked(|f| f.as_ref().map(|f| f.id));
    t.run_space.set(space.filter(|_| steps.iter().any(|s| matches!(s, Step::Typed(_)))));
    // A Stop after this moves `run_gen` on: this run is no longer live.
    let run_id = t.run_gen.get_untracked();
    let live = move || t.run_gen.get_untracked() == run_id;
    let device = dev.as_ref().map(|d| d.name.clone());
    if let Some(id) = typed {
        t.update_typed(id, |l| l.device = device.clone());
    }
    w.root.run(|| {
        spawn(async move {
            let (ok, on) = run_steps(steps, dev, Rc::new(TermSink { w, run_id, space, device, typed })).await;
            log::info!("terminal command {} {}", command_label(&line), if !live() { "stopped" } else if ok { "done" } else { "failed" });
            // Stopped: the prompt is back already, and a run started since owns `busy`.
            if !live() {
                return;
            }
            if let Some(id) = typed {
                t.update_typed(id, |l| l.ok = ok);
            }
            // The prompt is back at once; the result line says when it ran
            // now, and how many lines it caused once they came (`SETTLE`).
            t.busy.set(false);
            if ok || on.is_some() {
                let head = ran_head(on.as_deref());
                let i = t.moved.get_untracked() + t.lines.with_untracked(Vec::len);
                say(w, Kind::Caused, head.clone());
                set_timeout(SETTLE, move || {
                    let c = at.map(|(space, id, part, m)| Caused { space, id, part, lines: crate::live::lines_since(id, part, &m), what: line });
                    caused(w, i, &head, c);
                });
            }
        })
    });
}

/// What the log says a Terminal line ran: `/name` (its arguments left out),
/// or `!` for a shell command (its text may hold a secret).
fn command_label(line: &str) -> String {
    match line.trim_start().strip_prefix('/') {
        Some(rest) => format!("/{}", rest.split_whitespace().next().unwrap_or("")),
        None => "!".to_string(),
    }
}

/// The Terminal's console, for the runs started while `run_gen` was `run_id`:
/// after a Stop it is no longer live, and what still comes is dropped.
struct TermSink {
    pub(super) w: Ws,
    run_id: u64,
    /// The Log Space shown when it ran: its own shell runs `!` lines.
    pub(super) space: Option<u64>,
    /// The Device it runs on.
    device: Option<String>,
    /// The `!` line it runs ([`super::Typed::id`]).
    typed: Option<u64>,
}

impl Sink for TermSink {
    fn say(&self, kind: Kind, text: String) {
        if self.live() {
            say(self.w, kind, text);
        }
    }
    fn say_all(&self, kind: Kind, lines: Vec<String>) {
        if self.live() {
            say_all(self.w, kind, lines);
        }
    }
    fn built(&self, name: &str, args: &str) {
        if self.live() {
            builtin(self.w, name, args);
        }
    }
    fn live(&self) -> bool {
        self.w.term.run_gen.get_untracked() == self.run_id
    }
    fn shell_space(&self) -> Option<u64> {
        self.space
    }
    fn failed(&self, code: i32) {
        if let Some(id) = self.typed {
            // 127: no such command; 126: it cannot be run.
            self.w.term.update_typed(id, |t| t.no_command = matches!(code, 126 | 127));
        }
    }
    // Not after a Stop, which cleared it: a run started since may own it.
    fn feeding(&self, what: Option<&str>) {
        if self.live() {
            self.w.term.feeding.set(what.map(str::to_string));
            // Sent to the shell now: it runs in the folder that shell is in.
            if let (Some(_), Some(id), Some(space), Some(d)) = (what, self.typed, self.space, &self.device) {
                let folder = self.w.term.cwd.with_untracked(|m| m.get(&(space, d.clone())).cloned());
                self.w.term.update_typed(id, |t| t.folder = folder);
            }
        }
    }
    fn folder_gone(&self, device: &str) {
        if let Some(space) = self.space {
            self.w.term.cwd.update(|m| {
                m.remove(&(space, device.to_string()));
            });
        }
    }
    // The shell's folder is its state, not output: kept after a Stop too.
    fn cwd(&self, device: &str, dir: &str, home: &str) {
        if let Some(id) = self.typed {
            self.w.term.update_typed(id, |t| t.ended_in = Some((dir.to_string(), home.to_string())));
        }
        if let Some(space) = self.space {
            self.w.term.cwd.update(|m| {
                m.insert((space, device.to_string()), (dir.to_string(), home.to_string()));
            });
        }
    }
}

/// Says how many lines the command caused (a press on the count shows the
/// first), and keeps them for `/bookmark`.
/// The start of a command's result line: where and when it ran.
fn ran_head(on: Option<&str>) -> String {
    let at = chrono::Local::now().format("%H:%M:%S");
    match on {
        Some(d) => format!("ran on {d} · {at}"),
        None => format!("ran · {at}"),
    }
}

/// The result line at `i` (its place plus `Term::moved`; said as `head` when
/// the command ended) gets the count; one `/clear` took meanwhile is left gone.
pub(super) fn caused(w: Ws, i: usize, head: &str, c: Option<Caused>) {
    let n = c.as_ref().map_or(0, |c| c.lines.len());
    let mut text = head.to_string();
    text.push_str(" · ");
    let from = text.len();
    text.push_str(&format!("{} in {}", plural(n, "new line"), crate::spaces::show::space_name(w)));
    let link = c.clone().filter(|_| n > 0).map(|c| (from..text.len(), c));
    if n > 0 {
        text.push_str(" · /bookmark keeps them");
    }
    let mut there = false;
    let i = i.checked_sub(w.term.moved.get_untracked()).unwrap_or(usize::MAX);
    w.term.lines.update(|v| {
        if let Some(l) = v.get_mut(i).filter(|l| l.kind == Kind::Caused && l.text == head) {
            *l = Line { kind: Kind::Caused, text, link, typed: None };
            there = true;
        }
    });
    if there {
        w.term.caused.set(c);
    }
}

/// A press on "12 new lines in api-prod": the Main View shows the first of
/// them still held (its Log Space first, when another shows), as the current line.
pub fn show_caused(w: Ws, c: &Caused) {
    let Some(&first) = c.rows().first() else {
        return w.say("Those lines are no longer held".to_string());
    };
    if w.file.with_untracked(|f| f.as_ref().map(|f| f.key())) != Some(c.space) {
        crate::live::open_entry::open_entry(w, c.id, c.part);
    }
    crate::spaces::show::show_line(w, first);
}

/// The Device `!` runs on ([`device_name`]); none where the Terminal has
/// none, or while it still has to ask which.
pub fn server(w: Ws) -> Option<Device> {
    device_name(w).and_then(|n| w.dev.get(&n))
}

/// What `c` takes after its name here: its values without those this Log
/// Space's Device fills itself (its Device Variables, `engine::spec_on`).
fn spec_here(w: Ws, c: &TermCmd) -> String {
    spec_of(w, c, untracked(|| server(w)).as_ref())
}

/// Whether a pin or a Shortcut of `c` puts `/name ` in the prompt to type
/// instead of running: it takes a value here, `<needed>` or `[optional]`, as
/// the Commands tab asks any of them (commands-review 14).
pub(super) fn asks(w: Ws, c: &TermCmd) -> bool {
    !arg_names(&spec_here(w, c)).is_empty()
}

/// Whether `c` cannot run without a value typed after its name here: a
/// `<value>` its Device does not fill.
pub(super) fn needs(w: Ws, c: &TermCmd) -> bool {
    needs_value(&spec_here(w, c))
}

pub(super) fn builtin(w: Ws, name: &str, args: &str) {
    let t = w.term;
    match name {
        "clear" => {
            t.lines.set(Vec::new());
            super::save_row::emptied(w);
        }
        "help" => {
            let dev = untracked(|| server(w));
            let mut off = Vec::new();
            for c in all(w) {
                let key = if c.key.is_empty() { String::new() } else { format!("  {}", key_label(&c.key)) };
                let spec = spec_of(w, &c, dev.as_ref());
                let args = if spec.is_empty() { String::new() } else { format!(" {spec}") };
                // One that does not run here: faint, last, with why in place of what it does.
                match not_here(w, &c, dev.as_ref()) {
                    Some(why) => off.push(format!("/{}{args} — {why}", c.name)),
                    None => say(w, Kind::Out, format!("/{}{args} — {}{key}", c.name, c.about)),
                }
            }
            for l in off {
                say(w, Kind::Note, l);
            }
            say(w, Kind::Out, "!<command> — run a shell command on the Device of this Live Log Space");
            say(w, Kind::Note, "! lines share one shell per Device: cd, export and aliases stay · Tab completes a file or a command · while one runs, Enter sends what is typed to it (a ! first is dropped)");
            say(w, Kind::Note, "Terminal Commands run on their own, not in that shell · full-screen programs and jobs in the background: use the Device Shell");
        }
        "bookmark" => w.term.ask_bookmark(args),
        _ => {}
    }
}

/// Says `text` in the console as a note (for a Command that acts for it).
pub fn note(w: Ws, text: impl Into<String>) {
    say(w, Kind::Note, text);
}

/// What the last Terminal command caused, for a Command that keeps it: the
/// Log Space key, the rows still held, and the command's own words.
pub fn caused_rows(w: Ws) -> Option<(u64, Vec<usize>, String)> {
    let c = w.term.caused.get_untracked().filter(|c| !c.lines.is_empty())?;
    Some((c.space, c.rows(), c.what.clone()))
}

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
pub(crate) fn shell_devices(file: ReadSignal<Option<SharedSpace>>, info: ReadSignal<HashMap<u64, crate::live::Info>>, devices: ReadSignal<Vec<Device>>) -> Vec<String> {
    let Some(id) = file.with(|f| f.as_ref().map(|f| f.id)) else { return Vec::new() };
    let names: Vec<String> = info.with(|m| m.get(&id).map(|i| i.files.iter().map(|f| f.device.clone()).collect()).unwrap_or_default());
    devices.with(|l| log_core::live::sources::distinct(&names).into_iter().filter_map(|n| shell_device(&n, l)).collect())
}

/// The apps the open Logcats of each ADB Device read, by Device name, sorted:
/// what an Android command takes where the Device has no app stored.
pub(crate) fn logcat_apps(info: ReadSignal<HashMap<u64, crate::live::Info>>) -> BTreeMap<String, Vec<String>> {
    info.with(|m| apps_of(m.values().flat_map(|i| i.files.iter().map(|f| (f.device.as_str(), &f.what)))))
}

/// [`logcat_apps`] of `(Device, what is followed on it)`: the packages of the
/// names, without what is not one ([`package_of`]).
fn apps_of<'a>(files: impl Iterator<Item = (&'a str, &'a Follow)>) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (device, what) in files {
        let Follow::Logcat(spec) = what else { continue };
        let named = spec.apps().into_iter().filter_map(|a| package_of(&a).map(str::to_string));
        out.entry(device.to_string()).or_default().extend(named);
    }
    out.into_iter().filter(|(_, v)| !v.is_empty()).map(|(d, v)| (d, v.into_iter().collect())).collect()
}

/// The Terminal is there (its tab, ⌃`, its commands in the Command Palette)
/// only on a Live Log Space that follows a Device with a Shell (SSH or ADB):
/// one that follows files of this Mac only has none ([`NO_DEVICE`] says so).
pub fn has_terminal(w: Ws) -> bool {
    w.term.shell.with(|v| !v.is_empty())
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

impl Caused {
    /// The rows of those still held, sorted.
    pub fn rows(&self) -> Vec<usize> {
        crate::live::rows_held(self.id, self.part, &self.lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use log_core::device::LogcatSpec;

    #[test]
    fn the_apps_of_the_open_logcats_by_device() {
        let logcat = |apps: &[&str]| Follow::Logcat(LogcatSpec { buffers: Vec::new(), packages: apps.iter().map(|a| a.to_string()).collect(), advanced: Default::default() });
        let files = [("pixel", logcat(&["com.b", "com.a"])), ("pixel", logcat(&["com.a:push", "com.a", "x;reboot", "-r"])), ("tv", logcat(&[])), ("tab", Follow::Terminal)];
        let got = apps_of(files.iter().map(|(d, f)| (*d, f)));
        assert_eq!(got, BTreeMap::from([("pixel".to_string(), vec!["com.a".to_string(), "com.b".to_string()])]));
    }
}
