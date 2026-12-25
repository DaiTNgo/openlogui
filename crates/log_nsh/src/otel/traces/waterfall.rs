//! The waterfall of the chosen trace.

use crate::kit::tokens::AppTheme;
use crate::otel::traces::ByPtr;
use crate::otel::traces::FOLD_DEPTH;
use crate::otel::traces::INDENT;
use crate::otel::traces::LabelSide;
use crate::otel::traces::Pane;
use crate::otel::traces::Tab;
use crate::otel::traces::bar;
use crate::otel::traces::bar_label;
use crate::otel::traces::counted;
use crate::otel::traces::duration_text;
use crate::otel::traces::fold_key;
use crate::otel::traces::go_to_line;
use crate::otel::traces::lane_width;
use crate::otel::traces::log_marks;
use crate::otel::traces::log_says;
use crate::otel::traces::row_name;
use crate::otel::traces::row_says;
use crate::otel::traces::scale_steps;
use crate::otel::traces::service_color;
use crate::otel::traces::shows_service;
use log_core::telemetry::StatusCode;
use log_core::telemetry::assemble::NodeKind;
use log_core::telemetry::assemble::TraceTree;
use log_core::telemetry::assemble::TreeRow;
use nsh_base::theme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;

/// The longest service written by a bar; a longer one is cut in the middle.
const SERVICE_CHARS: usize = 24;
/// The width of the mark of a log record.
const MARK_W: f32 = 3.0; // token-ok: a thin mark on the bar

pub(super) fn waterfall(w: Ws, tab: Tab) -> View {
    let list = nsh_core::element::list(move || tab.rows.with(Vec::len), move |at| {
        let i = at.index();
        let row = computed(move || {
            let n = tab.rows.with(|r| r.get(i).copied())?;
            tab.tree.with(|t| t.as_ref().map(|t| (t.clone(), n)))
        });
        view().child(dynamic(move || match row.get() {
            Some((t, n)) => {
                let _ = tab.folds.get();
                untracked(|| span_row(w, tab, &t, n))
            }
            None => view(),
        }))
    })
    .estimated_item_size(px(size::text_h(size::ROW_H)))
    .empty(empty_state("Choose a trace on the left to see its spans.", NoteTone::Hint, "otel-no-trace", vec![]))
    .flex_1()
    .min_h(px(0.0));
    let scale = dynamic(move || {
        let Some(t) = tab.tree.get() else { return view() };
        let total = t.end_ns.saturating_sub(t.start_ns);
        // As many labels as the lane holds; each from its tick, the last ending at the lane's end.
        let n = scale_steps(lane_width(&tab.fitted.get()));
        let mut v = view().flex_1().min_w(px(0.0)).h(px(size::text_h(size::ROW_H - 2.0 * sp::SM))).relative().overflow_hidden().test_id("otel-scale");
        for q in 0..=n {
            let label = view().absolute().top(px(0.0)).child(mono(duration_text(total * q / n)).text_xs().text_color(theme().faint()));
            v = v.child(if q == n { label.right(px(0.0)) } else { label.left(relative(q as f32 / n as f32)) });
        }
        // The made-up rows are no spans.
        let spans = t.rows.iter().filter(|r| r.kind == NodeKind::Span).count();
        view().flex_row().items_center().w_full().child(view().w(move || Length::from(px(tab.fitted.get().name))).flex_none().child(mono(format!("{} · {}", counted(spans as u64, "span"), &t.trace_id.to_string()[..8])).text_xs().text_color(theme().muted_foreground))).child(v)
    });
    // Said once, over the rows, while the folds a big trace opened with are there.
    let folded = when(
        move || tab.folds.with(|f| f.says_folded()),
        move || {
            view()
                .h(px(size::text_h(size::ROW_H)))
                .flex_none()
                .flex_row()
                .items_center()
                .gap_1p5()
                .px_2()
                .border_b(px(1.0))
                .border_color(theme().line_soft())
                .test_id("otel-folded")
                .child(note_line(format!("Folded from depth {FOLD_DEPTH}"), NoteTone::Hint).min_w(px(0.0)))
                .child(link_btn("Open all", "otel-open-all").on_press(move || tab.folds.update(|f| f.open_all())))
        },
    );
    view()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .flex_col()
        .overflow_hidden()
        .focusable(true)
        .element_ref(&tab.fall_ref)
        .on_focus(move || tab.pane.set(Some(Pane::Waterfall)))
        .on_blur(move || tab.pane.update(|p| if *p == Some(Pane::Waterfall) { *p = None }))
        .test_id("otel-waterfall")
        .child(view().h(px(size::text_h(size::ROW_H))).flex_none().flex_row().items_center().px_2().border_b(px(1.0)).border_color(theme().line_soft()).child(scale))
        .child(folded)
        .child(list)
}

pub(super) fn bar_color(r: &TreeRow) -> AdaptiveColor {
    if r.span.status == StatusCode::Error {
        theme().destructive
    } else if r.kind != NodeKind::Span {
        theme().faint()
    } else {
        theme().field_fg(service_color(&r.span.service))
    }
}

