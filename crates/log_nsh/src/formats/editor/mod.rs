//! The Log Format editor tab: the format's name, the file names it applies
//! to on its own, which open Log Spaces use it; its template, compiled at
//! every keystroke (`log_core::log_format::compile_template`) with each field
//! in its color, or red with the reason when it cannot be read; the fields
//! and the column each fills; a preview over the first 20 lines of an open
//! file that uses it (else sample lines), each field in its color; between
//! them the Telemetry section (what reads the format's lines as telemetry:
//! None, OTLP or an installed Reader Plugin, with the plugin's settings), and
//! the Preview counts the records that reader makes of its lines. Save
//! keeps it (`formats`) and opens again the Log Spaces whose files use it,
//! so they are read with it. Closing the tab with changes not saved asks
//! Save / Discard / Cancel in a bar over the editor. On the right: templates
//! to start from and the Format Tokens.

use crate::spaces::{CONTENTS_LABELS, RULER_BUCKETS, SharedSpace};
use nsh_icon_lucide::Lucide;
use crate::command::args::{Arg, ArgKind};
use crate::command::ctx::Ctx;
use crate::formats;
use crate::kit::*;
use crate::kit::tokens;
use nsh_base::{collapsible, theme};
use log_core::prefs::SetPage;
use crate::ws::*;
use crate::spaces::timeline::Space;
use std::sync::Arc;
use log_core::log_format::{CompiledFormat, FIXED_FIELDS, FormatChoice, LogFormat, TOKENS, alone_format, compile_template, glob_matches, preview_format};
use std::collections::BTreeMap;
use std::rc::Rc;
use nsh_core::element::input;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::io::BufRead;
use serde_json::{Value, json};
use std::path::Path;
use log_core::telemetry::{PluginRef, ReaderRef};

/// The editor's top bar: as tall as a text field.
const TOP_H: f32 = size::FIELD_H;
/// The fields and buttons of the editor's form: as tall as a small bar, a
/// size up from `size::BTN`.
const CTRL_H: f32 = size::SMALL_BAR_H;
/// The editor's column: a reading width for the form, Fields and Preview,
/// and its margins (a page, not a panel: wider than any `sp` step).
const MAIN_MAX_W: f32 = 900.0;
const MAIN_PX: f32 = 32.0;
const MAIN_PB: f32 = 40.0;
/// The room above each block of the editor (Template, Fields, Preview).
const BLOCK_GAP: f32 = 22.0;
/// The Name field.
const NAME_W: f32 = 220.0;
/// The Fields table's Field and Token columns, and its "Read on" column.
const FIELD_COL_W: f32 = 150.0;
const READ_ON_W: f32 = 110.0;
/// A field's color square in the Fields table.
const SWATCH: f32 = 10.0;
/// The Preview's line numbers (up to 20 lines, room for four digits).
const LINE_NO_W: f32 = 44.0;
/// The right side: templates to start from and the Format Tokens.
const ASIDE_W: f32 = 270.0;
/// Save's narrowest: "Save · re-reads 10 files" fits, so Saved / Save and a
/// count of files that changes do not move Revert (ticket 22).
const SAVE_MIN_W: f32 = 184.0;
/// The slot of the state text by the buttons: its longest sentence fits, so
/// the note left of it does not move as the state changes (ticket 22).
const STATE_W: f32 = 340.0;

/// A format being edited, by the name its tab opened with.
#[derive(Clone, PartialEq, Debug)]
pub struct Draft {
    /// The name in the tab (`Page::LogFormat`).
    pub page: String,
    /// The format's id; empty for a new one, until it is saved.
    pub id: String,
    pub name: String,
    pub globs: String,
    pub template: String,
    /// The last template that compiled: the preview shows it while the one typed does not.
    pub good: String,
    /// Name, globs and template as saved.
    pub saved: (String, String, String),
    /// What reads the format's lines as telemetry, being edited (None: nothing).
    pub reader: Option<ReaderRef>,
    /// The reader as saved.
    pub saved_reader: Option<ReaderRef>,
    /// The format had a Telemetry Mapping (an older version's): the Telemetry
    /// section says it is gone until the format is saved.
    pub mapping_gone: bool,
}

