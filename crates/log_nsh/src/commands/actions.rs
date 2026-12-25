//! What can be done with Terminal Commands and Sets: pins, undo, edit, Sets, import, Save as command.

use crate::command::ctx::Ctx;
use crate::ws::{Page, Ws};
use super::model::{CmdSet, SetKind, Source, TermCmd};
use nsh_core::prelude::*;
use std::path::{Path, PathBuf};
use serde_json::json;
use super::store::CmdText;
use crate::commands::Draft;
use crate::commands::add_set;
use crate::commands::model;
use crate::commands::store;

// ----- pins ------------------------------------------------------------------

fn pins_file() -> PathBuf {
    log_core::files::config_file::path("pinned-commands.txt")
}

pub(crate) fn load_pins() -> Vec<String> {
    std::fs::read_to_string(pins_file()).map(|t| t.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()).unwrap_or_default()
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
    log_core::files::config_file::write_to(&pins_file(), &text);
}

/// The pinned commands usable here, in the order pinned.
pub fn pins(w: Ws) -> Vec<TermCmd> {
    let all = crate::commands::all(w);
    w.cmds.pins.get().iter().filter_map(|n| all.iter().find(|c| &c.name == n).cloned()).collect()
}

// ----- undo ------------------------------------------------------------------

/// The files `fs` as they are now (to put back).
fn snapshot(fs: &[&Path]) -> Vec<(PathBuf, Option<String>)> {
    fs.iter().map(|f| (f.to_path_buf(), std::fs::read_to_string(f).ok())).collect()
}

