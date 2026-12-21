//! Opening and reading Log Spaces: the files read, the plan, the quiet read for an agent, unpacking notes.

use crate::spaces::{CONTENTS_LABELS, RULER_BUCKETS, SharedSpace};
use nsh_icon_lucide::Lucide;
use crate::files::reading::{GoTo, Stats, parse_go_to};
use crate::files::paths::{self as picker, Entry, Recent};
use crate::spaces::entry::{CompareSpec, SourceSpec, SpaceEntry, SpaceKind, TabRef, ViewState, schedule_save};
use crate::spaces::timeline::{Space, numbered};
use nsh_core::prelude::*;
use crate::ws::*;
use crate::kit::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

/// What a new Log Space of `paths` is called: the Archive's name without its
/// compression suffix when it is exactly one Archive (`bundle.zip` is
/// "bundle", ADR-0028), else as [`crate::spaces::timeline::space_name`].
fn name_of(paths: &[PathBuf]) -> String {
    match paths {
        [one] if log_core::files::archives::kind(one).is_some() => log_core::files::archives::space_name(one),
        _ => crate::spaces::timeline::space_name(paths),
    }
}

/// The note after Archives were unpacked: its text and the folder its button
/// shows. None when nothing was written now and nothing was skipped (the
/// Unpacked Files were all there already: the open says nothing of it).
/// A folder that could not be written to, and the entries skipped (a path
/// too long), are named in it.
pub(crate) fn unpack_note(reports: &[log_core::files::archives::Report]) -> Option<(String, PathBuf)> {
    let shown: Vec<&log_core::files::archives::Report> = reports.iter().filter(|r| r.wrote || !r.skipped.is_empty()).collect();
    let first = shown.first()?;
    let mut text = match shown.as_slice() {
        [one] => format!("Unpacked to {}", picker::tilde(&one.folder)),
        many => format!("Unpacked {} archives", many.len()),
    };
    for r in &shown {
        if let Some(why) = &r.fallback {
            let name = r.archive.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            text.push_str(&format!(" · the folder of {name} cannot be written to ({why})"));
        }
    }
    let skipped: Vec<&str> = shown.iter().flat_map(|r| r.skipped.iter().map(String::as_str)).collect();
    if !skipped.is_empty() {
        text.push_str(&format!(" · skipped {}: {}", crate::kit::plural(skipped.len(), "file"), skipped.join("; ")));
    }
    Some((text, first.folder.clone()))
}

/// The status line while an Archive unpacks: "Unpacking bundle.zip… 42%".
fn unpacking_line(name: &str, percent: u8) -> String {
    format!("Unpacking {name}… {percent}%")
}

/// How often the status line and loading bar follow background unpacking / indexing.
const UNPACK_TICK: std::time::Duration = std::time::Duration::from_millis(120);

thread_local! {
    /// Archives unpacked before the read that opens their files starts (the
    /// Open picker's ticked entries): the read says where they went.
    static NOTED: RefCell<Vec<log_core::files::archives::Report>> = const { RefCell::new(Vec::new()) };
}

/// Remembers `reports` of an unpacking for the read that follows at once.
pub(crate) fn note_unpacked(reports: Vec<log_core::files::archives::Report>) {
    NOTED.with(|n| n.borrow_mut().extend(reports));
}

/// What [`note_unpacked`] kept, given back (and forgotten).
pub(crate) fn take_noted() -> Vec<log_core::files::archives::Report> {
    NOTED.with(|n| std::mem::take(&mut *n.borrow_mut()))
}

/// What reading files for a Log Space came to: its lines, or a Static Log
/// Space of the same files that is already there (its id and name).
enum Opened {
    Read(Space),
    Existing(u64, String),
}

/// One file of a Static Log Space, as compared for "the same files": its
/// canonical path, or (old data only: a Log Space saved before Unpacked
/// Files) an Archive Entry's Archive (canonical) and name in it.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum FileKey {
    File(PathBuf),
    Entry(PathBuf, String),
}

