//! The Assembler: everything about telemetry that needs more than one line.
//! It joins Span Start and Span End, gathers spans into traces, builds the
//! span tree (a stand-in root when the root is missing, a group for spans
//! whose parent is not there, a mark for clock skew) and puts log records on
//! their spans. Records come in any order and a batch at a time
//! ([`Assembler::push_batch`], a reader's `ReadOut`), as a Live Log Space
//! reads them. Only the light part of a record is kept: attributes and
//! events are read again from the record's lines when it is chosen.
//!
//! A record may take several lines (a Chunked Record, a Parent Line and its
//! Continuation Lines): each keeps its first line and its line count, and any
//! of its lines finds it again (design decision 6). What the viewer needs is
//! kept so it can be handed to another thread cheaply (design decision 9):
//! the summaries of the traces, refreshed only for the traces a batch changed
//! ([`Assembler::refresh`], [`Assembler::summary_table`]), and the lines of
//! the records ([`Assembler::src_lookup`]).

use super::convert::Reason;
use super::diag::{DiagGroup, DiagHit, Diagnostics, Level};
use super::model::*;
use super::pvec::{LineRange, LineRanges, PVec};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

/// The light part of a span, kept for every span.
#[derive(Debug, Clone, PartialEq)]
pub struct SpanCore {
    pub span_id: SpanId,
    pub parent: Option<SpanId>,
    pub name: Arc<str>,
    pub service: Arc<str>,
    pub kind: SpanKind,
    pub status: StatusCode,
    /// None for a Span End whose Span Start has not come.
    pub start_ns: Option<u64>,
    /// None while the span is open (its Span End has not come).
    pub end_ns: Option<u64>,
    /// The line the span is read from: its Span Start when it has two.
    pub src: Src,
    /// How many lines from `src` the span (or its Span Start) takes.
    pub src_count: u32,
    /// The line of its Span End, when it has two.
    pub end_src: Option<Src>,
    /// How many lines from `end_src` its Span End takes.
    pub end_count: u32,
}

/// A log record put on a trace or a span.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogRef {
    pub time_ns: u64,
    pub span_id: Option<SpanId>,
    pub severity: Severity,
    pub src: Src,
    /// How many lines from `src` the record takes.
    pub count: u32,
    /// Which of the log records starting at `src` this one is, from 0 in the
    /// order read (an OTLP line may hold many). Only those with a time count,
    /// as the others are dropped (`ReadOut::check`). Stops at 65 535.
    pub nth: u16,
}

/// What a line of the trace list shows.
#[derive(Debug, Clone, PartialEq)]
pub struct TraceSummary {
    pub trace_id: TraceId,
    /// The root span's name and service; without a root, those of the earliest span.
    pub root_name: Arc<str>,
    pub root_service: Arc<str>,
    pub has_root: bool,
    pub start_ns: u64,
    pub end_ns: u64,
    pub span_count: usize,
    pub error_count: usize,
}

impl TraceSummary {
    pub fn duration_ns(&self) -> u64 {
        self.end_ns.saturating_sub(self.start_ns)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    Span,
    /// "(missing root span)": stands for the root a trace has none of.
    VirtualRoot,
    /// "Spans whose parent was not found", at the end of the tree.
    OrphanGroup,
    /// "Logs with no span", after every other row: the log records of the
    /// trace that are on none of its spans.
    LogGroup,
}

/// One row of a trace's tree, in display order.
#[derive(Debug, Clone, PartialEq)]
pub struct TreeRow {
    pub kind: NodeKind,
    pub depth: usize,
    /// The span (for the other kinds a made-up one: spanning the trace, or for
    /// `LogGroup` its logs).
    pub span: SpanCore,
    /// Start and end as drawn: an open span ends at the newest time seen.
    pub start_ns: u64,
    pub end_ns: u64,
    pub open: bool,
    /// Starts before its parent does.
    pub clock_skew: bool,
    pub has_children: bool,
    pub logs: Vec<LogRef>,
}

/// One trace, laid out as a tree.
#[derive(Debug, Clone, PartialEq)]
pub struct TraceTree {
    pub trace_id: TraceId,
    pub start_ns: u64,
    pub end_ns: u64,
    pub rows: Vec<TreeRow>,
    /// Log records of the trace with no span of it.
    pub logs: Vec<LogRef>,
}

pub const VIRTUAL_ROOT_NAME: &str = "(missing root span)";
pub const ORPHAN_GROUP_NAME: &str = "Spans whose parent was not found";
pub const LOG_GROUP_NAME: &str = "Logs with no span";

/// What a line of a Log Space was read into: for going from a line of the Main View to the viewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpanKey {
    pub trace_id: TraceId,
    pub span_id: Option<SpanId>,
}


