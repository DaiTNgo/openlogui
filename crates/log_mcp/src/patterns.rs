//! The `patterns` tool (the messages of a log grouped into templates, ADR-0042,
//! mined by `log_core::pattern`) and the `pattern` argument of `read` and
//! `search`: the rows of one of them.
//!
//! The Scan is kept with the open log ([`Kept`]), so an id stays good for later
//! calls. Rows that are not those the Scan was made from (a followed log that
//! grew) are scanned again. A call that stops waiting leaves the Scan running:
//! a later call finds it further on.

use crate::logs::{Log, View};
use crate::query::{self, Pick};
use log_core::model::LogLevel;
use log_core::pattern::drain::{MAX_PATTERNS, PatternId};
use log_core::pattern::list::{self, Narrow, Sort};
use log_core::pattern::of_space::{read_since, sources_of};
use log_core::pattern::recount;
use log_core::pattern::scan::{LineSource, PatternScan, Progress};
use log_core::pattern::table::{PatternTable, level_rank};
use log_core::pattern::RwLock;
use log_core::row_count::escape;
use log_core::row_set::RowSet;
use log_core::space::Space;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const DEFAULT_LIMIT: usize = 20;
/// How long a call waits for the Scan: under the call's 30 s, so what was read
/// by then can still be counted and answered.
pub(crate) const WAIT: Duration = Duration::from_secs(25);
/// Rows looked at between two looks at the stop flag.
const CHECK_STOP: usize = 4096;

/// The patterns of one open log, once asked for.
pub type Kept = Mutex<Option<Arc<Mined>>>;

/// One Scan and what it fills.
pub struct Mined {
    /// The rows it was made from: the ids hold for these.
    space: Arc<Space>,
    table: Arc<RwLock<PatternTable>>,
    scan: PatternScan,
}

impl Mined {
    fn start(space: Arc<Space>, sources: Vec<Arc<dyn LineSource>>) -> Mined {
        let table = Arc::new(RwLock::new(PatternTable::new()));
        let scan = PatternScan::start(table.clone(), sources);
        Mined { space, table, scan }
    }
}

/// What `patterns` was asked for, besides the rows.
#[derive(Default)]
pub struct Ask {
    pub sort: Option<String>,
    pub find: Option<String>,
    pub since: Option<String>,
    pub limit: Option<usize>,
}

/// The Scan of `view`'s rows: the one kept, or a new one; true when that one
/// replaces the Scan of other rows.
fn mined_of(kept: &Kept, view: &View) -> (Arc<Mined>, bool) {
    let mut slot = kept.lock().unwrap();
    if let Some(mined) = slot.as_ref().filter(|m| Arc::ptr_eq(&m.space, &view.space)) {
        return (mined.clone(), false);
    }
    let again = slot.is_some();
    let mined = Arc::new(Mined::start(view.space.clone(), sources_of(&view.space)));
    *slot = Some(mined.clone());
    (mined, again)
}

