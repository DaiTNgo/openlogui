//! The Snapshot the Assembler thread publishes: trace list order and filter, the chosen trace.

use log_core::telemetry::assemble::{SrcLookup, Summaries};
use log_core::telemetry::diag::{DiagGroup, Level};
use log_core::telemetry::model::Lines;
use log_core::telemetry::{SpanKey, Src, TraceId, TraceSummary, TraceTree};
use std::cmp::Ordering as CmpOrdering;
use std::collections::HashSet;
use std::sync::Arc;

// ----- the Assembler thread and its snapshot ----------------------------------------

/// What the trace list is ordered by: a press on a column's title.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortBy {
    /// Oldest first, as the Main View reads.
    #[default]
    Start,
    /// Slowest first.
    Duration,
    /// Most error spans first.
    Errors,
}

/// The filter box of the trace list and its "errors only" switch.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListFilter {
    pub text: String,
    pub errors_only: bool,
}

impl ListFilter {
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty() && !self.errors_only
    }

    /// The text as it is matched: trimmed, in lower case.
    pub fn query(&self) -> String {
        self.text.trim().to_lowercase()
    }

    /// A trace is kept when its trace id starts with the text, or `named`: the
    /// name or service of one of its spans holds it (case ignored;
    /// `Assembler::traces_naming`); and, with "errors only", when it has an
    /// error span.
    pub fn keeps(&self, t: &TraceSummary, named: bool) -> bool {
        if self.errors_only && t.error_count == 0 {
            return false;
        }
        let q = self.query();
        q.is_empty() || named || t.trace_id.to_string().starts_with(&q)
    }
}

/// How two traces of the list come: ties keep the older first.
pub fn trace_cmp(a: &TraceSummary, b: &TraceSummary, sort: SortBy) -> CmpOrdering {
    match sort {
        SortBy::Start => (a.start_ns, a.trace_id.0).cmp(&(b.start_ns, b.trace_id.0)),
        SortBy::Duration => b.duration_ns().cmp(&a.duration_ns()).then(a.start_ns.cmp(&b.start_ns)),
        SortBy::Errors => b.error_count.cmp(&a.error_count).then(a.start_ns.cmp(&b.start_ns)),
    }
}

/// How the tab asks for its trace list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListView {
    pub sort: SortBy,
    pub filter: ListFilter,
}

/// The numbers of the traces `view` shows, in its order. `named`: the traces
/// its filter text names a span of.
pub fn trace_order(table: &Summaries, view: &ListView, named: &HashSet<u32>) -> Vec<u32> {
    let q = ListFilter { text: view.filter.query(), errors_only: view.filter.errors_only };
    let mut order: Vec<u32> = table.iter().enumerate().filter(|(i, t)| matches!(t, Some(t) if q.keeps(t, named.contains(&(*i as u32))))).map(|(i, _)| i as u32).collect();
    let at = |i: &u32| table.get(*i as usize).and_then(Option::as_ref).expect("a kept trace has a summary");
    order.sort_by(|a, b| trace_cmp(at(a), at(b), view.sort));
    order
}

/// The Telemetry Model as the Assembler thread last published it (task 6.2):
/// everything the Traces tab draws, read without a lock. The summaries and
/// the lines of the records are shared with the Assembler by chunks, so a
/// snapshot costs little more than its sorted list.
#[derive(Debug, Clone)]
pub struct Snapshot {
    /// Moves at each publish.
    pub version: u64,
    /// The sort and filter the list is made with (the tab may have asked for another since).
    pub view: ListView,
    pub(super) summaries: Summaries,
    /// The numbers of the traces the list shows, in order.
    pub(super) order: Arc<[u32]>,
    /// Traces with at least one span.
    pub trace_count: usize,
    /// Traces with log records and no span: not in the list.
    pub log_only_traces: usize,
    /// Log records with no trace id: not kept.
    pub untraced_logs: u64,
    /// Every log record read.
    pub log_count: u64,
    /// The trace chosen, and its tree.
    pub chosen: Option<TraceId>,
    pub tree: Option<Arc<TraceTree>>,
    pub diagnostics: Arc<[DiagGroup]>,
    pub span_count: usize,
    pub(super) by_src: SrcLookup,
}

impl Default for Snapshot {
    fn default() -> Self {
        Snapshot {
            version: 0,
            view: ListView::default(),
            summaries: Summaries::default(),
            order: Arc::from(Vec::new()),
            trace_count: 0,
            log_only_traces: 0,
            untraced_logs: 0,
            log_count: 0,
            chosen: None,
            tree: None,
            diagnostics: Arc::from(Vec::new()),
            span_count: 0,
            by_src: SrcLookup::default(),
        }
    }
}

impl Snapshot {
    /// How many traces the list shows.
    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// The `i`th trace of the list.
    pub fn get(&self, i: usize) -> Option<&TraceSummary> {
        self.summaries.get(*self.order.get(i)? as usize)?.as_ref()
    }

    /// The traces of the list, in order.
    pub fn visible(&self) -> impl Iterator<Item = &TraceSummary> {
        self.order.iter().filter_map(|&i| self.summaries.get(i as usize)?.as_ref())
    }

    /// Every trace with a span, filtered or not, by trace number.
    pub fn all(&self) -> impl Iterator<Item = &TraceSummary> {
        self.summaries.iter().flatten()
    }

    /// The tree of trace `id`, when it is the one chosen.
    pub fn tree_of(&self, id: TraceId) -> Option<Arc<TraceTree>> {
        (self.chosen == Some(id)).then(|| self.tree.clone()).flatten()
    }

    /// The trace (and span) the record holding line `src` was read into (the
    /// first, when the line holds several).
    pub fn lookup(&self, src: Src) -> Option<SpanKey> {
        self.by_src.lookup(src)
    }

    /// The trace (and span) of every record holding line `src`, in the order read.
    pub fn lookup_all(&self, src: Src) -> Vec<SpanKey> {
        self.by_src.lookup_all(src)
    }

    /// Which record of line `src` to show: `chosen` stays when it is one of
    /// them, else the first.
    pub fn lookup_keeping(&self, src: Src, chosen: Option<SpanKey>) -> Option<SpanKey> {
        let all = self.lookup_all(src);
        chosen.filter(|c| all.contains(c)).or_else(|| all.first().copied())
    }

    /// The lines of the record at `src` (its Chunks, its Continuation Lines).
    pub fn lines_of(&self, src: Src) -> Option<Lines> {
        self.by_src.lines_of(src)
    }

    pub fn diagnostic_count(&self, level: Level) -> u64 {
        self.diagnostics.iter().filter(|g| g.level == level).map(|g| g.count).sum()
    }
}