// Memory: a span costs about 90 bytes here, for a 1 million span file to stay
// near 100 MB. Each span is one fixed-size `Span` (no `Option`s, names as
// numbers into the interner) in one store grown a chunk at a time, so it is
// never copied to grow; a trace keeps only the store numbers of its spans,
// with an index by span id only once it is big; and a line is found again
// through a per-file list sorted by line, one entry per record with its line
// count (a line holding several records has one entry per span, and one per
// run of log records of one span). `SpanCore` is made from a `Span` only for
// what is asked: a summary, the tree of one trace. The line counts are `u16` (a record of more lines
// is cut at 65 535, far past `CONT_MAX`), so `Span` stays 72 bytes. A log
// record's place in its line (`LogRef::nth`) is a `u16` for the same reason:
// it fits in `LogRef`'s padding, which stays 40 bytes.

const HAS_PARENT: u8 = 1;
const HAS_START: u8 = 2;
const HAS_END: u8 = 4;
const HAS_END_SRC: u8 = 8;

/// The kept form of a span: `SpanCore` without `Option`s or `Arc`s.
#[derive(Clone)]
struct Span {
    span_id: SpanId,
    parent: SpanId,
    start_ns: u64,
    end_ns: u64,
    src_line: u64,
    end_line: u64,
    src_file: u32,
    end_file: u32,
    /// Numbers into `Assembler::names`.
    name: u32,
    service: u32,
    /// Lines of the span (or its Span Start) from `src_line`, and of its Span End from `end_line`.
    src_count: u16,
    end_count: u16,
    kind: SpanKind,
    status: StatusCode,
    flags: u8,
}

/// A line count as `Span` keeps it.
fn count16(n: u32) -> u16 {
    n.clamp(1, u16::MAX as u32) as u16
}

impl Span {
    fn has(&self, f: u8) -> bool {
        self.flags & f != 0
    }
    fn set(&mut self, f: u8, on: bool) {
        if on {
            self.flags |= f;
        } else {
            self.flags &= !f;
        }
    }
    fn parent(&self) -> Option<SpanId> {
        self.has(HAS_PARENT).then_some(self.parent)
    }
    fn set_parent(&mut self, p: Option<SpanId>) {
        self.set(HAS_PARENT, p.is_some());
        self.parent = p.unwrap_or(SpanId([0; 8]));
    }
    fn start_ns(&self) -> Option<u64> {
        self.has(HAS_START).then_some(self.start_ns)
    }
    fn set_start(&mut self, t: Option<u64>) {
        self.set(HAS_START, t.is_some());
        self.start_ns = t.unwrap_or(0);
    }
    fn end_ns(&self) -> Option<u64> {
        self.has(HAS_END).then_some(self.end_ns)
    }
    fn set_end(&mut self, t: Option<u64>) {
        self.set(HAS_END, t.is_some());
        self.end_ns = t.unwrap_or(0);
    }
    fn src(&self) -> Src {
        Src { file: self.src_file, line: self.src_line }
    }
    fn set_src(&mut self, s: Src, count: u32) {
        self.src_file = s.file;
        self.src_line = s.line;
        self.src_count = count16(count);
    }
    fn end_src(&self) -> Option<Src> {
        self.has(HAS_END_SRC).then_some(Src { file: self.end_file, line: self.end_line })
    }
    fn set_end_src(&mut self, s: Option<Src>, count: u32) {
        self.set(HAS_END_SRC, s.is_some());
        let s = s.unwrap_or_default();
        self.end_file = s.file;
        self.end_line = s.line;
        self.end_count = if self.has(HAS_END_SRC) { count16(count) } else { 0 };
    }
    /// Where the diagnostic of a span with no start is: its Span End.
    fn no_start_at(&self) -> Src {
        self.end_src().unwrap_or(self.src())
    }
}

const CHUNK: usize = 1 << 13;

/// Every span, numbered in the order it came; grown a chunk at a time.
#[derive(Default)]
struct Store {
    chunks: Vec<Vec<Span>>,
}

impl Store {
    fn len(&self) -> usize {
        self.chunks.last().map_or(0, |c| (self.chunks.len() - 1) * CHUNK + c.len())
    }
    fn push(&mut self, s: Span) -> u32 {
        let n = self.len() as u32;
        if self.chunks.last().is_none_or(|c| c.len() == CHUNK) {
            self.chunks.push(Vec::with_capacity(CHUNK));
        }
        self.chunks.last_mut().expect("a chunk").push(s);
        n
    }
    fn get(&self, i: u32) -> &Span {
        &self.chunks[i as usize / CHUNK][i as usize % CHUNK]
    }
    fn get_mut(&mut self, i: u32) -> &mut Span {
        &mut self.chunks[i as usize / CHUNK][i as usize % CHUNK]
    }
}

