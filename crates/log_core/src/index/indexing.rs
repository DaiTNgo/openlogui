//! Indexing (decision 7): a file's Line Index, `LineMeta`, Filter columns
//! and column widths built in the background, published as they grow.
//!
//! 1. A reader thread reads the source in blocks (a small first one so the
//!    first lines show early, then 4 MiB), each ending at a line break, at
//!    most four ahead of the workers.
//! 2. Workers read the lines of a block in parallel: their metadata and
//!    their column values (`ChunkColumns`).
//! 3. The blocks are added in file order, which settles the lines at the
//!    top of a block that continue a line of the block before.
//!
//! Each added block is published to `Indexed` at once; `Progress` tells a
//! listener, at most every 50 ms (and for the first and last block). A
//! cancelled Indexing keeps the lines added so far.

use super::fast;
use super::line_index::{line_text, split_lines};
use super::meta::{RawMeta, micros, seconds};
use super::kept_records::Places;
use super::records::{self, SplitLine};
use super::{FileIndex, ByteSource};
use crate::column::FieldMaxChars;
use crate::filter_index::{ChunkColumns, FilterIndex, LineFacts, Overflowed};
use crate::log_format::CompiledFormat;
use crate::model::LogEntry;
use crate::parser::otlp_line::Record;
use crate::parser::text::{LineConfig, otlp_event, parse_line_with, record_event};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock, mpsc};
use std::time::{Duration, Instant};

/// The first block, small so the first screen comes early.
const FIRST_READ: usize = 256 << 10;
/// Every later block.
const READ_BLOCK: usize = super::READ_BLOCK;
/// Blocks read ahead of the workers.
const READ_AHEAD: usize = 4;
/// Lines that must read alike both ways before a file locks on the fast
/// reader.
const LOCK_LINES: usize = 64;
/// How often `Progress` is sent at most.
const PUBLISH_EVERY: Duration = Duration::from_millis(50);

/// How a file's lines are read.
#[derive(Clone, Default)]
pub struct IndexOptions {
    /// The Log Format of the file (`None`: Auto-detect).
    pub format: Option<Arc<CompiledFormat>>,
    /// The Detected Fields turned on.
    pub config: Arc<LineConfig>,
    /// Never lock on the fast reader (to check it against Auto-detect).
    pub no_lock: bool,
    /// Read blocks of this many bytes instead (tests cross block edges).
    pub block_bytes: Option<usize>,
    /// The Arrival Times of the lines of a Live file whose lines have none
    /// of their own (`None`: the lines read as written).
    pub arrival: Option<Arc<super::arrival::ArrivalTable>>,
    /// Bytes indexed so far, incremented as ordered blocks land.
    pub progress: Option<Arc<AtomicU64>>,
    /// Set by whoever no longer wants the lines: Indexing stops within a
    /// block, and what it built is not given (`IndexedFile::index_now` fails).
    pub cancel: Arc<AtomicBool>,
    /// Which lines are kept (the Scope): only they enter the index. The
    /// default keeps every line.
    pub scope: Arc<crate::scope::ScopeTest>,
    /// A line is one row, whatever it holds: a Reader Plugin reads the file,
    /// and it is given lines.
    pub whole_lines: bool,
    /// The lines kept only in part when they came (a Live file under a Scope).
    pub kept_records: Option<Arc<super::kept_records::KeptRecords>>,
}

impl IndexOptions {
    /// Whether an OTLP line of several records is a row for each of them (but
    /// for a line the Log Format's template reads: `records::read`).
    pub(crate) fn splits(&self) -> bool {
        !self.whole_lines
    }
}

/// Holds every Indexing of the process after its first block, for the app's
/// tests of one under way: they need no file large enough to catch it.
/// `testing` builds only.
#[cfg(feature = "testing")]
pub mod hold {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    static HELD: AtomicBool = AtomicBool::new(false);

    /// Holds them (`on`), or lets them go on.
    pub fn set(on: bool) {
        HELD.store(on, Ordering::Release);
    }