impl Draft {
    pub fn dirty(&self) -> bool {
        (self.name.as_str(), self.globs.as_str(), self.template.as_str()) != (self.saved.0.as_str(), self.saved.1.as_str(), self.saved.2.as_str()) || self.reader != self.saved_reader
    }
}

/// The state of the Log Format tabs, one field of `Ws`.
#[derive(Clone, Copy)]
pub struct FormatState {
    pub(in crate::formats) drafts: Signal<Vec<Draft>>,
    /// The tab whose close waits for Save / Discard / Cancel.
    pub(in crate::formats) ask: Signal<Option<String>>,
    /// Bumped at every save, so lists of the library show it.
    pub(in crate::formats) lib: Signal<u64>,
    /// Why the last Save did not happen (a name taken or empty).
    pub(in crate::formats) note: Signal<String>,
    /// The file each tab previews (by page), when the user picked one.
    pub(in crate::formats) preview: Signal<Vec<(String, std::path::PathBuf)>>,
    /// What "Find a token" has typed.
    pub(in crate::formats) tok_q: Signal<String>,
    /// "+ Custom token": its form shows; the name and regex typed.
    pub(in crate::formats) custom: Signal<Option<(String, String)>>,
    /// Where each tab (by page) was opened from, when it says so at its top:
    /// a Log Space of several files, or a file row of one.
    pub(in crate::formats) origin: Signal<Vec<(String, Origin)>>,
    /// The tabs (by page) whose Telemetry section is open; it starts folded.
    pub(in crate::formats) tel_open: Signal<Vec<String>>,
    /// Bumped when a Reader Plugin has read a Preview in the background.
    pub(in crate::formats) tel_read: Signal<u64>,
}

impl FormatState {
    pub fn lib(self) -> ReadSignal<u64> {
        self.lib.read_only()
    }
}

/// Where a Log Format's editor was opened from (ADR-0022).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Origin {
    /// The status bar chip of a Log Space of several files: the Log Space's format.
    Space(u64),
    /// The status bar chip while file `.1` of the Log Space `.0` is Shown
    /// Alone: the format that file reads alone with in that Log Space (ADR-0029).
    File(u64, usize),
}

impl FormatState {
    pub fn new() -> Self {
        FormatState { drafts: signal(Vec::new()), ask: signal(None), lib: signal(0), note: signal(String::new()), preview: signal(Vec::new()), tok_q: signal(String::new()), custom: signal(None), origin: signal(Vec::new()), tel_open: signal(Vec::new()), tel_read: signal(0) }
    }
}

fn set_origin(w: Ws, page: &str, origin: Option<Origin>) {
    w.fmt.origin.update(|v| {
        v.retain(|(p, _)| p != page);
        if let Some(o) = origin {
            v.push((page.to_string(), o));
        }
    });
}

fn origin_of(w: Ws, page: &str) -> Option<Origin> {
    w.fmt.origin.with(|v| v.iter().find(|(p, _)| p == page).map(|(_, o)| *o))
}

fn draft(w: Ws, page: &str) -> Option<Draft> {
    w.fmt.drafts.with(|v| v.iter().find(|d| d.page == page).cloned())
}

fn edit(w: Ws, page: &str, f: impl FnOnce(&mut Draft)) {
    w.fmt.drafts.update(|v| {
        if let Some(d) = v.iter_mut().find(|d| d.page == page) {
            f(d);
            if compile_template(&d.template).is_ok() {
                d.good = d.template.clone();
            }
        }
    });
}

fn draft_of(f: &LogFormat) -> Draft {
    let globs = f.globs.join(", ");
    Draft { page: f.name.clone(), id: f.id.clone(), name: f.name.clone(), globs: globs.clone(), template: f.template.clone(), good: f.template.clone(), saved: (f.name.clone(), globs, f.template.clone()), reader: f.reader.clone(), saved_reader: f.reader.clone(), mapping_gone: f.mapping_gone }
}

/// Opens the editor of the format named `name` (its tab, if it is open).
pub fn open(w: Ws, name: &str) {
    if draft(w, name).is_none() {
        let Some(f) = formats::library().into_iter().find(|f| f.name == name) else { return };
        w.fmt.drafts.update(|v| v.push(draft_of(&f)));
    }
    w.show_page(Page::LogFormat(name.to_string()));
}