/// Past this many spans, a trace finds a span by an index rather than by looking through them.
const INDEX_FROM: usize = 32;

struct TraceBuild {
    trace_id: TraceId,
    /// Store numbers of the trace's spans.
    spans: Vec<u32>,
    /// Span id → store number; only for a big trace.
    index: Option<Box<HashMap<SpanId, u32>>>,
    logs: Vec<LogRef>,
    version: u64,
    /// Changed since its summary was last made (it is in `Assembler::dirty`).
    dirty: bool,
}

impl TraceBuild {
    fn find(&self, store: &Store, id: SpanId) -> Option<u32> {
        match &self.index {
            Some(ix) => ix.get(&id).copied(),
            None => self.spans.iter().copied().find(|&g| store.get(g).span_id == id),
        }
    }
    fn add(&mut self, store: &Store, g: u32) {
        self.spans.push(g);
        if let Some(ix) = &mut self.index {
            ix.insert(store.get(g).span_id, g);
        } else if self.spans.len() > INDEX_FROM {
            self.index = Some(Box::new(self.spans.iter().map(|&g| (store.get(g).span_id, g)).collect()));
        }
    }
}

/// Set in a line's item when it is a log record (the rest is the log record's number).
const LOG_ITEM: u32 = 1 << 31;

/// The lines records were read from, for going from a line to its trace and
/// span: per Source File, one entry per record with its line count. A copy
/// is cheap (its lists are shared by chunks), so a snapshot carries one.
#[derive(Debug, Clone, Default)]
pub struct SrcLookup {
    files: HashMap<u32, LineRanges>,
    /// By trace number.
    trace_ids: PVec<TraceId>,
    /// By store number.
    span_ids: PVec<SpanId>,
    /// The span of each log record, by its number.
    log_spans: PVec<Option<SpanId>>,
}

impl SrcLookup {
    /// The span of store number `item` was read at `src`; `known` when the
    /// span was pushed before, so this line may have it already.
    fn insert_span(&mut self, src: Src, count: u32, trace: u32, item: u32, known: bool) {
        let r = LineRange { line: src.line, count: count.max(1), trace, item };
        let ranges = self.files.entry(src.file).or_default();
        if !(known && ranges.update(r)) {
            ranges.insert(r);
        }
    }

    /// A log record of trace number `trace` was read at `src`. No entry of its
    /// own when the record before it at this line finds the same trace and
    /// span.
    fn insert_log(&mut self, src: Src, count: u32, trace: u32, span_id: Option<SpanId>) {
        let count = count.max(1);
        let last = self.files.get(&src.file).and_then(|f| f.last_at(src.line)).copied();
        if let Some(last) = last.filter(|l| l.trace == trace && self.span_of(l) == Some(span_id)) {
            if count > last.count {
                self.files.entry(src.file).or_default().update(LineRange { count, ..last });
            }
            return;
        }
        let n = self.log_spans.len() as u32;
        self.log_spans.push(span_id);
        self.files.entry(src.file).or_default().insert(LineRange { line: src.line, count, trace, item: LOG_ITEM | n });
    }

    /// The span an entry's record is of (`Some(None)`: a log record with none).
    fn span_of(&self, r: &LineRange) -> Option<Option<SpanId>> {
        if r.item & LOG_ITEM != 0 {
            self.log_spans.get((r.item & !LOG_ITEM) as usize).copied()
        } else {
            self.span_ids.get(r.item as usize).copied().map(Some)
        }
    }

    fn key_of(&self, r: &LineRange) -> Option<SpanKey> {
        Some(SpanKey { trace_id: *self.trace_ids.get(r.trace as usize)?, span_id: self.span_of(r)? })
    }

    /// The trace (and span) of the first record holding line `src`.
    pub fn lookup(&self, src: Src) -> Option<SpanKey> {
        let r = self.files.get(&src.file)?.find(src.line)?;
        self.key_of(r)
    }

    /// The trace (and span) of every record holding line `src`, each once, in
    /// the order read.
    pub fn lookup_all(&self, src: Src) -> Vec<SpanKey> {
        let Some(ranges) = self.files.get(&src.file) else { return Vec::new() };
        let mut seen = HashSet::new();
        ranges.holding(src.line).filter_map(|r| self.key_of(r)).filter(|k| seen.insert((k.trace_id, k.span_id))).collect()
    }