    /// Before block `seq` is read: waits while they are held; one that is
    /// cancelled does not.
    pub(super) fn wait(seq: usize, cancel: &AtomicBool) {
        while seq > 0 && HELD.load(Ordering::Acquire) && !cancel.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

/// What Indexing has built so far.
#[derive(Debug, Default)]
pub struct IndexedData {
    pub file: FileIndex,
    pub(crate) filter: FilterIndex,
    pub(crate) max_chars: FieldMaxChars,
    /// The latest Parent Line read was not kept by the Scope, so the lines
    /// after it that have no time of their own are not kept either.
    pub(crate) group_dropped: bool,
    /// A line with a time was read (kept or not): the lines after it that
    /// have none belong to its group. Before that every line is its own.
    pub(crate) parent_seen: bool,
}

impl IndexedData {
    /// Timestamp of line `row` as the Time Range sees it: its own, else the
    /// one of the line above that has one; none before the first.
    pub(crate) fn effective_timestamp(&self, row: usize) -> Option<f64> {
        let first = self.filter.first_timed_row()?;
        let meta = self.file.meta.get(row).filter(|_| row >= first)?;
        (meta.ts_us != crate::index::meta::NO_TIME).then(|| crate::index::meta::seconds(meta.ts_us))
    }
}

/// How an Indexing ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Outcome {
    Done,
    /// Cancelled: the lines read before stay.
    Cancelled,
    /// The source could not be read on; the lines read before stay.
    Failed(String),
}

/// Indexing's state, shared with whoever shows the file.
#[derive(Debug, Default)]
pub struct Indexed {
    /// Readers take it with `read` (a `RecursiveRwLock`): a view holds it while the rows
    /// it reads lock it again, and a plain read would wait behind a writer
    /// waiting for the view.
    pub data: parking_lot::RecursiveRwLock<IndexedData>,
    /// Bytes of the source when Indexing started.
    total: std::sync::atomic::AtomicU64,
    /// Whether the file locked on the fast reader.
    pub(crate) locked: AtomicBool,
    /// The file starts with a UTF-16 byte order mark: it is not indexed
    /// (`index::encoding`), and has no lines.
    utf16: AtomicBool,
}

impl Indexed {
    /// What an Indexing that ended built.
    pub(crate) fn from_data(data: IndexedData) -> Self {
        let total = data.file.lines.end();
        Self {
            data: parking_lot::RecursiveRwLock::new(data),
            total: std::sync::atomic::AtomicU64::new(total),
            ..Self::default()
        }
    }

    /// Whether the file starts with a UTF-16 byte order mark: it has no lines.
    pub fn is_utf16(&self) -> bool {
        self.utf16.load(Ordering::Acquire)
    }

    pub(crate) fn set_utf16(&self) {
        self.utf16.store(true, Ordering::Release);
    }

    /// Take what an Index Cache kept of the file (`persist-line-index`):
    /// Indexing is done, of a source of `total` bytes.
    pub fn take_saved(&self, saved: super::cache::Saved, total: u64) {
        *self.data.write() = saved.data;
        self.locked.store(saved.locked, Ordering::Release);
        self.total.store(total, Ordering::Release);
    }
}

/// What a listener hears: the lines indexed so far, and how far through the
/// source; `outcome` once it ended.
#[derive(Debug, Clone, PartialEq)]
struct Progress {
    lines: usize,
    bytes: u64,
    total: u64,
    outcome: Option<Outcome>,
}

/// Index all of `source` on the calling thread, the same way.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn index_all(source: &dyn ByteSource, options: &IndexOptions) -> (IndexedData, Outcome) {
    let (data, outcome, _) = index_all_utf16(source, options);
    (data, outcome)
}

/// [`index_all`], and whether the file starts with a UTF-16 byte order mark
/// (then it has no lines).
pub(crate) fn index_all_utf16(source: &dyn ByteSource, options: &IndexOptions) -> (IndexedData, Outcome, bool) {
    let indexed = Indexed::default();
    let (tx, _rx) = async_channel::unbounded();
    let outcome = run(source, options, &indexed, &options.cancel, &tx);
    source.release();
    let utf16 = indexed.is_utf16();
    (indexed.data.into_inner(), outcome, utf16)
}

/// A line's metadata and facts, read the fast way when the file locked on
/// it and the line allows, else by the app's parser. `records` are those of an
/// OTLP line, when they were read.
fn read_line(
    text: &str,
    records: Option<&[Record]>,
    options: &IndexOptions,
    locked: bool,
    each: &mut dyn FnMut(RawMeta, &LineFacts, Option<&str>),
) -> bool {
    // The fast reader does not give the message, which a Scope may read.
    if locked && !options.scope.reads_message() {
        if let Some(facts) = fast::read_line(text, &options.config) {
            let raw = RawMeta {
                has_time: true,
                ts_us: facts.timestamp.map(micros),
                level: facts.level,
                not_utf8: false,
                arrival: false,
                record: None,
            };
            each(raw, &facts, None);
            return true;
        }
    }
    let event = match records {
        Some(records) => otlp_event(0, records, text),
        None => parse_line_with(0, text, options.format.as_deref()),
    };
    let mut entry = LogEntry::from_event(event);
    entry.extra = options.config.extra_spans(&entry);
    let facts = LineFacts::of_entry(&entry);
    each(RawMeta::of_entry(&entry), &facts, Some(entry.payload()));
    false
}

