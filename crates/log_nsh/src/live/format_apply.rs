//! Applying a Log Format to a Log Space or a file: the status bar's Log Format button, the menus that pick one
//! (Log Space menu, file rows), reading the Log Spaces again with it, and its Undo. It writes the Log Space's
//! format (`SpaceEntry::format`, a Live Log Space's `set_format`), so it is `live/`'s (ADR 0048 R12); the editor
//! screen of one Log Format stays in `formats/`, which sits below the Log Spaces and gets what it asks of them
//! through [`apply`].

use crate::command::args::{Arg, ArgKind};
use crate::command::ctx::Ctx;
use crate::formats;
use crate::formats::editor::{Apply, Origin, open_from};
use crate::spaces::{CONTENTS_LABELS, RULER_BUCKETS, SharedSpace};
use crate::spaces::timeline::Space;
use crate::ws::*;
use log_core::log_format::{FormatChoice, LogFormat, alone_format};
use log_core::prefs::SetPage;
use nsh_core::prelude::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

/// The Commands of this file: "Log Format: Edit for This File…", the editor of a Log Format on the window (a page of its own; a menu to pick from first, sometimes).
pub fn commands() -> Vec<crate::command::Command> {
    use crate::command::{Command, Scope};
    use crate::formats::editor;
    vec![
        Command { log_only: true, asks: true, args: EDIT_ARGS, scope: Scope::Window, ..Command::view("log_format.edit_this", "Log Format", "Edit for This File…", edit_this) },
        // What an agent does with Log Formats (the editor's New, fields and Save, Telemetry, Preview): saved at once.
        Command { args: editor::NEW_ARGS, palette: false, ..Command::view("log_format.new", "Log Format", "New Log Format", |cx| editor::new_format_cmd(cx, reread)) },
        Command { args: editor::EDIT_FORMAT_ARGS, palette: false, ..Command::view("log_format.edit", "Log Format", "Edit Log Format", |cx| editor::edit_format(cx, reread)) },
        Command { args: editor::PREVIEW_ARGS, palette: false, ..Command::view("log_format.preview", "Log Format", "Preview Log Format", editor::preview_cmd) },
        Command { args: editor::SET_READER_ARGS, palette: false, ..Command::view("log_format.set_reader", "Log Format", "Set Telemetry Reader", |cx| editor::set_reader_cmd(cx, reread)) },
    ]
}

/// What the Log Format editor asks of the Log Spaces (the shell passes it to the page).
pub fn apply() -> Apply {
    Apply { choose_space_format, choose_source_format, reread }
}

/// The Log Space `id` as read, when it has several files (its own Log Format reads them).
pub(crate) fn merged_space(w: Ws, id: u64) -> Option<SharedSpace> {
    crate::spaces::show::loaded_space_untracked(w, id).filter(|s| s.space.is_merged())
}

/// The Log Format the shown Log Space reads with (ADR-0022): the file's own
/// in a Log Space of one file, the Log Space's in one of several (a file of
/// it shown alone too). None: Auto-detect.
pub fn space_format(w: Ws) -> Option<String> {
    w.fmt.lib().get();
    // A file Shown Alone (`part` Some): its `Space` is the one built for that
    // file, so its `reading.format` is what that file reads with alone. Else
    // the Log Space's, or the file's own in one of a single file.
    w.file.with(|f| f.as_ref().and_then(|sp| sp.space.reading.format.as_ref().map(|f| f.name.clone())))
}

/// The status bar's Log Format button: the format the shown Log Space reads with.
pub fn open_space_format(w: Ws) {
    let Some((id, part)) = w.file.with_untracked(|f| f.as_ref().map(|f| (f.id, f.part))) else { return };
    if merged_space(w, id).is_some() {
        // A file Shown Alone: the format it reads alone with (ADR-0029), not the Log Space's.
        if let Some(i) = part {
            return open_source_log_format(w, id, i);
        }
        return open_space_log_format(w, id);
    }
    match untracked(|| space_format(w)) {
        Some(name) => open_from(w, &name, None),
        None => w.open_settings(SetPage::Formats),
    }
}