pub(super) fn span_row(w: Ws, tab: Tab, t: &ByPtr<TraceTree>, n: usize) -> View {
    let r = &t.rows[n];
    let key = fold_key(r);
    let folded = tab.folds.with_untracked(|f| f.is_folded(r));
    let b = bar(t, r);
    let color = bar_color(r);
    let chosen = move || tab.span.get() == Some(key);
    let name = row_name(r);
    let said = row_says(r);
    let has_children = r.has_children;
    let row_ref = r.clone();
    let tree = t.clone();
    let toggle = move || {
        let r = &tree.rows[n];
        tab.folds.update(|f| f.toggle(r));
    };
    let chevron = if has_children {
        chevron_btn(move || !folded, if folded { "Open" } else { "Fold" }, format!("otel-fold-{n}")).on_press(toggle)
    } else {
        view().w(px(size::ICON_LG)).flex_none()
    };
    let mut name_cell = view()
        .w(move || Length::from(px(tab.fitted.get().name)))
        .flex_none()
        .overflow_hidden()
        .flex_row()
        .items_center()
        .gap_0p5()
        .pl(px(r.depth as f32 * INDENT))
        .child(chevron)
        .child(ui(name).truncate().flex_1().min_w(px(0.0)).text_xs().text_color(if r.kind == NodeKind::Span { theme().foreground } else { theme().muted_foreground }));
    if r.clock_skew {
        name_cell = name_cell.child(view().label("Starts before its parent: the clocks of their hosts differ").test_id(&format!("otel-skew-{n}")).child(ui("⚠").text_xs().text_color(theme().warn_text())));
    }
    let mut bar_v = view()
        .absolute()
        .top(px(sp::SM))
        .bottom(px(sp::SM))
        .left(relative(b.left))
        .w(relative(b.width))
        .rounded_xs()
        .test_id(&format!("otel-bar-{n}"));
    let dashed = r.open || r.kind != NodeKind::Span;
    bar_v = if dashed {
        // Open (no end yet), or a made-up row: a dashed outline.
        bar_v.border_1().border_dashed().border_color(color).bg(colors::tint(color, 0.15))
    } else {
        bar_v.bg(color)
    };
    // The service and the duration, by the bar: placed again as the lane's width changes.
    let service = shows_service(t, n).then(|| cut_middle(&r.span.service, SERVICE_CHARS));
    let duration = duration_text(r.end_ns.saturating_sub(r.start_ns));
    // The group of logs has its marks only: it has no duration to write.
    let timed = r.kind != NodeKind::LogGroup;
    let placed = computed(move || timed.then(|| bar_label(b, lane_width(&tab.fitted.get()), service.as_deref(), &duration)).flatten());
    let label = dynamic(move || match placed.get() {
        Some((text, at)) => {
            // On a filled bar the text takes the ground's color.
            let fg = if at.side == LabelSide::Inside && !dashed { theme().background } else { theme().muted_foreground };
            view()
                .absolute()
                .top(px(0.0))
                .bottom(px(0.0))
                .left(px(at.left))
                .flex_row()
                .items_center()
                .test_id(&format!("otel-duration-{n}"))
                .child(mono(text).text_xs().text_color(fg))
        }
        None => view(),
    });
    // Under the log dots.
    let mut lane = view().flex_1().min_w(px(0.0)).h_full().relative().child(bar_v).child(label);
    for (x, j) in log_marks(t, r) {
        let l = &r.logs[j];
        let log = *l;
        let src = l.src;
        let sev = l.severity;
        let model = tab.model;
        lane = lane.child(
            view()
                .absolute()
                .top(px(sp::XS))
                // Inside the lane at both its ends (a log may lie outside the trace's times).
                .left(relative(x))
                .ml(px(-MARK_W * x))
                .w(px(MARK_W))
                .h(px(size::text_h(size::ROW_H - 8.0)))
                .bg(if sev.0 >= log_core::telemetry::Severity::ERROR.0 { theme().destructive } else { theme().fg_2() })
                .cursor_pointer()
                .label(move || SharedString::from(model.get().and_then(|m| m.full_log_of(&log)).map_or_else(|| "A log record".to_string(), |l| log_says(&l))))
                .test_id(&format!("otel-log-{n}-{j}"))
                .on_press(move || go_to_line(w, src)),
        );
    }
    let trace_id = t.trace_id;
    let span_id = (r.kind == NodeKind::Span).then_some(r.span.span_id);
    let src = row_ref.span.src;
    let row = list_row(format!("otel-span-{n}"))
        .selected(chosen)
        .face()
        .px_2().gap_1p5() // style-ok: the lane is drawn to these insets, under the scale
        .on_press(move || {
            tab.span.set(Some(key));
            tab.fall_ref.focus();
            if span_id.is_some() {
                go_to_line(w, src);
            }
            let _ = trace_id;
        })
        .child(name_cell)
        .child(lane);
    row.label(said)
}

// ----- the span's details ---------------------------------------------------------------
