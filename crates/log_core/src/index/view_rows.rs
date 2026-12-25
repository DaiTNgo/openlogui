//! The rows of a view as numbers (decision 6), and the parsed lines kept
//! for the rows on screen (decision 5).
//!
//! - A File View's rows are its file's lines, `0..len`: no array.
//! - A Log Space's rows are its files' lines merged by effective timestamp,
//!   each packed in a `u64` as (file, line). `Merger` merges as the files
//!   are indexed, a line once, in the order `timeline::merge` gives.
//! - `RowCache` keeps the entries of the rows last shown, parsed again from
//!   their source when needed.

use super::meta::{LineMeta, NO_TIME};
use crate::chunked::{CHUNK, Chunked};
use crate::model::LogEntry;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::ops::Deref;
use std::sync::{Arc, OnceLock};

/// Bits of a packed row that hold the line.
const LINE_BITS: u32 = 48;

/// Row of line `line` of file `file` (its position in the Log Space).
pub fn pack(file: usize, line: usize) -> u64 {
    debug_assert!(file < 1 << 16 && (line as u64) < 1 << LINE_BITS);
    ((file as u64) << LINE_BITS) | line as u64
}

/// The file and line of a packed row.
pub(crate) fn unpack(row: u64) -> (usize, usize) {
    ((row >> LINE_BITS) as usize, (row & ((1 << LINE_BITS) - 1)) as usize)
}

/// What a view shows, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewRows {
    /// A File View: line `n` is row `n`.
    File { lines: usize },
    /// A Log Space: the merged rows, packed. Shared in chunks, so a Scan or
    /// a count of the rows takes them without a copy, and rows added to a
    /// copy (a Live Log Space's new rows) copy at most one chunk.
    Merged(MergedRows),
}

impl Default for ViewRows {
    fn default() -> Self {
        Self::File { lines: 0 }
    }
}

impl ViewRows {
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::File { lines } => *lines,
            Self::Merged(rows) => rows.len(),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The file and line of `row`; a File View's file is 0.
    pub(crate) fn get(&self, row: usize) -> Option<(usize, usize)> {
        match self {
            Self::File { lines } => (row < *lines).then_some((0, row)),
            Self::Merged(rows) => rows.get(row).map(|&r| unpack(r)),
        }
    }

    /// Row `row` packed as (file, line).
    pub(crate) fn packed(&self, row: usize) -> Option<u64> {
        match self {
            Self::File { lines } => (row < *lines).then(|| pack(0, row)),
            Self::Merged(rows) => rows.get(row).copied(),
        }
    }