/// What "Log Format: Edit for This File…" takes instead of asking.
const EDIT_ARGS: &[Arg] = &[Arg::required("format", ArgKind::Text, "The Log Format whose editor opens, by name or id (get_state with include log_formats lists them).")];

/// Log Format: Edit for This File…: the editor of `format` opens (said to
/// be the Log Space's own when the Log Space shown reads several files).
/// Without (a Shortcut, the Command Palette), the editor of the format the
/// Log Space shown reads with, or the formats to pick one from
/// ([`open_space_format`]). A page of the window: only on the View shown.
/// To make a Log Space read with a format: "Log Space: Set Log Format".
pub fn edit_this(cx: &Ctx) -> Result<Value, String> {
    let w = cx.window()?;
    let Some(typed) = cx.text("format").map(str::trim) else {
        open_space_format(w);
        return Ok(Value::Null);
    };
    let lib = formats::library();
    let f = lib.iter().find(|f| f.name == typed || f.id == typed).or_else(|| lib.iter().find(|f| f.name.eq_ignore_ascii_case(typed))).ok_or_else(|| format!("there is no Log Format \"{typed}\""))?;
    open_from(w, &f.name, edit_origin(w, &f.id));
    Ok(json!({ "format": f.name }))
}

/// Where the editor of the format `format_id` is opened from, when what shows
/// reads with it in a Log Space of several files: the Log Space itself, or
/// (while a file is Shown Alone) that file.
fn edit_origin(w: Ws, format_id: &str) -> Option<Origin> {
    let (id, part, reads) = w.file.with_untracked(|f| f.as_ref().map(|f| (f.id, f.part, f.space.reading.format.as_ref().is_some_and(|x| x.id == format_id))))?;
    if !reads || merged_space(w, id).is_none() {
        return None;
    }
    Some(match part {
        Some(i) => Origin::File(id, i),
        None => Origin::Space(id),
    })
}

/// The chip while file `i` of the Log Space `id` is Shown Alone: the editor of
/// the format it reads alone with, saying so; while that is Auto-detect, the
/// formats to pick one from.
pub fn open_source_log_format(w: Ws, id: u64, i: usize) {
    match untracked(|| space_format(w)) {
        Some(name) => open_from(w, &name, Some(Origin::File(id, i))),
        None => choose_source_format(w, id, i),
    }
}

/// "Log Format…" of a Log Space of several files: the editor of its own Log
/// Format, saying so; while it reads by Auto-detect, the formats to pick one from.
pub fn open_space_log_format(w: Ws, id: u64) {
    let Some(sp) = merged_space(w, id) else { return };
    match sp.space.reading.format.as_ref() {
        Some(f) => open_from(w, &f.name.clone(), Some(Origin::Space(id))),
        None => choose_space_format(w, id),
    }
}

/// The status bar's Log Format button: a menu of Auto-detect and the formats the
/// shown Log Space (or file) reads with, the current one checked, and the way to
/// the editor of that format (the Log Formats page of Settings for Auto-detect) at its end.
pub fn choose_shown_format(w: Ws) {
    let Some((id, part)) = w.file.with_untracked(|f| f.as_ref().map(|f| (f.id, f.part))) else { return };
    let mut items = if merged_space(w, id).is_some() {
        match part {
            Some(i) => source_format_items(w, id, i),
            None => space_format_items(w, id),
        }
    } else {
        match w.file.with_untracked(|f| f.as_ref().and_then(|f| f.space.files.first().map(|x| x.path.clone()))) {
            Some(path) => file_format_items(w, &path),
            None => Vec::new(),
        }
    };
    items.push(nsh_core::element::desktop::MenuItem::separator());
    items.push(nsh_core::element::desktop::MenuItem::new("Log Format settings…").on_select(move || open_space_format(w)));
    let _ = nsh_core::element::desktop::popup_menu(items);
}