/// Whether the lines of `head` read alike the fast way and by the app's
/// parser: `LOCK_LINES` of them do, and none differs. Lines the fast reader
/// leaves (a stack trace, a blank line) do not count either way. The file
/// then locks on the fast reader.
fn decide_lock(head: &[u8], options: &IndexOptions) -> bool {
    if options.no_lock || options.format.is_some() {
        return false;
    }
    let mut lines: Vec<&[u8]> = split_lines(head).collect();
    // The last line of the head may be cut off.
    if !head.ends_with(b"\n") {
        lines.pop();
    }
    let mut alike = 0;
    for bytes in lines {
        let text = String::from_utf8_lossy(line_text(bytes));
        let Some(fast) = fast::read_line(&text, &options.config) else { continue };
        let mut same = false;
        read_line(&text, None, options, false, &mut |_, slow, _| same = *slow == fast);
        if !same {
            return false;
        }
        alike += 1;
        if alike == LOCK_LINES {
            return true;
        }
    }
    false
}

struct Block {
    seq: usize,
    data: Vec<u8>,
    /// The number of its first line (0-based); only counted when the lines
    /// may have Arrival Times.
    first_line: usize,
}

/// How many lines `data` holds (the last one may have no line break).
fn count_lines(data: &[u8]) -> usize {
    memchr::memchr_iter(b'\n', data).count() + usize::from(!data.is_empty() && !data.ends_with(b"\n"))
}

struct BlockOut {
    seq: usize,
    lens: Vec<u64>,
    metas: Vec<RawMeta>,
    columns: ChunkColumns,
    /// With a Scope that drops lines: the lines at the top of the block
    /// that have no time, read apart because they continue the Parent Line
    /// of an earlier block, whose fate is known only when the blocks are
    /// added in order.
    head: Option<Head>,
    /// Bytes of dropped lines before the first line kept here: the line
    /// before takes them.
    lead_bytes: u64,
    /// Runs of dropped lines: (position in `lens` of the line after the
    /// run, lines dropped). Their bytes are part of the line before.
    gaps: Vec<(usize, u64)>,
    /// Whether the last Parent Line of the block was kept (`None`: the
    /// block has no Parent Line).
    last_group: Option<bool>,
    /// The lines that are several rows: `row` is a place in `lens`, `start`
    /// is from the top of the block.
    splits: Vec<SplitLine>,
}

/// The unsettled top of a block (`BlockOut::head`): its lines read as the
/// continuation of an earlier group, and, for a file that has no line with
/// a time yet (each line is its own group), only those the Scope keeps.
struct Head {
    lens: Vec<u64>,
    metas: Vec<RawMeta>,
    columns: ChunkColumns,
    own: OwnHead,
}

/// What a [`Head`] holds when each of its lines is judged alone.
struct OwnHead {
    lens: Vec<u64>,
    metas: Vec<RawMeta>,
    columns: ChunkColumns,
    /// Bytes of lines dropped above the first kept, and the runs after.
    lead_bytes: u64,
    gaps: Vec<(usize, u64)>,
    dropped: u64,
}

/// Collects the lines of a block, leaving out those the Scope drops.
struct Collector<'a> {
    scope: &'a crate::scope::ScopeTest,
    overflowed: Overflowed,
    out: BlockOut,
    /// A line with a time was met in the block.
    seen_parent: bool,
    /// Whether the group of the latest such line is kept.
    kept: bool,
    /// Lines dropped since the latest line kept.
    dropped: u64,
}

impl<'a> Collector<'a> {
    fn new(seq: usize, scope: &'a crate::scope::ScopeTest, overflowed: Overflowed) -> Self {
        let out = BlockOut {
            seq,
            lens: Vec::new(),
            metas: Vec::new(),
            columns: ChunkColumns::new(overflowed.clone()),
            head: None,
            lead_bytes: 0,
            gaps: Vec::new(),
            last_group: None,
            splits: Vec::new(),
        };
        Self { scope, overflowed, out, seen_parent: false, kept: true, dropped: 0 }
    }

    /// `len` bytes of the file that are no row's: the row above takes them.
    fn skip(&mut self, len: u64) {
        match self.out.lens.last_mut() {
            Some(last) => *last += len,
            None => self.out.lead_bytes += len,
        }
    }