/// The files read from `sources`, order and repeats aside. Blocking (it
/// asks the file system for canonical paths).
fn file_keys(sources: impl Iterator<Item = SourceSpec>) -> std::collections::BTreeSet<FileKey> {
    let canon = |p: PathBuf| std::fs::canonicalize(&p).unwrap_or(p);
    sources
        .map(|s| match s {
            SourceSpec::ArchiveEntry { archive, inner } => FileKey::Entry(canon(archive), inner),
            SourceSpec::Local(p) | SourceSpec::RemoteCopy { data_path: p, .. } => FileKey::File(canon(p)),
            // Not in a Static Log Space: never the same as a file.
            other => FileKey::Entry(PathBuf::new(), other.label()),
        })
        .collect()
}

/// What to read for a Log Space, worked out from its entry as it is when
/// the read starts: the entry with its name, files and their names as they
/// are to be read; None: nothing to read any more.
pub type Plan = Rc<dyn Fn(&SpaceEntry) -> Option<SpaceEntry>>;

thread_local! {
    /// An agent opens a Live Log Space for its Agent Tab ([`quietly`]).
    static QUIET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `f` for an agent's Agent Tab: a Live Log Space it opens or reopens
/// (`live::follow_local`, `live::reopen`) does not show in the window.
pub fn quietly<R>(f: impl FnOnce() -> R) -> R {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            QUIET.with(|q| q.set(self.0));
        }
    }
    let _back = Back(QUIET.with(|q| q.replace(true)));
    f()
}

/// Whether an agent opens something for its Agent Tab now ([`quietly`]):
/// what opens is not shown.
pub fn is_quiet() -> bool {
    QUIET.with(|q| q.get())
}

/// What an agent's quiet read ([`Ws::read_quietly`]) does once it is done,
/// on the UI thread: the Log Space's id, or why it could not be read.
pub type Then = Box<dyn FnOnce(Ws, Result<u64, String>)>;

/// A read of a Log Space from a [`Plan`]: the entry it was worked out from,
/// whether a tab showed it then, and whether the Done line says what was opened.
struct Guard {
    base: SpaceEntry,
    plan: Plan,
    tabbed: bool,
    opened: bool,
}

/// `all` (called `all_names`) with each of `paths` not in it yet, called by
/// `names` (in the order of `paths`) or its file name, numbered if taken.
fn with_new(mut all: Vec<PathBuf>, mut all_names: Vec<String>, paths: Vec<PathBuf>, names: Vec<String>) -> (Vec<PathBuf>, Vec<String>) {
    let mut names = names.into_iter();
    for p in paths {
        let given = names.next();
        if !all.contains(&p) {
            all.push(p.clone());
            let n = given.unwrap_or_else(|| crate::spaces::timeline::file_names(&[p], &all_names).remove(0));
            all_names.push(n);
        }
    }
    (all, all_names)
}

