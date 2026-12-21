//! The chosen span's details, the diagnostics, and the empty states.

use crate::kit::tokens::AppTheme;
use crate::otel::traces::CHOOSE_READER;
use crate::otel::traces::TELEMETRY_READER;
use crate::otel::traces::Tab;
use crate::otel::traces::diag_text;
use crate::otel::traces::duration_text;
use crate::otel::traces::empty_text;
use crate::otel::traces::fold_key;
use crate::otel::traces::go_to_line;
use crate::otel::traces::no_telemetry_text;
use crate::otel::traces::node_hint;
use crate::otel::traces::share_of_trace;
use crate::otel::traces::time_text;
use log_core::telemetry::AttrValue;
use log_core::telemetry::Attrs;
use log_core::telemetry::SpanRec;
use log_core::telemetry::Src;
use log_core::telemetry::StatusCode;
use log_core::telemetry::assemble::NodeKind;
use log_core::telemetry::assemble::TraceTree;
use log_core::telemetry::assemble::TreeRow;
use log_core::telemetry::diag::DiagGroup;
use log_core::telemetry::diag::Level;
use nsh_base::theme;
use nsh_icon_lucide::Lucide;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;

/// One line of the details: a heading, a key and its value, a log record, or a button.
#[derive(Clone, PartialEq)]
pub(super) enum Line {
    Head(String),
    Kv(String, String),
    Log(String, Src),
    Note(String),
}

pub(super) fn attrs_lines(out: &mut Vec<Line>, title: &str, attrs: &Attrs) {
    if attrs.is_empty() {
        return;
    }
    out.push(Line::Head(title.to_string()));
    out.extend(attrs.iter().map(|(k, v): &(String, AttrValue)| Line::Kv(k.clone(), v.to_string())));
}

/// What the details say of the span chosen: its own fields first, then
/// what is read again from its line (attributes, events), then its logs.
pub(super) fn detail_lines(tab: Tab, t: &TraceTree, r: &TreeRow, full: Option<&SpanRec>) -> Vec<Line> {
    let mut out = vec![Line::Head(r.span.name.to_string())];
    if let Some(h) = node_hint(r.kind) {
        out.push(Line::Note(h.to_string()));
    }
    out.push(Line::Kv("kind".into(), r.span.kind.name().to_string()));
    let status = match r.span.status {
        StatusCode::Unset => "UNSET",
        StatusCode::Ok => "OK",
        StatusCode::Error => "ERROR",
    };
    let msg = full.map(|f| f.status_message.clone()).filter(|m| !m.is_empty());
    out.push(Line::Kv("status".into(), msg.map_or_else(|| status.to_string(), |m| format!("{status} · {m}"))));
    out.push(Line::Kv("start".into(), time_text(r.start_ns)));
    let dur = duration_text(r.end_ns.saturating_sub(r.start_ns));
    out.push(Line::Kv("duration".into(), if r.open { format!("{dur} so far (no end yet)") } else { format!("{dur} · {}% of the trace", share_of_trace(t, r)) }));
    out.push(Line::Kv("service".into(), r.span.service.to_string()));
    out.push(Line::Kv("trace id".into(), t.trace_id.to_string()));
    if r.kind == NodeKind::Span {
        out.push(Line::Kv("span id".into(), r.span.span_id.to_string()));
    }
    if let Some(p) = r.span.parent {
        out.push(Line::Kv("parent".into(), p.to_string()));
    }
    if let Some(f) = full {
        if !f.scope.is_empty() {
            out.push(Line::Kv("scope".into(), f.scope.clone()));
        }
        attrs_lines(&mut out, "Attributes", &f.attrs);
        attrs_lines(&mut out, "Resource", &f.resource);
        if !f.events.is_empty() {
            out.push(Line::Head("Events".into()));
            for e in &f.events {
                out.push(Line::Kv(format!("+{}", duration_text(e.time_ns.saturating_sub(r.start_ns))), e.name.clone()));
            }
        }
    } else if r.kind == NodeKind::Span {
        out.push(Line::Note("Its attributes could not be read again from its line.".into()));
    }
    if !r.logs.is_empty() {
        out.push(Line::Head(format!("Logs ({})", r.logs.len())));
        let m = tab.model.get_untracked();
        for l in &r.logs {
            let body = m.as_ref().and_then(|m| m.full_log(l.src)).map_or_else(|| "a log record".to_string(), |l| l.body);
            out.push(Line::Log(format!("+{}  {body}", duration_text(l.time_ns.saturating_sub(r.start_ns))), l.src));
        }
    }
    out
}

