//! The waterfall of the chosen trace.

use crate::kit::tokens::AppTheme;
use crate::otel::traces::ByPtr;
use crate::otel::traces::INDENT;
use crate::otel::traces::Pane;
use crate::otel::traces::Tab;
use crate::otel::traces::bar;
use crate::otel::traces::duration_text;
use crate::otel::traces::fold_key;
use crate::otel::traces::go_to_line;
use crate::otel::traces::log_dots;
use crate::otel::traces::node_hint;
use crate::otel::traces::scale_steps;
use crate::otel::traces::service_color;
use log_core::telemetry::StatusCode;
use log_core::telemetry::assemble::NodeKind;
use log_core::telemetry::assemble::TraceTree;
use log_core::telemetry::assemble::TreeRow;
use nsh_base::theme;
use nsh_icon_lucide::Lucide;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;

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
    .estimated_item_size(px(size::ROW_H))
    .empty(view().p_2p5().child(ui("Choose a trace on the left to see its spans.").text_color(theme().faint()).test_id("otel-no-trace")))
    .flex_1()
    .min_h(px(0.0));
    let scale = dynamic(move || {
        let Some(t) = tab.tree.get() else { return view() };
        let total = t.end_ns.saturating_sub(t.start_ns);
        // As many labels as the lane holds; each from its tick, the last ending at the lane's end.
        let f = tab.fitted.get();
        let n = scale_steps(f.fall - 2.0 * sp::MD - f.name - sp::SM);
        let mut v = view().flex_1().min_w(px(0.0)).h(px(size::ROW_H - 2.0 * sp::SM)).relative().overflow_hidden().test_id("otel-scale");
        for q in 0..=n {
            let label = view().absolute().top(px(0.0)).child(mono(duration_text(total * q / n)).text_xs().text_color(theme().faint()));
            v = v.child(if q == n { label.right(px(0.0)) } else { label.left(relative(q as f32 / n as f32)) });
        }
        view().flex_row().items_center().w_full().child(view().w(move || Length::from(px(tab.fitted.get().name))).flex_none().child(mono(format!("{} · {}", plural(t.rows.len(), "span"), &t.trace_id.to_string()[..8])).text_xs().text_color(theme().muted_foreground))).child(v)
    });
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
        .child(view().h(px(size::ROW_H)).flex_none().flex_row().items_center().px_2().border_b(px(1.0)).border_color(theme().line_soft()).child(scale))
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
    let name = r.span.name.to_string();
    let hint = node_hint(r.kind);
    let has_children = r.has_children;
    let row_ref = r.clone();
    let tree = t.clone();
    let toggle = move || {
        let r = &tree.rows[n];
        tab.folds.update(|f| f.toggle(r));
    };
    let chevron = if has_children {
        box_btn(size::ICON_LG, size::ICON_LG).rounded_sm()
            .flex_none()
            .label(if folded { "Open" } else { "Fold" })
            .test_id(&format!("otel-fold-{n}"))
            .on_press(toggle)
            .child(icon(if folded { Lucide::ChevronRight } else { Lucide::ChevronDown }, size::ICON_XS).text_color(theme().muted_foreground))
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
        .top(px(6.0))  // token-ok: the inset of the span bar
        .bottom(px(6.0))  // token-ok: the inset of the span bar
        .left(relative(b.left))
        .w(relative(b.width))
        .rounded_xs()
        .test_id(&format!("otel-bar-{n}"));
    bar_v = if r.open || r.kind != NodeKind::Span {
        // Open (no end yet), or a made-up row: a dashed outline.
        bar_v.border_1().border_dashed().border_color(color).bg(colors::tint(color, 0.15))
    } else {
        bar_v.bg(color)
    };
    let mut lane = view().flex_1().min_w(px(0.0)).h_full().relative().child(bar_v);
    for (j, (x, l)) in log_dots(t, r).into_iter().zip(r.logs.iter()).enumerate() {
        let src = l.src;
        let sev = l.severity;
        let model = tab.model;
        lane = lane.child(
            view()
                .absolute()
                .top(px(4.0))  // token-ok: the offset of the marker
                .left(relative(x))
                .w(px(3.0))  // token-ok: the width of the marker
                .h(px(size::ROW_H - 8.0))
                .bg(if sev.0 >= log_core::telemetry::Severity::ERROR.0 { theme().destructive } else { theme().fg_2() })
                .cursor_pointer()
                .label(move || SharedString::from(model.get().and_then(|m| m.full_log(src)).map_or_else(|| "A log record".to_string(), |l| l.body)))
                .test_id(&format!("otel-log-{n}-{j}"))
                .on_press(move || go_to_line(w, tab, src)),
        );
    }
    let trace_id = t.trace_id;
    let span_id = (r.kind == NodeKind::Span).then_some(r.span.span_id);
    let src = row_ref.span.src;
    let mut row = list_row_on(chosen)
        .px_2()
        .gap_1p5()
        .test_id(&format!("otel-span-{n}"))
        .on_press(move || {
            tab.span.set(Some(key));
            tab.fall_ref.focus();
            if span_id.is_some() {
                go_to_line(w, tab, src);
            }
            let _ = trace_id;
        })
        .child(name_cell)
        .child(lane);
    if let Some(h) = hint {
        row = row.label(h);
    }
    row
}

// ----- the span's details ---------------------------------------------------------------