impl Ws {
    /// Shows the Log Space `id` (or its file `part` alone, a File View) in
    /// its tab, or a new one: read again from its files first when no tab had it.
    pub fn open_entry(self, id: u64, part: Option<usize>) {
        let Some(e) = self.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).cloned()) else { return };
        if let Some(space) = e.loaded.clone() {
            match part {
                Some(i) => self.show_file(id, i),
                None => self.activate(Some(SharedSpace { id, space, part: None })),
            }
            return;
        }
        match e.kind {
            SpaceKind::Live => {
                crate::live::reopen(self, id);
                // A File View shows its file again once the space reads (a Live Glob's files come later).
                if let Some(i) = part.filter(|_| self.loaded_space_untracked(id).is_some()) {
                    self.show_file(id, i);
                }
            }
            SpaceKind::Static => {
                if e.sources.is_empty() {
                    self.say(format!("Could not open {}: none of its files is here", e.name));
                    return;
                }
                // A file not there opens as missing; an old Archive Entry is
                // turned into an Unpacked File first (`saved.rs`).
                let recent = e.sources.iter().filter_map(|s| s.local_path()).collect();
                let format = e.format.clone();
                let file_formats = e.file_formats.clone();
                self.load_with_formats(Some(id), e.name.clone(), recent, part, None, format, file_formats, move || e.open_files());
            }
        }
    }

    pub fn open_space(self, paths: Vec<PathBuf>, into: Option<u64>) {
        self.open_space_as(paths, into, None, Vec::new());
    }

    /// Opens `paths` as a new Log Space called `name` (None: named after
    /// them, numbered if taken), or into the Log Space `into`. `names` are
    /// the files' names in the order of `paths`; a file without one gets its
    /// file name, numbered if the space has it.
    pub fn open_space_as(self, paths: Vec<PathBuf>, into: Option<u64>, name: Option<String>, names: Vec<String>) {
        self.open_as(paths, into, name, names, false);
    }

    /// Opens `paths` (files dropped, or chosen in the Open picker) as a new
    /// Static Log Space, unless a Static Log Space of exactly these files is
    /// there (in any order): that one opens instead, and the toast offers
    /// "Make a new one".
    pub fn open_new_space(self, paths: Vec<PathBuf>, name: Option<String>, names: Vec<String>) {
        self.open_as(paths, None, name, names, true);
    }

    fn open_as(self, paths: Vec<PathBuf>, into: Option<u64>, name: Option<String>, names: Vec<String>, check: bool) {
        if paths.is_empty() {
            return;
        }
        // Files go into a Static Log Space only: a Live one is built from what it follows.
        let target = into.filter(|&id| self.spaces.with_untracked(|v| v.iter().any(|e| e.id == id && e.kind == SpaceKind::Static)));
        let Some(id) = target else {
            let name_given = name.clone();
            let label = name.unwrap_or_else(|| numbered(&name_of(&paths), &self.names_taken()));
            let again = check.then(|| ToastAction::NewSpace { paths: paths.clone(), name: name_given.clone(), names: names.clone() });
            let (all, all_names) = with_new(Vec::new(), Vec::new(), paths, names);
            let recent = all.clone();
            self.load_with(None, label, recent, None, again, None, move || (all, all_names));
            return;
        };
        // Into a Log Space: its files as they are kept when the read starts, then these.
        self.load_planned(
            id,
            true,
            Rc::new(move |e: &SpaceEntry| {
                let mut e = e.clone();
                // Into a Log Space of one file: it takes that file's Log
                // Format (the first file's, when read), so its columns stay.
                if e.sources.len() == 1 {
                    e.format = None;
                }
                let mut names = names.clone().into_iter();
                for p in &paths {
                    let given = names.next();
                    if !e.sources.iter().any(|s| s.local_path().as_ref() == Some(p)) {
                        let n = given.unwrap_or_else(|| crate::spaces::timeline::file_names(std::slice::from_ref(p), &e.names).remove(0));
                        e.sources.push(SourceSpec::of_path(p));
                        e.names.push(n);
                    }
                }
                Some(e)
            }),
        );
    }

    /// Reads the Log Space `id` again as `plan` makes it from its entry as
    /// it is when the read starts (its name, its files and their names; None:
    /// nothing to read any more). If the entry changed while it was read
    /// (another open into it, a rename), it is read again from `plan`, so
    /// neither change is lost; if it was removed meanwhile, the read is
    /// dropped; if its last tab was closed meanwhile, it keeps the change and
    /// stays closed. `opened`: the Done line says what was opened in it.
    pub fn load_planned(self, id: u64, opened: bool, plan: Plan) {
        self.load_planned_at(id, opened, None, plan);
    }

    /// [`Ws::load_planned`] that shows file `part` alone when it is read (a
    /// file Shown Alone stays so while its format changes, ADR-0029); None
    /// shows the Log Space.
    pub fn load_planned_at(self, id: u64, opened: bool, part: Option<usize>, plan: Plan) {
        let Some(base) = self.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).cloned()) else { return };
        let Some(next) = plan(&base) else { return };
        if next.sources.is_empty() {
            return;
        }
        let tabbed = self.tabs.with_untracked(|v| v.iter().any(|t| t.space == id));
        let recent = next.sources.iter().filter_map(|s| s.local_path()).collect();
        let guard = Guard { base, plan, tabbed, opened };
        let format = next.format.clone();
        let file_formats = next.file_formats.clone();
        self.read(Some(id), next.name.clone(), recent, part, None, Some(guard), format, file_formats, None, move || next.open_files());
    }

    /// Reads `paths` as a new Static Log Space called `name` (None: named
    /// after them, numbered if taken), or the Static Log Space `id` again
    /// from its files, for an agent's Agent Tab (MCP `open_tab`): nothing
    /// shows, no tab of the user's opens, nothing goes in Recent, and the
    /// status bar says only "Opening…" meanwhile. `then` gets the Log
    /// Space's id once its lines are read, or why it could not be.
    pub fn read_quietly(self, id: Option<u64>, paths: Vec<PathBuf>, name: Option<String>, then: Then) {
        match id {
            None => {
                let label = name.unwrap_or_else(|| numbered(&name_of(&paths), &self.names_taken()));
                let (all, all_names) = with_new(Vec::new(), Vec::new(), paths, Vec::new());
                let recent = all.clone();
                self.read(None, label, recent, None, None, None, None, Default::default(), Some(then), move || (all, all_names));
            }
            Some(id) => {
                let Some(e) = self.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).cloned()) else {
                    return then(self, Err(format!("There is no Log Space {id}.")));
                };
                if e.sources.is_empty() {
                    return then(self, Err(format!("Could not open {}: none of its files is here", e.name)));
                }
                let recent = e.sources.iter().filter_map(|s| s.local_path()).collect();
                let format = e.format.clone();
                let file_formats = e.file_formats.clone();
                self.read(Some(id), e.name.clone(), recent, None, None, None, format, file_formats, Some(then), move || e.open_files());
            }
        }
    }

    /// Reads the files and their names `files` gives as the Log Space
    /// `space_label`: the Log Space `id` again, or a new one; `files` is
    /// called off the UI thread (it may unpack Archives); `recent` is what
    /// Recent keeps of them. Then shows its file `part` alone (a File View
    /// tab kept from the last run), or the Log Space when `part` is None.
    /// With `again` (a new Log Space only), a Static Log Space of the same
    /// files, once Archives are read, opens instead, and the toast's button
    /// does `again`.
    /// `format` is the Log Space's own Log Format, as kept (ADR-0022).
    #[allow(clippy::too_many_arguments)]
    pub fn load_with(self, id: Option<u64>, space_label: String, recent_paths: Vec<PathBuf>, part: Option<usize>, again: Option<ToastAction>, format: Option<log_core::log_format::FormatChoice>, files: impl FnOnce() -> (Vec<PathBuf>, Vec<String>) + Send + 'static) {
        self.load_with_formats(id, space_label, recent_paths, part, again, format, Default::default(), files);
    }

    /// [`Ws::load_with`] for a Log Space already kept: `file_formats` are its
    /// Source Files' Log Formats (`SpaceEntry::file_formats`, by the file's
    /// place in `files`), which a file Shown Alone, or the only file of the
    /// Log Space, reads with (ADR-0029).
    #[allow(clippy::too_many_arguments)]
    pub fn load_with_formats(self, id: Option<u64>, space_label: String, recent_paths: Vec<PathBuf>, part: Option<usize>, again: Option<ToastAction>, format: Option<log_core::log_format::FormatChoice>, file_formats: std::collections::BTreeMap<usize, log_core::log_format::FormatChoice>, files: impl FnOnce() -> (Vec<PathBuf>, Vec<String>) + Send + 'static) {
        self.read(id, space_label, recent_paths, part, again, None, format, file_formats, None, files);
    }

    /// `quiet`: an agent's read ([`Ws::read_quietly`]): nothing shows, and
    /// it says how it went to `quiet` only.
    #[allow(clippy::too_many_arguments)]
    fn read(self, id: Option<u64>, space_label: String, recent_paths: Vec<PathBuf>, part: Option<usize>, again: Option<ToastAction>, guard: Option<Guard>, format: Option<log_core::log_format::FormatChoice>, file_formats: std::collections::BTreeMap<usize, log_core::log_format::FormatChoice>, quiet: Option<Then>, files: impl FnOnce() -> (Vec<PathBuf>, Vec<String>) + Send + 'static) {
        let Ws { root, status, load_pct, .. } = self;
        // The Static Log Spaces to look for the same files in, in sidebar order.
        let existing: Vec<(u64, String, Vec<SourceSpec>)> = match (&again, id) {
            (Some(_), None) => self.spaces.with_untracked(|v| v.iter().filter(|e| e.kind == SpaceKind::Static && !e.sources.is_empty()).map(|e| (e.id, e.name.clone(), e.sources.clone())).collect()),
            _ => Vec::new(),
        };
        // A new Log Space, or files opened into one: the Done line says what.
        let say_opened = id.is_none() || guard.as_ref().is_some_and(|g| g.opened);
        let all = recent_paths;
        let count = all.len();
        status.set(format!("Opening {}…", crate::kit::plural(count, "file")));
        crate::diagnostics::activity::record("open-file", format!("{count} file(s) into {}", if id.is_some() { "a Log Space" } else { "a new Log Space" }));
        // An agent's read shows nothing; the user's says where Archives were unpacked.
        let shows_progress = quiet.is_none();
        if shows_progress {
            load_pct.set(Some(0));
        }
        let noted = take_noted();
        let had_noted = !noted.is_empty();
        // The Row Order and the Rotation Chain numbering the Log Space was kept with (a new one: Auto).
        // and the order its files are listed in (dragged), which File order and Auto follow.
        let (row_order, numbering, listed) = id
            .and_then(|id| self.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| (e.row_order(), e.rotation_numbering, e.file_order.clone()))))
            .unwrap_or((log_core::row_order::RowOrder::Auto, Default::default(), Vec::new()));
        // The Scope it is read under: the Log Space's own (a new one reads every line).
        let scope = Arc::new(id.and_then(|id| self.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| e.scope.compile()))).unwrap_or_default());
        root.run(|| spawn(async move {
            let label = space_label.clone();
            let label_for_log = space_label.clone();
            // An Archive unpacks beside itself and opens as the files it gave.
            let progress = log_core::files::archives::Progress::new();
            if had_noted {
                progress.mark_had_archive();
            }
            let unpacking = progress.clone();
            let open = move || {
                let (opened, names) = files();
                let asked = opened.len();
                let log_core::files::archives::Opened { paths: opened, names, reports } = log_core::files::archives::expand(&opened, &names, &unpacking).map_err(std::io::Error::other)?;
                // The places the Source File's Log Formats are kept by hold only while no Archive gave more files.
                let file_formats = if opened.len() == asked { file_formats } else { Default::default() };
                if !existing.is_empty() {
                    let mine = file_keys(opened.iter().map(|p| SourceSpec::of_path(p)));
                    if let Some((id, name, _)) = existing.into_iter().find(|(_, _, sources)| file_keys(sources.iter().cloned()) == mine) {
                        return Ok((Opened::Existing(id, name), reports));
                    }
                }
                let idx_progress = shows_progress.then(|| unpacking.begin_indexing(&opened));
                Space::open_in_with_progress_ordered(&crate::formats::library(), label, &opened, &names, format, &file_formats, RULER_BUCKETS, CONTENTS_LABELS, idx_progress, row_order, numbering, &listed, &scope).map(|sp| (Opened::Read(sp), reports))
            };
            // The status line and loading bar follow unpacking & indexing while the read runs off the UI thread.
            match self.unpacking(&progress, shows_progress, &space_label, blocking(open)).await {
                Ok(Ok((Opened::Existing(found, name), _))) => {
                    status.set(String::new());
                    if shows_progress {
                        load_pct.set(None);
                    }
                    if let Some(then) = quiet {
                        return then(self, Ok(found));
                    }
                    self.open_entry(found, None);
                    if let Some(again) = again {
                        self.say_with(format!("Opened the existing Log Space {name}"), again);
                    }
                }
                Ok(Ok((Opened::Read(sp), mut reports))) => {
                    reports.extend(noted);
                    let Some((id, sp)) = self.read_into(id, guard, sp) else {
                        if shows_progress {
                            load_pct.set(None);
                        }
                        if let Some(then) = quiet {
                            then(self, Err(format!("{label_for_log} was removed or changed while it was read")));
                        }
                        return;
                    };
                    match quiet {
                        Some(then) => {
                            log::info!("opened Log Space {id} \"{space_label}\" for an agent: {} files, {} rows", sp.files.len(), sp.len());
                            self.put_loaded(id, SpaceKind::Static, Arc::new(sp));
                            status.set(String::new());
                            schedule_save(self);
                            then(self, Ok(id));
                        }
                        None => {
                            self.show_read(id, sp, part, space_label, all, say_opened);
                            // After "Opened …": where the Archives were unpacked, with a button to show it.
                            if let Some((text, folder)) = unpack_note(&reports) {
                                self.say_with(text, ToastAction::Reveal { folder });
                            }
                        }
                    }
                }
                Ok(Err(e)) => {
                    log::warn!("open Log Space failed: {} files ({label_for_log}): {}", count, log_core::fail::describe(&e));
                    status.set(String::new());
                    if shows_progress {
                        load_pct.set(None);
                    }
                    match quiet {
                        Some(then) => then(self, Err(format!("Could not open: {e}"))),
                        None => self.say(format!("Could not open: {e}")),
                    }
                }
                Err(e) => {
                    log::warn!("open Log Space failed: the background task ended, {} files ({label_for_log}): {e}", count);
                    status.set(String::new());
                    if shows_progress {
                        load_pct.set(None);
                    }
                    match quiet {
                        Some(then) => then(self, Err(format!("Could not open: {e}"))),
                        None => self.say(format!("Could not open: {e}")),
                    }
                }
            }
        }));
    }

    /// The id the read `sp` goes in: Log Space `id` (if it is still as it
    /// was), or a new one. None: it goes nowhere now (removed meanwhile, read
    /// again, or kept without a tab).
    fn read_into(self, id: Option<u64>, guard: Option<Guard>, sp: Space) -> Option<(u64, Space)> {
        let status = self.status;
        let load_pct = self.load_pct;
        let Some(id) = id else {
            let id = self.next_id.get_untracked();
            self.next_id.set(id + 1);
            return Some((id, sp));
        };
        let Some(now) = self.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).cloned()) else {
            // Removed while it was read: it stays removed.
            status.set(String::new());
            load_pct.set(None);
            return None;
        };
        let Some(g) = guard else { return Some((id, sp)) };
        if (&now.name, &now.sources, &now.names, &now.format, &now.scope) != (&g.base.name, &g.base.sources, &g.base.names, &g.base.format, &g.base.scope) {
            // It changed meanwhile: read it again from what it is now.
            status.set(String::new());
            load_pct.set(None);
            self.load_planned(id, g.opened, g.plan);
            return None;
        }
        if g.tabbed && !self.tabs.with_untracked(|v| v.iter().any(|t| t.space == id)) {
            // Its tab was closed while it was read: it keeps the
            // change, and stays closed (its lines are let go).
            let space = Arc::new(sp);
            self.spaces.update(|v| {
                if let Some(e) = v.iter_mut().find(|e| e.id == id) {
                    e.read_from(&space);
                    e.loaded = None;
                }
            });
            schedule_save(self);
            status.set(String::new());
            load_pct.set(None);
            return None;
        }
        Some((id, sp))
    }

    /// Shows the read `sp` as Log Space `id` (or its file `part` alone), says
    /// so, and keeps the files `all` in Recent.
    fn show_read(self, id: u64, sp: Space, part: Option<usize>, space_label: String, all: Vec<PathBuf>, say_opened: bool) {
        // What the Done line names: the file's own name, as the space shows it.
        let what = match sp.files.as_slice() {
            [one] => one.name.clone(),
            fs => format!("{} files", fs.len()),
        };
        log::info!("opened Log Space {id} \"{space_label}\": {} files, {} rows", sp.files.len(), sp.len());
        // The line selected now (when this view is read again, e.g. under a new Scope): kept if the new rows still have it, else the nearest kept line after it.
        // (A file Shown Alone is made step by step off this thread: it keeps no line.)
        let keep = if part.is_none() { crate::filter::scope::line_before(self, id, None) } else { None };
        let space = Arc::new(sp);
        self.put_loaded(id, SpaceKind::Static, space.clone());
        match part {
            Some(i) => self.show_file(id, i),
            None => self.activate(Some(SharedSpace { id, space, part: None })),
        }
        crate::filter::scope::line_after(self, keep);
        self.status.set(String::new());
        self.load_pct.set(None);
        if say_opened {
            self.say(format!("Opened {what} in {space_label}"));
        }
        // Copies of a Device's files: its own Recent entry opens them again.
        let copies = crate::files::paths::copies_root();
        if !all.iter().all(|p| p.starts_with(&copies)) {
            let mut r = self.recent.get();
            picker::remember(&mut r, Recent::local(space_label, all));
            self.recent.set(r);
        }
    }
}