/// The formats a Log Space of several files can read with, the one it reads with checked.
pub fn choose_space_format(w: Ws, id: u64) {
    let _ = nsh_core::element::desktop::popup_menu(space_format_items(w, id));
}

/// Auto-detect and every Log Format, `now` (a format's id; None: Auto-detect) checked; `pick` sets one.
fn format_items(now: Option<String>, pick: impl Fn(log_core::log_format::FormatChoice) + Clone + 'static) -> Vec<nsh_core::element::desktop::MenuItem> {
    use nsh_core::element::desktop::MenuItem;
    let p = pick.clone();
    let mut items = vec![MenuItem::new("Auto-detect").checked(now.is_none()).on_select(move || p(FormatChoice::AutoDetect))];
    for f in formats::library() {
        let on = now.as_deref() == Some(f.id.as_str());
        let (choice, p) = (FormatChoice::Format(f.id.clone()), pick.clone());
        items.push(MenuItem::new(f.name.clone()).checked(on).on_select(move || p(choice.clone())));
    }
    items
}

/// The Log Format submenu of a Log Space of several files: the format it reads every file with.
pub fn space_format_items(w: Ws, id: u64) -> Vec<nsh_core::element::desktop::MenuItem> {
    // A Live Log Space says what it reads with itself, tab or not.
    let now = crate::live::reading_format_id(id).unwrap_or_else(|| merged_space(w, id).and_then(|s| s.space.reading.format.as_ref().map(|f| f.id.clone())));
    format_items(now, move |c| set_space_format(w, id, c, Every::Ask))
}

/// The formats file `i` of a Log Space of several files can read alone with,
/// the one it reads with now checked ([`Space::alone_reading`]).
pub fn choose_source_format(w: Ws, id: u64, i: usize) {
    let _ = nsh_core::element::desktop::popup_menu(source_format_items(w, id, i));
}

/// The Log Format submenu of a file row of a Log Space of several files (ADR-0029):
/// the format that file reads with when Shown Alone, ticked. A pick is the
/// Source File's Log Format ([`set_source_format`]): the whole Log Space and
/// the file's own Log Format do not change.
pub fn source_format_items(w: Ws, id: u64, i: usize) -> Vec<nsh_core::element::desktop::MenuItem> {
    let lib = formats::library();
    let files = file_refs(w, id);
    let now = alone_reads(w, id, &lib, &files).into_iter().nth(i).flatten().map(|f| f.id);
    format_items(now, move |c| set_source_format(w, id, i, c))
}

/// The Log Format submenu of a file (a Log Space of one file, or a file
/// row of one of several): the file's own format, used when it is opened on its own.
pub fn file_format_items(w: Ws, path: &std::path::Path) -> Vec<nsh_core::element::desktop::MenuItem> {
    let now = formats::format_for(&formats::library(), path).map(|f| f.id);
    let path = path.to_path_buf();
    format_items(now, move |c| set_file_format(w, &path, c))
}

/// The file at `path` reads with `choice` on its own from now on: the Log
/// Spaces of only that file read it again. A Log Space of several files
/// keeps reading it with its own format (ADR-0022).
pub fn set_file_format(w: Ws, path: &std::path::Path, choice: log_core::log_format::FormatChoice) {
    let lib = formats::library();
    let what = choice.format(&lib).map_or("Auto-detect".to_string(), |f| f.name.clone());
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if let Err(e) = formats::choose_for(path, choice) {
        w.say(format!("Could not keep the Log Format of {name}: {e}"));
        return;
    }
    w.say(format!("{name} reads with {what}"));
    let alone: Vec<u64> = w.spaces.with_untracked(|v| {
        v.iter().filter_map(|e| e.loaded.as_ref().filter(|s| !s.is_merged() && s.files.first().is_some_and(|f| f.path == path)).map(|_| e.id)).collect()
    });
    for id in alone {
        crate::spaces::open::load_planned(w, id, false, std::rc::Rc::new(|e: &crate::spaces::entry::SpaceEntry| Some(e.clone())));
    }
    // The Live files of that name (a Live file's own is kept by its name).
    crate::live::file_format_changed(w, &path.to_string_lossy());
}

