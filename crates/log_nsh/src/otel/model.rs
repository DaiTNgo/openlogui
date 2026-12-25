//! The Telemetry Model: its phases, progress, the shared state and the thread that builds it.

use crate::spaces::timeline::Space;
use log_core::parsed_file::ParsedFile;
use arc_swap::ArcSwap;
use log_core::telemetry::assemble::{LogRef, SpanCore};
use log_core::telemetry::diag::{DiagGroup, Level};
use log_core::plugin::Session as PluginSession;
use log_core::telemetry::{FullOut, LogRec, Record, SpanId, SpanKey, SpanRec, Src, StatusCode, TraceId, TraceSummary, TraceTree, attr};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use super::{ListView, QUEUE, Snapshot, ToAsm, Way, assemble, read_line, run};

/// Whether the model is being built or is up to date with the lines given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Lines are being read (the first build, or a Live Log Space's new lines).
    Building,
    /// Every line given is in the model.
    Ready,
}

/// How far the model is, for the corner of the tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub phase: Phase,
    /// Lines of files with telemetry read so far.
    pub lines_read: u64,
    /// Lines those files have, as last seen.
    pub lines_total: u64,
}

/// What the model knows of one Source File.
#[derive(Default)]
pub(super) struct FileRead {
    /// None: not decided yet; Some(None): no telemetry.
    pub(super) way: Option<Option<Way>>,
    pub(super) parsed: Option<ParsedFile>,
    pub(super) name: Arc<str>,
    /// The next line to read: lines before it are in the model.
    pub(super) done: usize,
    /// The next line to give the Reader Plugin (it may hold lines before it: `done`).
    pub(super) fed: usize,
    /// The plugin's session on this file, kept between the builds of a Live Log Space.
    pub(super) session: Option<PluginSession>,
}

/// The cache of spans read whole: those of one trace, the one last asked for.
#[derive(Default)]
pub(super) struct FullCache {
    pub(super) trace: Option<TraceId>,
    pub(super) spans: HashMap<SpanId, Arc<SpanRec>>,
}

pub(super) struct Shared {
    pub(super) files: Mutex<Vec<FileRead>>,
    pub(super) read: AtomicU64,
    pub(super) total: AtomicU64,
    /// Builds sent and not yet read and published.
    pub(super) pending: AtomicUsize,
    /// The version of the snapshot last published.
    pub(super) version: AtomicU64,
    pub(super) stop: AtomicBool,
    /// What the Assembler thread last published.
    pub(super) snap: ArcSwap<Snapshot>,
    /// The tab's latest asks (list view, chosen trace) and their number: the
    /// Assembler thread reads them each time it wakes, so an ask is never
    /// lost when its channel is full.
    pub(super) wanted: Mutex<(ListView, Option<TraceId>, u64)>,
    /// The Log Space is Live: its last Parent Line (and the Continuation
    /// Lines after it) wait for the next line, which may still add to it.
    pub(super) live: bool,
    pub(super) full: Mutex<FullCache>,
}

/// The Telemetry Model of one Log Space, built in the background.
///
/// Dropping it stops its thread at the next batch.
pub struct Model {
    pub(super) lineage: u64,
    pub(super) shared: Arc<Shared>,
    tx: mpsc::Sender<Arc<Space>>,
    /// Wakes the Assembler thread for an ask of the tab.
    asm_tx: mpsc::SyncSender<ToAsm>,
    /// Rows of the last build given.
    seen_len: AtomicUsize,
}

