//! What can be done with Terminal Commands and Sets: pins, undo, edit, Sets, import, Save as command.

use crate::ws::{Page, StripTab, Ws};
use super::model::{CmdSet, SetKind, Source, TermCmd};
use nsh_core::prelude::*;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;
use super::run::Run;
use super::store::CmdText;
use crate::commands::Draft;
use crate::commands::Undo;
use super::state::Saving;
use crate::commands::model;
use crate::commands::store;
use log_core::device::Kind;
use log_core::files::config_file::ConfigFile;

// ----- pins ------------------------------------------------------------------

fn pins_file() -> ConfigFile {
    ConfigFile::named("pinned-commands.txt", "pinned commands")
}

pub(crate) fn load_pins() -> Vec<String> {
    pins_file().text().lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()
}

pub fn pinned(w: Ws, name: &str) -> bool {
    w.cmds.pins.with(|p| p.iter().any(|x| x == name))
}

/// Pins `name` above the Terminal's prompt, or unpins it; kept for a restart.
pub fn toggle_pin(w: Ws, name: &str) {
    let on = pinned(w, name);
    w.cmds.pins.update(|p| {
        p.retain(|x| x != name);
        if !on {
            p.push(name.to_string());
        }
    });
    let text: String = w.cmds.pins.get_untracked().iter().map(|n| format!("{n}\n")).collect();
    pins_file().save(&text);
}

/// The pinned commands usable here, in the order pinned.
pub fn pins(w: Ws) -> Vec<TermCmd> {
    let all = crate::commands::all(w);
    w.cmds.pins.get().iter().filter_map(|n| all.iter().find(|c| &c.name == n).cloned()).collect()
}

// ----- undo ------------------------------------------------------------------

/// Files as they were, to put back (`None`: the file was not there).
pub type Files = Vec<(PathBuf, Option<String>)>;

/// The files `fs` as they are now; an error when one is there and cannot be read, as it could not be put back.
fn snapshot(fs: &[&Path]) -> Result<Files, String> {
    fs.iter().map(|f| Ok((f.to_path_buf(), store::read_text(f)?))).collect()
}

/// Puts files back as they were (⌘Z, or the note's Undo). One that cannot be read now
/// is left as it is, and that is said: what it holds is not known.
pub fn restore(w: Ws, files: Files) {
    for (f, text) in files {
        if let Err(e) = store::read_text(&f) {
            log::warn!("undo commands change refused: {e}");
            w.say(e);
            continue;
        }
        match text {
            Some(t) => ConfigFile::at(&f, "commands").save(&t),
            None => {
                if let Err(e) = std::fs::remove_file(&f) {
                    if e.kind() != std::io::ErrorKind::NotFound {
                        log::warn!("undo commands change failed: remove ({}): {}", f.display(), log_core::fail::describe(&e));
                    }
                }
            }
        }
    }
    crate::commands::reload_now(w);
}

/// Runs `change` on files `fs`; then says `done` with Undo (⌘Z), or gives back why it failed.
pub(crate) fn try_change(w: Ws, fs: &[&Path], done: String, change: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    let before = written(w, fs, change)?;
    did(w, &done, Undo::Files(before));
    Ok(())
}

/// Runs `change` on files `fs` and reads them again: the files as they were.
/// When it fails they are put back, and why is given; when one of them cannot
/// be read, `change` is not run. What is typed and waits
/// is written first, so that the files as they were hold it.
fn written(w: Ws, fs: &[&Path], change: impl FnOnce() -> Result<(), String>) -> Result<Files, String> {
    write_waiting(w);
    let before = snapshot(fs).inspect_err(|e| log::warn!("change commands refused: {e}"))?;
    match change() {
        Ok(()) => {
            crate::commands::reload_now(w);
            Ok(before)
        }
        Err(e) => {
            // The first line only: the message may quote a part of the file.
            log::warn!("change commands failed: {}", e.lines().next().unwrap_or("").chars().take(200).collect::<String>());
            restore(w, before);
            Err(e)
        }
    }
}

/// Says `done` with Undo (⌘Z).
fn did(w: Ws, done: &str, undo: Undo) {
    w.did(format!("{done} · Undo {}", crate::kit::key_label("mod+z")), undo);
}

// ----- what the dock and the tab show -------------------------------------------

pub fn sets(w: Ws) -> Vec<CmdSet> {
    w.cmds.loaded().with(|l| l.sets.clone())
}

/// The Set file a new command goes in: "My commands".
pub fn mine(w: Ws) -> PathBuf {
    w.cmds.loaded().with(|l| l.user.clone())
}

/// The command `name` of the Set file `file` (`None`: a built-in) as the files
/// hold it now; `None` once it is gone.
pub(super) fn command_at(w: Ws, file: Option<&Path>, name: &str) -> Option<TermCmd> {
    w.cmds.loaded().with(|l| l.command_at(file, name))
}

