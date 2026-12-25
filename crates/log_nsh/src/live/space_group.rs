//! Commands on Log Spaces (openspec agent-group-mcp, tasks 4.5 and 5.8):
//! the Log Space group: Rename,
//! Add Files, Remove File, Log Format, Read Files Again. Each one runs on
//! the Log Space of the View of its [`Ctx`] (an Agent Tab's in the
//! background too: a Log Space is one for every tab on it), or on the one
//! its `space` argument names.
//!
//! The dialogs ask for what an agent gives as `args`: Open Files' picker
//! and Rename's card, once confirmed, call the same function with the
//! `args` filled in (one path). The Commands that mean nothing without
//! `args` are left out of the Command Palette (`palette: false`).

use crate::spaces::actions::{Target, folder_files};
use crate::command::args::{Arg, ArgKind};
use crate::command::ctx::{Ctx, NO_LOG};
use crate::command::Command;
use crate::spaces::entry::{SpaceEntry, SpaceKind};
use log_core::log_format::FormatChoice;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::rc::Rc;

/// The `space` argument of the Log Space Commands.
const SPACE: Arg = Arg::optional("space", ArgKind::Int, "The Log Space's id (left out: the one the target's tab shows).");

const RENAME_ARGS: &[Arg] = &[
    Arg::required("name", ArgKind::Text, "The new name."),
    Arg::optional("file", ArgKind::Int, "Rename this file of the Log Space (its place, from 0) instead of the Log Space; the file on disk keeps its name."),
    SPACE,
];

const ADD_ARGS: &[Arg] = &[
    Arg::required("paths", ArgKind::Paths, "Files or folders on this computer to add (a folder: every file in it)."),
    Arg::optional("names", ArgKind::Texts, "Each file's name in the Log Space, in the order of `paths`."),
    SPACE,
];

const REMOVE_ARGS: &[Arg] = &[Arg::required("file", ArgKind::Int, "The file to take out (its place in the Log Space, from 0); the file on disk is unchanged."), SPACE];

const FORMAT_ARGS: &[Arg] = &[
    Arg::required("format", ArgKind::Text, "A Log Format's name or id (get_state with include log_formats lists them), or \"Auto-detect\"."),
    Arg::optional("file", ArgKind::Int, "Set this file's Log Format (its place, from 0) instead of the Log Space's: in a Log Space of several files the Source File's Log Format it reads with when shown alone, in one of a single file the file's own."),
    Arg::optional("every", ArgKind::Bool, "Also use this Log Format as the Source File's Log Format of every file, like \"Use ‹format› for every file\"; false keeps their formats. Never shows a card."),
    SPACE,
];

const RELOAD_ARGS: &[Arg] = &[
    Arg::optional("from_device", ArgKind::Bool, "Remote Copies are read again from their Device first (default true; needs Allow devices and the Device's box); false reads only what is on this computer."),
    SPACE,
];

const MOVE_ARGS: &[Arg] = &[Arg::required("space", ArgKind::Int, "The Log Space's id."), Arg::required("index", ArgKind::Int, "Its new place in the Log Spaces dock, from 0.")];

const MOVE_FILE_ARGS: &[Arg] = &[Arg::required("file", ArgKind::Int, "The file to move (its place in the Log Space, from 0)."), Arg::required("index", ArgKind::Int, "The place of the file it goes onto (from 0); a Rotation Chain moves whole."), SPACE];

const ROW_ORDER_ARGS: &[Arg] = &[
    Arg::required("order", ArgKind::OneOf(&["as_received", "by_time", "by_file", "auto"]), "as_received: Live only; auto: Static only."),
    SPACE,
];

const NUMBERING_ARGS: &[Arg] = &[Arg::required("higher_is", ArgKind::OneOf(&["older", "newer"]), "Which way the numbers of a Rotation Chain count (app.log.2 older than app.log.1, or newer)."), SPACE];

const SORT_ARGS: &[Arg] = &[Arg::required("by", ArgKind::OneOf(&["added", "name"]), "The order of the files in the Log Space's row."), SPACE];

const LOCATE_ARGS: &[Arg] = &[
    Arg::required("file", ArgKind::Int, "The missing file (its place in the Log Space, from 0)."),
    Arg::required("path", ArgKind::Path, "Where the file is now (on this computer)."),
    SPACE,
];

const ALONE_ARGS: &[Arg] = &[Arg::required("file", ArgKind::Int, "The file (its place in the Log Space, from 0)."), SPACE];