    /// The next line, `len` bytes with its line break.
    fn take(&mut self, len: u64, raw: RawMeta, facts: &LineFacts, message: Option<&str>) {
        if !self.take_row(len, raw, facts, message) {
            self.dropped += 1;
        }
    }

    /// The records of a line `start` bytes into the block, `len` bytes long: a
    /// row each. The Scope judges each of them (of `only`, when just those were
    /// kept as the line came); the line is dropped when it keeps none.
    fn take_records<'r>(&mut self, start: u64, len: u64, head: u64, only: Option<Places>, runs: Vec<records::RecordRun>, rows: impl Iterator<Item = (u64, RawMeta, LineFacts<'r>, &'r str)>) {
        self.skip(head);
        let (first, mut count, mut kept) = (self.out.lens.len(), 0, Vec::new());
        for (bytes, raw, facts, message) in rows {
            if only.as_ref().is_some_and(|o| o.binary_search(&count).is_err()) {
                self.skip(bytes);
            } else if self.take_row(bytes, raw, &facts, Some(message)) {
                kept.push(count);
            }
            count += 1;
        }
        if kept.is_empty() {
            self.dropped += 1;
        } else {
            self.out.splits.push(SplitLine::new(first, start, len, count, kept, runs));
        }
    }

    /// The next row; false when the Scope drops it. (A line at the top of the
    /// block whose fate is not known yet is kept in `head`, and counted there.)
    fn take_row(&mut self, len: u64, raw: RawMeta, facts: &LineFacts, message: Option<&str>) -> bool {
        if !self.scope.keeps_all() {
            if facts.has_time {
                self.seen_parent = true;
                self.kept = self.scope.keeps(|key| facts.column_value(key, message));
            } else if !self.seen_parent {
                let head = self.out.head.get_or_insert_with(|| Head {
                    lens: Vec::new(),
                    metas: Vec::new(),
                    columns: ChunkColumns::new(self.overflowed.clone()),
                    own: OwnHead {
                        lens: Vec::new(),
                        metas: Vec::new(),
                        columns: ChunkColumns::new(self.overflowed.clone()),
                        lead_bytes: 0,
                        gaps: Vec::new(),
                        dropped: 0,
                    },
                });
                head.lens.push(len);
                head.metas.push(raw);
                head.columns.push(facts);
                let own = &mut head.own;
                if self.scope.keeps_orphan(|key| facts.column_value(key, message)) {
                    if own.dropped > 0 {
                        own.gaps.push((own.lens.len(), own.dropped));
                        own.dropped = 0;
                    }
                    own.lens.push(len);
                    own.metas.push(raw);
                    own.columns.push(facts);
                } else {
                    match own.lens.last_mut() {
                        Some(last) => *last += len,
                        None => own.lead_bytes += len,
                    }
                    own.dropped += 1;
                }
                return true;
            }
            if !self.kept {
                self.skip(len);
                return false;
            }
        }
        if self.dropped > 0 {
            self.out.gaps.push((self.out.lens.len(), self.dropped));
            self.dropped = 0;
        }
        self.out.lens.push(len);
        self.out.metas.push(raw);
        self.out.columns.push(facts);
        true
    }

    fn finish(mut self) -> BlockOut {
        if let Some(head) = &mut self.out.head {
            if head.own.dropped > 0 {
                head.own.gaps.push((head.own.lens.len(), head.own.dropped));
            }
        }
        if self.dropped > 0 {
            self.out.gaps.push((self.out.lens.len(), self.dropped));
        }
        self.out.last_group = self.seen_parent.then_some(self.kept);
        self.out
    }
}