/// "+ New Log Format": an editor of a format that is not saved yet.
pub fn new_format(w: Ws) {
    let lib = formats::library();
    let taken = |n: &str| lib.iter().any(|f| f.name.eq_ignore_ascii_case(n)) || draft(w, n).is_some();
    let base = "New Log Format";
    let name = if !taken(base) { base.to_string() } else { (2..).map(|i| format!("{base} {i}")).find(|n| !taken(n)).unwrap() };
    let template = "%{TIMESTAMP:timestamp} %{LEVEL:level} %{GREEDY:message}".to_string();
    w.fmt.drafts.update(|v| {
        v.push(Draft { page: name.clone(), id: String::new(), name: name.clone(), globs: String::new(), template: template.clone(), good: template, saved: Default::default(), reader: None, saved_reader: None, mapping_gone: false })
    });
    w.show_page(Page::LogFormat(name));
}

/// Called before the tab of `p` closes: `true` keeps it open and asks first (changes not saved).
pub fn ask_before_close(w: Ws, p: &Page) -> bool {
    let Page::LogFormat(n) = p else { return false };
    if draft(w, n).is_some_and(|d| d.dirty()) {
        w.fmt.ask.set(Some(n.clone()));
        w.show_page(p.clone());
        return true;
    }
    w.fmt.drafts.update(|v| v.retain(|d| &d.page != n));
    if w.fmt.ask.with(|a| a.as_deref() == Some(n.as_str())) {
        w.fmt.ask.set(None);
    }
    false
}

/// The open Log Spaces with files that use the format `id`: (space, how many of its files).
pub fn users(spaces: &[SharedSpace], id: &str) -> Vec<(String, usize)> {
    spaces
        .iter()
        .filter_map(|s| {
            // Every file reads with the format the Log Space reads with (ADR-0022).
            let n = if s.space.reading.format.as_ref().is_some_and(|f| f.id == id) { s.space.files.len() } else { 0 };
            (n > 0).then(|| (s.space.name.clone(), n))
        })
        .collect()
}

/// The Log Space `id` as read, when it has several files (its own Log Format reads them).
fn merged_space(w: Ws, id: u64) -> Option<SharedSpace> {
    w.loaded_space_untracked(id).filter(|s| s.space.is_merged())
}

