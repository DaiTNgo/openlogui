//! The head and the trace list.

/// The Spans and Errors columns: a count.
const COUNT_W: f32 = 40.0; // token-ok: four digits

use crate::kit::overlay::tip_wrapped;
use crate::kit::tokens::AppTheme;
use crate::otel::ListFilter;
use crate::otel::SortBy;
use crate::otel::traces::LIST_FULL;
use crate::otel::traces::Pane;
use crate::otel::traces::Tab;
use crate::otel::traces::Visible;
use crate::otel::traces::count_text;
use crate::otel::traces::day_time_text;
use crate::otel::traces::duration_text;
use crate::otel::traces::left_out_text;
use crate::otel::traces::of_many_days;
use crate::otel::traces::root_label;
use crate::otel::traces::time_text;
use log_core::telemetry::assemble::TraceSummary;
use log_core::telemetry::diag::Level;
use nsh_base::theme;
use crate::kit::*;
use crate::kit::Appearance;
use crate::ws::*;
use nsh_core::prelude::*;

pub(super) fn head(tab: Tab) -> View {
    let filter = field()
        .sized(FieldSize::Small)
        .placeholder("Filter — trace id, span name or service")
        .label("Filter the traces")
        .value(move || tab.filter.get().text)
        .on_change(move |s: &str| tab.filter.update(|f| f.text = s.to_string()))
        .test_id("otel-filter")
        .flex_1()
        .min_w(px(0.0))
        .max_w(px(360.0));  // token-ok: the widest the search field grows
    // Of the list as published: its filter may be a moment behind the box.
    let count = mono(move || {
        let text = tab.traces.with(|v| v.0.as_ref().map_or_else(|| count_text(0, 0, false), |s| count_text(s.len(), s.trace_count, !s.view.filter.is_empty())));
        SharedString::from(text)
    })
    .text_xs()
    .text_color(theme().muted_foreground)
    .test_id("otel-count");
    let errors_only = btn("Errors only", "otel-errors-only")
        .appearance(Appearance::Subtle)
        .size(BtnSize::Small)
        .checked(move || tab.filter.get().errors_only)
        .on_press(move || tab.filter.update(|f| f.errors_only = !f.errors_only));
    let clear = when(move || !tab.filter.with(ListFilter::is_empty), move || link_btn("Clear", "otel-filter-clear").on_press(move || tab.filter.set(ListFilter::default())));
    let diag = dynamic(move || {
        let _ = tab.seen.get();
        let Some(m) = tab.model.get() else { return view() };
        let snap = m.snapshot();
        let (e, wn) = (snap.diagnostic_count(Level::Error), snap.diagnostic_count(Level::Warning));
        if e + wn == 0 {
            return view();
        }
        let text = match (e, wn) {
            (0, wn) => plural(wn as usize, "warning"),
            (e, 0) => plural(e as usize, "error"),
            (e, wn) => format!("{} · {}", plural(e as usize, "error"), plural(wn as usize, "warning")),
        };
        let (fg, bg) = if e > 0 { (theme().destructive, theme().error_soft()) } else { (theme().warn_text(), theme().warn_soft()) };
        disclosure_trigger(pressable().rounded_md(), move || tab.diag_open.get())
            .label("Lines a rule took but could not read — click to list them")
            .test_id("otel-diag")
            .on_press(move || tab.diag_open.update(|v| *v = !*v))
            .child(chip(text, fg, bg))
    });
    let progress = mono(move || {
        let p = tab.seen.get().1;
        SharedString::from(match p.phase {
            crate::otel::Phase::Ready => String::new(),
            crate::otel::Phase::Building if p.lines_total == 0 => "reading…".to_string(),
            crate::otel::Phase::Building => format!("reading {}%", p.lines_read * 100 / p.lines_total.max(1)),
        })
    })
    .text_xs()
    .text_color(theme().faint())
    .test_id("otel-progress");
    // What was read and is in no list: quiet, and first to be cut in a narrow tab.
    let left_out = dynamic(move || {
        let text = tab.traces.with(|v| v.0.as_ref().map_or_else(String::new, |s| left_out_text(s.log_only_traces, s.untraced_logs)));
        if text.is_empty() {
            return view();
        }
        view().flex_row().min_w(px(0.0)).tooltip(tip_wrapped(text.clone())).test_id("otel-left-out").child(note_line(text, NoteTone::Hint).min_w(px(0.0)))
    });
    small_bar(false)
        .child(ui("Traces").font_weight(FontWeight::SEMIBOLD).text_color(theme().foreground))
        .child(filter)
        .child(errors_only)
        .child(clear)
        .child(count)
        .child(view().flex_1().min_w(px(0.0)).flex_col().child(left_out))
        .child(diag)
        .child(progress)
}