    /// Every row, packed, in order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = u64> + '_ {
        let (lines, merged) = match self {
            Self::File { lines } => (*lines, None),
            Self::Merged(rows) => (0, Some(rows)),
        };
        (0..lines).map(|n| pack(0, n)).chain(merged.into_iter().flat_map(|m| m.iter().copied()))
    }

    /// The merged rows `rows`.
    pub(crate) fn merged(rows: Vec<u64>) -> Self {
        Self::Merged(rows.into())
    }

    /// Keeps the first `len` rows.
    pub(crate) fn truncate(&mut self, len: usize) {
        match self {
            Self::File { lines } => *lines = (*lines).min(len),
            Self::Merged(rows) => rows.truncate(len),
        }
    }

    /// Add `more` after the rows. A File View stays its lines while they
    /// come in line order; rows out of it write its list out.
    pub fn extend(&mut self, more: Vec<u64>) {
        if let Self::File { lines } = self {
            let next = *lines;
            if more.iter().enumerate().all(|(i, &r)| r == pack(0, next + i)) {
                *lines += more.len();
                return;
            }
            *self = Self::merged((0..next).map(|n| pack(0, n)).collect());
        }
        if let Self::Merged(rows) = self {
            rows.extend(more);
        }
    }

    /// The row showing line `line` of file `file`: the inverse of `get`.
    /// O(1) for a File View. A Log Space finds the chunk of rows that can
    /// hold the line by halves ([`Places`], made at the first call) and looks
    /// only there, so it can be called in a loop.
    pub fn row_of(&self, file: usize, line: usize) -> Option<usize> {
        match self {
            Self::File { lines } => (file == 0 && line < *lines).then_some(line),
            Self::Merged(rows) => rows.row_of(file, line),
        }
    }

    /// [`Self::row_of`] of each `(file, line)` of `wanted`, in one pass over
    /// the rows from row `from` on (a line above `from` is not found). It
    /// stops once every line is found. It does not go by the order of the
    /// rows: a Row Order may put the lines of one file out of line order.
    pub(crate) fn rows_of(&self, wanted: &[(usize, usize)], from: usize) -> Vec<Option<usize>> {
        let rows = match self {
            Self::File { lines } => return wanted.iter().map(|&(f, l)| (f == 0 && l >= from && l < *lines).then_some(l)).collect(),
            Self::Merged(rows) => rows,
        };
        let mut out = vec![None; wanted.len()];
        let mut sorted: Vec<(u64, usize)> = wanted.iter().enumerate().map(|(k, &(f, l))| (pack(f, l), k)).collect();
        sorted.sort_unstable();
        // A bit for each value of the low 16 bits wanted: most rows are told apart without a search.
        let mut low = [0u64; 1024];
        for &(w, _) in &sorted {
            low[(w as u16 >> 6) as usize] |= 1 << (w & 63);
        }
        let mut left = sorted.len();
        for n in from..rows.len() {
            if left == 0 {
                break;
            }
            let Some(&r) = rows.get(n) else { break };
            #[cfg(test)]
            looked::add(1);
            if low[(r as u16 >> 6) as usize] & (1 << (r & 63)) == 0 {
                continue;
            }
            let at = sorted.partition_point(|&(w, _)| w < r);
            for &(_, k) in sorted[at..].iter().take_while(|&&(w, _)| w == r) {
                out[k] = Some(n);
                left -= 1;
            }
        }
        out
    }
}

/// The merged rows of a Log Space, packed, and where each file's lines are
/// among them once a line was looked for.
#[derive(Debug, Clone, Default)]
pub struct MergedRows {
    rows: Chunked<u64>,
    /// Of the full chunks of `rows`; made at the first [`Self::row_of`].
    places: OnceLock<Arc<Places>>,
    /// The places of the rows these were made from, and how many of their
    /// chunks are still the first ones here: only the later chunks are read
    /// when `places` is made (a Live batch adds rows to a copy).
    before: Option<(Arc<Places>, usize)>,
}

impl MergedRows {
    /// Keeps the first `len` rows.
    fn truncate(&mut self, len: usize) {
        if len < self.rows.len() {
            self.changed_from(len);
            self.rows.truncate(len);
        }
    }

    /// Adds `more` after the rows.
    fn extend(&mut self, more: Vec<u64>) {
        self.changed_from(self.rows.len());
        self.rows.extend(more);
    }

    /// The rows from `from` on are to change: what is known of the full
    /// chunks above it holds.
    fn changed_from(&mut self, from: usize) {
        let full = from / CHUNK;
        if let Some(places) = self.places.take() {
            let chunks = places.chunks.min(full);
            self.before = Some((places, chunks));
        } else if let Some((_, chunks)) = &mut self.before {
            *chunks = (*chunks).min(full);
        }
    }

    /// The row of line `line` of file `file`.
    fn row_of(&self, file: usize, line: usize) -> Option<usize> {
        let places = self.places.get_or_init(|| Places::of(&self.rows, self.before.as_ref()));
        let want = pack(file, line);
        // The rows after the last full chunk are fewer than one: always looked at.
        places.chunks_of(file, line).chain([places.chunks]).find_map(|n| {
            let chunk = self.rows.chunk(n);
            let at = chunk.iter().position(|&r| r == want);
            #[cfg(test)]
            looked::add(at.map_or(chunk.len(), |i| i + 1));
            at.map(|i| n * CHUNK + i)
        })
    }
}