/// `c` as the files hold it now, with its steps (the dock's rows hold a command without them).
pub(super) fn whole(w: Ws, c: &TermCmd) -> TermCmd {
    untracked(|| command_at(w, c.from.file(), &c.name)).unwrap_or_else(|| c.clone())
}

/// Why `c` (of `set`) cannot run here, or `None` when it can. The Log
/// Space shown has no say: a command runs on a Device chosen for it.
pub fn why_not(w: Ws, set: Option<&CmdSet>, c: &TermCmd) -> Option<String> {
    if let Some(by) = w.cmds.loaded().with(|l| l.hidden_by(c)) {
        return Some(format!("Hidden here by the {by}'s /{}", c.name));
    }
    if let Some(s) = set {
        if !s.here {
            return Some(format!("{} is not in {}", s.label(), crate::commands::project_name(w)));
        }
    }
    None
}

// ----- the Commands tab -----------------------------------------------------------

/// The Commands tab of `name` is open.
fn is_open(w: Ws, name: &str) -> bool {
    w.pages.with_untracked(|v| v.contains(&Page::Command(name.to_string())))
}

/// What the Commands tab of `name` holds, when it is the command of `file`:
/// two Sets may each have one of that name.
fn draft_of(w: Ws, file: Option<&Path>, name: &str) -> Option<Draft> {
    w.cmds.drafts.with_untracked(|m| m.get(name).filter(|d| d.file.as_deref() == file).cloned())
}

fn is_running(w: Ws, name: &str) -> bool {
    w.cmds.runs.with_untracked(|m| m.get(name).is_some_and(Run::running))
}

/// Opens the Commands tab of `c` (a built-in opens to read).
pub fn edit(w: Ws, c: &TermCmd) {
    open_tab(w, c, false);
}

/// A click on `c` in the dock: [`edit`], in the Preview Tab if it has no tab (ADR-0056).
pub(super) fn look_at(w: Ws, c: &TermCmd) {
    open_tab(w, c, true);
}

/// [`edit`], or [`look_at`] (`look`); `false` when the tab shows a running command of the same name
/// and another Set, which keeps it.
pub(super) fn open_tab(w: Ws, c: &TermCmd, look: bool) -> bool {
    // The file may have changed since it was last looked at.
    crate::commands::reload_now(w);
    let c = whole(w, c);
    let file = c.from.file().map(Path::to_path_buf);
    let held = w.cmds.drafts.with_untracked(|m| m.get(&c.name).cloned());
    let same = held.as_ref().is_some_and(|d| d.file == file);
    if held.is_some() && !same {
        if is_running(w, &c.name) {
            w.say(format!("Another /{} is running in this tab: stop it first", c.name));
            crate::ws::show_page(w, Page::Command(c.name.clone()));
            return false;
        }
        // What the other one printed is not this one's.
        w.cmds.runs.update(|m| {
            m.remove(&c.name);
        });
    }
    // Its Set is unfolded in the dock, so the row of the tab that shows is seen.
    if w.cmds.folded.with_untracked(|f| f.contains(&file)) {
        w.cmds.folded.update(|f| {
            f.remove(&file);
        });
    }
    if !(same && is_open(w, &c.name)) {
        // The text is the file's; the Device and the values typed last stay with the command,
        // the Devices to let go with the tab.
        let held = held.unwrap_or_default();
        let mut d = Draft { rev: held.rev + 1, opened: held.opened, ..Draft::of(&c) };
        if same {
            (d.dev, d.last_args, d.last_spec) = (held.dev, held.last_args, held.last_spec);
        }
        w.cmds.drafts.update(|m| {
            m.insert(c.name.clone(), d);
        });
    }
    let page = Page::Command(c.name.clone());
    if look {
        crate::ws::preview_page(w, page);
    } else {
        crate::ws::show_page(w, page.clone());
        crate::ws::keep_tab(w, &StripTab::Page(page));
    }
    true
}

/// The open tabs take the text of their files again where it changed outside
/// them (another program, ⌘Z). One whose text is not written yet, or could not
/// be, keeps it.
pub(super) fn follow_files(w: Ws) {
    let now: Vec<(String, Draft)> = w.cmds.drafts.with_untracked(|m| {
        m.iter()
            .filter(|(name, d)| d.bad.is_empty() && !d.waits && d.file.is_some() && is_open(w, name))
            .filter_map(|(name, d)| {
                let now = Draft::of(&untracked(|| command_at(w, d.file.as_deref(), &d.name))?);
                (!d.same_text(&now)).then(|| (name.clone(), now))
            })
            .collect()
    });
    if now.is_empty() {
        return;
    }
    w.cmds.drafts.update(|m| {
        for (name, now) in now {
            if let Some(d) = m.get_mut(&name) {
                d.take_text(now);
            }
        }
    });
}

// ----- writing one command -------------------------------------------------------