impl Drop for Model {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

impl Model {
    /// Starts building the model of `space` on a thread of its own (task
    /// 5.2); `live` when it is a Live Log Space, whose later builds come
    /// through [`Model::follow`].
    pub fn start(space: Arc<Space>, live: bool) -> Arc<Model> {
        let shared = Arc::new(Shared {
            files: Mutex::new(Vec::new()),
            read: AtomicU64::new(0),
            total: AtomicU64::new(0),
            pending: AtomicUsize::new(1),
            version: AtomicU64::new(0),
            stop: AtomicBool::new(false),
            snap: ArcSwap::from_pointee(Snapshot::default()),
            wanted: Mutex::new((ListView::default(), None, 0)),
            live,
            full: Mutex::new(FullCache::default()),
        });
        let (tx, rx) = mpsc::channel::<Arc<Space>>();
        let (asm_tx, asm_rx) = mpsc::sync_channel::<ToAsm>(QUEUE);
        let lineage = space.lineage();
        let seen_len = AtomicUsize::new(space.len());
        let _ = tx.send(space);
        let assembler = shared.clone();
        let spawned = std::thread::Builder::new().name("otel-assembler".into()).spawn(move || assemble(&assembler, asm_rx));
        if let Err(e) = spawned {
            log::warn!("telemetry model: no thread to assemble it on: {e}");
            shared.pending.store(0, Ordering::Relaxed);
            return Arc::new(Model { lineage, shared, tx, asm_tx, seen_len });
        }
        let worker = shared.clone();
        let to_asm = asm_tx.clone();
        let spawned = std::thread::Builder::new().name("otel-model".into()).spawn(move || run(&worker, rx, &to_asm));
        if let Err(e) = spawned {
            log::warn!("telemetry model: no thread to build it on: {e}");
            shared.pending.store(0, Ordering::Relaxed);
        }
        Arc::new(Model { lineage, shared, tx, asm_tx, seen_len })
    }

    /// Takes a later build of the same Live Log Space (task 5.3): the lines
    /// its files gained are read and pushed as they come, through the same
    /// path as the first build. False when `space` is not of this model's
    /// lineage (it was read again from scratch): then start a new model.
    pub fn follow(&self, space: Arc<Space>) -> bool {
        if space.lineage() != self.lineage {
            return false;
        }
        if space.len() == self.seen_len.swap(space.len(), Ordering::Relaxed) {
            return true;
        }
        self.shared.pending.fetch_add(1, Ordering::Relaxed);
        if self.tx.send(space).is_err() {
            self.shared.pending.fetch_sub(1, Ordering::Relaxed);
        }
        true
    }

    /// The build of the Log Space this model reads (`Space::lineage`).
    pub fn lineage(&self) -> u64 {
        self.lineage
    }

    pub fn progress(&self) -> Progress {
        let sh = &self.shared;
        let phase = if sh.pending.load(Ordering::Relaxed) > 0 { Phase::Building } else { Phase::Ready };
        Progress { phase, lines_read: sh.read.load(Ordering::Relaxed), lines_total: sh.total.load(Ordering::Relaxed) }
    }

    /// Moves each time a snapshot is published: what was read from the
    /// model before may have changed.
    pub fn version(&self) -> u64 {
        self.shared.version.load(Ordering::Relaxed)
    }

    /// What the Assembler thread last published. No lock: cheap enough to
    /// take on every poll of the tab.
    pub fn snapshot(&self) -> Arc<Snapshot> {
        self.shared.snap.load_full()
    }

    /// Asks for the trace list sorted and filtered so (task 6.3): a later
    /// snapshot has it.
    pub fn set_view(&self, view: ListView) {
        self.ask(|w| {
            if w.0 == view {
                return false;
            }
            w.0 = view;
            true
        });
    }

    /// Asks for the tree of trace `id` (none: no trace chosen) (task 6.3): a
    /// later snapshot has it, and keeps it up to date as the trace grows.
    pub fn choose(&self, id: Option<TraceId>) {
        self.ask(|w| {
            if w.1 == id {
                return false;
            }
            w.1 = id;
            true
        });
    }

    pub(super) fn ask(&self, change: impl FnOnce(&mut (ListView, Option<TraceId>, u64)) -> bool) {
        {
            let mut w = self.shared.wanted.lock().unwrap();
            if !change(&mut w) {
                return;
            }
            w.2 += 1;
        }
        // Full: the thread is busy and reads the ask when it next wakes.
        let _ = self.asm_tx.try_send(ToAsm::Wake);
    }

