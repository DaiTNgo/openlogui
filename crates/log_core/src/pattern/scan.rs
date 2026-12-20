//! Feeding the table: a background Scan of a Log Space's files (task 3.1) and
//! the batches of a Live Log Space (task 3.2), change `line-patterns`.
//!
//! Reading, masking and tokenizing are done in parallel blocks; one consumer
//! feeds the Drain tree **in file order** (the Log Space's file order, each
//! file in line order), so the same files give the same patterns whatever the
//! Row Order (design D3). Only Parent Lines are fed: a Continuation Line takes
//! its Parent Line's pattern and is not counted (rule 19).

use super::mask::Analyzed;
use super::table::{LineInfo, PatternTable};
use crate::model::LogLevel;
use parking_lot::RwLock;
use rayon::prelude::*;
use smol_str::SmolStr;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Lines a Scan reads at a time, as every Scan does.
const BLOCK: usize = 10_000;

/// How often a Scan tells its listener at most.
const PUBLISH_EVERY: Duration = Duration::from_millis(50);

/// A batch of this many lines or more is masked on several threads.
const PARALLEL_BATCH: usize = 1_500;

/// What a pattern needs of a Parent Line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternLine {
    /// The MESSAGE, whole (the text of a whole record for a Chunked Record).
    pub message: String,
    pub level: LogLevel,
    pub module: Option<SmolStr>,
    /// The line has a timestamp of its own.
    pub timed: bool,
}

/// One file's lines, read for patterns.
pub trait LineSource: Send + Sync {
    /// Lines the file has.
    fn lines(&self) -> usize;

    /// Lines `block` (0-based): `None` for a Continuation Line. One entry
    /// per line asked for; an error when the file no longer has them.
    fn read(&self, block: Range<usize>) -> Result<Vec<Option<PatternLine>>, String>;
}

impl LineSource for crate::index::file::IndexedFile {
    fn lines(&self) -> usize {
        self.len()
    }

    fn read(&self, block: Range<usize>) -> Result<Vec<Option<PatternLine>>, String> {
        let entries = self.parse_uncached(block.clone());
        if entries.len() < block.len() {
            return Err("the file no longer has these lines".into());
        }
        Ok(entries
            .into_iter()
            .map(|e| {
                if e.is_continuation() {
                    return None;
                }
                let tag = e.tag();
                Some(PatternLine {
                    message: e.payload().to_string(),
                    level: e.level,
                    module: (!tag.is_empty()).then(|| SmolStr::new(tag)),
                    timed: e.has_time,
                })
            })
            .collect())
    }
}

/// A Parent Line masked and tokenized, ready to feed.
#[derive(Debug, Clone)]
pub struct Prepared {
    analyzed: Analyzed,
    level: LogLevel,
    module: Option<SmolStr>,
    timed: bool,
}

impl Prepared {
    fn new(line: PatternLine) -> Self {
        Self { analyzed: Analyzed::new(&line.message), level: line.level, module: line.module, timed: line.timed }
    }
}

/// Mask and tokenize a batch of lines: in parallel from [`PARALLEL_BATCH`]
/// lines up. This is the work a Live batch does on its worker; feeding the
/// table is [`PatternTable::feed_batch`].
pub fn prepare(lines: Vec<Option<PatternLine>>) -> Vec<Option<Prepared>> {
    if lines.len() >= PARALLEL_BATCH {
        lines.into_par_iter().map(|l| l.map(Prepared::new)).collect()
    } else {
        lines.into_iter().map(|l| l.map(Prepared::new)).collect()
    }
}

impl PatternTable {
    /// Feed the lines of `file` from line `first`, in order: a batch of a
    /// Live Log Space, or one block of a Scan. Returns how many lines made a
    /// pattern more general or new, for the list to refresh.
    pub fn feed_batch(&mut self, file: usize, first: usize, batch: Vec<Option<Prepared>>) -> usize {
        let mut changed = 0;
        for (i, line) in batch.into_iter().enumerate() {
            let Some(p) = line else { continue };
            let info = LineInfo { level: p.level, module: p.module.as_deref(), timed: p.timed };
            let fed = self.feed(file, first + i, &p.analyzed, info);
            changed += usize::from(fed.created || fed.grew);
        }
        changed
    }
}