/// Waits until the Scan ends or `wait` has passed; how far it got.
fn scanned(kept: &Kept, mined: &Mined, wait: Duration, stop: &AtomicBool) -> Result<Progress, String> {
    let from = Instant::now();
    loop {
        let progress = mined.scan.progress();
        if let Some(e) = &progress.error {
            // The next call tries again.
            *kept.lock().unwrap() = None;
            return Err(format!("the patterns could not be mined: {e}"));
        }
        if stop.load(Ordering::Relaxed) {
            return Err("stopped".into());
        }
        if progress.done || from.elapsed() >= wait {
            return Ok(progress);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn part(progress: &Progress) -> String {
    format!("only about {} of {} lines were read (each file from its start, the files in order)", progress.scanned, progress.total)
}

fn level_name(level: Option<LogLevel>) -> &'static str {
    match level {
        Some(LogLevel::Fatal) => "FATAL",
        Some(LogLevel::Error) => "ERROR",
        Some(LogLevel::Warn) => "WARN",
        Some(LogLevel::Info) => "INFO",
        Some(LogLevel::Debug) => "DEBUG",
        Some(LogLevel::Verbose) => "VERBOSE",
        Some(LogLevel::Unknown) | None => "",
    }
}

/// The highest level among `rows` and how many of them have it, from the
/// levels the Line Index keeps: no line is read.
fn worst_level(space: &Space, rows: &RowSet, stop: &AtomicBool) -> Result<(Option<LogLevel>, usize), String> {
    let (mut worst, mut having): (Option<LogLevel>, usize) = (None, 0);
    for (i, row) in rows.into_iter().enumerate() {
        if i % CHECK_STOP == 0 && stop.load(Ordering::Relaxed) {
            return Err("stopped".into());
        }
        let level = space.row_level(row).unwrap_or(LogLevel::Unknown);
        if worst == Some(level) {
            having += 1;
        } else if worst.is_none_or(|w| level_rank(level) > level_rank(w)) {
            (worst, having) = (Some(level), 1);
        }
    }
    Ok((worst, having))
}

/// The level cell: the highest level, and how many of the `count` rows have it when not all do.
fn level_cell(level: Option<LogLevel>, having: usize, count: usize) -> String {
    match level_name(level) {
        "" => String::new(),
        name if having < count => format!("{name} {having}"),
        name => name.into(),
    }
}

/// The answer of `patterns` (blocking).
pub fn patterns(log: &Log, pick: &Pick, ask: &Ask, stop: &AtomicBool) -> Result<String, String> {
    answer(&log.view()?, &log.patterns, pick, ask, WAIT, stop)
}

fn answer(view: &View, kept: &Kept, pick: &Pick, ask: &Ask, wait: Duration, stop: &AtomicBool) -> Result<String, String> {
    let space = &*view.space;
    let sort = match ask.sort.as_deref() {
        None | Some("count") => Sort::Count,
        Some("level") => Sort::Level,
        Some("first") => Sort::First,
        Some("last") => Sort::Last,
        Some(_) => return Err("sort is count, level, first or last".into()),
    };
    let since = match ask.since.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(typed) => Some(read_since(typed, space).ok_or_else(|| format!("since: \"{typed}\" is not a time of this log; write it like 10:05, -15m or 2026-12-22 10:05:00"))?),
        None => None,
    };
    let (set, said) = query::selected(view, pick, stop)?;
    let (mined, again) = mined_of(kept, view);
    let progress = scanned(kept, &mined, wait, stop)?;

    let table = mined.table.read();
    let rows = table.rowsets((0..space.len()).filter_map(|r| space.at(r)));
    // As the app counts: a Continuation Line is part of its Parent Line's.
    let counted: RowSet = (&set).into_iter().filter(|&r| !space.row_time(r).is_some_and(|(_, continuation)| continuation)).collect();
    let time_of = |r: usize| space.row_time(r).and_then(|(own, _)| own).map(|us| us as f64 / 1e6);
    let recount = recount::recount(&table, &rows, &counted, &time_of);
    let mut items = list::items(&table, &recount, &time_of);
    // `items` has the level of all the pattern's lines, as the app shows it;
    // here it is of the rows picked, as the count is.
    let mut having = Vec::with_capacity(items.len());
    for item in &mut items {
        let (level, n) = worst_level(space, &rows.rows(item.id).intersect(&counted), stop)?;
        item.level = level;
        having.push(n);
    }
    let narrow = Narrow { find: ask.find.clone().unwrap_or_default(), since, only_new: since.is_some(), ..Narrow::default() };
    let order = list::arrange(&items, sort, &narrow);
    let shown = order.len().min(ask.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, query::MAX_LIMIT));

    let covered: usize = items.iter().map(|i| i.counted.count).sum();
    let mut first = format!("{} patterns cover {covered} rows", items.len());
    if order.len() < items.len() {
        first.push_str(&format!("; {} match find/since", order.len()));
    }
    first.push_str(&format!("; {shown} shown"));
    if shown < order.len() {
        first.push_str(&format!("; {} more: raise limit", order.len() - shown));
    }
    let mut out = vec![first];
    if !progress.done {
        out.push(format!("INCOMPLETE: {}. Counts are of that part; call patterns again for the rest", part(&progress)));
    }
    if again {
        out.push("note: the log changed and was scanned again: ids of earlier answers do not hold".into());
    }
    if table.is_full() {
        out.push(format!("note: the table is full ({MAX_PATTERNS} patterns): later new messages are counted as \"Other messages\""));
    }
    out.extend(view.notes.iter().cloned());
    out.extend(said);
    if shown > 0 {
        out.push("id\tcount\thighest level (its rows, if not all)\tfirst\tlast\tpattern".into());
    }
    // The time as the row writes it, as `read` gives it.
    let time = |row: Option<usize>| row.and_then(|r| space.parsed(r, 1).pop()).map(|r| escape(&r.time().to_string())).unwrap_or_default();
    for &i in order.iter().take(shown) {
        let item = &items[i];
        out.push(format!(
            "{}\t{}\t{}\t{}\t{}\t{}",
            item.id.0,
            item.counted.count,
            level_cell(item.level, having[i], item.counted.count),
            time(item.counted.first),
            time(item.counted.last),
            escape(&item.text)
        ));
    }
    Ok(out.join("\n"))
}