fn index_block(block: Block, options: &IndexOptions, locked: bool, overflowed: Overflowed) -> BlockOut {
    let mut collect = Collector::new(block.seq, &options.scope, overflowed);
    let mut arrival = options.arrival.as_ref().and_then(|table| table.cursor(block.first_line));
    let mut start = 0;
    for (i, bytes) in split_lines(&block.data).enumerate() {
        let len = bytes.len() as u64;
        start += len;
        let text = String::from_utf8_lossy(line_text(bytes));
        let not_utf8 = matches!(text, Cow::Owned(_));
        let at = arrival.as_mut().and_then(|cursor| cursor.at(block.first_line + i));
        let found = options.splits().then(|| records::read(&text, options.format.as_deref())).flatten();
        if let Some(found) = found.as_ref().filter(|found| found.len() > 1) {
            let entries: Vec<(RawMeta, LogEntry)> = found
                .iter()
                .map(|record| {
                    let mut entry = LogEntry::from_event(record_event(0, record));
                    entry.extra = options.config.extra_spans(&entry);
                    if let Some(us) = at {
                        entry.set_arrival(us);
                    }
                    (RawMeta { record: Some(record.kind), arrival: at.is_some(), ..RawMeta::of_entry(&entry) }, entry)
                })
                .collect();
            let (head, lens) = records::stretches(&text, found, len);
            let rows = lens.into_iter().zip(&entries).map(|(len, (raw, entry))| (len, *raw, LineFacts::of_entry(entry), entry.payload()));
            let only = options.kept_records.as_ref().and_then(|k| k.of(block.first_line + i));
            collect.take_records(start - len, len, head, only, records::runs(&text, found), rows);
            continue;
        }
        // The records of a line that stays one row are read once, not again by the parser.
        read_line(&text, found.as_deref(), options, locked, &mut |raw, facts, message| match at {
            // A line with an Arrival Time: that is its time, whatever its text says.
            Some(us) => {
                let shown = super::arrival::arrival_text(us);
                let mut timed = facts.clone();
                timed.has_time = true;
                timed.timestamp = Some(seconds(us));
                timed.time_str = &shown;
                collect.take(len, RawMeta { not_utf8, has_time: true, ts_us: Some(us), arrival: true, ..raw }, &timed, message);
            }
            None => collect.take(len, RawMeta { not_utf8, ..raw }, facts, message),
        });
    }
    collect.finish()
}

/// Lines read and parsed, to be added to a file's index (`add_more`): the
/// reading needs no lock on the index, the adding a short one.
pub(crate) struct MoreLines(BlockOut);

/// Read the lines of `bytes` as Indexing would, for an index whose columns
/// overflowed as `overflowed` says; `first_line` is the number of the first
/// of them (0-based, for their Arrival Times).
pub(crate) fn read_more(bytes: Vec<u8>, options: &IndexOptions, locked: bool, overflowed: Overflowed, first_line: usize) -> MoreLines {
    MoreLines(index_block(Block { seq: 0, data: bytes, first_line }, options, locked, overflowed))
}

/// Add lines read by `read_more` after those `data` holds.
pub(crate) fn add_more(data: &mut IndexedData, more: MoreLines) {
    add_block(data, more.0);
}

fn add_block(data: &mut IndexedData, out: BlockOut) {
    let base = data.file.lines.end();
    if let Some(head) = out.head {
        if !data.parent_seen {
            // No line with a time yet: each line is its own group.
            data.file.lines.skip(head.own.lead_bytes);
            push_lines(data, head.own.columns, head.own.lens, head.own.metas, &head.own.gaps);
        } else if data.group_dropped {
            // The lines of a group the Scope dropped: no row, the line
            // before takes their bytes.
            data.file.skip(head.lens.iter().sum(), head.lens.len() as u64);
        } else {
            push_lines(data, head.columns, head.lens, head.metas, &[]);
        }
    }
    data.file.lines.skip(out.lead_bytes);
    for split in out.splits {
        data.file.records.push(SplitLine { row: data.file.lines.len() + split.row, start: base + split.start, ..split });
    }
    push_lines(data, out.columns, out.lens, out.metas, &out.gaps);
    if let Some(kept) = out.last_group {
        data.group_dropped = !kept;
        data.parent_seen = true;
    }
}

/// Add lines read into `columns`, `lens` and `metas`, with the runs of lines
/// dropped between them (`BlockOut::gaps`).
fn push_lines(data: &mut IndexedData, columns: ChunkColumns, lens: Vec<u64>, metas: Vec<RawMeta>, gaps: &[(usize, u64)]) {
    let continues = data.file.meta.continues();
    data.max_chars.merge(&columns.settled_max_chars(continues));
    data.filter.append_chunk(columns, continues);
    let mut gaps = gaps.iter().peekable();
    for (i, (len, raw)) in lens.iter().zip(metas).enumerate() {
        while let Some(&&(_, lines)) = gaps.peek().filter(|g| g.0 == i) {
            data.file.skips.add(data.file.len(), lines);
            gaps.next();
        }
        data.file.lines.push(*len);
        data.file.meta.push(raw);
    }
    for &(_, lines) in gaps {
        data.file.skips.add(data.file.len(), lines);
    }
}

