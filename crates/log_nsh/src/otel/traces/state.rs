//! The tab's state: what one Traces tab holds, as signals and memos.

use crate::otel::ListFilter;
use crate::otel::SortBy;
use crate::otel::traces::Drag;
use crate::otel::traces::Fitted;
use crate::otel::traces::FoldKey;
use crate::otel::traces::Folds;
use log_core::telemetry::SpanId;
use log_core::telemetry::TraceId;
use log_core::telemetry::assemble::TraceSummary;
use log_core::telemetry::assemble::TraceTree;
use std::sync::Arc;
use crate::ws::*;
use nsh_core::prelude::*;

// ----- the tab as drawn --------------------------------------------------------------

/// How often the tab looks at how far its model is while it is in sight.
pub(super) const POLL: std::time::Duration = std::time::Duration::from_millis(250);
/// The indent of one depth in the waterfall's names.
pub(super) const INDENT: f32 = 12.0;

/// An `Arc` compared by what it points at, so a memo of one is cheap to compare.
pub(super) struct ByPtr<T>(pub(super) Arc<T>);

impl<T> Clone for ByPtr<T> {
    fn clone(&self) -> Self {
        ByPtr(self.0.clone())
    }
}

impl<T> PartialEq for ByPtr<T> {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.0, &o.0)
    }
}

impl<T> std::ops::Deref for ByPtr<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

/// The trace list of a snapshot: compared by the snapshot it is of, so the
/// list is drawn again only when a new one is published.
#[derive(Clone, Default)]
pub(super) struct Visible(pub(super) Option<Arc<crate::otel::Snapshot>>);

impl PartialEq for Visible {
    fn eq(&self, o: &Self) -> bool {
        match (&self.0, &o.0) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}

impl Visible {
    pub(super) fn len(&self) -> usize {
        self.0.as_ref().map_or(0, |s| s.len())
    }

    pub(super) fn get(&self, i: usize) -> Option<TraceSummary> {
        self.0.as_ref()?.get(i).cloned()
    }
}

/// Which part of the tab has the keyboard: `j`/`k`/Enter in the list, the arrows in the waterfall.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Pane {
    List,
    Waterfall,
}

/// The tab's state, made each time it is drawn (a filter typed is lost when the group moves).
#[derive(Clone, Copy)]
pub(super) struct Tab {
    /// Selects a line in the Main View and scrolls to it (`spaces::show::show_line`, passed in by the shell: `marks` sits above this feature).
    pub(super) show_line: fn(Ws, usize),
    pub(super) model: Memo<Option<ByPtr<crate::otel::Model>>>,
    /// The model's version and progress, as last looked at.
    pub(super) seen: Signal<(u64, crate::otel::Progress)>,
    pub(super) filter: Signal<ListFilter>,
    pub(super) sort: Signal<SortBy>,
    /// The list as last published (sorted and filtered by the model's Assembler thread).
    pub(super) traces: Memo<Visible>,
    /// The trace in the waterfall, and the list's row under the keyboard.
    pub(super) trace: Signal<Option<TraceId>>,
    pub(super) cursor: Signal<usize>,
    pub(super) tree: Memo<Option<ByPtr<TraceTree>>>,
    pub(super) folds: Signal<Folds>,
    pub(super) rows: Memo<Vec<usize>>,
    /// The span chosen (its row's fold key: made-up rows have none of their own).
    pub(super) span: Signal<Option<FoldKey>>,
    /// A span to open the folds to once its trace's tree is published.
    pub(super) reveal: Signal<Option<SpanId>>,
    pub(super) pane: Signal<Option<Pane>>,
    pub(super) diag_open: Signal<bool>,
    pub(super) list_ref: ElementRef,
    pub(super) fall_ref: ElementRef,
    /// How wide the parts' row is, the widths as drawn in it, and a splitter held.
    pub(super) avail: Signal<f32>,
    pub(super) fitted: Memo<Fitted>,
    pub(super) drag: Signal<Option<Drag>>,
    /// The width the guide line of the splitter held stands for.
    pub(super) guide: Signal<f32>,
}

pub(super) fn progress_none() -> crate::otel::Progress {
    crate::otel::Progress { phase: crate::otel::Phase::Building, lines_read: 0, lines_total: 0 }
}