/// How long after the last key a command's file is written: the write waits for
/// the disk, on the UI thread, so it is not made at each key.
const WRITE_AFTER: Duration = Duration::from_millis(300);

/// What is typed in the form of tab `page`: kept in its draft, and written to
/// its file [`WRITE_AFTER`] the last key, or before that by [`write_waiting`].
pub(super) fn set_field(w: Ws, page: &str, f: impl FnOnce(&mut Draft)) {
    if !w.cmds.drafts.with_untracked(|m| m.contains_key(page)) {
        return;
    }
    w.cmds.drafts.update(|m| {
        if let Some(d) = m.get_mut(page) {
            f(d);
            if d.file.is_some() {
                d.args = d.text().args;
                d.waits = true;
            }
        }
    });
    w.cmds.keys.update(|n| *n += 1);
    let key = w.cmds.keys.get_untracked();
    // Under the window: the tab may close before.
    w.root.run(|| {
        set_timeout(WRITE_AFTER, move || {
            // A later key has its own timer.
            if w.cmds.keys.get_untracked() == key {
                write_waiting(w);
            }
        })
    });
}

/// Writes what was typed and is in no file yet, then reads the files again;
/// `false` when nothing waited. Called before anything reads a command from its
/// file, changes that file or closes its tab. The draft that waits holds its own
/// file and name, so a rename or a move, which write first, never part them. Why
/// one could not be written is said in its tab's head, and it no longer waits:
/// the next key, or an option, writes it again. Not for a memo or a view: it
/// writes signals.
pub(crate) fn write_waiting(w: Ws) -> bool {
    let waiting: Vec<(String, PathBuf, CmdText)> =
        w.cmds.drafts.with_untracked(|m| m.iter().filter(|(_, d)| d.waits).filter_map(|(page, d)| Some((page.clone(), d.file.clone()?, d.text()))).collect());
    if waiting.is_empty() {
        return false;
    }
    let wrote: Vec<(String, String)> = waiting
        .into_iter()
        .map(|(page, file, text)| {
            let _t = crate::diagnostics::probe::timed("commands.key_put");
            let bad = store::put(&file, Some(&text.name), &text).err().unwrap_or_default();
            (page, bad)
        })
        .collect();
    w.cmds.drafts.update(|m| {
        for (page, bad) in wrote {
            if let Some(d) = m.get_mut(&page) {
                d.waits = false;
                d.bad = bad;
            }
        }
    });
    let _t = crate::diagnostics::probe::timed("commands.key_reload");
    untracked(|| crate::commands::loaded::refresh(w, true));
    true
}

/// The Commands tabs `pages` closed: what was typed there last is written, and
/// said on the status bar when it could not be, as their heads are gone.
pub(super) fn write_closed(w: Ws, pages: &[String]) {
    if !write_waiting(w) {
        return;
    }
    let bad = w.cmds.drafts.with_untracked(|m| pages.iter().filter_map(|n| m.get(n)).map(|d| d.bad.clone()).find(|b| !b.is_empty()));
    if let Some(bad) = bad {
        w.say(bad);
    }
}

/// The command `name` of `file` to change and write: the file's, or what its
/// tab holds while that is not written yet.
fn text_now(w: Ws, file: &Path, name: &str) -> Result<CmdText, String> {
    // The file may have changed since it was last looked at.
    crate::commands::reload_now(w);
    if let Some(d) = draft_of(w, Some(file), name).filter(|d| !d.bad.is_empty() && is_open(w, name)) {
        return Ok(d.text());
    }
    untracked(|| command_at(w, Some(file), name)).map(|c| CmdText::from(&c)).ok_or_else(|| format!("/{name} is gone from its file"))
}

/// Ask before running, on or off.
pub(super) fn set_ask(w: Ws, c: &TermCmd, ask: bool) {
    let said = if ask { format!("/{} asks before running", c.name) } else { format!("/{} no longer asks before running", c.name) };
    change_options(w, c, said, ask, c.types.clone());
}

/// The Connection Types it runs on (none: every type).
pub(super) fn set_types(w: Ws, c: &TermCmd, types: Vec<Kind>) {
    let on = if types.is_empty() { "SSH and ADB Devices".to_string() } else { format!("{} Devices only", types.iter().map(|k| k.label()).collect::<Vec<_>>().join(", ")) };
    change_options(w, c, format!("/{} runs on {on}", c.name), c.ask, types);
}

fn change_options(w: Ws, c: &TermCmd, said: String, ask: bool, types: Vec<Kind>) {
    let Some(file) = c.from.file() else { return };
    let was = Undo::Options { file: file.to_path_buf(), name: c.name.clone(), ask: c.ask, types: c.types.clone() };
    match set_options(w, file, &c.name, ask, types) {
        Ok(()) => did(w, &said, was),
        Err(e) => w.say(e),
    }
}