// ----- the trace list --------------------------------------------------------------------

pub(super) fn trace_list(w: Ws, tab: Tab) -> View {
    let titles = titles_row()
        .child(sort_title(tab.sort, "Root span · UTC", Some(SortBy::Start), None, "otel-sort-start"))
        .child(sort_title(tab.sort, "Duration", Some(SortBy::Duration), Some(64.0), "otel-sort-duration"))
        .child(when(move || full_list(tab), move || sort_title(tab.sort, "Spans", None, Some(40.0), "otel-col-spans")))
        .child(when(move || full_list(tab), move || sort_title(tab.sort, "Errors", Some(SortBy::Errors), Some(40.0), "otel-sort-errors")));
    // Worked out once for each list published, not for each row drawn.
    let dated = computed(move || tab.traces.with(|v| v.0.as_ref().is_some_and(|s| of_many_days(s.visible().map(|t| t.start_ns)))));
    let list = nsh_core::element::list(move || tab.traces.with(Visible::len), move |at| {
        let i = at.index();
        let t = computed(move || tab.traces.with(|v| v.get(i)));
        view().child(dynamic(move || match t.get() {
            Some(t) => untracked(|| trace_row(w, tab, i, t, dated)),
            None => view(),
        }))
    })
    .estimated_item_size(px(size::text_h(size::ROW_H * 2.0)))
    .empty(
        empty_state("No trace matches the filter.", NoteTone::Hint, "otel-no-match", vec![link_btn("Clear the filter", "otel-no-match-clear").on_press(move || tab.filter.set(ListFilter::default()))]),
    )
    .flex_1()
    .min_h(px(0.0));
    view()
        .w(move || Length::from(px(tab.fitted.get().list)))
        .flex_none()
        .h_full()
        .flex_col()
        .focusable(true)
        .element_ref(&tab.list_ref)
        .on_focus(move || tab.pane.set(Some(Pane::List)))
        .on_blur(move || tab.pane.update(|p| if *p == Some(Pane::List) { *p = None }))
        .test_id("otel-traces")
        .child(titles)
        .child(list)
}

pub(super) fn trace_row(w: Ws, tab: Tab, i: usize, t: TraceSummary, dated: Memo<bool>) -> View {
    let id = t.trace_id;
    let chosen = move || tab.trace.get() == Some(id);
    let errors = t.error_count;
    let span_count = t.span_count;
    let name = root_label(&t).to_string();
    let service = t.root_service.clone();
    let start_ns = t.start_ns;
    // The time first, so a narrow list cuts the service and the id before it.
    let second = move || {
        let time = if dated.get() { day_time_text(start_ns) } else { time_text(start_ns) };
        SharedString::from(format!("{time} · {service} · {}", &id.to_string()[..8]))
    };
    // `Small`: the insets of `titles_row`, whose columns these stand under.
    list_row(format!("otel-trace-{i}"))
        .size(RowSize::Small)
        .selected(chosen)
        .grows()
        .on_press(move || {
            tab.cursor.set(i);
            tab.trace.set(Some(id));
            tab.span.set(None);
            tab.list_ref.focus();
            let _ = w;
        })
        .label(format!("Trace {id}"))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_col()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(when(move || errors > 0, move || dot(theme().destructive, size::DOT).test_id("otel-trace-error")))
                        .child(ui(name.clone()).truncate().text_color(if t.has_root { theme().foreground } else { theme().muted_foreground })),
                )
                .child(mono(second).truncate().text_xs().text_color(theme().faint())),
        )
        .child(mono(duration_text(t.duration_ns())).w(px(64.0)).flex_none().text_xs())  // token-ok: the width of the Duration column
        .child(when(move || full_list(tab), move || mono(span_count.to_string()).w(px(COUNT_W)).flex_none().text_xs().text_color(theme().muted_foreground)))
        .child(when(move || full_list(tab), move || mono(errors.to_string()).w(px(COUNT_W)).flex_none().text_xs().text_color(if errors > 0 { theme().destructive } else { theme().faint() })))
}

/// Whether the trace list is wide enough for its Spans and Errors columns.
pub(super) fn full_list(tab: Tab) -> bool {
    tab.fitted.get().list >= LIST_FULL
}

// ----- the waterfall --------------------------------------------------------------------