impl Deref for MergedRows {
    type Target = Chunked<u64>;

    fn deref(&self) -> &Chunked<u64> {
        &self.rows
    }
}

impl From<Vec<u64>> for MergedRows {
    fn from(rows: Vec<u64>) -> Self {
        Self { rows: rows.into(), ..Self::default() }
    }
}

/// By the rows alone: what was looked for in them does not count.
impl PartialEq for MergedRows {
    fn eq(&self, o: &Self) -> bool {
        self.rows == o.rows
    }
}

impl Eq for MergedRows {}

/// Which lines of each file are in each full chunk of merged rows, for
/// [`ViewRows::row_of`]. One [`Stretch`] per file and chunk, not a row number
/// per line: 100 million rows of one file are about 24,000 of them (1 MB,
/// where the rows are 800 MB).
#[derive(Debug, Default)]
struct Places {
    /// By file, its stretches from the first chunk to the last.
    files: Vec<Vec<Stretch>>,
    /// The full chunks read.
    chunks: usize,
}

/// The lines of one file in one chunk of rows.
#[derive(Debug, Clone, Copy)]
struct Stretch {
    chunk: usize,
    /// The first and the last line there. Not every line between has to be.
    first: usize,
    last: usize,
    /// The last line of the file in this chunk or any above it.
    last_above: usize,
    /// The first line of the file in this chunk or any below it.
    first_below: usize,
}

impl Places {
    /// The places in the full chunks of `rows`; `before` as [`MergedRows::before`].
    fn of(rows: &Chunked<u64>, before: Option<&(Arc<Places>, usize)>) -> Arc<Self> {
        let chunks = rows.len() / CHUNK;
        let (mut files, from): (Vec<Vec<Stretch>>, usize) = match before {
            Some((p, kept)) if *kept == chunks && p.chunks == chunks => return p.clone(),
            Some((p, kept)) => (p.files.iter().map(|s| s[..s.partition_point(|s| s.chunk < *kept)].to_vec()).collect(), *kept),
            None => (Vec::new(), 0),
        };
        for n in from..chunks {
            let chunk = rows.chunk(n);
            #[cfg(test)]
            looked::add(chunk.len());
            for &row in chunk {
                let (file, line) = unpack(row);
                if files.len() <= file {
                    files.resize_with(file + 1, Vec::new);
                }
                let stretches = &mut files[file];
                match stretches.last_mut().filter(|s| s.chunk == n) {
                    Some(s) => {
                        s.first = s.first.min(line);
                        s.last = s.last.max(line);
                    }
                    None => stretches.push(Stretch { chunk: n, first: line, last: line, last_above: 0, first_below: 0 }),
                }
            }
        }
        for stretches in &mut files {
            let mut last = 0;
            for s in stretches.iter_mut() {
                last = s.last.max(last);
                s.last_above = last;
            }
            let mut first = usize::MAX;
            for s in stretches.iter_mut().rev() {
                first = s.first.min(first);
                s.first_below = first;
            }
        }
        Arc::new(Self { files, chunks })
    }

    /// The chunks that can hold line `line` of file `file`, from the top. One,
    /// where the rows of the file are in line order. A Row Order may put them
    /// out of it (the lines of one tick in Received): then a few that lie
    /// together, and no line that is there is missed.
    fn chunks_of(&self, file: usize, line: usize) -> impl Iterator<Item = usize> + '_ {
        let stretches = self.files.get(file).map_or(&[][..], Vec::as_slice);
        let from = stretches.partition_point(|s| s.last_above < line);
        stretches[from..]
            .iter()
            .take_while(move |s| s.first_below <= line)
            .filter(move |s| s.first <= line && line <= s.last)
            .map(|s| s.chunk)
    }
}

