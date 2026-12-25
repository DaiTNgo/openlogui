//! A Static Log Space: its files, how it was read, and the skew of its times.

use crate::space::reading::Stats;
use crate::filter_index::ViewIndex;
use crate::log_format::FormatChoice;
use crate::log_format::LogFormat;
use crate::row_order::RowOrder;
use crate::parsed_file::ParsedFile;
use crate::text_metrics::text_cells;
use crate::view_data::ViewData;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::OnceLock;
use super::levels::Levels;
use super::peaks::Peaks;

/// One file of a Log Space.
pub struct SpaceFile {
    /// Its name in the sidebar and the SOURCE column.
    pub name: String,
    /// `name`, shared by every row read from the file (their SOURCE).
    pub(super) source: Arc<str>,
    pub path: PathBuf,
    pub(super) parsed: ParsedFile,
    /// It was not found when the Log Space was read: it is there with no
    /// lines, keeping its place and name, until it is located or removed.
    pub missing: bool,
    /// Most of its lines do not match the Log Format of its Log Space (of
    /// several files): its row in the sidebar carries a warning.
    pub mismatch: bool,
    /// Its lines are held in memory (a Live file: `SpaceFile::read`), not
    /// read from `path`: read again with another Log Format from those
    /// bytes, never from `path`.
    pub(super) held: bool,
    /// Its Clock Offset in µs (a Live Log Space's Device Clock Offset, 0 in
    /// any other): added to the time of its lines when the rows are ordered
    /// and when Time Range, Go to Time and Time Delta read it.
    pub(super) offset_us: i64,
    /// A Live file's id and the place of its first line held among every
    /// line it held ([`Space::row_key`]); None in a Static Log Space.
    pub(super) row_key: Option<(u64, i64)>,
    /// A copy made by Copy as one file (`copy_one_file`): the Source File of
    /// each of its lines, shown in the SOURCE column in place of `name`.
    pub(super) row_sources: Option<Arc<crate::source_map::SourceMap>>,
}

/// The Log Format a Log Space reads its lines with (ADR-0022), and the
/// columns it gives the views.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    /// The format applied (None: Auto-detect): the file's own in a Log
    /// Space of one file, the Log Space's in one of several.
    pub format: Option<LogFormat>,
    /// The Log Space's own Log Format, to keep with it (None: not set yet).
    pub kept: Option<FormatChoice>,
    /// The format's fields in its order (`timestamp`, `pid`, `level`, …).
    pub fields: Vec<String>,
}

impl Default for Reading {
    fn default() -> Self {
        Reading::of(None, None)
    }
}

impl Reading {
    pub fn of(format: Option<LogFormat>, kept: Option<FormatChoice>) -> Self {
        let fields = crate::formats::fields_of(format.as_ref());
        Reading { format, kept, fields }
    }
}

pub struct Space {
    pub name: String,
    pub files: Vec<SpaceFile>,
    /// The merged rows, the files they read (by file id) and their Filter
    /// columns, for Filter and Highlight Rules.
    pub(super) view: ViewData,
    pub(super) parsed: HashMap<String, ParsedFile>,
    pub(super) index: ViewIndex,
    /// Counts for the status bar, the ruler and the Contents dock; times for Go to time.
    pub stats: Stats,
    /// How finely `stats` counts, to count a file shown alone the same way.
    pub(super) buckets: usize,
    pub(super) labels: usize,
    /// Each file shown alone (a click on it in the sidebar), made the first
    /// time it is asked for, from the file as already read.
    pub(super) alone: Vec<OnceLock<Arc<Space>>>,
    /// The Log Format each file reads with when shown alone (ADR-0029),
    /// worked out when the space is made: its Source File's Log Format, else
    /// its File's Own (None: Auto-detect). Differs from `reading.format` in
    /// a Log Space of several files: `alone` then reads the file again.
    pub(super) alone_formats: Vec<Option<LogFormat>>,
    /// Each row's level as the ruler counts it (0 other, 1 warn, 2 error), so
    /// rows added at the end are counted without reading the others again.
    /// Shared with the build it was appended to (`appended`).
    pub(super) levels: Levels,
    /// The same for every build made by `appended` from this one that moved
    /// no row: they hold the same rows at the same places, the later ones
    /// more at the end.
    pub(super) lineage: u64,
    /// The lineages this one was merged from, the newest first, each with how
    /// many of its first rows are still here at their places
    /// ([`Space::rows_shared_with`]). At most [`ANCESTORS`].
    pub(super) ancestors: Arc<Vec<(u64, usize)>>,
    /// Where each row sorts, to place lines older than the last row.
    pub(super) peaks: Peaks,
    /// The widest MESSAGE, in monospace columns (`widest_message`): found
    /// once when the space is made, off the UI thread.
    pub(super) widest: usize,
    /// How wide the columns are while the space is a Provisional Reading
    /// (`relabel`): from the lines around the view, its files' indexes being
    /// of the Log Format before.
    pub(super) sampled: Option<crate::column::FieldMaxChars>,
    /// The Log Format its lines are read with.
    pub reading: Reading,
    /// How the rows are ordered (`RowOrder`). Every constructor that does not
    /// say means Time. Clock Offset applies only in Time.
    pub(super) order: RowOrder,
    /// What a space that is not in time order keeps about the times of its
    /// rows (Late Lines, the earliest and latest row, whether Go to time can
    /// halve). Empty in Time and in a space of one file.
    pub(super) skew: Skew,
}

