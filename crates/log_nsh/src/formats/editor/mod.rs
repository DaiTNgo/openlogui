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

use nsh_icon_lucide::Lucide;
use crate::formats;
use crate::kit::*;
use crate::kit::tokens;
use nsh_base::{collapsible, theme};
use log_core::prefs::SetPage;
use crate::ws::*;
use log_core::log_format::{CompiledFormat, FIXED_FIELDS, FormatChoice, LogFormat, TOKENS, alone_format, compile_template, glob_matches, preview_format};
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
    crate::ws::show_page(w, Page::LogFormat(name.to_string()));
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
    crate::ws::show_page(w, Page::LogFormat(name));
}

/// Called before the tab of `p` closes: `true` keeps it open and asks first (changes not saved).
pub fn ask_before_close(w: Ws, p: &Page) -> bool {
    let Page::LogFormat(n) = p else { return false };
    if draft(w, n).is_some_and(|d| d.dirty()) {
        w.fmt.ask.set(Some(n.clone()));
        crate::ws::show_page(w, p.clone());
        return true;
    }
    w.fmt.drafts.update(|v| v.retain(|d| &d.page != n));
    if w.fmt.ask.with(|a| a.as_deref() == Some(n.as_str())) {
        w.fmt.ask.set(None);
    }
    false
}

/// The open Log Spaces with files that use the format `id`: (space, how many of its files).
pub fn users(w: Ws, id: &str) -> Vec<(String, usize)> {
    w.spaces.with(|v| {
        v.iter()
            .filter_map(|e| {
                let space = e.loaded.as_ref()?;
                // Every file reads with the format the Log Space reads with (ADR-0022).
                let n = if space.reading.format.as_ref().is_some_and(|f| f.id == id) { space.files.len() } else { 0 };
                (n > 0).then(|| (space.name.clone(), n))
            })
            .collect()
    })
}

/// Whether the Log Space `id` is read now and has several files (its own Log Format reads them).
pub(crate) fn is_merged(w: Ws, id: u64) -> bool {
    w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).and_then(|e| e.loaded.as_ref()).is_some_and(|s| s.is_merged()))
}

/// The name of the Log Space `id`.
pub(crate) fn space_name(w: Ws, id: u64) -> String {
    w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| e.name.clone())).unwrap_or_default()
}

/// The name of file `i` of the Log Space `id`, when it is read now.
pub(crate) fn file_name(w: Ws, id: u64, i: usize) -> String {
    w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).and_then(|e| e.loaded.as_ref()).and_then(|s| s.files.get(i).map(|f| f.name.clone()))).unwrap_or_default()
}

/// What the editor asks of the Log Spaces, which sit above this feature: `live/format_apply.rs` makes it
/// and the shell passes it in with the page.
#[derive(Clone, Copy)]
pub struct Apply {
    /// A menu of the formats a Log Space of several files can read with.
    pub choose_space_format: fn(Ws, u64),
    /// A menu of the formats file `.1` of the Log Space `.0` can read alone with.
    pub choose_source_format: fn(Ws, u64, usize),
    /// Reads the Log Space `id` again from its files (a saved format changed what its files read with).
    pub reread: fn(Ws, u64),
}

/// Opens the editor of the format `name`, saying at its top where it was opened from.
pub(crate) fn open_from(w: Ws, name: &str, origin: Option<Origin>) {
    open(w, name);
    if draft(w, name).is_some() {
        set_origin(w, name, origin);
    }
}

/// Files of the open spaces that a save of `d` reads again: those that use it now, or would by its globs.
fn files_to_read(w: Ws, d: &Draft) -> Vec<u64> {
    let lib = formats::library();
    let globs = formats::globs_of(&d.globs);
    w.spaces.with_untracked(|v| {
        v.iter()
            .filter(|e| e.loaded.as_ref().is_some_and(|s| s.files.iter().any(|f| file_uses(&lib, &globs, d, s.is_merged(), s.reading.format.as_ref().map(|f| f.id.as_str()), &f.path))))
            .map(|e| e.id)
            .collect()
    })
}

/// Whether the file at `path` of a Log Space (`merged`: it has several files; `space_format`: the id of the format it
/// reads with) reads with `d`: in a Log Space of several files, when the Log Space's format is `d` (its own format, and
/// its globs, do not count there: ADR-0022); else when its own is, or would be by `d`'s globs.
fn file_uses(lib: &[LogFormat], globs: &[String], d: &Draft, merged: bool, space_format: Option<&str>, path: &Path) -> bool {
    if merged {
        return !d.id.is_empty() && space_format == Some(d.id.as_str());
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    (!d.id.is_empty() && formats::format_for(lib, path).is_some_and(|f| f.id == d.id)) || globs.iter().any(|g| glob_matches(g, &name))
}

fn count_files(w: Ws, d: &Draft) -> usize {
    let lib = formats::library();
    let globs = formats::globs_of(&d.globs);
    w.spaces.with_untracked(|v| {
        v.iter()
            .filter_map(|e| e.loaded.as_ref())
            .map(|s| s.files.iter().filter(|f| file_uses(&lib, &globs, d, s.is_merged(), s.reading.format.as_ref().map(|f| f.id.as_str()), &f.path)).count())
            .sum()
    })
}

/// Save: keeps the format and reads again the Log Spaces that use it. `false` when it cannot be saved.
pub fn save(w: Ws, page: &str, reread: fn(Ws, u64)) -> bool {
    let Some(d) = draft(w, page) else { return false };
    if compile_template(&d.template).is_err() {
        return false;
    }
    let name = d.name.trim().to_string();
    if name.is_empty() {
        w.fmt.note.set("Give the format a name".into());
        return false;
    }
    if formats::library().iter().any(|f| f.id != d.id && f.name.eq_ignore_ascii_case(&name)) {
        w.fmt.note.set(format!("“{name}” is already a Log Format — pick another name"));
        return false;
    }
    w.fmt.note.set(String::new());
    let before = files_to_read(w, &d);
    let files = count_files(w, &d);
    let id = match formats::save(LogFormat { id: d.id.clone(), name: name.clone(), template: d.template.clone(), globs: formats::globs_of(&d.globs), reader: saved_reader(&d), mapping_gone: false }) {
        Ok(id) => id,
        Err(e) => {
            w.say(format!("Could not save {name}: {e}"));
            return false;
        }
    };
    let saved = Draft { id, name: name.clone(), saved: (name.clone(), d.globs.clone(), d.template.clone()), saved_reader: d.reader.clone(), mapping_gone: false, ..d.clone() };
    let mut again = before;
    for s in files_to_read(w, &saved) {
        if !again.contains(&s) {
            again.push(s);
        }
    }
    // A new name renames the tab.
    let renamed = Draft { page: name.clone(), ..saved };
    w.fmt.drafts.update(|v| {
        if let Some(x) = v.iter_mut().find(|x| x.page == page) {
            *x = renamed.clone();
        }
    });
    if page != name {
        let (old, new) = (Page::LogFormat(page.to_string()), Page::LogFormat(name.clone()));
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
    w.fmt.lib.update(|n| *n += 1);
    // Read the spaces again with the format; the editor stays in front.
    for id in again {
        reread(w, id);
    }
    w.say(match files {
        0 => format!("Saved {name}"),
        1 => format!("Saved {name} · reading 1 file again"),
        n => format!("Saved {name} · reading {n} files again"),
    });
    true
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
    crate::ws::close_page(w, &Page::LogFormat(page.to_string()));
}

mod page;
mod telemetry;

pub use page::*;
pub use telemetry::*;