pub(super) fn detail(w: Ws, tab: Tab) -> View {
    let lines = computed(move || {
        let key = tab.span.get()?;
        let _ = tab.seen.get().0;
        let t = tab.tree.get()?;
        let r = t.rows.iter().find(|r| fold_key(r) == key)?.clone();
        untracked(|| {
            let full = (r.kind == NodeKind::Span).then(|| tab.model.get().and_then(|m| m.full_span(t.trace_id, &r.span))).flatten();
            Some((detail_lines(tab, &t, &r, full.as_deref()), r.span.src, r.kind == NodeKind::Span))
        })
    });
    let list = nsh_core::element::list(move || lines.with(|l| l.as_ref().map_or(0, |l| l.0.len())), move |at| {
        let i = at.index();
        let line = computed(move || lines.with(|l| l.as_ref().and_then(|l| l.0.get(i).cloned())));
        view().child(dynamic(move || match line.get() {
            Some(l) => untracked(|| detail_line(w, tab, i, l)),
            None => view(),
        }))
    })
    .estimated_item_size(px(size::ROW_H))
    .content_padding_bottom(px(sp::LG))
    .flex_1()
    .min_h(px(0.0));
    let open_line = dynamic(move || match lines.get() {
        Some((_, src, true)) => text_btn("Open its line", "otel-open-line", move || go_to_line(w, tab, src)),
        _ => view(),
    });
    view()
        .w(move || Length::from(px(tab.fitted.get().detail)))
        .flex_none()
        .h_full()
        .flex_col()
        .border_l(px(1.0))
        .border_color(theme().border)
        .test_id("otel-detail")
        .child(
            view()
                .h(px(size::ROW_H))
                .flex_none()
                .flex_row()
                .items_center()
                .px_2()
                .child(ui("Span").font_weight(FontWeight::SEMIBOLD))
                .child(spacer())
                .child(open_line)
                .child(box_btn(size::BTN_SM, size::BTN_SM).rounded_md().label("Close").test_id("otel-detail-close").on_press(move || tab.span.set(None)).child(icon(Lucide::X, size::ICON_SM).text_color(theme().muted_foreground))),
        )
        .child(list)
}

pub(super) fn detail_line(w: Ws, tab: Tab, i: usize, l: Line) -> View {
    match l {
        Line::Head(t) => view().pt_2().px_2().child(section_cap(t)),
        Line::Note(t) => view().px_2().child(ui(t).whitespace_normal().text_xs().text_color(theme().faint())),
        Line::Kv(k, v) => {
            let copy = v.clone();
            row_btn()
                .px_2()
                .gap_1p5()
                .min_h(px(size::ROW_H))
                .label("Click to copy the value")
                .test_id(&format!("otel-kv-{i}"))
                .on_press(move || {
                    let _ = set_clipboard_text(copy.clone());
                    w.say("Copied".to_string());
                })
                .child(mono(k).w(px(110.0)).flex_none().truncate().text_xs().text_color(theme().muted_foreground))  // token-ok: the width of the attribute key column
                .child(mono(v).flex_1().min_w(px(0.0)).whitespace_normal().text_xs())
        }
        Line::Log(t, src) => row_btn()
            .px_2()
            .gap_1p5()
            .min_h(px(size::ROW_H))
            .label("Open its line in the view above")
            .test_id(&format!("otel-detail-log-{i}"))
            .on_press(move || go_to_line(w, tab, src))
            .child(mono(t).flex_1().min_w(px(0.0)).truncate().text_xs()),
    }
}

// ----- diagnostics, the empty state, keys --------------------------------------------