/// Whether choosing a Log Format for a Log Space of several files asks "Use
/// ‹format› for every file?" when some files read alone with another one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Every {
    /// Asks (the card of `space_ask`) when some file reads alone with another format: what the menus do.
    Ask,
    /// Writes the format for every file too, with no card.
    Yes,
    /// Writes nothing for the files, and does not ask.
    No,
}

/// What the Source File's Log Formats and the Log Space's Log Format were
/// before a change: what its Undo puts back.
struct Before {
    space: Option<FormatChoice>,
    files: BTreeMap<usize, FormatChoice>,
    live: BTreeMap<String, FormatChoice>,
}

impl Before {
    fn undo(self, id: u64) -> crate::live::Undo {
        crate::live::Undo::Format { id, space: self.space, files: self.files, live: self.live }
    }
}

/// How the Log Space `id` is kept now: its Log Format, and its Source File's
/// Log Formats (by place in a Static one, by name in a Live one).
fn snapshot(w: Ws, id: u64) -> Before {
    let (space, files) = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| (e.format.clone(), e.file_formats.clone())).unwrap_or_default());
    match crate::live::source_formats(id) {
        // A Live Log Space says what it reads with itself: with none kept, the one applied.
        Some(live) => {
            let space = space.or_else(|| crate::live::reading_format_id(id).map(|f| f.map_or(FormatChoice::AutoDetect, FormatChoice::Format)));
            Before { space, files: BTreeMap::new(), live }
        }
        None => Before { space, files, live: BTreeMap::new() },
    }
}

/// A file of the Log Space `id`: its name, its key in a Live Log Space (its
/// name there, `format_key`; empty in a Static one) and its path (a Static
/// file on this computer).
struct FileRef {
    name: String,
    key: String,
    path: Option<std::path::PathBuf>,
}

/// The key a Live file's Source File's Log Format is kept by (`LiveFile::format_key`).
fn live_key(f: &crate::live::FileInfo) -> String {
    use log_core::device::Follow;
    match &f.what {
        Follow::File(p) => crate::live::key_of_path(p),
        Follow::Command(c) => crate::live::command_name(c),
        Follow::Tab(_) | Follow::UrlPattern(_) => crate::live::BROWSER_KEY.to_string(),
        Follow::Logcat(_) | Follow::LastBoot(_) => log_core::live::LOGCAT_KEY.to_string(),
        Follow::Terminal => crate::live::TERMINAL_KEY.to_string(),
    }
}

/// The files of the Log Space `id`, in order: as it follows or reads them, else as it keeps them.
fn file_refs(w: Ws, id: u64) -> Vec<FileRef> {
    if let Some(files) = w.live.info().with_untracked(|m| m.get(&id).map(|i| i.files.iter().map(|f| FileRef { name: f.name.clone(), key: live_key(f), path: None }).collect::<Vec<_>>())) {
        return files;
    }
    if let Some(s) = crate::spaces::show::loaded_space_untracked(w, id) {
        return s.space.files.iter().map(|f| FileRef { name: f.name.clone(), key: String::new(), path: Some(f.path.clone()) }).collect();
    }
    w.spaces.with_untracked(|v| {
        v.iter()
            .find(|e| e.id == id)
            .map(|e| e.sources.iter().enumerate().map(|(i, s)| FileRef { name: e.names.get(i).cloned().unwrap_or_default(), key: String::new(), path: s.local_path() }).collect())
            .unwrap_or_default()
    })
}