    /// The lines of the record holding line `src`: its first line and count
    /// (the longest, when several records start there).
    pub fn lines_of(&self, src: Src) -> Option<Lines> {
        let mut held = self.files.get(&src.file)?.holding(src.line);
        let first = held.next()?;
        Some(Lines { first: first.line, count: held.fold(first.count, |n, r| n.max(r.count)) })
    }
}

/// The summary of each trace by its number; `None` for a trace with no span
/// (only log records). A copy is cheap, so a snapshot carries one.
pub type Summaries = PVec<Option<TraceSummary>>;

/// A span as it is pushed, from whichever record it came.
struct PutSpan {
    trace_id: TraceId,
    span_id: SpanId,
    parent: Option<SpanId>,
    /// Numbers into `Assembler::names`, and whether the record left them out.
    name: u32,
    no_name: bool,
    service: u32,
    no_service: bool,
    kind: SpanKind,
    status: StatusCode,
    start_ns: Option<u64>,
    end_ns: Option<u64>,
    src: Src,
    count: u32,
    part: SpanPart,
}

#[derive(Default)]
pub struct Assembler {
    traces: Vec<TraceBuild>,
    trace_ix: HashMap<TraceId, u32>,
    store: Store,
    names: Vec<Arc<str>>,
    name_ix: HashMap<Arc<str>, u32>,
    by_src: SrcLookup,
    diag: Diagnostics,
    /// Spans with no start yet, where their diagnostic is: (line, store number).
    no_start: BTreeSet<(Src, u32)>,
    /// The newest time seen in any record: where open spans end.
    newest_ns: u64,
    cache: HashMap<TraceId, (u64, Arc<TraceTree>)>,
    /// Trace numbers changed since the last `refresh`.
    dirty: Vec<u32>,
    summaries: Summaries,
    /// Traces with an open span (or one with no start): their summary moves with `newest_ns`.
    open: HashSet<u32>,
    /// `newest_ns` at the last `refresh`.
    refreshed_ns: u64,
    /// Traces with at least one span.
    with_spans: usize,
    /// Log records kept or not, and those of them with no trace id.
    log_count: u64,
    untraced_logs: u64,
}

impl Assembler {
    pub fn new() -> Self {
        Self::default()
    }

    fn intern(&mut self, s: &str) -> u32 {
        if let Some(&n) = self.name_ix.get(s) {
            return n;
        }
        let a: Arc<str> = Arc::from(s);
        let n = self.names.len() as u32;
        self.names.push(a.clone());
        self.name_ix.insert(a, n);
        n
    }

    fn trace_of(&mut self, trace_id: TraceId) -> u32 {
        if let Some(&n) = self.trace_ix.get(&trace_id) {
            return n;
        }
        let n = self.traces.len() as u32;
        self.traces.push(TraceBuild { trace_id, spans: Vec::new(), index: None, logs: Vec::new(), version: 0, dirty: false });
        self.trace_ix.insert(trace_id, n);
        self.by_src.trace_ids.push(trace_id);
        n
    }

    /// Trace `ti` changed: its tree is made again, its summary at the next `refresh`.
    fn touch(&mut self, ti: u32) {
        let t = &mut self.traces[ti as usize];
        t.version += 1;
        if !t.dirty {
            t.dirty = true;
            self.dirty.push(ti);
        }
    }

    fn build_of(&self, id: TraceId) -> Option<&TraceBuild> {
        self.trace_ix.get(&id).map(|&n| &self.traces[n as usize])
    }

    fn core(&self, s: &Span) -> SpanCore {
        SpanCore {
            span_id: s.span_id,
            parent: s.parent(),
            name: self.names[s.name as usize].clone(),
            service: self.names[s.service as usize].clone(),
            kind: s.kind,
            status: s.status,
            start_ns: s.start_ns(),
            end_ns: s.end_ns(),
            src: s.src(),
            src_count: s.src_count as u32,
            end_src: s.end_src(),
            end_count: s.end_count as u32,
        }
    }

    /// Takes the diagnostics of the lines read (the Assembler adds its own).
    pub fn note(&mut self, hits: impl IntoIterator<Item = DiagHit>) {
        self.diag.extend(hits);
    }