/// Rows the lookups of this thread have looked at, for tests.
#[cfg(test)]
pub(crate) mod looked {
    use std::cell::Cell;

    thread_local!(static ROWS: Cell<usize> = const { Cell::new(0) });

    pub(super) fn add(n: usize) {
        ROWS.with(|r| r.set(r.get() + n));
    }

    /// The count since the last call.
    pub(crate) fn take() -> usize {
        ROWS.with(|r| r.replace(0))
    }
}

/// One file of a merge, as far as it is indexed.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Lane<'a> {
    pub(crate) meta: &'a [LineMeta],
    /// No more lines will come (Indexing ended).
    pub(crate) done: bool,
}

#[derive(Debug, Clone, Default)]
struct LaneState {
    /// The next line not merged yet.
    next: usize,
    /// Its head is in the heap.
    queued: bool,
    /// All its lines are merged, or it waits at the end for the tail.
    finished: bool,
    /// It has no timestamp at all: its rows come after every other row.
    untimed: bool,
}

/// A k-way merge of files by effective timestamp, advanced as their lines
/// are indexed. Rows sort by (timestamp, file, line), a Continuation Line
/// stays right below its Parent Line, and the rows of a file with no
/// timestamp at all come last, in file order. A line is merged only once
/// every file still being indexed has a line to compare it with, so what
/// comes out is what the merge of the whole files gives.
#[derive(Debug, Clone, Default)]
pub(crate) struct Merger {
    lanes: Vec<LaneState>,
    heap: BinaryHeap<Reverse<(i64, usize, usize)>>,
    /// A lane whose Continuation Lines are being merged below their Parent
    /// Line; its next line was not indexed yet.
    open_run: Option<usize>,
    tail_done: bool,
    /// Each file's Clock Offset in µs, added to the timestamps it sorts by
    /// (a file past the end of the list has none).
    offsets_us: Vec<i64>,
}

impl Merger {
    pub(crate) fn new(files: usize) -> Self {
        Self { lanes: vec![LaneState::default(); files], ..Self::default() }
    }

    /// A merge of as many files as `offsets_us` has, each sorting by its
    /// timestamps plus its Clock Offset.
    pub(crate) fn with_offsets(offsets_us: &[i64]) -> Self {
        Self { offsets_us: offsets_us.to_vec(), ..Self::new(offsets_us.len()) }
    }

    /// Merge the Continuation Lines of `file` from its next line; whether
    /// the run ended (it may go on in lines not indexed yet).
    fn run(&mut self, file: usize, lane: &Lane, out: &mut Vec<u64>) -> bool {
        let state = &mut self.lanes[file];
        while lane.meta.get(state.next).is_some_and(|m| m.parent_dist > 0) {
            out.push(pack(file, state.next));
            state.next += 1;
        }
        state.next < lane.meta.len() || lane.done
    }

    /// Put `file`'s next line in the heap when it is known; whether the lane
    /// can go on without waiting for more lines.
    fn queue(&mut self, file: usize, lane: &Lane) -> bool {
        let state = &mut self.lanes[file];
        if state.finished || state.queued {
            return true;
        }
        match lane.meta.get(state.next) {
            Some(m) if m.ts_us != NO_TIME => {
                let at = m.ts_us.saturating_add(self.offsets_us.get(file).copied().unwrap_or(0));
                self.heap.push(Reverse((at, file, state.next)));
                state.queued = true;
                true
            }
            // Lines before the first timestamp: wait for it, or for the end.
            Some(_) if !lane.done => false,
            Some(_) => {
                state.untimed = true;
                state.finished = true;
                true
            }
            None if lane.done => {
                state.finished = true;
                true
            }
            None => false,
        }
    }