/// Turns `view` to the rows the Scan was made from, where its ids mean what
/// `patterns` said: a followed log has grown since, and another Scan could give
/// an id to another message.
pub(crate) fn as_scanned(view: &mut View, kept: &Kept) {
    if let Some(mined) = kept.lock().unwrap().as_ref().filter(|m| !Arc::ptr_eq(&m.space, &view.space)) {
        view.space = mined.space.clone();
        view.notes.push("note: rows as of the last call of patterns; call it again for newer lines".into());
    }
}

/// The rows of pattern `id`, their Continuation Lines with them, and what to
/// say of it (blocking).
pub(crate) fn rows_of(view: &View, kept: &Kept, id: u64, wait: Duration, stop: &AtomicBool) -> Result<(RowSet, Vec<String>), String> {
    let unknown = || format!("there is no pattern {id}: call patterns for the ids of this log");
    if kept.lock().unwrap().is_none() {
        return Err(unknown());
    }
    let pattern = u32::try_from(id).map(PatternId).map_err(|_| unknown())?;
    let (mined, _) = mined_of(kept, view);
    let progress = scanned(kept, &mined, wait, stop)?;

    let space = &*view.space;
    let table = mined.table.read();
    if table.template(pattern).is_none() && !(pattern.is_other() && table.has_other()) {
        return Err(unknown());
    }
    let rows: RowSet = (0..space.len())
        .filter(|&r| {
            let Some((f, line)) = space.at(r) else { return false };
            let of = table.id_of(f, line).or_else(|| {
                // A Continuation Line has its Parent Line's pattern.
                let file = space.file_parsed(f)?.indexed.as_ref()?;
                table.id_of(f, file.meta(line)?.parent_of(line)?)
            });
            of == Some(pattern)
        })
        .collect();
    let mut notes = Vec::new();
    if !progress.done {
        notes.push(format!("INCOMPLETE: {}; rows of this pattern in the rest are missing", part(&progress)));
    }
    Ok((rows, notes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logs::{self, OpenAsk};
    use crate::roots::Roots;
    use log_core::pattern::scan::PatternLine;
    use std::ops::Range;

    /// A file whose lines cannot be read until `open` is set.
    struct Gated {
        file: Arc<dyn LineSource>,
        open: Arc<AtomicBool>,
    }

    impl LineSource for Gated {
        fn lines(&self) -> usize {
            self.file.lines()
        }

        fn read(&self, block: Range<usize>) -> Result<Vec<Option<PatternLine>>, String> {
            while !self.open.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(1));
            }
            self.file.read(block)
        }
    }

    #[test]
    fn a_scan_cut_by_time_says_so_and_goes_on() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.log");
        std::fs::write(&path, "2026-12-08 10:00:00.000 INFO user alice in\n2026-12-08 10:00:01.000 INFO user bob in\n").unwrap();
        let roots = Roots::new(vec![dir.path().to_path_buf()]).unwrap();
        let ask = OpenAsk {
            paths: vec![path.display().to_string()],
            log_format: None,
            template: Some("%{TIMESTAMP:timestamp} %{LEVEL:level} %{GREEDY:message}".into()),
            order: None,
        };
        let (log, _) = logs::open(&roots, ask).unwrap();
        let view = log.view().unwrap();
        let open = Arc::new(AtomicBool::new(false));
        let file = sources_of(&view.space).remove(0);
        let gated: Arc<dyn LineSource> = Arc::new(Gated { file, open: open.clone() });
        *log.patterns.lock().unwrap() = Some(Arc::new(Mined::start(view.space.clone(), vec![gated])));
        let stop = AtomicBool::new(false);
        let (pick, ask) = (Pick::default(), Ask::default());

        let cut = answer(&view, &log.patterns, &pick, &ask, Duration::from_millis(20), &stop).unwrap();
        assert!(cut.starts_with("0 patterns cover 0 rows"), "{cut}");
        assert!(cut.contains("INCOMPLETE") && cut.contains("0 of 2 lines"), "{cut}");
        let cancelled = answer(&view, &log.patterns, &pick, &ask, WAIT, &AtomicBool::new(true));
        assert!(cancelled.is_err(), "{cancelled:?}");

        open.store(true, Ordering::Relaxed);
        let whole = answer(&view, &log.patterns, &pick, &ask, WAIT, &stop).unwrap();
        assert!(whole.starts_with("1 patterns cover 2 rows"), "{whole}");
        assert!(!whole.contains("INCOMPLETE") && whole.contains("user ∅ in"), "{whole}");
    }
}