    /// Takes a full record read from one line.
    pub fn push(&mut self, rec: Record) {
        let (s, part) = match rec {
            Record::Span(s) => (s, SpanPart::Whole),
            Record::SpanStart(s) => (s, SpanPart::Start),
            Record::SpanEnd(s) => (s, SpanPart::End),
            Record::Log(l) => {
                // Records pushed one at a time are each the only one of their line.
                self.put_log(l.src, 1, 0, l.time_ns, l.severity, l.trace_id, l.span_id);
                return;
            }
        };
        let (Some(trace_id), Some(span_id)) = (s.trace_id, s.span_id) else { return };
        let name = self.intern(&s.name);
        let service = self.intern(&s.service);
        self.put_span(PutSpan {
            trace_id,
            span_id,
            parent: s.parent,
            name,
            no_name: s.name.is_empty(),
            service,
            no_service: s.service == UNKNOWN_SERVICE,
            kind: s.kind,
            status: s.status,
            start_ns: s.start_ns,
            end_ns: s.end_ns,
            src: s.src,
            count: 1,
            part,
        });
    }

    /// Takes what a reader gave for a batch of lines of Source File `file`
    /// (task 5.1): records missing a required field are dropped and counted
    /// (`ReadOut::check`), names are interned from the batch's string table
    /// (each once per batch), and the light records pushed with their lines.
    pub fn push_batch(&mut self, file: u32, mut out: ReadOut) {
        out.check();
        for d in &out.diags {
            self.diag.add(d.hit(file));
        }
        // Batch string number → interned number.
        let mut names: Vec<u32> = vec![u32::MAX; out.strings.len()];
        let unknown = self.intern(UNKNOWN_SERVICE);
        let mut name_of = |asm: &mut Self, i: u32| -> (u32, bool) {
            let text = out.strings.get(i as usize).map_or("", String::as_str);
            if text.trim().is_empty() {
                return (asm.intern(""), true);
            }
            let n = match names.get(i as usize) {
                Some(&n) if n != u32::MAX => n,
                _ => {
                    let n = asm.intern(text);
                    if let Some(slot) = names.get_mut(i as usize) {
                        *slot = n;
                    }
                    n
                }
            };
            (n, false)
        };
        for s in &out.spans {
            let (name, no_name) = name_of(self, s.name);
            let (service, no_service) = match name_of(self, s.service) {
                (_, true) => (unknown, true),
                (n, false) => (n, self.names[n as usize].as_ref() == UNKNOWN_SERVICE),
            };
            self.put_span(PutSpan {
                trace_id: s.trace_id,
                span_id: s.span_id,
                parent: s.parent,
                name,
                no_name,
                service,
                no_service,
                kind: s.kind,
                status: s.status,
                start_ns: s.start_ns,
                end_ns: s.end_ns,
                src: Src { file, line: s.lines.first },
                count: s.lines.len(),
                part: s.part,
            });
        }
        // How many log records started at each line so far, for `LogRef::nth`.
        let mut at_line: HashMap<u64, u16> = HashMap::new();
        for l in &out.logs {
            let n = at_line.entry(l.lines.first).or_default();
            let nth = *n;
            *n = n.saturating_add(1);
            self.put_log(Src { file, line: l.lines.first }, l.lines.len(), nth, l.time_ns, l.severity, l.trace_id, l.span_id);
        }
    }

    fn put_span(&mut self, s: PutSpan) {
        for t in [s.start_ns, s.end_ns].into_iter().flatten() {
            self.newest_ns = self.newest_ns.max(t);
        }
        let is_start = s.part != SpanPart::End;
        let is_end = s.part != SpanPart::Start;
        let ti = self.trace_of(s.trace_id);
        self.touch(ti);
        let found = self.traces[ti as usize].find(&self.store, s.span_id);
        if let Some(g) = found {
            let have = self.store.get(g);
            if !have.has(HAS_START) {
                self.no_start.remove(&(have.no_start_at(), g));
            }
        }
        let g = match (is_start, is_end, found) {
            // The other part came first: join them, the end's fields winning.
            (true, false, Some(g)) => {
                let have = self.store.get_mut(g);
                have.set_start(s.start_ns);
                have.set_src(s.src, s.count);
                if self.names[have.name as usize].is_empty() {
                    have.name = s.name;
                }
                if !have.has(HAS_PARENT) {
                    have.set_parent(s.parent);
                }
                g
            }
            (false, true, Some(g)) => {
                let have = self.store.get_mut(g);
                have.set_end(s.end_ns.or(have.end_ns()));
                have.set_end_src(Some(s.src), s.count);
                if !s.no_name {
                    have.name = s.name;
                }
                if s.parent.is_some() {
                    have.set_parent(s.parent);
                }
                if s.status != StatusCode::Unset {
                    have.status = s.status;
                }
                if s.kind != SpanKind::Internal {
                    have.kind = s.kind;
                }
                if !s.no_service {
                    have.service = s.service;
                }
                g
            }
            (_, _, found) => {
                let whole = is_start && is_end;
                let mut span = Span {
                    span_id: s.span_id,
                    parent: SpanId([0; 8]),
                    start_ns: 0,
                    end_ns: 0,
                    src_line: 0,
                    end_line: 0,
                    src_file: 0,
                    end_file: 0,
                    name: s.name,
                    service: s.service,
                    src_count: 1,
                    end_count: 0,
                    kind: s.kind,
                    status: s.status,
                    flags: 0,
                };
                span.set_parent(s.parent);
                // A Span End may carry its start (start + duration); a Span Start has no end yet.
                span.set_start(s.start_ns);
                span.set_end(if is_end { s.end_ns } else { None });
                span.set_src(s.src, s.count);
                span.set_end_src(if is_end && !whole { Some(s.src) } else { None }, s.count);
                match found {
                    Some(g) => {
                        *self.store.get_mut(g) = span;
                        g
                    }
                    None => {
                        let g = self.store.push(span);
                        self.by_src.span_ids.push(s.span_id);
                        if self.traces[ti as usize].spans.is_empty() {
                            self.with_spans += 1;
                        }
                        self.traces[ti as usize].add(&self.store, g);
                        g
                    }
                }
            }
        };
        let now = self.store.get(g);
        if !now.has(HAS_START) {
            self.no_start.insert((now.no_start_at(), g));
        }
        self.by_src.insert_span(s.src, s.count, ti, g, found.is_some());
    }