fn run(
    source: &dyn ByteSource,
    options: &IndexOptions,
    indexed: &Indexed,
    cancel: &AtomicBool,
    tx: &async_channel::Sender<Progress>,
) -> Outcome {
    let total = match source.len() {
        Ok(total) => total,
        Err(e) => return Outcome::Failed(e.to_string()),
    };
    indexed.total.store(total, Ordering::Release);
    let mut head = vec![0; FIRST_READ.min(total as usize)];
    let (locked, bom) = match source.read_at(0, &mut head) {
        Ok(n) => {
            let head = &head[..n];
            // UTF-16 is not decoded: no lines, and the file says so.
            if super::encoding::is_utf16(head) {
                indexed.set_utf16();
                if let Some(p) = &options.progress {
                    p.fetch_add(total, Ordering::Relaxed);
                }
                return Outcome::Done;
            }
            // The first line starts after a UTF-8 byte order mark.
            let bom = super::encoding::utf8_bom_len(head);
            (decide_lock(&head[bom..], options), bom)
        }
        Err(e) => return Outcome::Failed(e.to_string()),
    };
    drop(head);
    if bom > 0 {
        indexed.data.write().file.lines.skip_start(bom as u64);
    }
    indexed.locked.store(locked, Ordering::Release);

    let overflowed = Arc::new(RwLock::new(Overflowed::default()));
    let failed: Mutex<Option<String>> = Mutex::new(None);
    let workers = std::thread::available_parallelism()
        .map_or(1, |n| {
            let cores = n.get();
            if cores >= 4 { cores - 2 } else { cores.saturating_sub(1) }
        })
        .max(1);
    let mut outcome = Outcome::Done;
    std::thread::scope(|s| {
        let (block_tx, block_rx) = mpsc::sync_channel::<Block>(READ_AHEAD);
        // Shared by the workers only: once they all stop, a reader waiting
        // to hand over a block stops too.
        let block_rx = Arc::new(Mutex::new(block_rx));
        let (out_tx, out_rx) = mpsc::channel::<BlockOut>();

        let failed = &failed;
        s.spawn(move || {
            let mut carry: Vec<u8> = Vec::new();
            let mut offset = bom as u64;
            let mut seq = 0;
            let mut line = 0usize;
            loop {
                #[cfg(feature = "testing")]
                hold::wait(seq, cancel);
                if cancel.load(Ordering::Acquire) {
                    return;
                }
                let want = options.block_bytes.unwrap_or(if seq == 0 { FIRST_READ } else { READ_BLOCK });
                let mut buf = std::mem::take(&mut carry);
                let have = buf.len();
                buf.resize(have + want, 0);
                let got = match source.read_at(offset, &mut buf[have..]) {
                    Ok(got) => got,
                    Err(e) => {
                        *failed.lock().unwrap() = Some(e.to_string());
                        return;
                    }
                };
                offset += got as u64;
                buf.truncate(have + got);
                let eof = got < want;
                if !eof {
                    match memchr::memrchr(b'\n', &buf) {
                        Some(at) => carry = buf.split_off(at + 1),
                        // One line longer than the block: read on.
                        None => {
                            carry = buf;
                            continue;
                        }
                    }
                }
                if !buf.is_empty() {
                    let lines = if options.arrival.is_some() { count_lines(&buf) } else { 0 };
                    if block_tx.send(Block { seq, data: buf, first_line: line }).is_err() {
                        return;
                    }
                    line += lines;
                    seq += 1;
                }
                if eof {
                    return;
                }
            }
        });

        for _ in 0..workers {
            let (block_rx, out_tx, overflowed) = (block_rx.clone(), out_tx.clone(), overflowed.clone());
            s.spawn(move || {
                loop {
                    let block = block_rx.lock().unwrap().recv();
                    let Ok(block) = block else { return };
                    // The blocks read ahead are left when nobody wants them.
                    if cancel.load(Ordering::Acquire) {
                        return;
                    }
                    let seen = overflowed.read().unwrap().clone();
                    if out_tx.send(index_block(block, options, locked, seen)).is_err() {
                        return;
                    }
                }
            });
        }
        drop(out_tx);
        drop(block_rx);

        let mut waiting = BTreeMap::new();
        let mut next = 0;
        let mut published = None::<Instant>;
        let mut reported = 0u64;
        for out in out_rx.iter() {
            if cancel.load(Ordering::Acquire) {
                outcome = Outcome::Cancelled;
                break;
            }
            waiting.insert(out.seq, out);
            while let Some(out) = waiting.remove(&next) {
                next += 1;
                let mut data = indexed.data.write();
                add_block(&mut data, out);
                *overflowed.write().unwrap() = data.filter.overflowed();
                let lines = data.file.len();
                let bytes = data.file.lines.end();
                drop(data);
                if let Some(p) = &options.progress {
                    let delta = bytes.saturating_sub(reported);
                    if delta > 0 {
                        p.fetch_add(delta, Ordering::Relaxed);
                        reported = bytes;
                    }
                }
                if published.is_none_or(|at| at.elapsed() >= PUBLISH_EVERY) {
                    published = Some(Instant::now());
                    let _ = tx.try_send(Progress { lines, bytes, total, outcome: None });
                }
            }
        }
        if matches!(outcome, Outcome::Done) && !cancel.load(Ordering::Acquire) && failed.lock().unwrap().is_none() && reported < total {
            if let Some(p) = &options.progress {
                p.fetch_add(total.saturating_sub(reported), Ordering::Relaxed);
            }
        }
        // Dropping the receiver stops the workers, and then the reader.
        drop(out_rx);
    });
    if cancel.load(Ordering::Acquire) {
        outcome = Outcome::Cancelled;
    }
    if let Some(error) = failed.into_inner().unwrap() {
        outcome = Outcome::Failed(error);
    }
    let mut data = indexed.data.write();
    data.file.shrink_to_fit();
    outcome
}