const SHOW_ARGS: &[Arg] = &[
    Arg::required("space", ArgKind::Int, "The Log Space's id (get_state lists them)."),
    Arg::optional("file", ArgKind::Int, "Show this file of it alone (its place, from 0) instead of the whole Log Space."),
];

const SWITCH_ARGS: &[Arg] = &[
    Arg::optional("index", ArgKind::Int, "The tab's place in the tab bar, from 0 (an Agent Tab is not the user's)."),
    Arg::optional("space", ArgKind::Int, "Or: the Log Space's id; its tab that is open shows."),
];

/// The Log Space group's Commands (Open Files… is the Workspace's, in `palette_ui::builtin`).
pub fn commands() -> Vec<Command> {
    let v = |id: &'static str, title: &'static str, run: fn(&Ctx) -> Result<Value, String>| Command { log_only: true, ..Command::view(id, "Log Space", title, run) };
    vec![
        Command { asks: true, args: RENAME_ARGS, ..v("log_space.rename", "Rename…", rename) },
        Command { asks: true, args: ADD_ARGS, ..v("log_space.add_files", "Add Files…", add_files) },
        Command { args: REMOVE_ARGS, palette: false, ..v("log_space.remove_file", "Remove File", remove_file) },
        Command { args: FORMAT_ARGS, palette: false, ..v("log_space.set_format", "Set Log Format", set_format) },
        Command { args: RELOAD_ARGS, ..v("log_space.reload", "Read Files Again", reload) },
    ]
}

// ----- helpers of the arguments (Open Files… is the Workspace's, in `shell/cmds.rs`) ----------
/// Commands for the Log Spaces dock and menu, and the user's tabs. Added to
/// the registry once, by `lib.rs`; all take `args` and are left out of the
/// Command Palette (`palette: false`): they mean nothing without.
pub fn register(w: crate::ws::Ws) {
    let v = |id: &'static str, title: &'static str, run: fn(&Ctx) -> Result<Value, String>| Command { log_only: true, palette: false, ..Command::view(id, "Log Space", title, run) };
    w.palette.add(Command { args: MOVE_ARGS, log_only: false, ..v("log_space.move", "Move Log Space", move_space) });
    w.palette.add(Command { args: MOVE_FILE_ARGS, ..v("log_space.move_file", "Move File", move_file) });
    w.palette.add(Command { args: ROW_ORDER_ARGS, ..v("log_space.set_row_order", "Row Order", set_row_order) });
    w.palette.add(Command { args: NUMBERING_ARGS, ..v("log_space.rotated_numbering", "Rotated Files Numbering", rotated_numbering) });
    w.palette.add(Command { args: SORT_ARGS, ..v("log_space.sort_files", "Sort Files By", sort_files) });
    w.palette.add(Command { args: LOCATE_ARGS, ..v("log_space.locate", "Locate File", locate) });
    w.palette.add(Command { args: ALONE_ARGS, ..v("log_space.open_file_alone", "Open in New Log Space", open_file_alone) });
    // The user's tab: refused for an Agent Tab as `target` (`mcp::cmds::USER_TAB_ONLY`).
    let win = |id: &'static str, title: &'static str, args: &'static [Arg], run: fn(&Ctx) -> Result<Value, String>| Command { args, palette: false, ..Command::view(id, "Workspace", title, run) };
    w.palette.add(win("workspace.show", "Show Log Space", SHOW_ARGS, show));
    w.palette.add(win("workspace.switch_tab", "Switch Tab", SWITCH_ARGS, switch_tab));
}

// ----- Open Files… ------------------------------------------------------------