/// The Log Format each of `files` reads with when Shown Alone, in their
/// order (None: Auto-detect): its Source File's Log Format, else its own
/// (`alone_format`, the same rule the Log Space is read by, [`Space::alone_reading`]).
fn alone_reads(w: Ws, id: u64, lib: &[LogFormat], files: &[FileRef]) -> Vec<Option<LogFormat>> {
    let live = crate::live::source_formats(id);
    let places = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| e.file_formats.clone()).unwrap_or_default());
    files
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let source = match &live {
                Some(m) => m.get(&f.key),
                None => places.get(&i),
            };
            let at = f.path.clone().unwrap_or_else(|| std::path::PathBuf::from(&f.key));
            let own = formats::format_for(lib, &at);
            alone_format(lib, source, own.as_ref()).cloned()
        })
        .collect()
}

fn what_of(lib: &[LogFormat], choice: &FormatChoice) -> String {
    choice.format(lib).map_or("Auto-detect".to_string(), |f| f.name.clone())
}

/// What a write to a Static Log Space's entry changes: its Log Format
/// (`space`; the outer None: leave it) and its Source File's Log Formats.
#[derive(Clone)]
struct Edit {
    space: Option<Option<FormatChoice>>,
    files: Option<Files>,
}

#[derive(Clone)]
enum Files {
    /// File `.0` reads alone with `.1`.
    Set(usize, FormatChoice),
    /// Every file reads alone with it (Auto-detect included).
    All(FormatChoice),
    /// Exactly these (an Undo).
    Put(BTreeMap<usize, FormatChoice>),
}

impl Edit {
    fn put_space(&self, e: &mut crate::spaces::entry::SpaceEntry) {
        if let Some(s) = &self.space {
            e.format = s.clone();
        }
    }

    fn put_files(&self, e: &mut crate::spaces::entry::SpaceEntry) {
        match &self.files {
            None => {}
            Some(Files::Set(i, c)) => {
                e.file_formats.insert(*i, c.clone());
            }
            Some(Files::All(c)) => e.file_formats = (0..e.sources.len()).map(|i| (i, c.clone())).collect(),
            Some(Files::Put(m)) => e.file_formats = m.clone(),
        }
    }
}

/// Writes `edit` to the Static Log Space `id` and reads it again when it is
/// read now (one read for both: the Log Space's Log Format and its files').
/// The Source File's Log Formats go in the entry at once, so a read that
/// ends later keeps them; the Log Format goes by the read, as it always did.
fn write_static(w: Ws, id: u64, edit: Edit) {
    let loaded = crate::spaces::show::loaded_space_untracked(w, id).is_some();
    crate::spaces::update_entries(w, |v| {
        if let Some(e) = v.iter_mut().find(|e| e.id == id) {
            edit.put_files(e);
            if !loaded {
                edit.put_space(e);
            }
        }
    });
    crate::spaces::entry::schedule_save(w);
    if loaded {
        // A file of it Shown Alone stays so: it is read again with its format.
        let part = w.file.with_untracked(|f| f.as_ref().filter(|f| f.id == id).and_then(|f| f.part));
        crate::spaces::open::load_planned_at(w, id,
            false,
            part,
            Rc::new(move |e: &crate::spaces::entry::SpaceEntry| {
                let mut e = e.clone();
                edit.put_space(&mut e);
                edit.put_files(&mut e);
                Some(e)
            }),
        );
    }
}