/// Puts files back as they were (⌘Z, or the note's Undo).
pub fn restore(w: Ws, files: Vec<(PathBuf, Option<String>)>) {
    for (f, text) in files {
        match text {
            Some(t) => log_core::files::config_file::write_to(&f, &t),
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

/// Runs `change` on files `fs`; then says `done` with Undo (⌘Z), or why it failed.
pub(crate) fn change(w: Ws, fs: &[&Path], done: String, change: impl FnOnce() -> Result<(), String>) -> bool {
    match try_change(w, fs, done, change) {
        Ok(()) => true,
        Err(e) => {
            w.say(e);
            false
        }
    }
}

/// [`change`] that gives back why it failed instead of saying it.
pub(crate) fn try_change(w: Ws, fs: &[&Path], done: String, change: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    let before = snapshot(fs);
    match change() {
        Ok(()) => {
            crate::commands::reload_now(w);
            w.did(format!("{done} · Undo {}", crate::kit::key_label("mod+z")), crate::commands::Undo::Files(before));
            Ok(())
        }
        Err(e) => {
            // The first line only: the message may quote a part of the file.
            log::warn!("change commands failed: {}", e.lines().next().unwrap_or("").chars().take(200).collect::<String>());
            restore(w, before);
            Err(e)
        }
    }
}

// ----- what the dock and the tab show -------------------------------------------

pub fn sets(w: Ws) -> Vec<CmdSet> {
    w.cmds.loaded().with(|l| l.sets.clone())
}

/// The Set file a new command goes in: "My commands".
pub fn mine(w: Ws) -> PathBuf {
    w.cmds.loaded().with(|l| l.user.clone())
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

/// Opens the Commands tab of `c` (a built-in opens to read).
pub fn edit(w: Ws, c: &TermCmd) {
    let d = Draft {
        file: c.from.file().map(Path::to_path_buf),
        name: c.name.clone(),
        about: c.about.clone(),
        script: c.run.join("\n"),
        args: c.args.clone(),
        key: c.key.clone(),
        types: c.types.clone(),
        ask: c.ask,
        ..Draft::default()
    };
    // Its Set is unfolded in the dock, so the row of the tab that shows is seen.
    if w.cmds.folded.with_untracked(|f| f.contains(&d.file)) {
        w.cmds.folded.update(|f| {
            f.remove(&d.file);
        });
    }
    w.cmds.drafts.update(|m| {
        m.entry(c.name.clone()).or_insert(d);
    });
    crate::ws::show_page(w, Page::Command(c.name.clone()));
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
    let before = snapshot(&[f]);
    if let Err(e) = store::put(f, None, &text) {
        restore(w, before);
        return Err(e);
    }
    crate::commands::reload_now(w);
    // A filter that would hide the new command goes.
    let q = w.cmds.q.get_untracked().to_lowercase();
    if !q.is_empty() && !name.to_lowercase().contains(&q) {
        w.cmds.q.set(String::new());
    }
    // What an earlier command of this name left in a tab is not this one's.
    forget(w, &name);
    if let Some(c) = sets(w).into_iter().find(|s| s.file == f).and_then(|s| s.cmds.into_iter().find(|c| c.name == name)) {
        edit(w, &c);
    }
    w.did(format!("Added /{name} · Undo {}", crate::kit::key_label("mod+z")), crate::commands::Undo::Made { files: before, name });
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

/// Closes the Commands tab of a command that is gone.
pub(super) fn close_tab(w: Ws, name: &str) {
    crate::ws::close_page(w, &Page::Command(name.to_string()));
    forget(w, name);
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
    close_tab(w, &name);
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
    let label = sets(w).into_iter().find(|s| s.file == to).map(|s| s.label()).unwrap_or_default();
    let text = CmdText { name: c.name.clone(), args: c.args.clone(), about: c.about.clone(), run: c.run.clone(), key: c.key.clone(), types: c.types.clone(), ask: c.ask };
    let name = c.name.clone();
    let to2 = to.to_path_buf();
    try_change(w, &[&from, to], format!("/{name} moved to {label}"), || {
        store::put(&to2, None, &text)?;
        store::remove(&from, &name).map(|_| ())
    })?;
    w.cmds.drafts.update(|m| {
        if let Some(d) = m.get_mut(&name).filter(|d| d.file.as_ref() == Some(&from)) {
            d.file = Some(to.to_path_buf());
        }
    });
    Ok(())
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
    let name = free_name(w, &format!("{}-copy", c.name));
    let text = CmdText { name: name.clone(), args: c.args.clone(), about: c.about.clone(), run: c.run.clone(), key: String::new(), types: c.types.clone(), ask: c.ask };
    let f2 = f.clone();
    try_change(w, &[&f], format!("Made /{name} in {label}: change it there"), || store::put(&f2, None, &text))?;
    Ok(TermCmd { name, args: c.args.clone(), about: c.about.clone(), run: c.run.clone(), key: String::new(), types: c.types.clone(), ask: c.ask, from: to })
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

/// Create Set: a new named Set in this Project, run on the Devices ticked; a
/// command that asked for it (`+ New Set…` in its tab) moves into it.
pub fn create_set(w: Ws) {
    let c = w.cmds;
    let name = c.add_name.get_untracked().trim().to_string();
    if !set_name_ok(&name) || set_taken(w, &name) {
        return;
    }
    let devs = c.add_devs.get_untracked();
    // The same run as "Commands: Add Set…" with the name and Devices given.
    match add_set(&Ctx::shown(w).with_args(json!({ "name": name, "devices": devs }))) {
        Ok(_) => {
            c.add_open.set(false);
            c.add_name.set(String::new());
            c.add_devs.set(Vec::new());
            if let Some(cmd) = c.add_for.get_untracked() {
                c.add_for.set(None);
                if let Some(tc) = find(w, &cmd) {
                    move_into(w, &tc, &model::sets_dir().join(format!("{name}.toml")));
                }
            }
        }
        Err(e) => w.say(e),
    }
}

/// A command of this Project by name, wherever it is (a hidden one too).
pub fn find(w: Ws, name: &str) -> Option<TermCmd> {
    crate::commands::all(w).into_iter().find(|c| c.name == name).or_else(|| sets(w).into_iter().flat_map(|s| s.cmds).find(|c| c.name == name))
}

/// This Project's folder, or why there is none yet.
pub(super) fn project_root(w: Ws) -> Result<PathBuf, String> {
    w.cmds.loaded().with_untracked(|l| l.root.clone()).ok_or_else(|| format!("No Project here yet: open a log file from {} first", crate::kit::os_words::this_computer_lower_here()))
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
    let Some(root) = w.cmds.loaded().with(|l| l.root.clone()) else { return };
    let p: Vec<PathBuf> = set.projects.iter().filter(|x| **x != root).cloned().collect();
    let f = set.file.clone();
    change(w, &[&set.file], format!("{} is no longer in {}: Use a Set from another Project… brings it back", set.name, crate::commands::project_name(w)), || store::set_meta(&f, Some(&p), None));
}

/// Turns the Project `p` on or off for a named Set ("Used in").
pub fn flip_project(w: Ws, set: &CmdSet, p: &Path) {
    let mut v = set.projects.clone();
    match v.iter().position(|x| x == p) {
        Some(i) => {
            v.remove(i);
        }
        None => v.push(p.to_path_buf()),
    }
    let f = set.file.clone();
    change(w, &[&set.file], format!("{} is in {}", set.name, crate::kit::plural(v.len(), "Project")), || store::set_meta(&f, Some(&v), None));
}

/// Ticks or unticks a Device a Set runs on (none ticked: every Device).
pub fn flip_device(w: Ws, set: &CmdSet, d: &str) {
    let mut v = set.devices.clone();
    match v.iter().position(|x| x == d) {
        Some(i) => {
            v.remove(i);
        }
        None => v.push(d.to_string()),
    }
    let mut s2 = set.clone();
    s2.devices = v.clone();
    let f = set.file.clone();
    change(w, &[&set.file], format!("{} runs on {}", set.label(), s2.scope()), || store::set_meta(&f, None, Some(&v)));
}

/// Delete Set: its file goes, in every Project.
pub fn delete_set(w: Ws, set: &CmdSet) {
    let f = set.file.clone();
    change(w, &[&set.file], format!("Deleted {} and its commands, in every Project", set.name), || std::fs::remove_file(&f).map_err(|e| e.to_string()));
}

/// Export file…: the Set's file, copied to Downloads.
pub fn export_set(w: Ws, set: &CmdSet) {
    let to = crate::files::paths::downloads_dir().join(format!("{}.toml", set.name));
    match std::fs::read_to_string(&set.file).and_then(|t| std::fs::write(&to, t)) {
        Ok(()) => w.say(format!("Saved {}.toml to Downloads: a teammate drops it on their Commands dock", set.name)),
        Err(e) => {
            log::warn!("export commands failed: {} ({}): {}", set.name, to.display(), log_core::fail::describe(&e));
            w.say(format!("Could not save {}: {e}", to.display()));
        }
    }
}

/// Copy as text: the Set's file on the clipboard.
pub fn copy_set(w: Ws, set: &CmdSet) {
    let _ = set_clipboard_text(std::fs::read_to_string(&set.file).unwrap_or_default());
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
    let Some(root) = w.cmds.loaded().with(|l| l.root.clone()) else {
        return Err(format!("No Project here yet: open a log file from {} first", crate::kit::os_words::this_computer_lower_here()));
    };
    let base = model::set_name(path);
    let name = if set_taken(w, &base) { (2..).map(|i| format!("{base}-{i}")).find(|n| !set_taken(w, n)).expect("free") } else { base };
    let f = model::sets_dir().join(format!("{name}.toml"));
    let before = snapshot(&[&f]);
    let written = std::fs::create_dir_all(model::sets_dir()).and_then(|_| log_core::fs_util::write_atomic(&f, text.as_bytes())).map_err(|e| e.to_string()).and_then(|_| store::set_meta(&f, Some(&[root]), None));
    if let Err(e) = written {
        restore(w, before);
        return Err(e);
    }
    crate::commands::reload_now(w);
    let n = cmds.len();
    let warn: Vec<String> = w.cmds.loaded().with(|l| cmds.iter().filter_map(|c| l.cmds.iter().find(|x| x.name == c.name).filter(|x| x.from.file() != Some(&f)).map(|x| format!("/{} is hidden by the {}'s", c.name, l.set_of(&x.from).map(|s| s.label()).unwrap_or_default()))).collect());
    let count = crate::kit::plural(n, "command");
    // A warning comes first: the note may be cut at its end.
    let said = if warn.is_empty() {
        format!("Added {name}: {count}, used in {}", crate::commands::project_name(w))
    } else {
        format!("Added {name} ({count}): {}", warn.join(" · "))
    };
    w.did(said, crate::commands::Undo::Files(before));
    Ok(name)
}

/// Shows the Commands dock.
pub fn show_dock(w: Ws) {
    w.left.set(Some(crate::ws::LeftPanel::Commands));
}

// ----- Save this line as a command ---------------------------------------------

/// The name a typed `!` line is saved as: its first word.
pub fn name_for(line: &str) -> String {
    let first = line.trim_start_matches('!').split_whitespace().next().unwrap_or("cmd");
    let base: String = first.rsplit('/').next().unwrap_or(first).chars().filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_').collect();
    if base.is_empty() { "cmd".to_string() } else { base }
}

/// Save: the `!` line becomes a command of My commands.
pub fn save_line(w: Ws, line: &str, name: &str) {
    let name = name.trim().trim_start_matches('/').to_string();
    if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_') {
        return w.say("A command's name is letters, digits, - and _".into());
    }
    if find(w, &name).is_some() || model::builtins().iter().any(|b| b.name == name) {
        return w.say(format!("/{name} is already a command: choose another name"));
    }
    let f = mine(w);
    let text = CmdText { name: name.clone(), about: "Saved from the Terminal".into(), run: vec![line.trim_start_matches('!').trim().to_string()], ..CmdText::default() };
    let f2 = f.clone();
    if change(w, &[&f], format!("Saved /{name}: type it here, or double-click it in the Commands dock"), || store::put(&f2, None, &text)) {
        w.cmds.saving.set(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_saved_as_its_first_word() {
        assert_eq!(name_for("!tail -n 50 /srv/api/logs/worker.log"), "tail");
        assert_eq!(name_for("!/usr/bin/journalctl -u api"), "journalctl");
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
