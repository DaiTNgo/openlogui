//! The tab's poll of its model and the link with the Main View (design decision 8).

use crate::otel::traces::FoldKey;
use crate::otel::traces::Folds;
use crate::otel::traces::LinkGuard;
use crate::otel::traces::POLL;
use crate::otel::traces::Tab;
use crate::otel::traces::parent_row;
use log_core::telemetry::SpanId;
use log_core::telemetry::SpanKey;
use log_core::telemetry::Src;
use log_core::telemetry::TraceId;
use log_core::telemetry::assemble::NodeKind;
use log_core::telemetry::assemble::TraceTree;
use std::cell::RefCell;
use crate::ws::*;
use nsh_core::prelude::*;

/// Looks at the model while the tab is in sight: its version and progress
/// change only when it read more lines, and only then is the tab drawn again.
pub(super) fn poll(w: Ws, tab: Tab, in_sight: fn(Ws) -> bool) {
    thread_local! {
        static EPOCH: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    }
    let epoch = EPOCH.with(|g| {
        g.set(g.get() + 1);
        g.get()
    });
    fn tick(w: Ws, tab: Tab, epoch: u64, in_sight: fn(Ws) -> bool) {
        if EPOCH.with(|g| g.get()) != epoch {
            return;
        }
        if let Some(m) = tab.model.get_untracked() {
            let now = (m.version(), m.progress());
            if tab.seen.get_untracked() != now {
                // Read to the end: Settings › Plugins shows it as the plugins' last read.
                if now.1.phase == crate::otel::Phase::Ready {
                    let diags = m.snapshot().diagnostics.to_vec();
                    w.file.with_untracked(|f| {
                        if let Some(f) = f {
                            crate::otel::note_read(w, &f.space, &diags);
                        }
                    });
                }
                tab.seen.set(now);
            }
        }
        set_timeout(POLL, move || {
            if in_sight(w) || tab.seen.get_untracked().1.phase != crate::otel::Phase::Ready {
                tick(w, tab, epoch, in_sight)
            } else {
                // Out of sight and up to date: looked at again when it shows.
                retick_when_shown(w, tab, epoch, in_sight);
            }
        });
    }
    fn retick_when_shown(w: Ws, tab: Tab, epoch: u64, in_sight: fn(Ws) -> bool) {
        set_timeout(POLL * 4, move || {
            if EPOCH.with(|g| g.get()) != epoch {
                return;
            }
            if in_sight(w) { tick(w, tab, epoch, in_sight) } else { retick_when_shown(w, tab, epoch, in_sight) }
        });
    }
    tick(w, tab, epoch, in_sight);
}

/// How often, and how many times, the tab looks for the snapshot that
/// answers an ask (a sort, a trace chosen) before it waits for its poll.
pub(super) const NUDGE: std::time::Duration = std::time::Duration::from_millis(16);
pub(super) const NUDGES: u32 = 12;

/// Looks soon for the snapshot answering an ask, rather than at the next poll.
pub(super) fn nudge(tab: Tab) {
    fn again(tab: Tab, left: u32) {
        set_timeout(NUDGE, move || {
            let Some(m) = tab.model.get_untracked() else { return };
            let seen = tab.seen.get_untracked();
            if m.version() != seen.0 {
                tab.seen.set((m.version(), m.progress()));
            } else if left > 1 {
                again(tab, left - 1);
            }
        });
    }
    again(tab, NUDGES);
}

thread_local! {
    /// The guard of decision 8, for the tab in sight.
    static GUARD: RefCell<LinkGuard> = RefCell::new(LinkGuard::default());
}

