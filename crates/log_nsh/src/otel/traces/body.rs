//! The tab as drawn: its head, the parts, and what the model's snapshot gives them.

use crate::otel::ListFilter;
use crate::otel::ListView;
use crate::otel::SortBy;
use crate::otel::traces::ByPtr;
use crate::otel::traces::FoldKey;
use crate::otel::traces::Folds;
use crate::otel::traces::Split;
use crate::otel::traces::Tab;
use crate::otel::traces::Visible;
use crate::otel::traces::detail;
use crate::otel::traces::diagnostics_list;
use crate::otel::traces::empty_state;
use crate::otel::traces::fit;
use crate::otel::traces::guide;
use crate::otel::traces::head;
use crate::otel::traces::keys;
use crate::otel::traces::link_from_main_view;
use crate::otel::traces::nudge;
use crate::otel::traces::poll;
use crate::otel::traces::progress_none;
use crate::otel::traces::rows_in_sight;
use crate::otel::traces::splitter;
use crate::otel::traces::trace_list;
use crate::otel::traces::unfold_to;
use crate::otel::traces::waterfall;
use log_core::telemetry::SpanId;
use log_core::telemetry::TraceId;
use nsh_base::theme;
use crate::ws::*;
use nsh_core::prelude::*;

/// The Traces tab of the OpenTelemetry group.
/// `in_sight` says whether the group is in sight now (the Bottom View's, which sits above this feature, passes it in).
pub fn body(w: Ws, in_sight: fn(Ws) -> bool) -> View {
    // A new model only for another Log Space or another lineage of it.
    // Install, Reload or Remove of a plugin (Settings › Plugins) lets the model of a
    // Log Space reading with it go: the tick makes the new one here.
    let key = computed(move || {
        let reloads = w.plugins.tick.get();
        w.file.with(|f| f.as_ref().map(|f| (f.id, f.space.lineage(), reloads)))
    });
    let model = computed(move || {
        let _ = key.get();
        // A plugin installed, reloaded or removed: the models of the Log Spaces reading with it are made again.
        crate::otel::plugins_changed(w.plugins.tick.get_untracked());
        untracked(|| w.file.with(|f| f.as_ref().map(|f| ByPtr(crate::otel::model_for(&f.space, crate::live::is_live(w, f.id))))))
    });
    // A Live batch: the model reads its new lines.
    effect(move || {
        let sp = w.file.with(|f| f.as_ref().map(|f| f.space.clone()));
        untracked(|| {
            if let (Some(m), Some(sp)) = (model.get(), sp) {
                m.follow(sp);
            }
        })
    });
    let seen = signal((0u64, progress_none()));
    // The window's (`Bottom::otel_list`): the Commands `otel.filter` and `otel.sort` set them.
    let (filter, sort) = w.bottom.otel_list();
    // The list as the model's Assembler thread last published it: no sort here.
    let traces = computed(move || {
        let _ = seen.get().0;
        untracked(|| Visible(model.get().map(|m| m.snapshot())))
    });
    let trace = signal(None::<TraceId>);
    // The chosen trace's tree, once a snapshot has it.
    let tree = computed(move || {
        let _ = seen.get().0;
        let id = trace.get()?;
        untracked(|| model.get()?.tree(id).map(ByPtr))
    });
    let folds = signal(Folds::default());
    let reveal = signal(None::<SpanId>);
    // A new trace opens with its own folds; a Live one that grew keeps them.
    // A span asked for from the Main View is unfolded to once its tree is here.
    effect(move || {
        if let Some(t) = tree.get() {
            untracked(|| {
                let now = folds.get().for_tree(&t);
                if now != folds.get() {
                    folds.set(now);
                }
                if let Some(sp) = reveal.get() {
                    if unfold_to(folds, &t, sp) {
                        reveal.set(None);
                    }
                }
            });
        }
    });
    let rows = computed(move || {
        let f = folds.get();
        tree.with(|t| t.as_ref().map(|t| rows_in_sight(t, &f)).unwrap_or_default())
    });
    let avail = signal(1200.0f32);
    let span = signal(None::<FoldKey>);
    let fitted = computed(move || fit(avail.get(), w.bottom.otel_widths().get(), span.get().is_some()));
    let tab = Tab {
        model,
        seen,
        filter,
        sort,
        traces,
        trace,
        cursor: signal(0),
        tree,
        folds,
        rows,
        span,
        reveal,
        pane: signal(None),
        diag_open: signal(false),
        list_ref: element_ref(),
        fall_ref: element_ref(),
        avail,
        fitted,
        drag: signal(None),
        guide: signal(0.0),
    };
    // Sort, filter and the chosen trace are asks to the model's Assembler thread (task 6.3).
    effect(move || {
        let view = ListView { sort: sort.get(), filter: filter.get() };
        let Some(m) = model.get() else { return };
        untracked(|| {
            m.set_view(view);
            nudge(tab);
        });
    });
    effect(move || {
        let id = trace.get();
        let Some(m) = model.get() else { return };
        untracked(|| {
            m.choose(id);
            nudge(tab);
        });
    });
    poll(w, tab, in_sight);
    link_from_main_view(w, tab);
    let keys = keys(w, tab);
    view()
        .flex_1()
        .min_h(px(0.0))
        .flex_col()
        .bg(theme().background)
        .test_id("otel")
        .child(keys)
        .child(head(tab))
        .child(dynamic(move || {
            if tab.diag_open.get() {
                return untracked(|| diagnostics_list(w, tab));
            }
            let empty = tab.seen.get().1.phase == crate::otel::Phase::Ready && untracked(|| tab.model.get().is_none_or(|m| m.snapshot().span_count == 0));
            if empty {
                return untracked(|| empty_state(w, tab));
            }
            untracked(|| parts(w, tab))
        }))
}

/// The trace list, the waterfall and the span details side by side, with
/// their splitters. When the details do not fit beside the waterfall they
/// lie over its right edge.
pub(super) fn parts(w: Ws, tab: Tab) -> View {
    let beside = move || tab.span.get().is_some() && !tab.fitted.get().overlay;
    let over = move || tab.span.get().is_some() && tab.fitted.get().overlay;
    view()
        .flex_1()
        .min_h(px(0.0))
        .flex_row()
        .relative()
        .on_layout(move |b: &Bounds<Points>| {
            let v = b.size.width.0;
            if (tab.avail.get_untracked() - v).abs() > 0.5 {
                tab.avail.set(v);
            }
        })
        .child(trace_list(w, tab))
        .child(view().w(px(1.0)).h_full().bg(theme().border))
        .child(waterfall(w, tab))
        .child(when(beside, move || detail(w, tab)))
        .child(when(over, move || detail(w, tab).absolute().top(px(0.0)).bottom(px(0.0)).right(px(0.0)).bg(theme().background).test_id("otel-detail-over")))
        .child(splitter(w, tab, Split::List, "otel-split-list", "Drag to resize the trace list; double-click for its usual width"))
        .child(when(move || tab.tree.get().is_some(), move || splitter(w, tab, Split::Name, "otel-split-name", "Drag to resize the span names; double-click for their usual width")))
        .child(when(move || tab.span.get().is_some(), move || splitter(w, tab, Split::Detail, "otel-split-detail", "Drag to resize the span details; double-click for their usual width")))
        .child(guide(tab))
}