/// The Log Format the shown Log Space reads with (ADR-0022): the file's own
/// in a Log Space of one file, the Log Space's in one of several (a file of
/// it shown alone too). None: Auto-detect.
pub fn space_format(w: Ws) -> Option<String> {
    w.fmt.lib.get();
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
pub const EDIT_ARGS: &[Arg] = &[Arg::required("format", ArgKind::Text, "The Log Format whose editor opens, by name or id (get_state with include log_formats lists them).")];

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

/// Opens the editor of the format `name`, saying at its top where it was opened from.
fn open_from(w: Ws, name: &str, origin: Option<Origin>) {
    open(w, name);
    if draft(w, name).is_some() {
        set_origin(w, name, origin);
    }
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
        w.load_planned(id, false, std::rc::Rc::new(|e: &crate::spaces::entry::SpaceEntry| Some(e.clone())));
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
    fn undo(self, id: u64) -> crate::formats::Undo {
        crate::formats::Undo::Format { id, space: self.space, files: self.files, live: self.live }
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
    if let Some(s) = w.loaded_space_untracked(id) {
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
    let loaded = w.loaded_space_untracked(id).is_some();
    w.spaces.update(|v| {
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
        w.load_planned_at(
            id,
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
    let name = w.name_of(id).unwrap_or_default();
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
    let name = w.name_of(id).unwrap_or_default();
    // The entry of the Log Format just chosen, if it is still the newest.
    let mut kept = None;
    w.undo_stack.update(|v| {
        if matches!(v.last(), Some(crate::ws::Undo::Formats(crate::formats::Undo::Format { id: i, .. })) if *i == id) {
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
        return w.open_space_as(vec![path], None, None, vec![name]);
    };
    // The entry is made with the format at its place 0, then opened like a Log Space from before.
    let label = crate::spaces::timeline::numbered(&crate::spaces::timeline::space_name(std::slice::from_ref(&path)), &w.names_taken());
    let new = w.next_id.get_untracked();
    w.next_id.set(new + 1);
    let mut e = crate::spaces::entry::SpaceEntry::new(new, label, crate::spaces::entry::SpaceKind::Static, crate::spaces::entry::ViewState::for_new(w));
    e.sources = vec![crate::spaces::entry::SourceSpec::of_path(&path)];
    e.names = vec![name];
    e.file_formats.insert(0, choice);
    crate::spaces::fresh::mark_fresh(new);
    w.spaces.update(|v| v.push(e));
    crate::spaces::entry::schedule_save(w);
    w.open_entry(new, None);
}

/// Files of the open spaces that a save of `d` reads again: those that use it now, or would by its globs.
fn files_to_read(w: Ws, d: &Draft) -> Vec<u64> {
    let lib = formats::library();
    let globs = formats::globs_of(&d.globs);
    w.loaded().iter().filter(|s| s.space.files.iter().any(|f| file_uses(&lib, &globs, d, &s.space, &f.path))).map(|s| s.id).collect()
}

/// Whether the file at `path` of `space` reads with `d`: in a Log Space of
/// several files, when the Log Space's format is `d` (its own format, and
/// its globs, do not count there: ADR-0022); else when its own is, or
/// would be by `d`'s globs.
fn file_uses(lib: &[LogFormat], globs: &[String], d: &Draft, space: &Space, path: &Path) -> bool {
    if space.is_merged() {
        return !d.id.is_empty() && space.reading.format.as_ref().is_some_and(|f| f.id == d.id);
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    (!d.id.is_empty() && formats::format_for(lib, path).is_some_and(|f| f.id == d.id)) || globs.iter().any(|g| glob_matches(g, &name))
}

fn count_files(w: Ws, d: &Draft) -> usize {
    let lib = formats::library();
    let globs = formats::globs_of(&d.globs);
    w.loaded().iter().map(|s| s.space.files.iter().filter(|f| file_uses(&lib, &globs, d, &s.space, &f.path)).count()).sum()
}

/// Why a Log Format cannot be saved, in the words the editor shows (or an agent is given).
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Refused {
    /// The template does not compile: the editor already shows it in red.
    Template(String),
    /// The name is empty or taken: the editor's note.
    Name(String),
    /// The library could not be written.
    Disk(String),
}

impl Refused {
    pub(crate) fn why(&self) -> &str {
        match self {
            Refused::Template(s) | Refused::Name(s) | Refused::Disk(s) => s,
        }
    }
}

/// A Log Format written to the library: what is left to do (read again, say so).
pub(crate) struct Written {
    pub id: String,
    pub name: String,
    /// Files of the open Log Spaces that use it.
    files: usize,
    /// The open Log Spaces to read again.
    again: Vec<u64>,
}

/// The checks of Save and the write itself: the same for the editor's Save and for an agent's
/// `log_format.new` / `log_format.edit` / `log_format.set_reader`.
pub(crate) fn write(w: Ws, d: &Draft) -> Result<Written, Refused> {
    if let Err(e) = compile_template(&d.template) {
        return Err(Refused::Template(e.message));
    }
    let name = d.name.trim().to_string();
    if name.is_empty() {
        return Err(Refused::Name("Give the format a name".into()));
    }
    if formats::library().iter().any(|f| f.id != d.id && f.name.eq_ignore_ascii_case(&name)) {
        return Err(Refused::Name(format!("“{name}” is already a Log Format — pick another name")));
    }
    let before = files_to_read(w, d);
    let files = count_files(w, d);
    let id = match formats::save(LogFormat { id: d.id.clone(), name: name.clone(), template: d.template.clone(), globs: formats::globs_of(&d.globs), reader: saved_reader(d), mapping_gone: false }) {
        Ok(id) => id,
        Err(e) => return Err(Refused::Disk(format!("Could not save {name}: {e}"))),
    };
    let saved = Draft { id: id.clone(), name: name.clone(), ..d.clone() };
    let mut again = before;
    for s in files_to_read(w, &saved) {
        if !again.contains(&s) {
            again.push(s);
        }
    }
    Ok(Written { id, name, files, again })
}

/// After [`write`]: the library shows it, the Log Spaces that use it are read again, the status bar says so.
pub(crate) fn finish_write(w: Ws, done: &Written) {
    w.fmt.lib.update(|n| *n += 1);
    // Read the spaces again with the format; the editor stays in front.
    for id in &done.again {
        if let Some(sp) = w.loaded_space(*id) {
            reread(w, sp);
        }
    }
    let name = &done.name;
    w.say(match done.files {
        0 => format!("Saved {name}"),
        1 => format!("Saved {name} · reading 1 file again"),
        n => format!("Saved {name} · reading {n} files again"),
    });
}

/// The tab `page` now holds `renamed` (a new name renames the tab).
fn retab(w: Ws, page: &str, renamed: Draft) {
    let name = renamed.page.clone();
    w.fmt.drafts.update(|v| {
        if let Some(x) = v.iter_mut().find(|x| x.page == page) {
            *x = renamed;
        }
    });
    if page != name {
        let (old, new) = (Page::LogFormat(page.to_string()), Page::LogFormat(name));
        w.pages.update(|v| {
            for p in v.iter_mut() {
                if *p == old {
                    *p = new.clone();
                }
            }
        });
        if w.page.with(|p| p.as_ref() == Some(&old)) {
            w.page.set(Some(new));
        }
    }
}

/// Save: keeps the format and reads again the Log Spaces that use it. `false` when it cannot be saved.
pub fn save(w: Ws, page: &str) -> bool {
    let Some(d) = draft(w, page) else { return false };
    let done = match write(w, &d) {
        Ok(done) => done,
        Err(Refused::Template(_)) => return false,
        Err(Refused::Name(why)) => {
            w.fmt.note.set(why);
            return false;
        }
        Err(Refused::Disk(why)) => {
            w.say(why);
            return false;
        }
    };
    w.fmt.note.set(String::new());
    let saved = Draft { id: done.id.clone(), name: done.name.clone(), saved: (done.name.clone(), d.globs.clone(), d.template.clone()), saved_reader: d.reader.clone(), mapping_gone: false, ..d.clone() };
    // A new name renames the tab.
    retab(w, page, Draft { page: done.name.clone(), ..saved });
    finish_write(w, &done);
    true
}

/// Opens `sp` again from its files (in the background, keeping their names)
/// and puts it in place of the old one; a file shown alone stays shown alone.
fn reread(w: Ws, sp: SharedSpace) {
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
            if w.loaded_space_untracked(id).is_none() {
                return;
            }
            w.put_loaded(id, crate::spaces::entry::SpaceKind::Static, shared.space.clone());
            if w.file.with(|f| f.as_ref().is_some_and(|f| f.id == id)) {
                let shown = match (part, alone) {
                    (Some(i), Some(a)) => SharedSpace { id, space: a, part: Some(i) },
                    _ => shared,
                };
                w.stats.set(Some(shown.space.stats.clone()));
                w.file.set(Some(shown));
            }
        })
    });
}

fn revert(w: Ws, page: &str) {
    edit(w, page, |d| {
        d.name = d.saved.0.clone();
        d.globs = d.saved.1.clone();
        d.template = if d.saved.2.is_empty() { d.template.clone() } else { d.saved.2.clone() };
        d.reader = d.saved_reader.clone();
    });
}

/// The reader Save writes: the draft's; OTLP JSON Lines keeps its built-in reader.
fn saved_reader(d: &Draft) -> Option<ReaderRef> {
    if d.id == formats::OTLP_FORMAT_ID {
        return Some(ReaderRef::Otlp);
    }
    d.reader.clone()
}

fn close_now(w: Ws, page: &str) {
    w.fmt.ask.set(None);
    w.fmt.drafts.update(|v| v.retain(|d| d.page != page));
    w.close_page(&Page::LogFormat(page.to_string()));
}

mod agent;
mod page;
mod telemetry;

pub(crate) use agent::{EDIT_FORMAT_ARGS, NEW_ARGS, PREVIEW_ARGS, SET_READER_ARGS, edit_format, file_formats_json, format_facts, new_format_cmd, plugins_json, preview_cmd, set_reader_cmd};

pub use page::*;
pub use telemetry::*;