/// How far a Scan has got.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Progress {
    /// Lines read so far, and to read ("counting… 38%").
    pub scanned: usize,
    pub total: usize,
    pub done: bool,
    /// Patterns found so far.
    pub patterns: usize,
    /// Why the Scan stopped before the end, if it failed.
    pub error: Option<String>,
}

impl Progress {
    /// The fraction done, 0..=1.
    pub fn fraction(&self) -> f64 {
        if self.total == 0 { 1.0 } else { self.scanned as f64 / self.total as f64 }
    }
}

/// A running Scan: it reads every file of the Log Space and feeds `table`
/// while the list reads it (cancelled when dropped).
pub struct PatternScan {
    progress: Arc<Mutex<Progress>>,
    cancel: Arc<AtomicBool>,
    pub updates: async_channel::Receiver<Progress>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl PatternScan {
    /// Scan `sources` (a Log Space's files, in its file order) into `table`.
    pub fn start(table: Arc<RwLock<PatternTable>>, sources: Vec<Arc<dyn LineSource>>) -> Self {
        Self::start_from(table, sources, Vec::new())
    }

    /// As [`Self::start`], each file read from line `from[i]` on (0 when it
    /// has no entry): the new lines of a Live file, whose earlier lines the
    /// table already has.
    pub fn start_from(table: Arc<RwLock<PatternTable>>, sources: Vec<Arc<dyn LineSource>>, from: Vec<usize>) -> Self {
        let total: usize = sources.iter().enumerate().map(|(i, s)| s.lines().saturating_sub(from.get(i).copied().unwrap_or(0))).sum();
        let progress = Arc::new(Mutex::new(Progress { total, ..Progress::default() }));
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, updates) = async_channel::unbounded();
        let thread = {
            let (progress, cancel) = (progress.clone(), cancel.clone());
            std::thread::Builder::new()
                .name("patterns".into())
                .spawn(move || run(&table, &sources, &from, rayon::current_num_threads(), &progress, &cancel, &tx))
                .expect("spawn the patterns thread")
        };
        Self { progress, cancel, updates, thread: Some(thread) }
    }

    pub fn progress(&self) -> Progress {
        self.progress.lock().unwrap().clone()
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Release);
    }

    /// Wait for the end; how far it got.
    pub fn wait(mut self) -> Progress {
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        self.progress()
    }
}