    /// Merge what `lanes` (in the Log Space's file order) allow into `out`.
    pub(crate) fn advance(&mut self, lanes: &[Lane], out: &mut Vec<u64>) {
        debug_assert_eq!(lanes.len(), self.lanes.len());
        if self.tail_done {
            return;
        }
        if let Some(file) = self.open_run {
            if !self.run(file, &lanes[file], out) {
                return;
            }
            self.open_run = None;
        }
        loop {
            let mut ready = true;
            for (file, lane) in lanes.iter().enumerate() {
                ready &= self.queue(file, lane);
            }
            if !ready {
                return;
            }
            let Some(Reverse((_, file, line))) = self.heap.pop() else { break };
            out.push(pack(file, line));
            let state = &mut self.lanes[file];
            state.queued = false;
            state.next = line + 1;
            if !self.run(file, &lanes[file], out) {
                self.open_run = Some(file);
                return;
            }
        }
        // Every timed line is merged: the files with no timestamp follow.
        for (file, lane) in lanes.iter().enumerate() {
            if self.lanes[file].untimed {
                out.extend((self.lanes[file].next..lane.meta.len()).map(|line| pack(file, line)));
            }
        }
        self.tail_done = true;
    }

    /// Whether `file` turned out to have no timestamp at all.
    pub(crate) fn is_untimed(&self, file: usize) -> bool {
        self.lanes.get(file).is_some_and(|l| l.untimed)
    }
}

/// Where a parsed line comes from: its file in the view, its Generation and
/// its line number.
type RowKey = (usize, u32, usize);

/// No node: the end of the recency list.
const NIL: usize = usize::MAX;

/// A kept entry, linked in the recency list (most recently used first).
#[derive(Debug)]
struct Node {
    key: RowKey,
    entry: Arc<LogEntry>,
    weight: usize,
    prev: usize,
    next: usize,
}

/// The entries of the rows last shown, parsed again from their source. Each
/// entry weighs what it was kept with (`insert_weighed`; 1 by default), and
/// past the capacity the least recently used go. The entries are linked by
/// recency in a slab, so using one and letting the oldest go are O(1): no
/// sort under the shard's lock.
#[derive(Debug)]
pub(crate) struct RowCache {
    capacity: usize,
    weight: usize,
    index: HashMap<RowKey, usize>,
    nodes: Vec<Option<Node>>,
    free: Vec<usize>,
    /// Most recently used.
    head: usize,
    /// Least recently used: the next to go.
    tail: usize,
}

impl Default for RowCache {
    fn default() -> Self {
        Self::new(1)
    }
}

/// Bytes of parsed rows the whole app keeps: a few screens around the ones
/// shown, however many files are open.
const ROW_CACHE_BYTES: usize = 64 << 20;

/// Shards of the shared Row Cache: a file's rows are all in one, so the UI
/// thread and the reads in the background rarely wait on each other.
const ROW_SHARDS: usize = 16;

/// What a parsed row of a line `len` bytes long is counted as.
pub(crate) fn row_weight(len: usize) -> usize {
    std::mem::size_of::<LogEntry>() + len + 64
}