    #[allow(clippy::too_many_arguments)]
    fn put_log(&mut self, src: Src, count: u32, nth: u16, time_ns: u64, severity: Severity, trace_id: Option<TraceId>, span_id: Option<SpanId>) {
        self.newest_ns = self.newest_ns.max(time_ns);
        self.log_count += 1;
        let Some(trace_id) = trace_id else {
            self.untraced_logs += 1;
            return;
        };
        let ti = self.trace_of(trace_id);
        self.touch(ti);
        self.traces[ti as usize].logs.push(LogRef { time_ns, span_id, severity, src, count: count.max(1), nth });
        self.by_src.insert_log(src, count, ti, span_id);
    }

    /// The trace (and span) the record holding line `src` was read into (the
    /// first, when the line holds several): any line of a record of several
    /// lines finds it.
    pub fn lookup(&self, src: Src) -> Option<SpanKey> {
        self.by_src.lookup(src)
    }

    /// [`SrcLookup::lookup_all`].
    pub fn lookup_all(&self, src: Src) -> Vec<SpanKey> {
        self.by_src.lookup_all(src)
    }

    /// The lines of every record, for looking a line up on another thread.
    pub fn src_lookup(&self) -> SrcLookup {
        self.by_src.clone()
    }

    pub fn span_count(&self) -> usize {
        self.store.len()
    }

    /// Every log record read, whether it is on a trace or not.
    pub fn log_count(&self) -> u64 {
        self.log_count
    }

    /// Log records with no trace id: counted, not kept.
    pub fn untraced_logs(&self) -> u64 {
        self.untraced_logs
    }

    /// Traces that have log records and no span: no trace list shows them.
    pub fn log_only_traces(&self) -> usize {
        self.traces.len() - self.with_spans
    }

    /// The numbers (as in [`Assembler::summary_table`]) of the traces with a
    /// span whose name or service holds `text` (any case). The interned names
    /// are matched once; then each trace's spans are looked through for one
    /// of those.
    pub fn traces_naming(&self, text: &str) -> HashSet<u32> {
        let q = text.to_lowercase();
        let hit: Vec<bool> = self.names.iter().map(|n| n.to_lowercase().contains(&q)).collect();
        if !hit.contains(&true) {
            return HashSet::new();
        }
        let named = |&g: &u32| {
            let s = self.store.get(g);
            hit[s.name as usize] || hit[s.service as usize]
        };
        (0u32..).zip(&self.traces).filter(|(_, t)| t.spans.iter().any(named)).map(|(n, _)| n).collect()
    }

    /// The number of trace `id`, for [`Assembler::summary_table`].
    pub fn trace_number(&self, id: TraceId) -> Option<u32> {
        self.trace_ix.get(&id).copied()
    }

    /// Every trace with at least one span, in no set order. Walks every span:
    /// a viewer keeps [`Assembler::summary_table`] instead.
    pub fn summaries(&self) -> Vec<TraceSummary> {
        self.traces.iter().filter(|t| !t.spans.is_empty()).map(|t| self.summary(t).0).collect()
    }