#[cfg(test)]
mod bench {
    //! Indexing time of generated ~1M-line files (nsh-core-performance 02).
    //! Run with `cargo test --release --lib index::indexing::bench -- --ignored --nocapture`.
    use super::*;
    use crate::index::BytesSource;
    use std::fmt::Write as _;

    const LINES: usize = 1_000_000;
    const LEVELS: [&str; 5] = ["INFO", "WARN", "ERROR", "DEBUG", "TRACE"];

    fn standard() -> Vec<u8> {
        let mut s = String::new();
        for i in 0..LINES {
            let (h, m, sec, ms) = (i / 3_600_000 % 24, i / 60_000 % 60, i / 1000 % 60, i % 1000);
            let level = LEVELS[i % 5];
            let _ = writeln!(s, "2026-09-05 {h:02}:{m:02}:{sec:02}.{ms:03} [{level}] [svc{}] request {i} done user=u{} took={}ms", i % 7, i % 1500, i % 300);
        }
        s.into_bytes()
    }

    fn json() -> Vec<u8> {
        let mut s = String::new();
        for i in 0..LINES {
            let (h, m, sec, ms) = (i / 3_600_000 % 24, i / 60_000 % 60, i / 1000 % 60, i % 1000);
            let level = LEVELS[i % 5].to_lowercase();
            let _ = writeln!(s, r#"{{"ts":"2026-09-05T{h:02}:{m:02}:{sec:02}.{ms:03}Z","level":"{level}","service":"svc{}","msg":"request {i} done","user":"u{}","took":{},"ok":true}}"#, i % 7, i % 1500, i % 300);
        }
        s.into_bytes()
    }

    fn formatted() -> Vec<u8> {
        let mut s = String::new();
        for i in 0..LINES {
            let (h, m, sec) = (i / 3_600_000 % 24, i / 60_000 % 60, i / 1000 % 60);
            let _ = writeln!(s, r#"10.0.{}.{} - u{} [05/Sep/2026:{h:02}:{m:02}:{sec:02} +0000] "GET /api/{} HTTP/1.1" {} {} "-" "curl/8""#, i % 250, i % 200, i % 1500, i % 50, [200, 404, 500][i % 3], i % 5000);
        }
        s.into_bytes()
    }

    fn time(label: &str, bytes: &[u8], options: &IndexOptions) {
        let source = BytesSource::new(bytes.to_vec());
        let start = Instant::now();
        let (data, outcome) = index_all(&source, options);
        let index = start.elapsed();
        assert_eq!(outcome, Outcome::Done);
        assert_eq!(data.file.len(), LINES);
        let text = std::str::from_utf8(bytes).unwrap();
        let start = Instant::now();
        let mut parser = crate::parser::text::LineParser::new();
        parser.set_format(options.format.clone());
        let mut n = 0usize;
        for (i, line) in text.lines().enumerate() {
            n += parser.parse(i + 1, line).spans.get("message").map_or(0, |r| r.len());
        }
        let parse = start.elapsed();
        eprintln!("{label:<24} index {:>8.1} ms   parse rows {:>8.1} ms  ({n})", index.as_secs_f64() * 1e3, parse.as_secs_f64() * 1e3);
    }

    #[test]
    #[ignore]
    fn index_1m_lines() {
        let auto = IndexOptions::default();
        let slow = IndexOptions { no_lock: true, ..IndexOptions::default() };
        let access = crate::log_format::compile_template(crate::log_format::BUILT_IN[0].1).unwrap();
        let format = IndexOptions { format: Some(Arc::new(access)), ..IndexOptions::default() };
        let standard = standard();
        time("standard (fast reader)", &standard, &auto);
        time("standard (Auto-detect)", &standard, &slow);
        time("json", &json(), &auto);
        let formatted = formatted();
        time("access (Auto-detect)", &formatted, &auto);
        time("access (Log Format)", &formatted, &format);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filter_index::FilterIndex;
    use crate::index::BytesSource;
    use std::fmt::Write as _;

    /// Each column as a comparable summary: name, overflow, lines covered and
    /// its values with their counts.
    fn columns(index: &FilterIndex) -> Vec<(String, bool, usize, Vec<(String, usize)>)> {
        let mut out: Vec<_> = index
            .columns
            .iter()
            .map(|c| {
                let mut values: Vec<_> = c.values.iter().map(|v| (v.folded.clone(), v.count)).collect();
                values.sort();
                (c.key.clone(), c.overflow, c.covered(), values)
            })
            .collect();
        out.sort();
        out
    }

    /// Cancels the Indexing that reads it once it is read at `at` or after.
    struct CancelledAt {
        bytes: BytesSource,
        at: u64,
        cancel: Arc<AtomicBool>,
        /// Reads that started with `cancel` set.
        after: AtomicU64,
    }

    impl ByteSource for CancelledAt {
        fn len(&self) -> std::io::Result<u64> {
            self.bytes.len()
        }

        fn read_at(&self, offset: u64, buf: &mut [u8]) -> std::io::Result<usize> {
            if self.cancel.load(Ordering::Acquire) {
                self.after.fetch_add(1, Ordering::AcqRel);
            }
            if offset >= self.at {
                self.cancel.store(true, Ordering::Release);
            }
            self.bytes.read_at(offset, buf)
        }
    }

    #[test]
    fn a_cancelled_indexing_stops_within_a_block_and_gives_no_file() {
        let bytes = b"2026-12-08 10:00:01.000 INFO api one more line\n".repeat(40_000);
        let total = bytes.len() as u64;
        let (cancel, done) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU64::new(0)));
        let options = IndexOptions { block_bytes: Some(64 << 10), cancel: cancel.clone(), progress: Some(done.clone()), ..IndexOptions::default() };
        let source = Arc::new(CancelledAt { bytes: BytesSource::new(bytes), at: total / 2, cancel, after: AtomicU64::new(0) });
        let (data, outcome) = index_all(&*source, &options);
        assert_eq!(outcome, Outcome::Cancelled);
        assert_eq!(source.after.load(Ordering::Acquire), 0, "no block is read after it");
        assert!(data.file.lines.end() < total && done.load(Ordering::Acquire) < total);
        // Cancelled before it starts, and what is left is never a file.
        assert!(crate::index::file::IndexedFile::index_now(source, options).is_err());
    }

    /// Indexing in blocks builds the columns `FilterIndex::build` builds from
    /// every parsed line: a high-cardinality column overflows the same way,
    /// case variants are one value, and Continuation Lines at the top of a
    /// block are settled the same way.
    #[test]
    fn blocks_build_the_columns_parsed_lines_build() {
        let mut s = String::new();
        for i in 0..3_000 {
            let _ = writeln!(
                s,
                r#"{{"ts":"2026-09-05T00:00:{:02}.{:03}Z","level":"{}","user":"u{}","team":"{}","n":{i}}}"#,
                i / 1000 % 60,
                i % 1000,
                ["info", "WARN", "Error"][i % 3],
                i % 1_400,
                if i % 2 == 0 { format!("T{}", i % 600) } else { format!("t{}", i % 600) },
            );
            if i % 7 == 0 {
                s.push_str("    at continuation line\n");
            }
        }
        let bytes = s.into_bytes();
        let entries = crate::parser::parse_text_bytes(&bytes).unwrap().entries;
        let want = columns(&FilterIndex::build(&entries));
        for block_bytes in [997, 64 << 10] {
            let options = IndexOptions { block_bytes: Some(block_bytes), ..IndexOptions::default() };
            let (data, outcome) = index_all(&BytesSource::new(bytes.clone()), &options);
            assert_eq!(outcome, Outcome::Done);
            assert_eq!(columns(&data.filter), want, "block_bytes {block_bytes}");
        }
        let user = want.iter().find(|c| c.0 == "user").unwrap();
        assert!(user.1, "1400 users overflow");
        let team = want.iter().find(|c| c.0 == "team").unwrap();
        assert_eq!((team.1, team.3.len()), (false, 600), "T1 and t1 are one value");
    }
}