impl Ws {
    /// Waits for `job`, a blocking task that unpacks/indexes with `progress`,
    /// updating `load_pct` continuously and `status` while unpacking (`show`:
    /// off for an agent's read, which shows nothing).
    pub(crate) async fn unpacking<T>(
        self,
        progress: &log_core::files::archives::Progress,
        show: bool,
        space_label: &str,
        mut job: tokio::task::JoinHandle<T>,
    ) -> Result<T, tokio::task::JoinError> {
        loop {
            tokio::select! {
                r = &mut job => return r,
                _ = timer(UNPACK_TICK) => {
                    if !show {
                        continue;
                    }
                    self.load_pct.set(Some(progress.bar_percent()));
                    if let Some((name, percent)) = progress.snapshot() {
                        self.status.set(unpacking_line(&name, percent));
                    } else if progress.had_archive() {
                        self.status.set(format!("Reading {space_label}…"));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(archive: &str, folder: &str, wrote: bool) -> log_core::files::archives::Report {
        log_core::files::archives::Report { archive: archive.into(), folder: folder.into(), wrote, ..Default::default() }
    }

    #[test]
    fn unpacking_says_where_only_when_it_wrote() {
        // Reused files: nothing to say.
        assert_eq!(unpack_note(&[report("/d/bundle.zip", "/d/bundle", false)]), None);
        assert_eq!(unpack_note(&[]), None);
        let (text, folder) = unpack_note(&[report("/d/bundle.zip", "/d/bundle", true)]).unwrap();
        assert_eq!(text, "Unpacked to /d/bundle");
        assert_eq!(folder, PathBuf::from("/d/bundle"));
        // Two Archives, one of them reused.
        let (text, folder) = unpack_note(&[report("/d/a.zip", "/d/a", false), report("/d/b.zip", "/d/b", true)]).unwrap();
        assert_eq!((text.as_str(), folder), ("Unpacked to /d/b", PathBuf::from("/d/b")));
    }

    #[test]
    fn unpacking_names_the_fallback_and_the_skipped() {
        let mut r = report("/Volumes/Logs/bundle.zip", "/cfg/Extracted/bundle", true);
        r.fallback = Some("Permission denied".into());
        r.skipped = vec!["a/very/long.log: path too long".into()];
        let (text, _) = unpack_note(&[r]).unwrap();
        assert!(text.starts_with("Unpacked to /cfg/Extracted/bundle"), "{text}");
        assert!(text.contains("bundle.zip cannot be written to (Permission denied)"), "{text}");
        assert!(text.contains("skipped 1 file: a/very/long.log: path too long"), "{text}");
    }

    #[test]
    fn the_status_line_follows_the_unpacking() {
        assert_eq!(unpacking_line("bundle.zip", 42), "Unpacking bundle.zip… 42%");
    }
}