impl RowCache {
    fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            weight: 0,
            index: HashMap::new(),
            nodes: Vec::new(),
            free: Vec::new(),
            head: NIL,
            tail: NIL,
        }
    }

    fn node(&self, at: usize) -> &Node {
        self.nodes[at].as_ref().expect("a linked node")
    }

    fn node_mut(&mut self, at: usize) -> &mut Node {
        self.nodes[at].as_mut().expect("a linked node")
    }

    /// Take node `at` out of the recency list.
    fn unlink(&mut self, at: usize) {
        let (prev, next) = {
            let n = self.node(at);
            (n.prev, n.next)
        };
        match prev {
            NIL => self.head = next,
            p => self.node_mut(p).next = next,
        }
        match next {
            NIL => self.tail = prev,
            n => self.node_mut(n).prev = prev,
        }
    }

    /// Put node `at` first in the recency list.
    fn link_front(&mut self, at: usize) {
        let head = self.head;
        {
            let n = self.node_mut(at);
            n.prev = NIL;
            n.next = head;
        }
        match head {
            NIL => self.tail = at,
            h => self.node_mut(h).prev = at,
        }
        self.head = at;
    }

    /// Drop node `at`: out of the list, the index and the weight.
    fn remove_at(&mut self, at: usize) {
        self.unlink(at);
        let node = self.nodes[at].take().expect("a linked node");
        self.index.remove(&node.key);
        self.weight -= node.weight;
        self.free.push(at);
    }

    /// The entry of `key`, when it is kept; it counts as used.
    pub(crate) fn get(&mut self, key: RowKey) -> Option<Arc<LogEntry>> {
        let at = *self.index.get(&key)?;
        if self.head != at {
            self.unlink(at);
            self.link_front(at);
        }
        Some(self.node(at).entry.clone())
    }

    /// Keep `entry` as the entry of `key`, weighing `weight`. Past the
    /// capacity the least recently used go, one at a time.
    pub(crate) fn insert_weighed(&mut self, key: RowKey, entry: Arc<LogEntry>, weight: usize) {
        if let Some(&at) = self.index.get(&key) {
            let old = std::mem::replace(&mut self.node_mut(at).weight, weight);
            self.node_mut(at).entry = entry;
            self.weight = self.weight - old + weight;
            if self.head != at {
                self.unlink(at);
                self.link_front(at);
            }
        } else {
            let node = Node { key, entry, weight, prev: NIL, next: NIL };
            let at = match self.free.pop() {
                Some(at) => {
                    self.nodes[at] = Some(node);
                    at
                }
                None => {
                    self.nodes.push(Some(node));
                    self.nodes.len() - 1
                }
            };
            self.index.insert(key, at);
            self.weight += weight;
            self.link_front(at);
        }
        // The one just kept stays, however much it weighs.
        while self.weight > self.capacity && self.tail != self.head {
            self.remove_at(self.tail);
        }
    }

    /// Forget the entry of `key`, if it is kept.
    pub(crate) fn remove(&mut self, key: RowKey) {
        if let Some(&at) = self.index.get(&key) {
            self.remove_at(at);
        }
    }

    /// Forget every line of file `file`.
    fn forget_file(&mut self, file: usize) {
        let gone: Vec<usize> = self.index.iter().filter(|(k, _)| k.0 == file).map(|(_, &at)| at).collect();
        for at in gone {
            self.remove_at(at);
        }
        if self.index.is_empty() {
            self.nodes.clear();
            self.free.clear();
        }
    }

    /// Entries kept.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.index.len()
    }
}

/// The Row Cache of the whole app: the parsed rows of every file, by the
/// file's key (`IndexedFile::file_key`), its Generation and its line,
/// within `ROW_CACHE_BYTES`.
#[derive(Debug)]
pub(crate) struct SharedRowCache {
    shards: Vec<std::sync::Mutex<RowCache>>,
}

impl SharedRowCache {
    /// A cache of `capacity` bytes in all.
    fn new(capacity: usize) -> Self {
        let each = (capacity / ROW_SHARDS).max(1);
        Self { shards: (0..ROW_SHARDS).map(|_| std::sync::Mutex::new(RowCache::new(each))).collect() }
    }

    /// The shard that holds the rows of file `file`.
    pub(crate) fn shard(&self, file: usize) -> std::sync::MutexGuard<'_, RowCache> {
        self.shards[file % ROW_SHARDS].lock().unwrap()
    }

    /// Forget every row of file `file`.
    pub(crate) fn forget(&self, file: usize) {
        self.shard(file).forget_file(file);
    }

    /// Forget only line `line` of file `file` (Generation 0).
    pub(crate) fn forget_row(&self, file: usize, line: usize) {
        self.shard(file).remove((file, 0, line));
    }
}

