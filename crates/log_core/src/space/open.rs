//! Opening a Space: reading its files and building the merged view.

use crate::space::reading::Stats;
use crate::space::LINEAGE;
use crate::space::Skew;
use crate::space::mark_mismatches;
use crate::files::names::file_names;
use crate::filter_index::ViewIndex;
use crate::index::view_rows::ViewRows;
use crate::log_format::FormatChoice;
use crate::log_format::LogFormat;
use crate::row_order::RotationNumbering;
use crate::row_order::RowOrder;
use crate::parsed_file::ParsedFile;
use crate::space_view::build_space_view_listed;
use crate::space_view::build_space_view_with_offsets;
use crate::space_view::space_index;
use crate::workspace::log_space::LogFile;
use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use super::levels::Levels;
use super::peaks::Peaks;
use super::space::Reading;
use super::space::Space;
use super::space::SpaceFile;

impl Space {
    /// Opens and indexes every file (blocking: run it off the UI thread), merges
    /// them by timestamp and counts what the status bar shows. A file that is
    /// not there is kept with no lines, marked `missing`; any other file that
    /// cannot be read fails the whole open, naming it.
    pub fn open(name: String, paths: &[PathBuf], buckets: usize, labels: usize) -> io::Result<Self> {
        Self::open_named(name, paths, &[], None, buckets, labels)
    }

    /// As [`Space::open`], with the files called `names` (in the order of
    /// `paths`); a file without one is called by its file name, numbered.
    /// `kept` is the Log Space's own Log Format: with two files or more,
    /// every file is read with it (with the first file's when None).
    pub fn open_named(name: String, paths: &[PathBuf], names: &[String], kept: Option<FormatChoice>, buckets: usize, labels: usize) -> io::Result<Self> {
        let lib = crate::formats::library();
        Self::open_in(&lib, name, paths, names, kept, buckets, labels)
    }

    /// As [`Space::open_named`], with the Log Formats of `lib`.
    pub fn open_in(lib: &[LogFormat], name: String, paths: &[PathBuf], names: &[String], kept: Option<FormatChoice>, buckets: usize, labels: usize) -> io::Result<Self> {
        Self::open_in_with(lib, name, paths, names, kept, &BTreeMap::new(), buckets, labels)
    }

    /// As [`Space::open_in`], with the Source File's Log Format of the files
    /// kept (`file_formats`, by the file's place in `paths`, ADR-0029): a
    /// file shown alone reads with it, else with its File's Own Log Format
    /// (`alone`); a Log Space of one file reads that file so. With two files
    /// or more the whole Log Space reads with its own Log Format (`kept`)
    /// whatever `file_formats` holds.
    #[allow(clippy::too_many_arguments)]
    pub fn open_in_with(lib: &[LogFormat], name: String, paths: &[PathBuf], names: &[String], kept: Option<FormatChoice>, file_formats: &BTreeMap<usize, FormatChoice>, buckets: usize, labels: usize) -> io::Result<Self> {
        Self::open_in_with_progress(lib, name, paths, names, kept, file_formats, buckets, labels, None)
    }

    /// As [`Space::open_in_with`], incrementing `progress` by indexed bytes as each file completes blocks.
    #[allow(clippy::too_many_arguments)]
    pub fn open_in_with_progress(
        lib: &[LogFormat],
        name: String,
        paths: &[PathBuf],
        names: &[String],
        kept: Option<FormatChoice>,
        file_formats: &BTreeMap<usize, FormatChoice>,
        buckets: usize,
        labels: usize,
        progress: Option<Arc<std::sync::atomic::AtomicU64>>,
    ) -> io::Result<Self> {
        Self::open_in_with_progress_ordered(lib, name, paths, names, kept, file_formats, buckets, labels, progress, RowOrder::Time, RotationNumbering::default(), &[], &Arc::default(), &Arc::default())
    }