/// Writes the options of the command `name` of `file`; its tab follows. Text
/// typed there and not written yet is written with them.
pub(super) fn set_options(w: Ws, file: &Path, name: &str, ask: bool, types: Vec<Kind>) -> Result<(), String> {
    let text = CmdText { ask, types, ..text_now(w, file, name)? };
    store::put(file, Some(name), &text)?;
    w.cmds.drafts.update(|m| {
        if let Some(d) = m.get_mut(name).filter(|d| d.file.as_deref() == Some(file)) {
            d.ask = text.ask;
            d.types = text.types;
            d.bad.clear();
        }
    });
    crate::commands::reload_now(w);
    Ok(())
}

/// `typed` as a command's name, or why it cannot be a new one's.
pub(super) fn check_name(w: Ws, typed: &str) -> Result<String, String> {
    let name = typed.trim().trim_start_matches('/');
    if !model::name_ok(name) {
        return Err(model::BAD_NAME.to_string());
    }
    if find(w, name).is_some() {
        return Err(format!("/{name} is already a command"));
    }
    Ok(name.to_string())
}

/// Rename…: gives `c` the name `typed`, or says why not.
pub(super) fn rename(w: Ws, c: &TermCmd, typed: &str) -> Result<(), String> {
    if typed.trim().trim_start_matches('/') == c.name {
        return Ok(());
    }
    let name = check_name(w, typed)?;
    let Some(file) = c.from.file() else { return Err(format!("/{} is built in: it cannot be renamed", c.name)) };
    set_name(w, file, &c.name, &name)?;
    did(w, &format!("Renamed /{} to /{name}", c.name), Undo::Renamed { file: file.to_path_buf(), from: c.name.clone(), to: name });
    Ok(())
}

/// Writes the name `to` for the command `from` of `file`; its pin, its tab and
/// what it last printed follow.
pub(super) fn set_name(w: Ws, file: &Path, from: &str, to: &str) -> Result<(), String> {
    let held = || draft_of(w, Some(file), from);
    // A run goes on under the name it started with.
    if held().is_some() && is_running(w, from) {
        return Err(format!("/{from} is running: stop it, then rename it"));
    }
    let text = CmdText { name: to.to_string(), ..text_now(w, file, from)? };
    // The pin is by name: the one of a command that hides this one is not its.
    let pin = pinned(w, from) && untracked(|| find(w, from)).is_some_and(|c| c.from.file() == Some(file));
    store::put(file, Some(from), &text)?;
    if pin {
        toggle_pin(w, from);
        if !pinned(w, to) {
            toggle_pin(w, to);
        }
    }
    if let Some(mut d) = held() {
        d.name = to.to_string();
        d.args = text.args;
        d.bad.clear();
        w.cmds.drafts.update(|m| {
            m.remove(from);
            m.insert(to.to_string(), d);
        });
        w.cmds.runs.update(|m| {
            // What an earlier command of the new name printed is not this one's.
            m.remove(to);
            if let Some(r) = m.remove(from) {
                m.insert(to.to_string(), r);
            }
        });
        let (old, new) = (Page::Command(from.to_string()), Page::Command(to.to_string()));
        // A tab left under the new name goes; this one takes the name and keeps its place.
        if w.pages.with_untracked(|v| v.contains(&old) && v.contains(&new)) {
            w.pages.update(|v| v.retain(|p| *p != new));
            let order = w.tab_order.get_untracked().into_iter().filter(|t| !matches!(t, StripTab::Page(p) if *p == new)).collect();
            crate::ws::set_tab_order(w, order);
        }
        crate::ws::rename_page(w, &old, new);
    }
    crate::commands::reload_now(w);
    Ok(())
}

/// A name not taken by a built-in or another command of this Project.
pub(super) fn free_name(w: Ws, base: &str) -> String {
    let taken: Vec<String> = crate::commands::all(w).into_iter().map(|c| c.name).chain(sets(w).into_iter().flat_map(|s| s.cmds.into_iter().map(|c| c.name))).collect();
    log_core::device::free_name_sep(base, "-", |n| taken.iter().any(|t| t == n))
}

/// New Command…: the dialog asks for the Script, Name and Set; nothing is written yet.
pub fn new_command(w: Ws) {
    super::new_dialog::open(w, None);
}

/// Create: writes `text` into the Set file `f` and opens its tab; says so with Undo.
pub(super) fn add_command(w: Ws, f: &Path, text: CmdText) -> Result<(), String> {
    let name = text.name.clone();
    let before = written(w, &[f], || store::add(f, &text))?;
    // A filter that would hide the new command goes.
    let q = w.cmds.q.get_untracked().to_lowercase();
    if !q.is_empty() && !name.to_lowercase().contains(&q) {
        w.cmds.q.set(String::new());
    }
    // What an earlier command of this name left in a tab is not this one's.
    forget(w, &name);
    if let Some(c) = untracked(|| command_at(w, Some(f), &name)) {
        edit(w, &c);
    }
    did(w, &format!("Added /{name}"), Undo::Made { files: before, file: f.to_path_buf(), name });
    Ok(())
}