/// The Log Space `id` reads every file with `choice` from now on (ADR-0022):
/// they are read again, with the status line's progress. Each Source File's
/// Log Format is left as it is, unless `every` writes `choice` for all of them
/// (ADR-0029): `Ask` opens the card "Use ‹format› for every file?" when some
/// file reads alone with another format, and `every_file` does it on the
/// button. One Undo takes back both ([`apply_every`] keeps it).
pub fn set_space_format(w: Ws, id: u64, choice: FormatChoice, every: Every) {
    let lib = formats::library();
    let what = what_of(&lib, &choice);
    let name = crate::spaces::show::name_of(w, id).unwrap_or_default();
    let files = file_refs(w, id);
    // The files that read alone with a format other than `choice`: (file, format).
    let target = choice.format(&lib).map(|f| f.id.clone());
    let differ: Vec<(String, String)> = alone_reads(w, id, &lib, &files)
        .into_iter()
        .zip(&files)
        .filter(|(f, _)| f.as_ref().map(|f| &f.id) != target.as_ref())
        .map(|(f, file)| (file.name.clone(), f.map_or("Auto-detect".to_string(), |f| f.name)))
        .collect();
    let before = snapshot(w, id);
    let all = every == Every::Yes;
    if crate::live::source_formats(id).is_some() {
        crate::live::set_format(w, id, choice.clone());
        if all {
            let keys: BTreeMap<String, FormatChoice> = files.iter().map(|f| (f.key.clone(), choice.clone())).collect();
            crate::live::set_source_formats(w, id, keys);
        }
    } else {
        write_static(w, id, Edit { space: Some(Some(choice.clone())), files: all.then(|| Files::All(choice.clone())) });
    }
    let n = files.len();
    w.did(if all { format!("{name} and each of its {n} files read with {what}") } else { format!("{name} reads its {n} files with {what}") }, before.undo(id));
    if every == Every::Ask && n > 1 && !differ.is_empty() {
        crate::spaces::ask::every_file(w, id, choice, differ);
    }
}

/// "Use ‹format› for every file" (the card): every file of the Log Space `id`
/// reads alone with `choice` from now on, Auto-detect included; the Log
/// Space's Log Format was set already ([`set_space_format`]). The Undo that
/// call left holds the files as they were, so it is the one taken again (a
/// toast with its Undo): one ⌘Z puts back the Log Space and its files. Files
/// added later get nothing, and no File's Own Log Format changes.
pub fn apply_every(w: Ws, id: u64, choice: FormatChoice) {
    let lib = formats::library();
    let what = what_of(&lib, &choice);
    let name = crate::spaces::show::name_of(w, id).unwrap_or_default();
    // The entry of the Log Format just chosen, if it is still the newest.
    let mut kept = None;
    w.undo_stack.update(|v| {
        if matches!(v.last(), Some(crate::ws::Undo::Live(crate::live::Undo::Format { id: i, .. })) if *i == id) {
            kept = v.pop();
        }
    });
    let undo = kept.unwrap_or_else(|| snapshot(w, id).undo(id).into());
    if crate::live::source_formats(id).is_some() {
        let keys: BTreeMap<String, FormatChoice> = file_refs(w, id).into_iter().map(|f| (f.key, choice.clone())).collect();
        crate::live::set_source_formats(w, id, keys);
    } else {
        write_static(w, id, Edit { space: None, files: Some(Files::All(choice)) });
    }
    w.did(format!("{name}: every file reads alone with {what} too"), undo);
}

/// File `i` of the Log Space `id` (of several files) reads alone with `choice`
/// from now on, in this Log Space only (ADR-0029): what the whole Log Space
/// shows and the file's own Log Format do not change; the file is read again
/// when it is Shown Alone. A Live Log Space keeps it by the file's name.
/// ⌘Z takes it back.
pub fn set_source_format(w: Ws, id: u64, i: usize, choice: FormatChoice) {
    let lib = formats::library();
    let files = file_refs(w, id);
    let Some(file) = files.get(i) else { return };
    let said = format!("{} reads alone with {}", file.name, what_of(&lib, &choice));
    let before = snapshot(w, id);
    if crate::live::source_formats(id).is_some() {
        if !crate::live::set_source_format(w, id, &file.key.clone(), choice) {
            return;
        }
    } else {
        if before.files.get(&i) == Some(&choice) {
            w.say(said);
            return;
        }
        write_static(w, id, Edit { space: None, files: Some(Files::Set(i, choice)) });
    }
    w.did(said, before.undo(id));
}