    /// As [`Space::open_in_with`], with the rows in Row Order `order` and the
    /// Rotation Chains of the files numbered as `numbering` says (the Log
    /// Space's saved values). Received is for a Live Log Space only: here it
    /// is read as Time.
    #[allow(clippy::too_many_arguments)]
    pub fn open_in_with_ordered(
        lib: &[LogFormat],
        name: String,
        paths: &[PathBuf],
        names: &[String],
        kept: Option<FormatChoice>,
        file_formats: &BTreeMap<usize, FormatChoice>,
        buckets: usize,
        labels: usize,
        order: RowOrder,
        numbering: RotationNumbering,
    ) -> io::Result<Self> {
        Self::open_in_with_progress_ordered(lib, name, paths, names, kept, file_formats, buckets, labels, None, order, numbering, &[], &Arc::default(), &Arc::default())
    }

    /// As [`Space::open_in_with_progress`], with the rows in Row Order
    /// `order` and the Rotation Chains numbered as `numbering` says. `listed` is
    /// the order the user listed the files in (`SpaceEntry::file_order`, places
    /// in `paths`; empty: as given), which File order, Auto and two lines of
    /// the same time follow; the rows name the files by their place in `paths`.
    ///
    /// Setting `cancel` stops it: the file being indexed within a block, and
    /// the files after it are not read. It then fails with
    /// `ErrorKind::Interrupted`: files read in part are never a Log Space. (The
    /// merge of files all read is not stopped.)
    #[allow(clippy::too_many_arguments)]
    pub fn open_in_with_progress_ordered(
        lib: &[LogFormat],
        name: String,
        paths: &[PathBuf],
        names: &[String],
        kept: Option<FormatChoice>,
        file_formats: &BTreeMap<usize, FormatChoice>,
        buckets: usize,
        labels: usize,
        progress: Option<Arc<std::sync::atomic::AtomicU64>>,
        order: RowOrder,
        numbering: RotationNumbering,
        listed: &[usize],
        scope: &Arc<crate::scope::ScopeTest>,
        cancel: &Arc<AtomicBool>,
    ) -> io::Result<Self> {
        let stopped = || cancel.load(Ordering::Acquire);
        let (reading, alone_formats) = Self::reading_of(lib, paths, kept.as_ref(), file_formats);
        let mut parsed = Vec::new();
        for path in paths {
            if stopped() {
                return Err(crate::index_cache::stopped());
            }
            let t = std::time::Instant::now();
            match crate::formats::parsed_under_scope(path, reading.format.as_ref(), scope, paths, progress.clone(), cancel) {
                Ok(p) => {
                    log::info!("read {}: {} lines in {:.2?}", path.display(), p.len(), t.elapsed());
                    parsed.push((path.clone(), p, false));
                }
                // Not the file's fault, whatever it says.
                Err(_) if stopped() => return Err(crate::index_cache::stopped()),
                Err(e) if e.kind() == io::ErrorKind::NotFound || matches!(path.try_exists(), Ok(false)) => {
                    log::warn!("read file failed: not found ({}); kept as a missing file", path.display());
                    parsed.push((path.clone(), ParsedFile::failed(format!("{}: not found", path.display())), true));
                }
                Err(e) => {
                    log::warn!("read file failed: {} ({}): {}", crate::fail::file_name(path), path.display(), crate::fail::describe(&e));
                    return Err(io::Error::new(e.kind(), format!("{}: {e}", path.display())));
                }
            }
        }
        if stopped() {
            return Err(crate::index_cache::stopped());
        }
        let mut given: Vec<String> = names.iter().take(paths.len()).cloned().collect();
        let rest = file_names(&paths[given.len()..], &given);
        given.extend(rest);
        let mut files: Vec<SpaceFile> = parsed.into_iter().zip(given).map(|((path, parsed, missing), name)| SpaceFile { source: Arc::from(name.as_str()), name, path, parsed, missing, mismatch: false, held: false, offset_us: 0, row_key: None, row_sources: None }).collect();
        // A copy of Copy as one file read alone: its `.sources` gives each line's Source File.
        if let [one] = files.as_mut_slice() {
            one.row_sources = crate::source_map::load_for(&one.path, one.line_count());
        }
        // Received is a Live Log Space's: a Static one reads it as Time.
        let order = if order.allowed(false) { order } else { RowOrder::Time };
        Ok(Self::of_ordered(name, files, reading, Some(alone_formats), order, numbering, listed, buckets, labels))
    }