/// What the Commands tab of `name` holds: its form and what it printed.
fn forget(w: Ws, name: &str) {
    w.cmds.drafts.update(|m| {
        m.remove(name);
    });
    w.cmds.runs.update(|m| {
        m.remove(name);
    });
}

/// Closes the Commands tab of the command `name` of `file`, which is gone; one
/// of another Set's command of that name stays.
pub(super) fn close_tab(w: Ws, file: &Path, name: &str) {
    if draft_of(w, Some(file), name).is_some() {
        crate::ws::close_page(w, &Page::Command(name.to_string()));
        forget(w, name);
    }
}

/// Delete: the command leaves its file (⌘Z puts it back); its tab closes.
pub fn delete(w: Ws, c: &TermCmd) {
    if let Err(e) = try_delete(w, c) {
        w.say(e);
    }
}

/// [`delete`], giving why it could not instead of saying it.
pub(crate) fn try_delete(w: Ws, c: &TermCmd) -> Result<(), String> {
    let Some(f) = c.from.file().map(Path::to_path_buf) else { return Err(format!("/{} is built in: it cannot be deleted", c.name)) };
    let name = c.name.clone();
    try_change(w, &[&f], format!("Deleted /{name}"), || store::remove(&f, &name).map(|_| ()))?;
    close_tab(w, &f, &name);
    Ok(())
}

/// Moves `c` into the Set file `to`.
pub fn move_into(w: Ws, c: &TermCmd, to: &Path) {
    if let Err(e) = try_move_into(w, c, to) {
        w.say(e);
    }
}

/// [`move_into`], giving why it could not instead of saying it.
pub(crate) fn try_move_into(w: Ws, c: &TermCmd, to: &Path) -> Result<(), String> {
    let Some(from) = c.from.file().map(Path::to_path_buf) else { return Err(format!("/{} is built in: it cannot be moved", c.name)) };
    if from == to {
        return Ok(());
    }
    let target = sets(w).into_iter().find(|s| s.file == to);
    let label = target.as_ref().map(|s| s.label()).unwrap_or_default();
    // Writing it there would replace the other one.
    if target.is_some_and(|s| s.cmds.iter().any(|x| x.name == c.name)) {
        return Err(format!("{label} has a /{} already: rename one of them first", c.name));
    }
    let text = text_now(w, &from, &c.name)?;
    let files = written(w, &[&from, to], || put_across(&from, to, &text))?;
    move_tab(w, &c.name, &from, to);
    did(w, &format!("/{} moved to {label}", c.name), Undo::Moved { files, name: c.name.clone(), from, to: to.to_path_buf() });
    Ok(())
}

/// Writes `text` in the Set file `to` and takes it out of `from`.
fn put_across(from: &Path, to: &Path, text: &CmdText) -> Result<(), String> {
    store::add(to, text)?;
    store::remove(from, &text.name).map(|_| ())
}

/// The Commands tab of the command `name` of `from` is now that of `to`'s.
pub(super) fn move_tab(w: Ws, name: &str, from: &Path, to: &Path) {
    w.cmds.drafts.update(|m| {
        if let Some(d) = m.get_mut(name).filter(|d| d.file.as_deref() == Some(from)) {
            d.file = Some(to.to_path_buf());
            d.bad.clear();
        }
    });
}

/// Duplicate: a copy in the same Set (a built-in's in My commands), opened in its tab.
pub fn copy(w: Ws, c: &TermCmd) {
    let to = match &c.from {
        Source::Built => Source::User(mine(w)),
        from => from.clone(),
    };
    match copy_into(w, c, to) {
        Ok(copy) => edit(w, &copy),
        Err(e) => w.say(e),
    }
}

/// An agent's copy, always into My commands and without opening its tab: the copy made, or why not.
pub(crate) fn try_copy(w: Ws, c: &TermCmd) -> Result<TermCmd, String> {
    copy_into(w, c, Source::User(mine(w)))
}

/// A copy of `c` under a free name, in the Set file `to` holds.
fn copy_into(w: Ws, c: &TermCmd, to: Source) -> Result<TermCmd, String> {
    let Some(f) = to.file().map(Path::to_path_buf) else { return Err(format!("/{} cannot be copied there", c.name)) };
    let label = match &to {
        Source::User(_) => "My commands".to_string(),
        _ => sets(w).into_iter().find(|s| s.file == f).map(|s| s.label()).unwrap_or_default(),
    };
    crate::commands::reload_now(w);
    let name = free_name(w, &format!("{}-copy", c.name));
    let copy = TermCmd { name: name.clone(), key: String::new(), from: to, ..whole(w, c) };
    let files = written(w, &[&f], || store::add(&f, &CmdText::from(&copy)))?;
    // What an earlier command of this name left in a tab is not this one's.
    forget(w, &name);
    did(w, &format!("Made /{name} in {label}: change it there"), Undo::Made { files, file: f, name });
    Ok(copy)
}