pub(super) fn diagnostics_list(w: Ws, tab: Tab) -> View {
    let groups: Vec<DiagGroup> = tab.model.get_untracked().map(|m| m.snapshot().diagnostics.to_vec()).unwrap_or_default();
    let mut v = view().flex_1().min_h(px(0.0)).flex_col().p_2().gap_1().test_id("otel-diag-list");
    v = v.child(view().flex_row().items_center().child(section_cap("Lines the reader took but could not read")).child(spacer()).child(text_btn("Back to the traces", "otel-diag-back", move || tab.diag_open.set(false))));
    // The plugin of each file, named with its version (task 11.3).
    let plugins: Vec<Option<String>> = w.file.with_untracked(|f| f.as_ref().map(|f| (0..f.space.files.len()).map(|i| crate::otel::file_plugin(&f.space, i).map(|n| crate::formats::plugins_page::plugin_label(&n))).collect()).unwrap_or_default());
    for (i, g) in groups.into_iter().enumerate() {
        let shown = diag_text(plugins.get(g.first.file as usize).and_then(Option::as_deref), &g);
        let at = g.first;
        let color = if g.level == Level::Error { theme().destructive } else { theme().warn_text() };
        v = v.child(
            row_btn()
                .min_h(px(size::ROW_H))
                .gap_1p5()
                .label("Open the first line it happened on")
                .test_id(&format!("otel-diag-{i}"))
                .on_press(move || go_to_line(w, tab, at))
                .child(dot(color, size::DOT))
                .child(mono(shown).flex_1().min_w(px(0.0)).truncate().text_xs())
                .child(mono(plural(g.count as usize, "line")).text_xs().text_color(theme().muted_foreground)),
        );
    }
    v
}

/// The Reader Plugin a file of the shown Log Space names that is not installed.
pub(super) fn missing_plugin(w: Ws) -> Option<String> {
    w.file.with_untracked(|f| {
        let sp = &f.as_ref()?.space;
        (0..sp.files.len()).filter_map(|i| crate::otel::file_plugin(sp, i)).find(|n| !crate::formats::plugins_page::is_installed(n))
    })
}

pub(super) fn empty_state(w: Ws, tab: Tab) -> View {
    let snap = tab.model.get_untracked().map(|m| m.snapshot());
    let errors = snap.as_ref().map_or(0, |s| s.diagnostic_count(Level::Error));
    // The most common error (spec `otel-viewer`, "Trạng thái trống").
    let top = snap.as_ref().and_then(|s| s.diagnostics.iter().filter(|g| g.level == Level::Error).max_by_key(|g| g.count).map(|g| g.to_string()));
    let missing = missing_plugin(w);
    let text = empty_text(missing.as_deref(), errors, top.as_deref());
    let buttons = match missing {
        // Not installed: Settings › Plugins in place of the Telemetry Reader.
        Some(_) => view().flex_row().gap_1p5().child(action_btn("Open Settings › Plugins", "otel-open-plugins", true, move || crate::formats::plugins_page::open(w))),
        None => view()
            .flex_row()
            .gap_1p5()
            .child(action_btn(TELEMETRY_READER, "otel-telemetry-reader", true, move || edit_reader(w)))
            .child(when(move || errors > 0, move || action_btn("See the errors", "otel-empty-diag", false, move || tab.diag_open.set(true)))),
    };
    view().flex_1().p_3().gap_2().test_id("otel-empty").child(ui(text).whitespace_normal().text_color(theme().muted_foreground).test_id("otel-empty-text")).child(buttons)
}

/// The Log Format reading the shown Log Space, as "Telemetry Reader…" opens it.
pub(super) fn reading_format(w: Ws) -> Option<String> {
    w.file.with_untracked(|f| f.as_ref().and_then(|f| crate::otel::mapping_format(&f.space)))
}

/// "Telemetry Reader…" (and "Choose a Reader Plugin…"): the Log Format editor of the
/// format that reads the Log Space, at its Telemetry section.
pub fn edit_reader(w: Ws) {
    match reading_format(w) {
        Some(name) => crate::formats::plugins_page::edit_reader(w, &name),
        None => w.say("No Log Format reads this Log Space: choose one for its files first".to_string()),
    }
}

/// "OpenTelemetry: Show Traces" on a Log Space with no telemetry: says why, with
/// "Choose a Reader Plugin…" when a Log Format reads it.
pub fn say_no_telemetry(w: Ws) {
    match reading_format(w) {
        Some(name) => w.say_with(no_telemetry_text(Some(&name)), ToastAction::Call { label: CHOOSE_READER, arg: name, run: |w, format| crate::formats::plugins_page::edit_reader(w, format) }),
        None => w.say(no_telemetry_text(None)),
    }
}