    /// Sends the Assembler thread a message; false when its queue is full or it is gone.
    pub(super) fn send_asm(&self, msg: ToAsm) -> bool {
        self.asm_tx.try_send(msg).is_ok()
    }

    /// Every trace with at least one span, in the order of trace numbers
    /// (the order they were first seen), as last published.
    pub fn summaries(&self) -> Vec<TraceSummary> {
        self.snapshot().all().cloned().collect()
    }

    /// The tree of trace `id` as last published: only for the trace chosen
    /// with [`Model::choose`].
    pub fn tree(&self, id: TraceId) -> Option<Arc<TraceTree>> {
        self.snapshot().tree_of(id)
    }

    /// The trace (and span) a line was read into: for going from the Main View to the tab.
    pub fn lookup(&self, src: Src) -> Option<SpanKey> {
        self.snapshot().lookup(src)
    }

    pub fn span_count(&self) -> usize {
        self.snapshot().span_count
    }

    /// What went wrong reading, grouped, most frequent first.
    pub fn diagnostics(&self) -> Vec<DiagGroup> {
        self.snapshot().diagnostics.to_vec()
    }

    pub fn diagnostic_count(&self, level: Level) -> u64 {
        self.snapshot().diagnostic_count(level)
    }

    /// The records of the record at line `src`, read again now with
    /// everything they carry (an OTLP line, or the lines a Reader Plugin
    /// gave the record). Empty when the file has no telemetry or no such
    /// line. Blocking, but one record.
    pub fn records_at(&self, src: Src) -> FullOut {
        let got = {
            let files = self.shared.files.lock().unwrap();
            files.get(src.file as usize).and_then(|f| match (&f.way, &f.parsed) {
                (Some(Some(way)), Some(parsed)) => Some((way.clone(), parsed.clone())),
                _ => None,
            })
        };
        let Some((way, parsed)) = got else { return FullOut::default() };
        let lines = matches!(way, Way::Plugin(..)).then(|| self.snapshot().lines_of(src)).flatten();
        read_line(&way, &parsed, src, lines)
    }

    /// The log record of line `src`, read whole (its body and attributes):
    /// the first, when the line holds several.
    pub fn full_log(&self, src: Src) -> Option<LogRec> {
        self.records_at(src).records.into_iter().find_map(|r| match r {
            Record::Log(l) => Some(l),
            _ => None,
        })
    }

    /// The log record `log` stands for, read whole: of those starting at its
    /// line, the one it says ([`LogRef::nth`]).
    pub fn full_log_of(&self, log: &LogRef) -> Option<LogRec> {
        let logs = self.records_at(log.src).records.into_iter().filter_map(|r| match r {
            Record::Log(l) => Some(l),
            _ => None,
        });
        // Counted as the Assembler numbers them: none without a time, and none
        // of another record among the lines read again.
        logs.filter(|l| l.src == log.src && l.time_ns > 0).nth(log.nth.into())
    }