// ----- Sets --------------------------------------------------------------------

/// A Set's name that can be a file name.
pub fn set_name_ok(name: &str) -> bool {
    let n = name.trim();
    !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' || c == '.') && !n.starts_with('.')
}

pub fn set_taken(w: Ws, name: &str) -> bool {
    let n = name.trim();
    n.eq_ignore_ascii_case("mine") || sets(w).iter().any(|s| s.kind == SetKind::Named && s.name.eq_ignore_ascii_case(n))
}

/// A command of this Project by name, wherever it is (a hidden one too).
pub fn find(w: Ws, name: &str) -> Option<TermCmd> {
    crate::commands::all(w).into_iter().find(|c| c.name == name).or_else(|| sets(w).into_iter().flat_map(|s| s.cmds).find(|c| c.name == name))
}

/// This Project's folder, or why there is none yet.
pub(super) fn project_root(w: Ws) -> Result<PathBuf, String> {
    w.cmds.loaded().with_untracked(|l| l.root.clone()).ok_or_else(|| format!("No Project here yet: open a log file from {} first", crate::kit::os_words::this_computer_lower_here()))
}

/// Makes the Set `name`, used in this Project and run on `devices` (none:
/// every Device), and moves `then_move` into it: one step of ⌘Z.
pub(super) fn create_set(w: Ws, name: &str, devices: &[String], then_move: Option<&TermCmd>) -> Result<(), String> {
    let name = name.trim();
    if !set_name_ok(name) {
        return Err(format!("\"{name}\" cannot be a Set's name: letters, digits, spaces, - _ and ., not first"));
    }
    if set_taken(w, name) {
        return Err(format!("You have a Set named {name} already"));
    }
    if let Some(d) = devices.iter().find(|d| w.dev.get(d).is_none()) {
        return Err(format!("there is no Device \"{d}\""));
    }
    let root = project_root(w)?;
    let f = model::sets_dir().join(format!("{name}.toml"));
    let made = format!("Made the Set {name} in {}", crate::commands::project_name(w));
    let Some((c, from)) = then_move.and_then(|c| Some((c, c.from.file()?))) else {
        return try_change(w, &[&f], made, || store::create(&f, &[root], devices));
    };
    let text = text_now(w, from, &c.name)?;
    let files = written(w, &[&f, from], || {
        store::create(&f, &[root], devices)?;
        put_across(from, &f, &text)
    })?;
    move_tab(w, &c.name, from, &f);
    did(w, &format!("{made}, with /{}", c.name), Undo::Moved { files, name: c.name.clone(), from: from.to_path_buf(), to: f });
    Ok(())
}

/// Edit Set…'s Save: writes what is not as it was in `was`, the Set as the
/// dialog opened on it. What others changed in it since stays.
pub(super) fn save_set(w: Ws, was: &CmdSet, devices: &[String], projects: &[PathBuf]) -> Result<(), String> {
    crate::commands::reload_now(w);
    let Some(now) = sets(w).into_iter().find(|s| s.file == was.file) else {
        return Err(format!("{} is gone: its file was deleted", was.label()));
    };
    let devs = (!same_items(devices, &was.devices)).then_some(devices);
    let used = (was.kind == SetKind::Named && !same_items(projects, &was.projects)).then(|| {
        let mut v: Vec<PathBuf> = now.projects.into_iter().filter(|p| projects.contains(p) || !was.projects.contains(p)).collect();
        for p in projects {
            if !was.projects.contains(p) && !v.contains(p) {
                v.push(p.clone());
            }
        }
        v
    });
    if devs.is_none() && used.is_none() {
        return Ok(());
    }
    try_change(w, &[&was.file], format!("Saved {}", was.label()), || store::set_meta(&was.file, used.as_deref(), devs))
}

/// The same items, whatever their order (ticked off and on again, one goes last).
pub(super) fn same_items<T: PartialEq>(a: &[T], b: &[T]) -> bool {
    a.len() == b.len() && a.iter().all(|x| b.contains(x))
}

/// Use here: the Set is used in this Project too.
pub fn use_here(w: Ws, set: &CmdSet) {
    if let Err(e) = try_use_here(w, set) {
        w.say(e);
    }
}

/// [`use_here`], giving why it could not instead of saying it.
pub(crate) fn try_use_here(w: Ws, set: &CmdSet) -> Result<(), String> {
    let root = project_root(w)?;
    let mut p = set.projects.clone();
    if !p.contains(&root) {
        p.push(root);
    }
    let f = set.file.clone();
    try_change(w, &[&set.file], format!("Added {} to {}", set.name, crate::commands::project_name(w)), || store::set_meta(&f, Some(&p), None))
}

/// Remove from this Project: the Set stays, used elsewhere.
pub fn remove_here(w: Ws, set: &CmdSet) {
    if project_root(w).is_err() {
        return;
    }
    if let Err(e) = try_remove_here(w, set) {
        w.say(e);
    }
}