    /// What a Log Space of the files at `paths` is read with, and what each of
    /// them reads with when shown alone: `kept` is its own Log Format,
    /// `file_formats` its Source File's Log Formats, by place.
    pub fn reading_of(lib: &[LogFormat], paths: &[PathBuf], kept: Option<&FormatChoice>, file_formats: &BTreeMap<usize, FormatChoice>) -> (Reading, Vec<Option<LogFormat>>) {
        let own: Vec<Option<LogFormat>> = paths.iter().map(|p| crate::formats::format_for(lib, p)).collect();
        // What each file reads with shown alone: its Source File's Log Format, else its own.
        let alone_formats: Vec<Option<LogFormat>> = own.iter().enumerate().map(|(i, o)| crate::log_format::alone_format(lib, file_formats.get(&i), o.as_ref()).cloned()).collect();
        // A Log Space of one file reads it as it is shown alone. Of several it reads with its
        // own (`kept`), the first file's as it reads alone when it has none yet: the columns
        // a file had when it was the only one stay.
        let own_refs: Vec<Option<&LogFormat>> = alone_formats.iter().map(Option::as_ref).collect();
        let (applied, kept) = crate::log_format::space_format(lib, kept, &own_refs);
        (Reading::of(applied.cloned(), kept), alone_formats)
    }

    /// A Log Space of files already read: merged by timestamp, then counted.
    /// In a Log Space of several files, a file most of whose lines its Log
    /// Format does not match is marked (`mismatch`).
    pub(super) fn of(name: String, files: Vec<SpaceFile>, reading: Reading, buckets: usize, labels: usize) -> Self {
        Self::of_with(name, files, reading, None, buckets, labels)
    }

    /// [`Space::of`] with the Log Format each file reads with when shown
    /// alone, in the order of `files` (`alone_formats`; None: every file
    /// reads as the space does, so a file shown alone is not read again).
    pub(super) fn of_with(name: String, files: Vec<SpaceFile>, reading: Reading, alone_formats: Option<Vec<Option<LogFormat>>>, buckets: usize, labels: usize) -> Self {
        Self::of_ordered(name, files, reading, alone_formats, RowOrder::Time, RotationNumbering::default(), &[], buckets, labels)
    }