/// The Main View's current line chose a line of a span or of a log record
/// of one: that span is shown. The tab's own move does not come back (decision 8).
pub(super) fn link_from_main_view(w: Ws, tab: Tab) {
    // A line of a log record on no span: its group is chosen once the trace's tree is here.
    let waiting = signal(None::<(TraceId, Option<SpanId>)>);
    effect(move || {
        let (Some((id, span)), Some(t)) = (waiting.get(), tab.tree.get()) else { return };
        untracked(|| {
            // Another trace chosen since: the wait is over.
            if tab.trace.get() != Some(id) {
                waiting.set(None);
            } else if t.trace_id == id {
                if t.rows.iter().any(|r| r.kind == NodeKind::LogGroup && r.logs.iter().any(|l| l.span_id == span)) {
                    waiting.set(None);
                    tab.reveal.set(None);
                    tab.span.set(Some(FoldKey::LogGroup));
                } else if span.is_some_and(|s| t.rows.iter().any(|r| r.kind == NodeKind::Span && r.span.span_id == s)) {
                    waiting.set(None);
                }
                // Else the record is not in this tree yet (a Live trace): the next one.
            }
        });
    });
    effect(move || {
        let Some(row) = w.selected.get() else { return };
        untracked(|| {
            if !GUARD.with(|g| g.borrow_mut().should_follow(row)) {
                return;
            }
            let Some(m) = tab.model.get() else { return };
            let Some(src) = w.file.with(|f| f.as_ref().and_then(|f| crate::otel::src_of(&f.space, row))) else { return };
            // The span chosen stays when the line holds it (a line may hold several).
            let span_id = match tab.span.get() {
                Some(FoldKey::Span(id)) => Some(id),
                _ => None,
            };
            waiting.set(None);
            let chosen = tab.trace.get().map(|trace_id| SpanKey { trace_id, span_id });
            let Some(key) = m.snapshot().lookup_keeping(src, chosen) else { return };
            show_span(tab, key.trace_id, key.span_id);
            // Only a log names no span, or one that was not read.
            waiting.set(Some((key.trace_id, key.span_id)));
        });
    });
}

/// Opens trace `id` in the waterfall with span `span` chosen (and unfolded
/// to: now when its tree is here, else once a snapshot brings it).
pub(super) fn show_span(tab: Tab, id: TraceId, span: Option<SpanId>) {
    if tab.trace.get_untracked() != Some(id) {
        tab.trace.set(Some(id));
    }
    let Some(span) = span else { return };
    let here = tab.tree.get_untracked().filter(|t| t.trace_id == id).is_some_and(|t| unfold_to(tab.folds, &t, span));
    tab.reveal.set(if here { None } else { Some(span) });
    tab.span.set(Some(FoldKey::Span(span)));
}

/// Opens the ancestors of span `span` of tree `t`, so it is in sight; false
/// when the tree does not have it (yet).
pub(super) fn unfold_to(folds: Signal<Folds>, t: &TraceTree, span: SpanId) -> bool {
    let Some(i) = t.rows.iter().position(|r| r.kind == NodeKind::Span && r.span.span_id == span) else { return false };
    let mut f = folds.get_untracked().for_tree(t);
    let mut at = Some(i);
    while let Some(j) = at.and_then(|j| parent_row(t, j)) {
        f.unfold(&t.rows[j]);
        at = Some(j);
    }
    if f != folds.get_untracked() {
        folds.set(f);
    }
    true
}

/// The Main View of the Command's tab goes to the line a record was read from (`otel.go_to_line`):
/// its row. The tab does not follow it back (decision 8).
pub(crate) fn jump_to(cx: &crate::command::ctx::Ctx, at: Src) -> Result<usize, String> {
    let ss = cx.tab_view()?.file.get_untracked().ok_or_else(|| crate::command::ctx::NO_LOG.to_string())?;
    let row = crate::otel::row_of(&ss.space, at).ok_or("that line is not in the view (a Filter or another file shows)")?;
    if cx.on_screen() {
        GUARD.with(|g| g.borrow_mut().send(row));
    }
    cx.show_line(row);
    Ok(row)
}

/// The Main View goes to the line a record was read from.
pub(super) fn go_to_line(w: Ws, at: Src) {
    let row = w.file.with(|f| f.as_ref().and_then(|f| crate::otel::row_of(&f.space, at)));
    match row {
        Some(row) => {
            GUARD.with(|g| g.borrow_mut().send(row));
            crate::spaces::show::show_line(w, row);
        }
        None => w.say("That line is not in the view (a Filter or another file shows)".to_string()),
    }
}

// ----- the head ------------------------------------------------------------------------