/// [`remove_here`], giving why it could not instead of saying it.
pub(crate) fn try_remove_here(w: Ws, set: &CmdSet) -> Result<(), String> {
    let root = project_root(w)?;
    let p: Vec<PathBuf> = set.projects.iter().filter(|x| **x != root).cloned().collect();
    let f = set.file.clone();
    try_change(w, &[&set.file], format!("{} is no longer in {}: Use a Set from another Project… brings it back", set.name, crate::commands::project_name(w)), || store::set_meta(&f, Some(&p), None))
}

/// Delete Set: its file goes, in every Project.
pub fn delete_set(w: Ws, set: &CmdSet) {
    if let Err(e) = try_delete_set(w, set) {
        w.say(e);
    }
}

/// [`delete_set`], giving why it could not instead of saying it.
pub(crate) fn try_delete_set(w: Ws, set: &CmdSet) -> Result<(), String> {
    let f = set.file.clone();
    try_change(w, &[&set.file], format!("Deleted {} and its commands, in every Project", set.name), || std::fs::remove_file(&f).map_err(|e| e.to_string()))
}

/// Export file…: the Set's file, copied to Downloads (over a file of its name there).
pub fn export_set(w: Ws, set: &CmdSet) {
    if let Err(e) = try_export_set(w, set, true) {
        w.say(e);
    }
}

/// [`export_set`], giving the file written, or why it could not instead of
/// saying it. Without `replace`, a file of that name is left and refused.
pub(crate) fn try_export_set(w: Ws, set: &CmdSet, replace: bool) -> Result<PathBuf, String> {
    write_waiting(w);
    let to = crate::files::paths::downloads_dir().join(format!("{}.toml", set.name));
    let written = std::fs::read_to_string(&set.file).and_then(|t| {
        if replace {
            std::fs::write(&to, t)
        } else {
            std::fs::File::create_new(&to).and_then(|mut f| f.write_all(t.as_bytes()))
        }
    });
    match written {
        Ok(()) => {
            w.say(format!("Saved {}.toml to Downloads: a teammate drops it on their Commands dock", set.name));
            Ok(to)
        }
        Err(e) if !replace && e.kind() == std::io::ErrorKind::AlreadyExists => Err(format!("{} is already there: only the user replaces it", to.display())),
        Err(e) => {
            log::warn!("export commands failed: {} ({}): {}", set.name, to.display(), log_core::fail::describe(&e));
            Err(format!("Could not save {}: {e}", to.display()))
        }
    }
}

/// Copy as text: the Set's file on the clipboard.
pub fn copy_set(w: Ws, set: &CmdSet) {
    write_waiting(w);
    let text = match store::read_text(&set.file) {
        Ok(text) => text.unwrap_or_default(),
        Err(e) => return w.say(e),
    };
    let _ = set_clipboard_text(text);
    w.say(format!("Copied {}", set.name));
}

/// Import: a `.toml` of commands becomes a named Set used in this Project
/// (a file dropped on the dock); why not, on the status bar.
pub fn import(w: Ws, path: &Path) {
    if let Err(e) = import_file(w, path) {
        w.say(e);
    }
}