    /// Makes again the summaries of the traces changed since the last call
    /// (and of the traces with an open span when a newer time came, since an
    /// open span ends at the newest time): only those, not every trace (task
    /// 6.1). True when any summary may have changed.
    pub fn refresh(&mut self) -> bool {
        if self.newest_ns != self.refreshed_ns {
            self.refreshed_ns = self.newest_ns;
            let open: Vec<u32> = self.open.iter().copied().collect();
            for ti in open {
                self.touch(ti);
            }
        }
        let dirty = std::mem::take(&mut self.dirty);
        if dirty.is_empty() {
            return false;
        }
        for ti in dirty {
            let t = &self.traces[ti as usize];
            let (sum, open) = if t.spans.is_empty() {
                (None, false)
            } else {
                let (s, o) = self.summary(t);
                (Some(s), o)
            };
            while self.summaries.len() <= ti as usize {
                self.summaries.push(None);
            }
            self.summaries.set(ti as usize, sum);
            if open {
                self.open.insert(ti);
            } else {
                self.open.remove(&ti);
            }
            self.traces[ti as usize].dirty = false;
        }
        true
    }

    /// The summary of each trace by its number, as of the last [`Assembler::refresh`].
    pub fn summary_table(&self) -> Summaries {
        self.summaries.clone()
    }

    /// The summary of a trace, and whether it has an open span (or one with no start).
    fn summary(&self, t: &TraceBuild) -> (TraceSummary, bool) {
        let mut start = u64::MAX;
        let mut end = 0;
        let mut errors = 0;
        let mut open = false;
        let mut root: Option<&Span> = None;
        let mut earliest: Option<&Span> = None;
        for s in t.spans.iter().map(|&g| self.store.get(g)) {
            let (s0, s1) = self.times(s);
            start = start.min(s0);
            end = end.max(s1);
            open |= !s.has(HAS_END) || !s.has(HAS_START);
            if s.status == StatusCode::Error {
                errors += 1;
            }
            if !s.has(HAS_PARENT) && root.is_none_or(|r| s0 < self.times(r).0) {
                root = Some(s);
            }
            if earliest.is_none_or(|e| s0 < self.times(e).0) {
                earliest = Some(s);
            }
        }
        let shown = root.or(earliest).expect("a trace with spans");
        let sum = TraceSummary {
            trace_id: t.trace_id,
            root_name: self.names[shown.name as usize].clone(),
            root_service: self.names[shown.service as usize].clone(),
            has_root: root.is_some(),
            start_ns: start,
            end_ns: end.max(start),
            span_count: t.spans.len(),
            error_count: errors,
        };
        (sum, open)
    }

    /// A span's start and end as drawn: an open span ends at the newest time
    /// seen; a span with no start starts at its end.
    fn times(&self, s: &Span) -> (u64, u64) {
        let end = s.end_ns().unwrap_or(self.newest_ns.max(s.start_ns().unwrap_or(0)));
        let start = s.start_ns().unwrap_or(end);
        (start, end.max(start))
    }

    /// The trace laid out as a tree (kept until the trace changes).
    pub fn trace(&mut self, id: TraceId) -> Option<Arc<TraceTree>> {
        let t = self.build_of(id).filter(|t| !t.spans.is_empty())?;
        if let Some((v, tree)) = self.cache.get(&id) {
            if *v == t.version {
                return Some(tree.clone());
            }
        }
        let version = t.version;
        let tree = Arc::new(self.build(t));
        self.cache.insert(id, (version, tree.clone()));
        Some(tree)
    }

