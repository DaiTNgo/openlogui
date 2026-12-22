//! The editor's state, layout constants and form.

use crate::formats;
use log_core::log_format::LogFormat;
use log_core::log_format::compile_template;
use log_core::log_format::glob_matches;
use log_core::telemetry::ReaderRef;
use std::path::Path;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;

/// The editor's top bar: as tall as a text field.
pub(super) const TOP_H: f32 = size::FIELD_H;
/// The fields and buttons of the editor's form: as tall as a small bar, a
/// size up from `size::BTN`.
pub(super) const CTRL_H: f32 = size::SMALL_BAR_H;
/// The editor's column: a reading width for the form, Fields and Preview,
/// and its margins (a page, not a panel: wider than any `sp` step).
pub(super) const MAIN_MAX_W: f32 = 900.0;
pub(super) const MAIN_PX: f32 = 32.0;
pub(super) const MAIN_PB: f32 = 40.0;
/// The room above each block of the editor (Template, Fields, Preview).
pub(super) const BLOCK_GAP: f32 = 22.0;
/// The Name field.
pub(super) const NAME_W: f32 = 220.0;
/// The Fields table's Field and Token columns, and its "Read on" column.
pub(super) const FIELD_COL_W: f32 = 150.0;
pub(super) const READ_ON_W: f32 = 110.0;
/// A field's color square in the Fields table.
pub(super) const SWATCH: f32 = 10.0;
/// The Preview's line numbers (up to 20 lines, room for four digits).
pub(super) const LINE_NO_W: f32 = 44.0;
/// The right side: templates to start from and the Format Tokens.
pub(super) const ASIDE_W: f32 = 270.0;
/// Save's narrowest: "Save · re-reads 10 files" fits, so Saved / Save and a
/// count of files that changes do not move Revert (ticket 22).
pub(super) const SAVE_MIN_W: f32 = 184.0;
/// The slot of the state text by the buttons: its longest sentence fits, so
/// the note left of it does not move as the state changes (ticket 22).
pub(super) const STATE_W: f32 = 340.0;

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

pub(super) fn set_origin(w: Ws, page: &str, origin: Option<Origin>) {
    w.fmt.origin.update(|v| {
        v.retain(|(p, _)| p != page);
        if let Some(o) = origin {
            v.push((page.to_string(), o));
        }
    });
}

pub(super) fn origin_of(w: Ws, page: &str) -> Option<Origin> {
    w.fmt.origin.with(|v| v.iter().find(|(p, _)| p == page).map(|(_, o)| *o))
}

pub(super) fn draft(w: Ws, page: &str) -> Option<Draft> {
    w.fmt.drafts.with(|v| v.iter().find(|d| d.page == page).cloned())
}

pub(super) fn edit(w: Ws, page: &str, f: impl FnOnce(&mut Draft)) {
    w.fmt.drafts.update(|v| {
        if let Some(d) = v.iter_mut().find(|d| d.page == page) {
            f(d);
            if compile_template(&d.template).is_ok() {
                d.good = d.template.clone();
            }
        }
    });
}

pub(super) fn draft_of(f: &LogFormat) -> Draft {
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
pub(super) fn files_to_read(w: Ws, d: &Draft) -> Vec<u64> {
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
pub(super) fn file_uses(lib: &[LogFormat], globs: &[String], d: &Draft, merged: bool, space_format: Option<&str>, path: &Path) -> bool {
    if merged {
        return !d.id.is_empty() && space_format == Some(d.id.as_str());
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    (!d.id.is_empty() && formats::format_for(lib, path).is_some_and(|f| f.id == d.id)) || globs.iter().any(|g| glob_matches(g, &name))
}

pub(super) fn count_files(w: Ws, d: &Draft) -> usize {
    let lib = formats::library();
    let globs = formats::globs_of(&d.globs);
    w.spaces.with_untracked(|v| {
        v.iter()
            .filter_map(|e| e.loaded.as_ref())
            .map(|s| s.files.iter().filter(|f| file_uses(&lib, &globs, d, s.is_merged(), s.reading.format.as_ref().map(|f| f.id.as_str()), &f.path)).count())
            .sum()
    })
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

/// After [`write`]: the library shows it, the Log Spaces that use it are read again (`reread`, the
/// Log Spaces' to do), the status bar says so.
pub(crate) fn finish_write(w: Ws, done: &Written, reread: fn(Ws, u64)) {
    w.fmt.lib.update(|n| *n += 1);
    // Read the spaces again with the format; the editor stays in front.
    for id in &done.again {
        reread(w, *id);
    }
    let name = &done.name;
    w.say(match done.files {
        0 => format!("Saved {name}"),
        1 => format!("Saved {name} · reading 1 file again"),
        n => format!("Saved {name} · reading {n} files again"),
    });
}

/// The tab `page` now holds `renamed` (a new name renames the tab).
pub(crate) fn retab(w: Ws, page: &str, renamed: Draft) {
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
pub fn save(w: Ws, page: &str, reread: fn(Ws, u64)) -> bool {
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
    finish_write(w, &done, reread);
    true
}

pub(super) fn revert(w: Ws, page: &str) {
    edit(w, page, |d| {
        d.name = d.saved.0.clone();
        d.globs = d.saved.1.clone();
        d.template = if d.saved.2.is_empty() { d.template.clone() } else { d.saved.2.clone() };
        d.reader = d.saved_reader.clone();
    });
}

/// The reader Save writes: the draft's; OTLP JSON Lines keeps its built-in reader.
pub(super) fn saved_reader(d: &Draft) -> Option<ReaderRef> {
    if d.id == formats::OTLP_FORMAT_ID {
        return Some(ReaderRef::Otlp);
    }
    d.reader.clone()
}

pub(super) fn close_now(w: Ws, page: &str) {
    w.fmt.ask.set(None);
    w.fmt.drafts.update(|v| v.retain(|d| d.page != page));
    crate::ws::close_page(w, &Page::LogFormat(page.to_string()));
}