/// [`import`], giving the Set's name, or why not.
pub(crate) fn import_file(w: Ws, path: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    let cmds = match model::parse(&text, Source::Set(path.to_path_buf())) {
        Ok((c, _)) => c,
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let root = project_root(w)?;
    let base = model::set_name(path);
    let name = if set_taken(w, &base) { (2..).map(|i| format!("{base}-{i}")).find(|n| !set_taken(w, n)).expect("free") } else { base };
    let f = model::sets_dir().join(format!("{name}.toml"));
    let before = written(w, &[&f], || {
        std::fs::create_dir_all(model::sets_dir()).and_then(|_| log_core::fs_util::write_atomic(&f, text.as_bytes())).map_err(|e| e.to_string())?;
        store::set_meta(&f, Some(&[root]), None)
    })?;
    let n = cmds.len();
    let warn: Vec<String> = w.cmds.loaded().with(|l| cmds.iter().filter_map(|c| l.cmds.iter().find(|x| x.name == c.name).filter(|x| x.from.file() != Some(&f)).map(|x| format!("/{} is hidden by the {}'s", c.name, l.set_of(&x.from).map(|s| s.label()).unwrap_or_default()))).collect());
    let count = crate::kit::plural(n, "command");
    // A warning comes first: the note may be cut at its end.
    let said = if warn.is_empty() {
        format!("Added {name}: {count}, used in {}", crate::commands::project_name(w))
    } else {
        format!("Added {name} ({count}): {}", warn.join(" · "))
    };
    w.did(said, Undo::Files(before));
    Ok(name)
}

/// Shows the Commands dock.
pub fn show_dock(w: Ws) {
    w.left.set(Some(crate::ws::LeftPanel::Commands));
}

// ----- Save this line as a command ---------------------------------------------

/// The name a typed `!` line is saved as: its first word, without its folder and extension.
pub fn name_for(line: &str) -> String {
    let first = line.trim_start_matches('!').split_whitespace().next().unwrap_or("cmd");
    let file = first.rsplit('/').next().unwrap_or(first);
    // `python3.11` has no extension.
    let stem = file.rsplit_once('.').filter(|(stem, ext)| !stem.is_empty() && !ext.is_empty() && ext.chars().all(|c| c.is_ascii_alphabetic())).map_or(file, |(stem, _)| stem);
    let base: String = stem.chars().filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_').collect();
    if base.is_empty() { "cmd".to_string() } else { base }
}

/// "Save as command" on the Terminal's line `line`, typed as `text`: its row opens with a free name.
pub fn name_line(w: Ws, line: u64, text: &str) {
    let name = untracked(|| free_name(w, &name_for(text)));
    batch(|| {
        w.cmds.saving_name.set(name);
        w.cmds.saving_bad.set(None);
        w.cmds.saving.set(Some(Saving { line, saved: None }));
    });
}

/// Save: the line named in the open row becomes a command of My commands whose one step
/// runs the shell line `run`.
/// Its name; `None` when it was refused, which the row says.
pub fn save_line(w: Ws, run: &str) -> Option<String> {
    let c = w.cmds;
    let line = c.saving.with_untracked(|s| s.as_ref().filter(|s| s.saved.is_none()).map(|s| s.line))?;
    // The file may have changed since it was last looked at.
    crate::commands::reload_now(w);
    let f = mine(w);
    let made = untracked(|| check_name(w, &c.saving_name.get())).and_then(|name| {
        let text = CmdText { name: name.clone(), about: "Saved from the Terminal".into(), run: vec![model::shell_step(run)], ..CmdText::default() };
        written(w, &[&f], || store::add(&f, &text))?;
        Ok(name)
    });
    match made {
        Ok(name) => {
            // What an earlier command of this name left in a tab is not this one's.
            forget(w, &name);
            w.did_in_place(Undo::Saved { file: f.clone(), name: name.clone() });
            c.saving.set(Some(Saving { line, saved: Some((f, name.clone())) }));
            Some(name)
        }
        Err(e) => {
            c.saving_bad.set(Some(e));
            None
        }
    }
}

/// Undo of the Terminal's saved row: the command goes, whatever was done since.
pub fn unsave(w: Ws, file: &Path, name: &str) {
    let step = Undo::Saved { file: file.to_path_buf(), name: name.to_string() };
    let as_kept: crate::ws::Undo = step.clone().into();
    w.undo_stack.update(|v| {
        // The files kept by the changes made after it have the command: those bring it back no more.
        let after = v.iter().rposition(|u| *u == as_kept).unwrap_or(0);
        for u in &mut v[after..] {
            if let crate::ws::Undo::Commands(u) = u {
                u.forget(file, name);
            }
        }
        v.retain(|u| *u != as_kept);
    });
    step.put_back(w);
}

/// Takes a saved line's command out of `file` again; the file's other commands stay as they are now.
pub(super) fn take_out(w: Ws, file: &Path, name: &str) -> Result<(), String> {
    written(w, &[file], || store::remove(file, name).map(|_| ()))?;
    close_tab(w, file, name);
    Ok(())
}

/// Edit of the Terminal's saved row: opens the command's tab.
pub fn edit_at(w: Ws, file: &Path, name: &str) {
    if let Some(c) = untracked(|| command_at(w, Some(file), name)) {
        edit(w, &c);
    }
}

/// Whether the newest change ⌘Z takes back is a line saved in the Terminal.
pub fn saved_last(w: Ws) -> bool {
    w.undo_stack.with(|v| matches!(v.last(), Some(crate::ws::Undo::Commands(Undo::Saved { .. }))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ticked_list_is_the_same_in_any_order() {
        assert!(same_items(&["a", "b"], &["b", "a"]));
        assert!(!same_items(&["a"], &["a", "b"]) && !same_items(&["a", "c"], &["a", "b"]));
    }

    #[test]
    fn a_line_is_saved_as_its_first_word() {
        assert_eq!(name_for("!tail -n 50 /srv/api/logs/worker.log"), "tail");
        assert_eq!(name_for("!/usr/bin/journalctl -u api"), "journalctl");
        assert_eq!(name_for("!./deploy.sh staging"), "deploy");
        assert_eq!(name_for("!python3.11 x.py"), "python311");
        assert_eq!(name_for("!~/.profile"), "profile");
        assert_eq!(name_for("!"), "cmd");
    }

    #[test]
    fn set_names_are_file_names() {
        assert!(set_name_ok("prod-ops"));
        assert!(!set_name_ok(""));
        assert!(!set_name_ok("../x"));
        assert!(!set_name_ok("a/b"));
    }
}