impl Drop for PatternScan {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// The blocks of every file, in file order, each file in line order.
fn blocks(sources: &[Arc<dyn LineSource>], from: &[usize]) -> Vec<(usize, Range<usize>)> {
    let mut out = Vec::new();
    for (file, source) in sources.iter().enumerate() {
        let n = source.lines();
        let first = from.get(file).copied().unwrap_or(0).min(n);
        out.extend((first..n).step_by(BLOCK).map(|s| (file, s..(s + BLOCK).min(n))));
    }
    out
}

fn run(
    table: &RwLock<PatternTable>,
    sources: &[Arc<dyn LineSource>],
    from: &[usize],
    workers: usize,
    progress: &Mutex<Progress>,
    cancel: &AtomicBool,
    tx: &async_channel::Sender<Progress>,
) {
    let end = feed_in_rounds(table, sources, from, workers, cancel, |p| {
        *progress.lock().unwrap() = p.clone();
        let _ = tx.try_send(p);
    });
    *progress.lock().unwrap() = end.clone();
    let _ = tx.try_send(end);
}

/// Read, mask and tokenize `workers` blocks at a time in parallel, then feed
/// them in order. After each round, at most every 50 ms, `on_step` hears how
/// far it got. Stops after the round in which `cancel` is set. How far it got.
pub(crate) fn feed_in_rounds(
    table: &RwLock<PatternTable>,
    sources: &[Arc<dyn LineSource>],
    from: &[usize],
    workers: usize,
    cancel: &AtomicBool,
    mut on_step: impl FnMut(Progress),
) -> Progress {
    let order = blocks(sources, from);
    let mut p = Progress { total: order.iter().map(|(_, r)| r.len()).sum(), ..Progress::default() };
    let mut published = None::<Instant>;
    'rounds: for round in order.chunks(workers.max(1)) {
        if cancel.load(Ordering::Acquire) {
            break;
        }
        let read = |(file, block): &(usize, Range<usize>)| -> Result<Vec<Option<Prepared>>, String> {
            Ok(prepare(sources[*file].read(block.clone())?))
        };
        let results: Vec<Result<Vec<Option<Prepared>>, String>> =
            if round.len() == 1 { vec![read(&round[0])] } else { round.par_iter().with_max_len(1).map(read).collect() };
        let mut t = table.write();
        for ((file, block), result) in round.iter().zip(results) {
            match result {
                Ok(batch) => {
                    t.feed_batch(*file, block.start, batch);
                    p.scanned += block.len();
                }
                Err(e) => {
                    p.error = Some(e);
                    p.patterns = t.len();
                    break 'rounds;
                }
            }
        }
        p.patterns = t.len();
        drop(t);
        if p.scanned < p.total && published.is_none_or(|at| at.elapsed() >= PUBLISH_EVERY) {
            published = Some(Instant::now());
            on_step(p.clone());
        }
    }
    p.done = p.scanned == p.total && p.error.is_none();
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::drain::PatternId;

