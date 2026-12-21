//! The live registry as the lower folders see it: what a Live Log Space shows
//! (`Info`, `FileInfo`, `Top`, `Limits`), plain queries on it, and the hooks
//! `live/` fills for the actions other folders trigger (ticket 17, R11).
//!
//! `live/` writes all of it (R3); `filter/`, `formats/`, `otel/`, `terminal/`
//! and `files/` read it from here and never name `crate::live`.

use super::Ws;
use log_core::device::Follow;
use log_core::live::source::EarlierFile;
use log_core::log_format::FormatChoice;
use log_core::row_order::RowOrder;
use log_core::scope::{Scope, SourceKind};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The `format_key` of every Browser Console source.
pub const BROWSER_KEY: &str = "browser-console";
/// The key a Log Terminal's Log Format is kept by (a command's output has no
/// file name of its own).
pub const TERMINAL_KEY: &str = "terminal";

/// The `format_key` of a followed file at `path` on a Device: its name.
pub fn key_of_path(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_string()
}


/// `kubectl logs -f worker` -> `worker`: a Remote Command's name in its space.
pub fn command_name(c: &str) -> String {
    c.split_whitespace().filter(|t| !t.starts_with('-')).last().unwrap_or(c).to_string()
}


/// The settings a Live file reads by (Settings › Live & remote).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Live Window: the newest lines each Remote File keeps.
    pub window: usize,
    /// Load More Step: older lines one Load more adds.
    pub step: usize,
    /// Full Read Limit: the most lines a file may hold.
    pub full: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { window: 100_000, step: 10_000, full: 2_000_000 }
    }
}

/// What the Break above a file's oldest line held says.
#[derive(Clone, PartialEq, Debug)]
pub enum Top {
    /// The file is held from its first line: no Break.
    Start,
    /// Older lines left the Live Window.
    Left,
    /// Load more is reading `want` older lines; `got` so far.
    Loading { want: usize, got: usize },
    /// More lines held than the Live Window: new lines no longer push them out.
    Extended,
    /// Held from the first line of `top`, the file of the oldest line held
    /// (the file followed, or a Rotated File read above it); `next`, the
    /// Generation before it (a Rotated File), is on the Device: Load more
    /// reads it.
    Generation { top: String, next: EarlierFile },
    /// As many lines held as the Full Read Limit.
    Limit,
    /// Cleared at this time; this many lines were freed.
    Cleared { at: String, freed: usize },
}


/// What one file of a Live Log Space shows.
#[derive(Clone, PartialEq, Debug)]
pub struct FileInfo {
    pub name: String,
    pub device: String,
    /// `prod-2:/var/log/api/app.log`, or `prod-2$ kubectl logs -f worker`.
    pub label: String,
    pub what: Follow,
    pub live: bool,
    pub status: String,
    /// What its source says about the connection (`status` is its text).
    pub state: log_core::live::SourceStatus,
    pub top: Top,
    /// Lost since, the next try, and the seconds until it.
    pub lost: Option<(String, u32, u64)>,
    /// Why the last try to connect failed, while it is lost.
    pub why: Option<String>,
    pub held: usize,
    /// New lines with a LEVEL of ERROR or above since it was followed
    /// (`live::held::LiveFile::errors`).
    pub errors: u64,
    /// The Clock Offset its rows have now, in milliseconds: its Device's, or
    /// 0 while "Giờ như trong file" is on (`live::held::LiveSpace::offset_for_row`).
    pub offset_ms: i64,
    /// Its lines have no time of their own: each shows the time the app read
    /// it (Arrival Time), in muted italics.
    pub arrival: bool,
    /// A Logcat of apps: its running processes, `(pid, full name)` by pid
    /// (`live::held::LiveFile::processes`).
    pub processes: Vec<(u32, String)>,
    /// A Log Terminal: where its shell stands, for the panel and the button.
    pub terminal: Option<log_core::terminal::TerminalState>,
}

/// What a Live Log Space shows, for the top bar, the Breaks and the status bar.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Info {
    pub paused: Option<String>,
    pub waiting: usize,
    pub files: Vec<FileInfo>,
    /// The Clock Offset of each Device (this computer's files under
    /// [`crate::kit::os_words::LOCAL_DEVICE`]) the Log Space follows files on, as set (also while
    /// `raw_time` is on), and "Giờ như trong file" (Sources).
    pub offsets: Vec<(String, i64)>,
    pub raw_time: bool,
    /// How its rows are ordered (`live::held::LiveSpace::order`); None until it is known.
    /// Clock Offsets and "Giờ như trong file" show and apply in Time only.
    pub order: Option<RowOrder>,
    /// Breaks drawn above rows of the merged view, by row.
    pub breaks: Arc<BTreeMap<usize, String>>,
    /// Breaks below the last row.
    pub trailing: Vec<String>,
    pub can_load_more: bool,
    pub limits: Limits,
}


/// The Live Log Space shown (its id and what it shows), if the tab shows one.
pub fn shown(w: Ws) -> Option<(u64, Option<usize>, Info)> {
    let (id, part) = w.view_key_tracked()?;
    w.live.info().with(|m| m.get(&id).cloned()).map(|i| (id, part, i))
}

/// The Devices a Live Log Space follows files on (a Log Space follows several,
/// `multi-device-live-space`), each once, in the order its files first name
/// them; its files on this computer are [`crate::kit::os_words::LOCAL_DEVICE`].
pub fn devices_of(w: Ws, id: u64) -> Vec<String> {
    w.live.info().with(|m| m.get(&id).map(|i| log_core::live::sources::distinct(&i.files.iter().map(|f| f.device.clone()).collect::<Vec<_>>())).unwrap_or_default())
}