    fn build(&self, t: &TraceBuild) -> TraceTree {
        let spans: Vec<&Span> = t.spans.iter().map(|&g| self.store.get(g)).collect();
        let ids: HashSet<SpanId> = spans.iter().map(|s| s.span_id).collect();
        let mut children: HashMap<SpanId, Vec<&Span>> = HashMap::new();
        let mut roots = Vec::new();
        let mut orphans = Vec::new();
        for &s in &spans {
            match s.parent() {
                None => roots.push(s),
                Some(p) if ids.contains(&p) => children.entry(p).or_default().push(s),
                Some(_) => orphans.push(s),
            }
        }
        let by_start = |a: &&Span, b: &&Span| self.times(a).0.cmp(&self.times(b).0).then(a.span_id.cmp(&b.span_id));
        roots.sort_by(by_start);
        orphans.sort_by(by_start);
        for c in children.values_mut() {
            c.sort_by(by_start);
        }
        let mut logs_of: HashMap<SpanId, Vec<LogRef>> = HashMap::new();
        let mut trace_logs = Vec::new();
        for l in &t.logs {
            match l.span_id.filter(|s| ids.contains(s)) {
                Some(s) => logs_of.entry(s).or_default().push(*l),
                None => trace_logs.push(*l),
            }
        }
        for v in logs_of.values_mut() {
            v.sort_by_key(|l| l.time_ns);
        }
        trace_logs.sort_by_key(|l| l.time_ns);

        let (mut start, mut end) = (u64::MAX, 0);
        for &s in &spans {
            let (a, b) = self.times(s);
            start = start.min(a);
            end = end.max(b);
        }

        let mut rows = Vec::with_capacity(spans.len() + 3);
        let mut seen: HashSet<SpanId> = HashSet::new();
        let walk = |rows: &mut Vec<TreeRow>, seen: &mut HashSet<SpanId>, top: &Span, depth: usize, parent_start: Option<u64>| {
            // Iterative, so a deep or cyclic tree cannot overflow the stack.
            let mut stack = vec![(top, depth, parent_start)];
            while let Some((s, d, ps)) = stack.pop() {
                if !seen.insert(s.span_id) {
                    continue;
                }
                let (a, b) = self.times(s);
                let kids = children.get(&s.span_id);
                rows.push(TreeRow {
                    kind: NodeKind::Span,
                    depth: d,
                    span: self.core(s),
                    start_ns: a,
                    end_ns: b,
                    open: !s.has(HAS_END),
                    clock_skew: ps.is_some_and(|p| a < p),
                    has_children: kids.is_some_and(|k| !k.is_empty()),
                    logs: logs_of.get(&s.span_id).cloned().unwrap_or_default(),
                });
                if let Some(k) = kids {
                    for c in k.iter().rev() {
                        stack.push((*c, d + 1, Some(a)));
                    }
                }
            }
        };

        let made_up = |name: &str, kind: NodeKind, depth: usize, has_children: bool| TreeRow {
            kind,
            depth,
            span: SpanCore {
                span_id: SpanId([0; 8]),
                parent: None,
                name: Arc::from(name),
                service: Arc::from(""),
                kind: SpanKind::Unspecified,
                status: StatusCode::Unset,
                start_ns: Some(start),
                end_ns: Some(end),
                src: Src::default(),
                src_count: 0,
                end_src: None,
                end_count: 0,
            },
            start_ns: start,
            end_ns: end,
            open: false,
            clock_skew: false,
            has_children,
            logs: Vec::new(),
        };

        if roots.is_empty() {
            rows.push(made_up(VIRTUAL_ROOT_NAME, NodeKind::VirtualRoot, 0, false));
        }
        for r in &roots {
            walk(&mut rows, &mut seen, *r, 0, None);
        }
        // Spans no root reaches: those under a missing parent, and any caught in a parent cycle.
        let orphan_ids: HashSet<SpanId> = orphans.iter().map(|o| o.span_id).collect();
        let mut lost: Vec<&Span> = orphans;
        let mut rest: Vec<&Span> = spans.iter().copied().filter(|s| !seen.contains(&s.span_id) && !orphan_ids.contains(&s.span_id)).collect();
        rest.sort_by(by_start);
        lost.extend(rest);
        if !lost.is_empty() {
            rows.push(made_up(ORPHAN_GROUP_NAME, NodeKind::OrphanGroup, 0, true));
            for o in lost {
                walk(&mut rows, &mut seen, o, 1, None);
            }
        }
        // Last, the logs on no span. Its times are its logs' (sorted), which may
        // lie outside the trace's: those stay its spans'.
        if let (Some(first), Some(last)) = (trace_logs.first(), trace_logs.last()) {
            let mut row = made_up(LOG_GROUP_NAME, NodeKind::LogGroup, 0, false);
            (row.start_ns, row.end_ns) = (first.time_ns, last.time_ns);
            (row.span.start_ns, row.span.end_ns) = (Some(first.time_ns), Some(last.time_ns));
            row.logs = trace_logs.clone();
            rows.push(row);
        }
        TraceTree { trace_id: t.trace_id, start_ns: start, end_ns: end.max(start), rows, logs: trace_logs }
    }

    /// The diagnostics of the lines read, and the Assembler's own: Span Ends
    /// whose Span Start has not come. Does not walk the spans.
    pub fn diagnostics(&self) -> Vec<DiagGroup> {
        let mut d = self.diag.clone();
        if let Some(&(first, _)) = self.no_start.first() {
            d.add_count(DiagHit { field: "start", reason: Reason::NoStart, level: Level::Error, src: first }, self.no_start.len() as u64);
        }
        d.groups()
    }

    pub fn diagnostic_count(&self, level: Level) -> u64 {
        let own = if level == Level::Error { self.no_start.len() as u64 } else { 0 };
        self.diag.count(level) + own
    }
}