/// `paths` as files on this computer: `~/` expanded, each one there (else
/// `Err` names those that are not), a folder giving its files (`folders`).
pub(crate) fn files_of(cx: &Ctx, folders: bool) -> Result<Vec<PathBuf>, String> {
    let given: Vec<String> = cx.arg("paths").and_then(Value::as_array).map(|a| a.iter().filter_map(|p| p.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let mut files = Vec::new();
    let mut missing = Vec::new();
    for g in given {
        let p = crate::files::paths::expand(g.trim());
        if p.is_dir() && folders {
            files.extend(folder_files(&p));
        } else if p.is_file() {
            files.push(p);
        } else if p.is_dir() {
            return Err(format!("{g} is a folder: give its files"));
        } else {
            missing.push(g);
        }
    }
    if !missing.is_empty() {
        return Err(format!("no file at {}", missing.join(", ")));
    }
    if files.is_empty() {
        return Err("nothing to open: no files there".into());
    }
    Ok(files)
}

pub(crate) fn names_arg(cx: &Ctx) -> Vec<String> {
    cx.arg("names").and_then(Value::as_array).map(|a| a.iter().filter_map(|n| n.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

pub(crate) fn int_arg(cx: &Ctx, name: &str) -> Option<i64> {
    cx.arg(name).and_then(Value::as_i64)
}

// ----- the Log Space group ----------------------------------------------------

/// The Log Space a Command acts on: `space`, else the one the View shows.
fn space_of(cx: &Ctx) -> Result<SpaceEntry, String> {
    let id = match int_arg(cx, "space") {
        Some(id) => id as u64,
        None => cx.tab_view()?.file.with_untracked(|f| f.as_ref().map(|f| f.id)).ok_or(NO_LOG)?,
    };
    cx.w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).cloned()).ok_or_else(|| format!("there is no Log Space {id}"))
}

/// The `index` argument as a place below `n`.
fn place_of(cx: &Ctx, n: usize) -> Result<usize, String> {
    let i = int_arg(cx, "index").ok_or("missing `index`")?;
    usize::try_from(i).ok().filter(|&i| i < n).ok_or_else(|| format!("`index` is from 0 to {}", n.saturating_sub(1)))
}

/// File `file` of `e`, checked: its place.
fn file_of(e: &SpaceEntry, i: i64) -> Result<usize, String> {
    place_in(&e.name, e.sources.len(), i)
}

/// `i` as the place of one of the `n` files of the Log Space `name`.
fn place_in(name: &str, n: usize, i: i64) -> Result<usize, String> {
    usize::try_from(i).ok().filter(|&i| i < n).ok_or_else(|| format!("{name} has {n} files: `file` is from 0 to {}", n.saturating_sub(1)))
}

/// Rename…: the Log Space (or its file `file`) is called `name`. Without
/// `name` the Rename card asks; its Enter calls this again with it.
pub(crate) fn rename(cx: &Ctx) -> Result<Value, String> {
    let e = space_of(cx)?;
    let t = match int_arg(cx, "file") {
        Some(i) => Target::File(e.id, file_of(&e, i)?),
        None => Target::Space(e.id),
    };
    let Some(new) = cx.text("name").map(str::trim) else {
        crate::spaces::ask::rename(cx.window()?, t, crate::spaces::ask::Place::Window);
        return Ok(Value::Null);
    };
    if new.is_empty() {
        return Err("`name` is empty".into());
    }
    if let Target::File(..) = t {
        if e.loaded.is_none() {
            return Err(format!("{} is not open: its files' names change while a tab reads it", e.name));
        }
    }
    super::space_ops::rename(cx.w, t, new.to_string());
    Ok(json!({ "space": e.id, "name": new }))
}

/// Add Files…: `paths` join the Static Log Space, which reads them with
/// the files it has. Without, the Open picker with it picked as where the
/// files go (its Open reads them the same way).
fn add_files(cx: &Ctx) -> Result<Value, String> {
    let e = space_of(cx)?;
    if e.kind == SpaceKind::Live {
        return Err(format!("{} is Live: it follows files (Live: Follow other files…)", e.name));
    }
    if cx.arg("paths").is_none() {
        crate::files::picker::actions::open_picker_into(cx.window()?, e.id);
        return Ok(Value::Null);
    }
    let files = files_of(cx, true)?;
    let shown: Vec<String> = files.iter().map(|p| p.display().to_string()).collect();
    super::open_picker::open_local(cx.w, files, Some(e.id), None, names_arg(cx));
    Ok(json!({ "space": e.id, "adding": shown }))
}

/// Remove File: file `file` leaves the Log Space (it stays on disk). A
/// Static one reads the others again; a Live one stops following it, as its
/// menu does.
fn remove_file(cx: &Ctx) -> Result<Value, String> {
    let e = space_of(cx)?;
    // A Live one: the files it follows (a Live Glob is one source that brings several).
    let followed = cx.w.live.info.with_untracked(|m| m.get(&e.id).map(|info| info.files.iter().map(|f| f.name.clone()).collect::<Vec<_>>()));
    if let Some(files) = followed {
        let i = place_in(&e.name, files.len(), int_arg(cx, "file").ok_or("missing `file`")?)?;
        if files.len() < 2 {
            return Err(format!("{} has one file: remove the Log Space instead (Workspace: Remove Log Space)", e.name));
        }
        if !super::remove_file(cx.w, e.id, i) {
            return Err(format!("{} is not read now: open a tab on it first", e.name));
        }
        return Ok(json!({ "space": e.id, "removed": files[i] }));
    }
    let i = file_of(&e, int_arg(cx, "file").ok_or("missing `file`")?)?;
    if e.sources.len() < 2 {
        return Err(format!("{} has one file: remove the Log Space instead (Workspace: Remove Log Space)", e.name));
    }
    if e.loaded.is_none() {
        return Err(format!("{} is not open: open a tab on it first", e.name));
    }
    let name = e.names.get(i).cloned().unwrap_or_default();
    crate::spaces::actions::remove_file(cx.w, e.id, i);
    Ok(json!({ "space": e.id, "removed": name }))
}

/// Set Log Format: the Log Space reads with `format`, as its Log Format menu
/// sets it, and what reads with it is read again; with `every` true every
/// file also takes it as its Source File's Log Format ("Use ‹format› for every
/// file"), false keeps theirs, and no card asks (ADR-0029). `file` in a Log
/// Space of several files: that file's Source File's Log Format (read when it
/// shows alone); a Log Space of one file: that file's own (ADR-0022).
fn set_format(cx: &Ctx) -> Result<Value, String> {
    use super::format_apply::Every;
    let e = space_of(cx)?;
    let typed = cx.text("format").map(str::trim).ok_or("missing `format`")?;
    let lib = crate::formats::library();
    let (choice, what) = if typed.eq_ignore_ascii_case("Auto-detect") {
        (FormatChoice::AutoDetect, "Auto-detect".to_string())
    } else {
        let f = lib.iter().find(|f| f.name == typed || f.id == typed).or_else(|| lib.iter().find(|f| f.name.eq_ignore_ascii_case(typed))).ok_or_else(|| format!("there is no Log Format \"{typed}\""))?;
        (FormatChoice::Format(f.id.clone()), f.name.clone())
    };
    let every = cx.flag("every").unwrap_or(false);
    let file = match int_arg(cx, "file") {
        Some(i) => Some(file_of(&e, i)?),
        // One file: its own Log Format (ADR-0022).
        None if e.sources.len() == 1 => Some(0),
        None => None,
    };
    match file {
        // Several files: the Source File's Log Format of that file (ADR-0029).
        Some(i) if e.sources.len() > 1 => super::format_apply::set_source_format(cx.w, e.id, i, choice),
        Some(i) => {
            let path = super::format_apply::own_format_path(cx.w, e.id).ok_or_else(|| format!("file {i} of {} is not on this computer", e.name))?;
            super::format_apply::set_file_format(cx.w, &path, choice);
        }
        None => super::format_apply::set_space_format(cx.w, e.id, choice, if every { Every::Yes } else { Every::No }),
    }
    Ok(json!({ "space": e.id, "format": what, "file": file, "every": file.is_none() && every }))
}

/// Read Files Again: a Static Log Space's files are read again as they are
/// on disk now (a Live one follows them already). Its Remote Copies are read
/// again from their Device first, as Reload does (`from_device`, default
/// true): an agent needs Allow devices and each Device's box for that.
fn reload(cx: &Ctx) -> Result<Value, String> {
    let e = space_of(cx)?;
    if e.kind == SpaceKind::Live {
        return Err(format!("{} is Live: it follows its files as they grow", e.name));
    }
    if e.loaded.is_none() {
        return Err(format!("{} is not open: opening a tab on it reads it", e.name));
    }
    let copies: Vec<usize> = if cx.flag("from_device").unwrap_or(true) { (0..e.sources.len()).filter(|&i| crate::spaces::remote_copies::remote_copy_of(cx.w, e.id, i).is_some()).collect() } else { Vec::new() };
    if !copies.is_empty() {
        if cx.actor.is_some() {
            for i in &copies {
                if let Some((device, ..)) = crate::spaces::remote_copies::remote_copy_of(cx.w, e.id, *i) {
                    crate::devices::cmds::agent_gate(cx.w, Some(device.as_str()))?;
                }
            }
        }
        // Its end reads the Log Space again.
        crate::spaces::remote_copies::reload_copies(cx.w, e.id, copies.clone());
        return Ok(cx.note(format!("Reloading {} Remote Copies of {} from their Device", copies.len(), e.name)));
    }
    crate::spaces::open::load_planned(cx.w, e.id, false, Rc::new(|e: &SpaceEntry| Some(e.clone())));
    Ok(cx.note(format!("Reading {} again", e.name)))
}

// ----- the dock and the menu --------------------------------------------------

/// Move Log Space: `space` goes to place `index` of the dock (kept in `spaces.json`).
fn move_space(cx: &Ctx) -> Result<Value, String> {
    let id = int_arg(cx, "space").ok_or("missing `space`")? as u64;
    let n = cx.w.spaces.with_untracked(|v| v.len());
    if crate::spaces::show::name_of(cx.w, id).is_none() {
        return Err(format!("there is no Log Space {id}"));
    }
    let to = place_of(cx, n)?;
    crate::spaces::actions::move_space(cx.w, id, to);
    Ok(json!({ "space": id, "index": to }))
}

/// Move File: file `file` takes the place of file `index`, as dragging it
/// onto that file does; the Log Space is built again with the new order.
fn move_file(cx: &Ctx) -> Result<Value, String> {
    let e = space_of(cx)?;
    let n = e.sources.len();
    if n < 2 {
        return Err(format!("{} has one file", e.name));
    }
    let file = file_of(&e, int_arg(cx, "file").ok_or("missing `file`")?)?;
    let over = place_of(cx, n)?;
    crate::live::space_ops::move_file(cx.w, e.id, file, over);
    Ok(json!({ "space": e.id, "file": file, "index": over }))
}

/// Row order ▸: the Log Space is built again in that Row Order (a Log Space of several files only, as its menu).
fn set_row_order(cx: &Ctx) -> Result<Value, String> {
    use log_core::row_order::RowOrder;
    let e = space_of(cx)?;
    if e.sources.len() < 2 {
        return Err(format!("{} has one file: Row Order is for several", e.name));
    }
    let word = cx.text("order").ok_or("missing `order`")?;
    let order = match word {
        "as_received" => RowOrder::Received,
        "by_time" => RowOrder::Time,
        "by_file" => RowOrder::File,
        "auto" => RowOrder::Auto,
        _ => return Err(format!("`order` \"{word}\" is none of as_received, by_time, by_file, auto")),
    };
    if !order.allowed(e.kind == SpaceKind::Live) {
        return Err(format!("{} is {}: it cannot be ordered {word}", e.name, if e.kind == SpaceKind::Live { "Live (not auto)" } else { "Static (not as_received)" }));
    }
    if !crate::live::space_ops::set_row_order(cx.w, e.id, order) {
        return Err("the rows could not be put in that order".into());
    }
    Ok(json!({ "space": e.id, "order": word }))
}

/// "Rotated files: Higher number is older / newer".
fn rotated_numbering(cx: &Ctx) -> Result<Value, String> {
    use log_core::row_order::RotationNumbering;
    let e = space_of(cx)?;
    if e.sources.len() < 2 {
        return Err(format!("{} has one file: a Rotation Chain is several", e.name));
    }
    let word = cx.text("higher_is").ok_or("missing `higher_is`")?;
    let n = match word {
        "older" => RotationNumbering::HigherIsOlder,
        "newer" => RotationNumbering::HigherIsNewer,
        _ => return Err(format!("`higher_is` \"{word}\" is neither older nor newer")),
    };
    if !crate::live::space_ops::set_rotation_numbering(cx.w, e.id, n) {
        return Err("the rotated files could not be numbered that way".into());
    }
    Ok(json!({ "space": e.id, "higher_is": word }))
}

/// Sort files by ▸ Added or Name.
fn sort_files(cx: &Ctx) -> Result<Value, String> {
    use crate::spaces::entry::FileSort;
    let e = space_of(cx)?;
    if e.sources.len() < 2 {
        return Err(format!("{} has one file", e.name));
    }
    let word = cx.text("by").ok_or("missing `by`")?;
    let by = match word {
        "added" => FileSort::Added,
        "name" => FileSort::Name,
        _ => return Err(format!("`by` \"{word}\" is neither added nor name")),
    };
    crate::live::space_ops::sort_files(cx.w, e.id, by);
    Ok(json!({ "space": e.id, "by": word }))
}

/// Locate…: file `file`, not found when the Log Space was read, is read from
/// `path` from now on (the Log Space is read again; the name stays).
fn locate(cx: &Ctx) -> Result<Value, String> {
    let e = space_of(cx)?;
    let i = file_of(&e, int_arg(cx, "file").ok_or("missing `file`")?)?;
    let sp = crate::spaces::show::loaded_space_untracked(cx.w, e.id).ok_or_else(|| format!("{} is not open: open a tab on it first", e.name))?;
    if !sp.space.files.get(i).is_some_and(|f| f.missing) {
        return Err(format!("file {i} of {} is not missing", e.name));
    }
    let path = crate::files::paths::expand(cx.text("path").ok_or("missing `path`")?.trim());
    if !path.is_file() {
        return Err(format!("no file at {}", path.display()));
    }
    crate::spaces::actions::locate(cx.w, e.id, i, path.clone());
    Ok(json!({ "space": e.id, "file": i, "path": path.display().to_string() }))
}

/// Open in new Log Space: file `file` of a Log Space of several opens as a
/// Log Space of its own, keeping the Log Format it reads alone with.
fn open_file_alone(cx: &Ctx) -> Result<Value, String> {
    let e = space_of(cx)?;
    let i = file_of(&e, int_arg(cx, "file").ok_or("missing `file`")?)?;
    if e.sources.len() < 2 {
        return Err(format!("{} has one file already", e.name));
    }
    let sp = crate::spaces::show::loaded_space_untracked(cx.w, e.id).ok_or_else(|| format!("{} is not open: open a tab on it first", e.name))?;
    let f = sp.space.files.get(i).filter(|f| !f.missing).ok_or_else(|| format!("file {i} of {} is missing: locate it first", e.name))?;
    let name = f.name.clone();
    crate::live::format_apply::open_file_in_new_space(cx.w, e.id, i, f.path.clone(), name.clone());
    Ok(json!({ "space": e.id, "file": i, "name": name }))
}

// ----- the user's tab ---------------------------------------------------------

/// A Live Log Space nothing reads is followed again when it shows, which
/// connects to its Devices: an agent needs Allow devices and each one's box.
pub(crate) fn gate_reopen(cx: &Ctx, id: u64) -> Result<(), String> {
    if cx.actor.is_some() && (crate::live::is_asleep(id) || crate::spaces::show::loaded_space_untracked(cx.w, id).is_none()) {
        for d in crate::live::reopen_devices(cx.w, id) {
            crate::devices::cmds::agent_gate(cx.w, Some(d.as_str()))?;
        }
    }
    Ok(())
}

/// Show: the Log Space `space` (or its file `file` alone) shows in the
/// user's tab, as a click on its row in the dock does: its tab, or a new one,
/// read again first when no tab had it.
fn show(cx: &Ctx) -> Result<Value, String> {
    let id = int_arg(cx, "space").ok_or("missing `space`")? as u64;
    let e = cx.w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).cloned()).ok_or_else(|| format!("there is no Log Space {id}"))?;
    let part = match int_arg(cx, "file") {
        Some(i) => Some(file_of(&e, i)?),
        None => None,
    };
    gate_reopen(cx, id)?;
    crate::spaces::agent_groups::follow_off(cx.w);
    crate::live::open_entry::open_entry(cx.w, id, part);
    Ok(json!({ "space": id, "name": e.name, "file": part }))
}

/// Switch tab: tab `index` of the tab bar, or the open tab of Log Space
/// `space`, shows; only the user's tabs.
fn switch_tab(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let tabs: Vec<crate::spaces::entry::TabRef> = w.tabs.with_untracked(|v| v.clone());
    let i = match (int_arg(cx, "index"), int_arg(cx, "space")) {
        (Some(i), _) => usize::try_from(i).ok().filter(|&i| i < tabs.len()).ok_or_else(|| format!("there are {} tabs: `index` is from 0 to {}", tabs.len(), tabs.len().saturating_sub(1)))?,
        (None, Some(id)) => tabs.iter().position(|t| t.is_user() && t.space == id as u64 && t.part.is_none()).ok_or_else(|| format!("Log Space {id} has no open tab (workspace.show opens it)"))?,
        (None, None) => return Err("give `index` or `space`".into()),
    };
    if !tabs[i].is_user() {
        return Err("that is an Agent Tab: only the user's tabs switch here".into());
    }
    // As a click on the tab: from a page back to the tab it covered.
    if crate::spaces::show::shown_tab(w) == Some(i) {
        w.page.set(None);
    } else {
        gate_reopen(cx, tabs[i].space)?;
        crate::spaces::agent_groups::follow_off(w);
        // A user's tab: what `view::tabs::activate_tab` does for one.
        crate::diagnostics::activity::record("switch-tab", format!("tab {} of {}", i + 1, tabs.len()));
        crate::live::open_entry::open_entry(w, tabs[i].space, tabs[i].part);
    }
    Ok(json!({ "index": i, "space": tabs[i].space, "file": tabs[i].part }))
}