    /// [`Space::of_with`] with the rows in Row Order `order` (Clock Offset is
    /// applied only in Time) and the Rotation Chains numbered as `numbering`.
    /// Received is not built here (`of_arrival_with`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn of_ordered(
        name: String,
        mut files: Vec<SpaceFile>,
        reading: Reading,
        alone_formats: Option<Vec<Option<LogFormat>>>,
        order: RowOrder,
        numbering: RotationNumbering,
        listed: &[usize],
        buckets: usize,
        labels: usize,
    ) -> Self {
        let places = files.len();
        let mut alone_formats = alone_formats.unwrap_or_else(|| files.iter().map(|_| reading.format.clone()).collect());
        alone_formats.resize(files.len(), reading.format.clone());
        mark_mismatches(&mut files, &reading);
        // A file opened twice (same path) is there once, the first time.
        let mut logs: Vec<LogFile> = Vec::new();
        let mut ordered = Vec::new();
        let mut alone_ordered = Vec::new();
        for (sf, alone_format) in files.into_iter().zip(alone_formats) {
            let log = LogFile::from_path(&sf.path.to_string_lossy());
            if !logs.iter().any(|l| l.file_id == log.file_id) {
                logs.push(log);
                ordered.push(sf);
                alone_ordered.push(alone_format);
            }
        }
        // Clock Offset orders the rows (and is added to their times) in Time only.
        let offsets_us: Vec<i64> = if order.is_time() { ordered.iter().map(|sf| sf.offset_us).collect() } else { Vec::new() };
        let refs = logs.iter().zip(&ordered).map(|(l, sf)| (l, &sf.parsed)).collect::<Vec<_>>();
        // One file has one order: its lines.
        // The user's listing holds for the files as given: a file left out (the same path twice) puts it out of use.
        let listed = if ordered.len() == places { listed } else { &[] };
        let built = if ordered.len() <= 1 { build_space_view_with_offsets(&refs, &offsets_us) } else { build_space_view_listed(&refs, &offsets_us, order, numbering, listed) };
        Self::assembled(name, logs, ordered, alone_ordered, built.view, built.index, reading, order, buckets, labels)
    }

    /// A Live Log Space's build in Received: the rows are `rows`, the order
    /// the lines arrived in (as (file place, line) packed, from the arrival
    /// sequence of the caller; nothing is sorted here), over `files` as given
    /// (none is left out: the places in `rows` are theirs). The Filter index
    /// is built over those rows. Clock Offset is not applied.
    pub fn of_arrival_with(name: String, files: Vec<SpaceFile>, rows: ViewRows, reading: Reading, alone_formats: Vec<Option<LogFormat>>, buckets: usize, labels: usize) -> Self {
        use crate::index::meta::NO_TIME;
        let mut files = files;
        let mut alone_formats = alone_formats;
        alone_formats.resize(files.len(), reading.format.clone());
        mark_mismatches(&mut files, &reading);
        let logs: Vec<LogFile> = files.iter().map(|sf| LogFile::from_path(&sf.path.to_string_lossy())).collect();
        // The files and their Markers as a build of no rows has them: only
        // the rows are the caller's.
        let none = ParsedFile::empty();
        let skeleton = build_space_view_with_offsets(&logs.iter().map(|l| (l, &none)).collect::<Vec<_>>(), &[]);
        let mut view = skeleton.view;
        view.rows = rows;
        // A file with no timestamp at all: its first line has none.
        let untimed: Vec<usize> = files.iter().enumerate().filter(|(_, sf)| sf.parsed.indexed.as_ref().and_then(|ix| ix.meta(0)).is_some_and(|m| m.ts_us == NO_TIME)).map(|(i, _)| i).collect();
        let index = space_index(&logs.iter().zip(&files).map(|(l, sf)| (l, &sf.parsed)).collect::<Vec<_>>(), &view.rows, &untimed);
        Self::assembled(name, logs, files, alone_formats, view, index, reading, RowOrder::Received, buckets, labels)
    }

    /// A space of `files` (their `logs`, in the same order) with the rows
    /// and Filter index built, counted for the status bar and the ruler.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn assembled(
        name: String,
        logs: Vec<LogFile>,
        files: Vec<SpaceFile>,
        alone_formats: Vec<Option<LogFormat>>,
        view: crate::view_data::ViewData,
        index: ViewIndex,
        reading: Reading,
        order: RowOrder,
        buckets: usize,
        labels: usize,
    ) -> Self {
        let parsed = logs.into_iter().zip(&files).map(|(l, sf)| (l.file_id, sf.parsed.clone())).collect();
        let alone = files.iter().map(|_| OnceLock::new()).collect();
        let lineage = LINEAGE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut out = Self { name, files, view, parsed, index, stats: Stats::default(), buckets, labels, alone, alone_formats, levels: Levels::default(), lineage, ancestors: Arc::default(), peaks: Peaks::default(), widest: 0, sampled: None, reading, order, skew: Skew::default() };
        let (mut levels, mut skew) = (Levels::default(), Skew::default());
        out.stats = out.count(0, Stats::default(), &mut levels, &mut skew);
        out.levels = levels;
        out.skew = skew;
        let mut peaks = Peaks::default();
        out.track_peaks(&mut peaks);
        out.peaks = peaks;
        out.widest = out.widest_from(&[]);
        out
    }

    /// A Log Space of files already read (`SpaceFile::read`) with `reading`, merged by timestamp.
    pub fn of_read(name: String, files: Vec<SpaceFile>, reading: Reading, buckets: usize, labels: usize) -> Self {
        Self::of(name, files, reading, buckets, labels)
    }

    /// [`Space::of_read`] with the Log Format each file reads with when shown
    /// alone (`alone_formats`, in the order of `files`): a Live Log Space's.
    pub fn of_read_with(name: String, files: Vec<SpaceFile>, reading: Reading, alone_formats: Vec<Option<LogFormat>>, buckets: usize, labels: usize) -> Self {
        Self::of_with(name, files, reading, Some(alone_formats), buckets, labels)
    }
}