/// How many of a file's longest lines are always read to find its widest
/// MESSAGE (`Space::widest_from`), and the most read when lines of wide
/// characters keep the next one in the running.
pub(super) const WIDEST_SURE: usize = 8;
pub(super) const WIDEST_READS: usize = 256;

/// How many rows that have a time are read, from either end of the rows
/// counted, to find the first and the last clock.
pub(super) const CLOCK_TRIES: usize = 64;

/// How often a file read step by step ([`Space::alone_stepwise`]) shows what is read, at most.
pub(super) const STEP_EVERY: std::time::Duration = std::time::Duration::from_millis(150);

/// How many merges back a build still says what it shares with an older one.
/// A reader further behind than that works every row out again.
pub(super) const ANCESTORS: usize = 128;

/// The next [`Space::lineage`].
pub(super) static LINEAGE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// What a [`Space`] whose rows are not in time order keeps about their
/// times, extended as rows are added at the end (openspec `row-order`, D5,
/// D6). Shared in chunks with the builds it was appended to.
#[derive(Clone)]
pub(super) struct Skew {
    /// For each row, the greatest own time (µs) of the rows above it
    /// (`i64::MIN`: none above).
    pub(super) above: crate::chunked::Chunked<i64>,
    /// The greatest own time (µs) of the rows so far.
    pub(super) max_own: i64,
    /// The greatest effective timestamp (µs) of the rows so far.
    pub(super) max_ts: i64,
    /// A row whose file has no timestamp at all was seen (Time puts them
    /// after every timed row).
    pub(super) untimed: bool,
    /// Every row's effective timestamp is at or after the one above it, and
    /// the rows with none come last: Go to time can halve over them.
    pub(super) ordered: bool,
    /// The row with the earliest and the row with the latest own time
    /// (µs, row): the first of the earliest, the last of the latest.
    pub(super) min: Option<(i64, usize)>,
    pub(super) max: Option<(i64, usize)>,
}

impl Default for Skew {
    fn default() -> Self {
        Skew { above: Default::default(), max_own: i64::MIN, max_ts: i64::MIN, untimed: false, ordered: true, min: None, max: None }
    }
}

/// The time (µs) a line has of its own, none for a Continuation Line or a
/// line with none.
pub(super) fn own_time_of(m: &crate::index::meta::LineMeta) -> Option<i64> {
    (m.has_time() && m.flags & crate::index::meta::flags::OWN_TS != 0 && m.parent_dist == 0).then_some(m.ts_us)
}

impl SpaceFile {
    /// A file already read (the lines a Live file holds), called `name`;
    /// `path` is what it is known by (`prod-2:/var/log/api/app.log`).
    pub fn read(name: String, path: PathBuf, parsed: ParsedFile) -> Self {
        Self { source: Arc::from(name.as_str()), name, path, parsed, missing: false, mismatch: false, held: true, offset_us: 0, row_key: None, row_sources: None }
    }

    /// It starts with a UTF-16 byte order mark: it has no lines, and the
    /// sidebar says "This file is UTF-16" (`crate::index::encoding`).
    pub fn utf16(&self) -> bool {
        self.parsed.indexed.as_ref().is_some_and(|f| f.is_utf16())
    }