    /// A file of canned messages; `None` is a Continuation Line.
    struct Canned(Vec<Option<&'static str>>);

    impl LineSource for Canned {
        fn lines(&self) -> usize {
            self.0.len()
        }

        fn read(&self, block: Range<usize>) -> Result<Vec<Option<PatternLine>>, String> {
            Ok(self.0[block]
                .iter()
                .map(|m| {
                    m.map(|message| PatternLine {
                        message: message.to_string(),
                        level: LogLevel::Info,
                        module: None,
                        timed: true,
                    })
                })
                .collect())
        }
    }

    fn sources(files: Vec<Vec<Option<&'static str>>>) -> Vec<Arc<dyn LineSource>> {
        files.into_iter().map(|f| Arc::new(Canned(f)) as Arc<dyn LineSource>).collect()
    }

    fn scan(files: Vec<Vec<Option<&'static str>>>) -> (PatternTable, Progress) {
        let table = Arc::new(RwLock::new(PatternTable::new()));
        let p = PatternScan::start(table.clone(), sources(files)).wait();
        let t = Arc::try_unwrap(table).unwrap().into_inner();
        (t, p)
    }

    #[test]
    fn a_scan_feeds_every_parent_line_and_skips_continuations() {
        let (t, p) = scan(vec![vec![Some("boom now"), None, Some("boom later"), Some("ok")]]);
        assert!(p.done && p.error.is_none());
        assert_eq!((p.scanned, p.total), (4, 4));
        assert_eq!(t.id_of(0, 1), None);
        assert_eq!(t.id_of(0, 0), t.id_of(0, 2));
        assert_eq!(t.templates()[0].text(), "boom ∅");
        assert_eq!(p.patterns, 2);
    }

    #[test]
    fn files_are_fed_in_their_order() {
        // `a b c` then `a x c` join into `a ∅ c` whichever way the rows are
        // later ordered; the order they are fed in decides the template.
        let (t, _) = scan(vec![vec![Some("a b c")], vec![Some("a x c")]]);
        assert_eq!(t.templates().len(), 1);
        assert_eq!(t.id_of(0, 0), t.id_of(1, 0));
    }

    #[test]
    fn blocks_cover_every_line_of_every_file() {
        let s = sources(vec![vec![Some("x"); BLOCK + 5], vec![Some("y"); 3], vec![]]);
        let b = blocks(&s, &[]);
        assert_eq!(b, [(0, 0..BLOCK), (0, BLOCK..BLOCK + 5), (1, 0..3)]);
    }

    #[test]
    fn a_big_file_is_scanned_in_blocks_with_the_same_result_as_one_batch() {
        let lines: Vec<Option<&'static str>> =
            (0..BLOCK * 2 + 17).map(|i| Some(["alpha one", "beta two three", "gamma"][i % 3])).collect();
        let (t, p) = scan(vec![lines]);
        assert_eq!(p.scanned, BLOCK * 2 + 17);
        assert_eq!(t.len(), 3);
        assert_eq!(t.stats(PatternId(0)).unwrap().lines as usize, (BLOCK * 2 + 17).div_ceil(3));
    }

    #[test]
    fn a_scan_can_start_after_the_lines_the_table_has() {
        let table = Arc::new(RwLock::new(PatternTable::new()));
        let files = vec![vec![Some("alpha one"), Some("alpha one"), Some("beta two three")]];
        let p = PatternScan::start_from(table.clone(), sources(files), vec![2]).wait();
        assert_eq!((p.scanned, p.total, p.done), (1, 1, true));
        let t = table.read();
        assert_eq!(t.id_of(0, 0), None);
        assert!(t.id_of(0, 2).is_some());
    }

    #[test]
    fn a_failed_read_stops_the_scan_and_says_why() {
        struct Shrunk;
        impl LineSource for Shrunk {
            fn lines(&self) -> usize {
                10
            }
            fn read(&self, _: Range<usize>) -> Result<Vec<Option<PatternLine>>, String> {
                Err("the file no longer has these lines".into())
            }
        }
        let table = Arc::new(RwLock::new(PatternTable::new()));
        let p = PatternScan::start(table, vec![Arc::new(Shrunk)]).wait();
        assert!(!p.done);
        assert!(p.error.is_some());
    }

    #[test]
    fn a_cancelled_scan_stops_before_the_end() {
        let table = RwLock::new(PatternTable::new());
        let cancel = AtomicBool::new(true);
        let p = feed_in_rounds(&table, &sources(vec![vec![Some("x y"); 50]]), &[], 2, &cancel, |_| {});
        assert!(!p.done);
        assert_eq!(p.scanned, 0);
    }

    #[test]
    fn a_live_batch_is_masked_then_fed_in_order() {
        let mut t = PatternTable::new();
        let batch = |ms: &[&str]| {
            prepare(
                ms.iter()
                    .map(|m| {
                        Some(PatternLine { message: m.to_string(), level: LogLevel::Info, module: None, timed: true })
                    })
                    .collect(),
            )
        };
        let changed = t.feed_batch(0, 0, batch(&["user bob in", "user alice in"]));
        // The first made a pattern, the second made it more general.
        assert_eq!(changed, 2);
        let changed = t.feed_batch(0, 2, batch(&["user chen in"]));
        assert_eq!(changed, 0);
        assert_eq!(t.templates()[0].text(), "user ∅ in");
        assert_eq!(t.stats(PatternId(0)).unwrap().lines, 3);
    }

    #[test]
    fn a_big_batch_is_masked_in_parallel_to_the_same_result() {
        let make = |n: usize| -> Vec<Option<PatternLine>> {
            (0..n)
                .map(|i| {
                    Some(PatternLine {
                        message: format!("retry {i}/5 after {i}ms"),
                        level: LogLevel::Info,
                        module: None,
                        timed: true,
                    })
                })
                .collect()
        };
        let big = prepare(make(PARALLEL_BATCH + 10));
        let small: Vec<_> = prepare(make(10));
        assert_eq!(big[3].as_ref().unwrap().analyzed, small[3].as_ref().unwrap().analyzed);
        assert_eq!(big.len(), PARALLEL_BATCH + 10);
    }
}