/// The app's Row Cache.
pub(crate) fn rows() -> &'static SharedRowCache {
    static ROWS: std::sync::OnceLock<SharedRowCache> = std::sync::OnceLock::new();
    ROWS.get_or_init(|| SharedRowCache::new(ROW_CACHE_BYTES))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(n: usize) -> Arc<LogEntry> {
        Arc::new(LogEntry::new(n, 0.0, String::new(), String::new(), crate::model::LogLevel::Info, String::new(), String::new()))
    }

    fn kept(cache: &mut RowCache, n: usize) -> bool {
        cache.get((1, 0, n)).is_some()
    }

    #[test]
    fn rows_of_finds_what_a_scan_for_each_line_finds() {
        // A small generator of numbers, the same on every run.
        let mut state = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = move |n: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state % n.max(1) as u64) as usize
        };
        for round in 0..40 {
            let lines = [next(3000), next(3000), next(50)];
            let mut rows: Vec<u64> = lines.iter().enumerate().flat_map(|(f, &n)| (0..n).map(move |l| pack(f, l))).collect();
            // As a merge by time has them, then shuffled: the order of no Row Order is assumed.
            if round % 2 == 0 {
                rows.sort_by_key(|&r| (unpack(r).1, unpack(r).0));
            } else {
                for i in (1..rows.len()).rev() {
                    rows.swap(i, next(i + 1));
                }
            }
            for view in [ViewRows::Merged(rows.into()), ViewRows::File { lines: lines[0] }] {
                // Lines held, lines not held, and the same line twice.
                let mut wanted: Vec<(usize, usize)> = (0..next(60)).map(|_| (next(4), next(3100))).collect();
                if let Some(&again) = wanted.first() {
                    wanted.push(again);
                }
                let one_by_one: Vec<_> = wanted.iter().map(|&(f, l)| view.row_of(f, l)).collect();
                assert_eq!(view.rows_of(&wanted, 0), one_by_one);
                let from = next(view.len() + 1);
                let after: Vec<_> = one_by_one.iter().map(|r| r.filter(|&r| r >= from)).collect();
                assert_eq!(view.rows_of(&wanted, from), after);
            }
        }
    }

    /// Every line of `view` at its row, and none that is not there.
    fn finds_each_line(view: &ViewRows, why: &str) {
        for row in (0..view.len()).step_by(97).chain(view.len().checked_sub(1)) {
            let (file, line) = view.get(row).unwrap();
            assert_eq!(view.row_of(file, line), Some(row), "{why}: line {line} of {file}");
        }
        assert_eq!((view.row_of(0, 1 << 40), view.row_of(9, 0)), (None, None), "{why}");
    }

    /// `n` rows of three files in turn from line `from` of each. With `mixed`,
    /// each run of 300 rows is upside down, as a tick whose times go back is.
    fn in_turn(from: usize, n: usize, mixed: bool) -> Vec<u64> {
        let mut rows: Vec<u64> = (0..n).map(|i| pack(i % 3, from + i / 3)).collect();
        if mixed {
            rows.chunks_mut(300).for_each(<[u64]>::reverse);
        }
        rows
    }

    #[test]
    fn row_of_holds_as_rows_are_added_and_cut() {
        for mixed in [false, true] {
            let mut view = ViewRows::merged(in_turn(0, CHUNK * 3 + 700, mixed));
            finds_each_line(&view, "made");
            // Added to a copy: the one it came from is as it was.
            let was = view.clone();
            view.extend(in_turn(50_000, CHUNK * 2, mixed));
            finds_each_line(&view, "added to");
            assert_eq!((was.row_of(1, 50_000), view.row_of(1, 50_000).is_some()), (None, true));
            finds_each_line(&was, "the one copied");
            // Cut inside a chunk, then other rows: the lines cut are gone.
            view.truncate(CHUNK + 10);
            let (file, line) = was.get(CHUNK + 10).unwrap();
            assert_eq!(view.row_of(file, line), None);
            view.extend(in_turn(90_000, CHUNK * 2 + 5, mixed));
            finds_each_line(&view, "cut and added to");
            // Changed twice with no look between.
            view.truncate(CHUNK * 2);
            view.truncate(5);
            view.extend(in_turn(70_000, CHUNK + 1, mixed));
            finds_each_line(&view, "changed twice");
            // The first lines left (a Live Window's trim): a list of its own, from line 0 again.
            finds_each_line(&ViewRows::merged(in_turn(0, CHUNK + 9, mixed)), "made again");
        }
        finds_each_line(&ViewRows::merged(Vec::new()), "no rows");
    }

    #[test]
    fn row_of_in_a_loop_reads_the_rows_once() {
        let n = CHUNK * 50;
        let mut view = ViewRows::merged(in_turn(0, n, false));
        looked::take();
        for i in 0..1000 {
            assert!(view.row_of(i % 3, i * 60).is_some());
        }
        assert!(looked::take() <= n + 1000 * CHUNK, "one pass, then a chunk for each line");
        // A batch at the end: the chunks above it are not read again.
        view.extend(in_turn(n, CHUNK, false));
        assert!(view.row_of(0, n).is_some());
        assert!(looked::take() <= 3 * CHUNK);
    }

    #[test]
    fn the_least_recently_used_go_first() {
        let mut cache = RowCache::new(3);
        for n in 0..3 {
            cache.insert_weighed((1, 0, n), entry(n), 1);
        }
        // Using row 0 makes row 1 the oldest.
        assert_eq!(cache.get((1, 0, 0)).unwrap().index, 0);
        cache.insert_weighed((1, 0, 3), entry(3), 1);
        assert_eq!(cache.len(), 3);
        assert!(!kept(&mut cache, 1));
        assert!(kept(&mut cache, 0) && kept(&mut cache, 2) && kept(&mut cache, 3));
    }

    #[test]
    fn eviction_goes_by_weight_and_keeps_the_one_just_kept() {
        let mut cache = RowCache::new(10);
        for n in 0..5 {
            cache.insert_weighed((1, 0, n), entry(n), 2);
        }
        assert_eq!(cache.weight, 10);
        cache.insert_weighed((1, 0, 5), entry(5), 5);
        // Rows 0..3 go to fit 5 more.
        assert_eq!(cache.weight, 9);
        assert!((0..3).all(|n| !kept(&mut cache, n)));
        assert!((3..6).all(|n| kept(&mut cache, n)));
        // Heavier than the whole cache: it alone stays.
        cache.insert_weighed((1, 0, 6), entry(6), 50);
        assert_eq!(cache.len(), 1);
        assert!(kept(&mut cache, 6));
    }

    #[test]
    fn keeping_a_row_again_replaces_it_and_its_weight() {
        let mut cache = RowCache::new(100);
        cache.insert_weighed((1, 0, 0), entry(0), 10);
        cache.insert_weighed((1, 0, 0), entry(7), 4);
        assert_eq!(cache.weight, 4);
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.get((1, 0, 0)).unwrap().index, 7);
    }

    #[test]
    fn forgetting_a_row_or_a_file_leaves_the_rest() {
        let mut cache = RowCache::new(100);
        for n in 0..4 {
            cache.insert_weighed((1, 0, n), entry(n), 1);
            cache.insert_weighed((2, 0, n), entry(n), 1);
        }
        cache.remove((1, 0, 3));
        assert_eq!(cache.weight, 7);
        assert!(!kept(&mut cache, 3) && kept(&mut cache, 2));
        cache.forget_file(2);
        assert_eq!(cache.len(), 3);
        assert_eq!(cache.weight, 3);
        assert!(cache.get((2, 0, 0)).is_none());
        // Slots freed are used again, and the order still holds.
        for n in 10..14 {
            cache.insert_weighed((1, 0, n), entry(n), 1);
        }
        assert_eq!(cache.nodes.len(), 8);
        assert!((0..3).chain(10..14).all(|n| kept(&mut cache, n)));
    }
}