/// Whether the Space `id` is a Live Log Space the window keeps.
pub fn is_live(w: Ws, id: u64) -> bool {
    w.live.info().with(|m| m.contains_key(&id))
}


/// The actions on the live registry that lower folders trigger, as plain
/// functions `live/` puts here when the window's state is made
/// (`live::Live::new`). The registry lives on the UI thread, so do these.
#[derive(Clone, Copy)]
pub struct Hooks {
    pub apply_scope: fn(Ws, u64, &Scope, bool) -> u64,
    pub drop_outside: fn(u64) -> u64,
    pub scope_counts: fn(u64) -> Option<(u64, u64, Vec<SourceKind>)>,
    pub mark: fn(u64) -> Option<Vec<i64>>,
    pub lines_since: fn(u64, Option<usize>, &[i64]) -> Vec<(usize, i64)>,
    pub rows_held: fn(u64, Option<usize>, &[(usize, i64)]) -> Vec<usize>,
    pub device_of_row: fn(u64, usize, Option<usize>) -> Option<String>,
    pub reading_format_id: fn(u64) -> Option<Option<String>>,
    pub source_formats: fn(u64) -> Option<BTreeMap<String, FormatChoice>>,
    pub set_format: fn(Ws, u64, FormatChoice) -> bool,
    pub set_source_format: fn(Ws, u64, &str, FormatChoice) -> bool,
    pub set_source_formats: fn(Ws, u64, BTreeMap<String, FormatChoice>) -> bool,
    pub file_format_changed: fn(Ws, &str),
}

thread_local! {
    static HOOKS: Cell<Option<Hooks>> = const { Cell::new(None) };
}

/// Called by `live/` once per window state.
pub fn set_hooks(h: Hooks) {
    HOOKS.with(|c| c.set(Some(h)));
}

fn hooks() -> Option<Hooks> {
    HOOKS.with(|c| c.get())
}

/// The Scope of the Live Log Space `id` is now `scope`; `widen`: it may keep lines it did not. Returns how many lines held lie outside it.
pub fn apply_scope(w: Ws, id: u64, scope: &Scope, widen: bool) -> u64 {
    hooks().map_or(0, |h| (h.apply_scope)(w, id, scope, widen))
}

/// "Drop them now": the lines the Live Log Space `id` holds outside its Scope go.
pub fn drop_outside(id: u64) -> u64 {
    hooks().map_or(0, |h| (h.drop_outside)(id))
}

/// How many lines of the Live Log Space `id` lie outside its Scope, how many its files dropped, and the kinds of source it has.
pub fn scope_counts(id: u64) -> Option<(u64, u64, Vec<SourceKind>)> {
    hooks().and_then(|h| (h.scope_counts)(id))
}

/// What the Terminal takes before a command runs on the Live Log Space `id`: each file's next sequence number.
pub fn mark(id: u64) -> Option<Vec<i64>> {
    hooks().and_then(|h| (h.mark)(id))
}

/// The lines of the Live Log Space `id` (or of its file `part`) that came after `marks`.
pub fn lines_since(id: u64, part: Option<usize>, marks: &[i64]) -> Vec<(usize, i64)> {
    hooks().map_or_else(Vec::new, |h| (h.lines_since)(id, part, marks))
}

/// The rows of those of `lines` still held, sorted.
pub fn rows_held(id: u64, part: Option<usize>, lines: &[(usize, i64)]) -> Vec<usize> {
    hooks().map_or_else(Vec::new, |h| (h.rows_held)(id, part, lines))
}

/// The Device of the file row `row` of the Live Log Space `id` is from.
pub fn device_of_row(id: u64, row: usize, part: Option<usize>) -> Option<String> {
    hooks().and_then(|h| (h.device_of_row)(id, row, part))
}

/// The Log Format the Live Log Space `id` reads by (outer None: not live).
pub fn reading_format_id(id: u64) -> Option<Option<String>> {
    hooks().and_then(|h| (h.reading_format_id)(id))
}

/// The Log Format each file of the Live Log Space `id` reads with when Shown Alone (None: not live).
pub fn source_formats(id: u64) -> Option<BTreeMap<String, FormatChoice>> {
    hooks().and_then(|h| (h.source_formats)(id))
}

/// The Live Log Space `id` reads by `choice`; `false` when it is not live.
pub fn set_format(w: Ws, id: u64, choice: FormatChoice) -> bool {
    hooks().is_some_and(|h| (h.set_format)(w, id, choice))
}

/// The file `key` of the Live Log Space `id` reads with `choice` when Shown Alone.
pub fn set_source_format(w: Ws, id: u64, key: &str, choice: FormatChoice) -> bool {
    hooks().is_some_and(|h| (h.set_source_format)(w, id, key, choice))
}

/// Every file's Log Format of the Live Log Space `id` at once.
pub fn set_source_formats(w: Ws, id: u64, formats: BTreeMap<String, FormatChoice>) -> bool {
    hooks().is_some_and(|h| (h.set_source_formats)(w, id, formats))
}

/// The Log Format of the files named `key` was chosen: Live Log Spaces following them take it.
pub fn file_format_changed(w: Ws, key: &str) {
    if let Some(h) = hooks() {
        (h.file_format_changed)(w, key)
    }
}