    /// Span `span` of trace `trace_id` read whole (task 5.4): its line read
    /// again and mapped, and its Span End's line too when it has one (the
    /// two put together). Kept for the spans of that trace until another
    /// trace is asked for. `None` for the rows that stand for no span (the
    /// stand-in root, the group of spans whose parent was not found) and
    /// when the line no longer gives it.
    pub fn full_span(&self, trace_id: TraceId, span: &SpanCore) -> Option<Arc<SpanRec>> {
        {
            let full = self.shared.full.lock().unwrap();
            if full.trace == Some(trace_id) {
                if let Some(s) = full.spans.get(&span.span_id) {
                    return Some(s.clone());
                }
            }
        }
        let find = |at: Src| {
            self.records_at(at).records.into_iter().find_map(|r| match r {
                Record::Span(s) | Record::SpanStart(s) | Record::SpanEnd(s) if s.span_id == Some(span.span_id) && s.trace_id.is_none_or(|t| t == trace_id) => Some(s),
                _ => None,
            })
        };
        let mut whole = find(span.src);
        if let Some(end_at) = span.end_src.filter(|e| *e != span.src) {
            whole = match (whole, find(end_at)) {
                (Some(start), Some(end)) => Some(joined(start, end)),
                (a, b) => a.or(b),
            };
        }
        let whole = Arc::new(whole?);
        let mut full = self.shared.full.lock().unwrap();
        if full.trace != Some(trace_id) {
            *full = FullCache { trace: Some(trace_id), spans: HashMap::new() };
        }
        full.spans.insert(span.span_id, whole.clone());
        Some(whole)
    }
}

/// A span read from its Span Start and its Span End: the start's, with what
/// only the end has.
fn joined(mut start: SpanRec, end: SpanRec) -> SpanRec {
    if start.end_ns.is_none() {
        start.end_ns = end.end_ns;
    }
    if start.start_ns.is_none() {
        start.start_ns = end.start_ns;
    }
    if end.status != StatusCode::Unset {
        start.status = end.status;
    }
    if start.status_message.is_empty() {
        start.status_message = end.status_message;
    }
    if start.name.is_empty() {
        start.name = end.name;
    }
    if start.parent.is_none() {
        start.parent = end.parent;
    }
    for (k, v) in end.attrs {
        if attr(&start.attrs, &k).is_none() {
            start.attrs.push((k, v));
        }
    }
    for (k, v) in end.resource {
        if attr(&start.resource, &k).is_none() {
            start.resource.push((k, v));
        }
    }
    start.events.extend(end.events);
    start.links.extend(end.links);
    start.dropped_attrs = start.dropped_attrs.saturating_add(end.dropped_attrs);
    start.dropped_events = start.dropped_events.saturating_add(end.dropped_events);
    start.dropped_links = start.dropped_links.saturating_add(end.dropped_links);
    if start.scope.is_empty() {
        start.scope = end.scope;
    }
    if start.scope_version.is_empty() {
        start.scope_version = end.scope_version;
    }
    for (k, v) in end.scope_attrs {
        if attr(&start.scope_attrs, &k).is_none() {
            start.scope_attrs.push((k, v));
        }
    }
    start
}

#[cfg(test)]
mod tests {
    use super::*;
    use log_core::telemetry::AttrValue;

    fn text(k: &str, v: &str) -> (String, AttrValue) {
        (k.to_string(), AttrValue::Str(v.to_string()))
    }

    #[test]
    fn joined_adds_what_was_dropped_and_stops_at_the_most() {
        let start = SpanRec { dropped_attrs: 2, dropped_events: u32::MAX, ..SpanRec::default() };
        let end = SpanRec { dropped_attrs: 3, dropped_events: 1, dropped_links: 4, ..SpanRec::default() };
        let whole = joined(start, end);
        assert_eq!((whole.dropped_attrs, whole.dropped_events, whole.dropped_links), (5, u32::MAX, 4));
    }

    #[test]
    fn joined_takes_the_scope_of_the_start_else_of_the_end() {
        let end = SpanRec { scope: "http".into(), scope_version: "1.2".into(), scope_attrs: vec![text("a", "end"), text("b", "end")], ..SpanRec::default() };
        let whole = joined(SpanRec::default(), end.clone());
        assert_eq!((whole.scope.as_str(), whole.scope_version.as_str()), ("http", "1.2"));
        let start = SpanRec { scope: "rpc".into(), scope_version: "2.0".into(), scope_attrs: vec![text("a", "start")], ..SpanRec::default() };
        let whole = joined(start, end);
        assert_eq!((whole.scope.as_str(), whole.scope_version.as_str()), ("rpc", "2.0"));
        assert_eq!(whole.scope_attrs, vec![text("a", "start"), text("b", "end")]);
    }
}