    /// The same file with Clock Offset `ms` (milliseconds; 0: none).
    pub fn with_clock_offset_ms(mut self, ms: i64) -> Self {
        self.offset_us = ms.saturating_mul(1000);
        self
    }

    /// The same Live file, its rows keyed by `uid` and their place among
    /// every line it held, its first line held being `first`.
    pub fn with_row_key(mut self, uid: u64, first: i64) -> Self {
        self.row_key = Some((uid, first));
        self
    }

    /// The same file, for another Log Space made from it.
    pub(super) fn again(&self) -> Self {
        Self { name: self.name.clone(), source: self.source.clone(), path: self.path.clone(), parsed: self.parsed.clone(), missing: self.missing, mismatch: self.mismatch, held: self.held, offset_us: self.offset_us, row_key: self.row_key, row_sources: self.row_sources.clone() }
    }

    pub fn line_count(&self) -> usize {
        self.parsed.len()
    }

    /// A Live file's uid and the place, among every line it held, of its
    /// first line held; `None` in a Static Log Space.
    pub fn row_key(&self) -> Option<(u64, i64)> {
        self.row_key
    }

    /// Its lines come with the Source File of each (a copy made by Copy as one file).
    pub fn has_row_sources(&self) -> bool {
        self.row_sources.is_some()
    }

    /// The Source File of line `line`: its own name, or the one its copy's `.sources` gives.
    pub(super) fn source_of(&self, line: usize) -> Arc<str> {
        self.row_sources.as_ref().and_then(|m| m.name_of(line)).cloned().unwrap_or_else(|| self.source.clone())
    }

    pub(super) fn source_name(&self, line: usize) -> &str {
        self.row_sources.as_ref().and_then(|m| m.name_of(line)).map_or(self.name.as_str(), |n| &**n)
    }
}


/// In a Log Space of several files, marks each file most of whose lines the
/// Log Format of `reading` does not match (`mismatch`).
pub(super) fn mark_mismatches(files: &mut [SpaceFile], reading: &Reading) {
    if files.len() > 1 {
        if let Some(f) = &reading.format {
            for file in files.iter_mut().filter(|x| !x.missing) {
                let (miss, seen) = crate::formats::mismatches(&file.parsed, f);
                file.mismatch = seen > 0 && miss * 2 > seen;
            }
        }
    }
}

impl Space {
    /// The longest value (in characters) of each column and field, over its
    /// files, from their indexes: how wide each column of the views is.
    pub fn max_chars(&self) -> crate::column::FieldMaxChars {
        if let Some(sampled) = &self.sampled {
            return sampled.clone();
        }
        let mut max = crate::column::FieldMaxChars::new();
        for f in &self.files {
            if let Some(indexed) = f.parsed.indexed.as_ref() {
                max.merge(&indexed.max_chars());
            }
        }
        max
    }

    /// How many monospace columns the widest MESSAGE takes: how wide the
    /// Main View scrolls sideways. Kept from when the space was made: the
    /// views ask on every layout.
    pub fn widest_message(&self) -> usize {
        self.widest
    }

    /// The widest MESSAGE of each file from line `from[i]` on (0 without
    /// one), found from the Line Index; only the longest lines are read
    /// (blocking). A character never takes more cells than its bytes
    /// (`text_cells`: ASCII one, a wide one 2 of its 3 or 4), so a line of
    /// `b` bytes holds a MESSAGE of at most `b` cells: the lines are read
    /// longest first until the next one could not be wider than the widest
    /// found. A line of wide characters that is not among the longest in
    /// bytes is found that way too, at most `WIDEST_READS` lines a file.
    pub(super) fn widest_from(&self, from: &[usize]) -> usize {
        let mut widest = 0;
        for (i, file) in self.files.iter().enumerate() {
            let Some(indexed) = file.parsed.indexed.as_ref() else { continue };
            for (k, (line, bytes)) in indexed.longest_lines_from(from.get(i).copied().unwrap_or(0), WIDEST_READS).into_iter().enumerate() {
                if k >= WIDEST_SURE && bytes as usize <= widest {
                    break;
                }
                if let Some(e) = file.parsed.entry(line) {
                    widest = widest.max(text_cells(e.payload()));
                }
            }
        }
        widest
    }
}