/// Undo of a Log Format change: the Log Space's Log Format and its Source
/// File's Log Formats are put back together (a Live Log Space's by name), and
/// the files are read again as needed.
pub fn put_formats_back(w: Ws, id: u64, space: Option<FormatChoice>, files: BTreeMap<usize, FormatChoice>, live: BTreeMap<String, FormatChoice>) {
    if crate::live::source_formats(id).is_some() {
        crate::live::set_source_formats(w, id, live);
        if let Some(c) = space {
            let applied = match &c {
                FormatChoice::Format(f) => Some(f.clone()),
                FormatChoice::AutoDetect => None,
            };
            if crate::live::reading_format_id(id) != Some(applied) {
                crate::live::set_format(w, id, c);
            }
        }
        return;
    }
    write_static(w, id, Edit { space: Some(space), files: Some(Files::Put(files)) });
}

/// "Open in new Log Space" on file `i` of the Log Space `id` (at `path`, called
/// `name`): the new Log Space reads that file with the format it reads alone
/// with here, when it has a Source File's Log Format (ADR-0029), else as before.
pub fn open_file_in_new_space(w: Ws, id: u64, i: usize, path: std::path::PathBuf, name: String) {
    let kept = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).and_then(|e| e.file_formats.get(&i).cloned()));
    let Some(choice) = kept else {
        return crate::spaces::open::open_space_as(w, vec![path], None, None, vec![name]);
    };
    // The entry is made with the format at its place 0, then opened like a Log Space from before.
    let label = crate::spaces::timeline::numbered(&crate::spaces::timeline::space_name(std::slice::from_ref(&path)), &crate::spaces::show::names_taken(w));
    let new = w.next_id.get_untracked();
    crate::spaces::set_next_id(w, new + 1);
    let mut e = crate::spaces::entry::SpaceEntry::new(new, label, crate::spaces::entry::SpaceKind::Static, crate::spaces::entry::ViewState::for_new(w));
    e.sources = vec![crate::spaces::entry::SourceSpec::of_path(&path)];
    e.names = vec![name];
    e.file_formats.insert(0, choice);
    crate::spaces::fresh::mark_fresh(new);
    crate::spaces::update_entries(w, |v| v.push(e));
    crate::spaces::entry::schedule_save(w);
    crate::spaces::open::open_static_entry(w, new, None);
}

/// Opens `sp` again from its files (in the background, keeping their names)
/// and puts it in place of the old one; a file shown alone stays shown alone.
fn reread(w: Ws, id: u64) {
    let Some(sp) = crate::spaces::show::loaded_space(w, id) else { return };
    let paths: Vec<std::path::PathBuf> = sp.space.files.iter().map(|f| f.path.clone()).collect();
    let names: Vec<String> = sp.space.files.iter().map(|f| f.name.clone()).collect();
    let (name, id) = (sp.space.name.clone(), sp.id);
    let kept = sp.space.reading.kept.clone();
    let part = w.file.with(|f| f.as_ref().filter(|f| f.id == id).and_then(|f| f.part));
    w.root.run(|| {
        spawn(async move {
            let Ok(Ok((new, alone))) = blocking(move || {
                Space::open_named(name, &paths, &names, kept, RULER_BUCKETS, CONTENTS_LABELS).map(|s| {
                    let alone = part.and_then(|i| s.alone(i));
                    (s, alone)
                })
            })
            .await
            else {
                return;
            };
            let shared = SharedSpace { id, space: Arc::new(new), part: None };
            // Only if it is still read (a tab still shows it).
            if crate::spaces::show::loaded_space_untracked(w, id).is_none() {
                return;
            }
            crate::spaces::show::put_loaded(w, id, crate::spaces::entry::SpaceKind::Static, shared.space.clone());
            if w.file.with(|f| f.as_ref().is_some_and(|f| f.id == id)) {
                let shown = match (part, alone) {
                    (Some(i), Some(a)) => SharedSpace { id, space: a, part: Some(i) },
                    _ => shared,
                };
                crate::spaces::set_stats(w, Some(shown.space.stats.clone()));
                crate::spaces::set_file(w, Some(shown));
            }
        })
    });
}
