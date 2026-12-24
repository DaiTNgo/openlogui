//! The chosen span's details, the diagnostics, and the empty states.

use crate::kit::overlay::tip_wrapped;
use crate::kit::tokens::AppTheme;
use crate::otel::traces::CHOOSE_READER;
use crate::otel::traces::TELEMETRY_READER;
use crate::otel::traces::Tab;
use crate::otel::traces::date_time_text;
use crate::otel::traces::diag_text;
use crate::otel::traces::duration_text;
use crate::otel::traces::empty_text;
use crate::otel::traces::fold_key;
use crate::otel::traces::go_to_line;
use crate::otel::traces::link::show_span;
use crate::otel::traces::log_says;
use crate::otel::traces::no_telemetry_text;
use crate::otel::traces::node_hint;
use crate::otel::traces::share_of_trace;
use log_core::telemetry::AttrValue;
use log_core::telemetry::Attrs;
use log_core::telemetry::SpanId;
use log_core::telemetry::SpanRec;
use log_core::telemetry::Src;
use log_core::telemetry::StatusCode;
use log_core::telemetry::TraceId;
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
use std::collections::HashSet;

/// The attribute of an `exception` event whose value is a whole stack trace.
const STACKTRACE: &str = "exception.stacktrace";

/// One line of the details: a heading, a key and its value, an attribute of the
/// event or link above it, a link, a log record, or a note.
#[derive(Clone, PartialEq)]
pub(super) enum Line {
    Head(String),
    Kv(String, String),
    Sub(String, String),
    /// The `at`th link of the span; `read`: its trace is in the Log Space.
    Link { at: usize, trace: TraceId, span: SpanId, read: bool },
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

/// The attributes of an event or a link, under its line.
fn sub_lines(out: &mut Vec<Line>, attrs: &Attrs) {
    out.extend(attrs.iter().map(|(k, v): &(String, AttrValue)| Line::Sub(k.clone(), v.to_string())));
}

/// Which of the traces `full` links to the Log Space has: one walk over the
/// traces, made when the details' lines are, not when a row is drawn.
fn linked_traces_read(tab: Tab, full: &SpanRec) -> HashSet<TraceId> {
    let Some(m) = tab.model.get_untracked() else { return HashSet::new() };
    let wanted: HashSet<TraceId> = full.links.iter().map(|l| l.trace_id).collect();
    let snap = m.snapshot();
    let read = snap.all().map(|t| t.trace_id).filter(|id| wanted.contains(id)).collect();
    read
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
    out.push(Line::Kv("start".into(), date_time_text(r.start_ns)));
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
                sub_lines(&mut out, &e.attrs);
            }
        }
        if !f.links.is_empty() {
            out.push(Line::Head(format!("Links ({})", f.links.len())));
            let read = linked_traces_read(tab, f);
            for (at, l) in f.links.iter().enumerate() {
                out.push(Line::Link { at, trace: l.trace_id, span: l.span_id, read: read.contains(&l.trace_id) });
                sub_lines(&mut out, &l.attrs);
            }
        }
    } else if r.kind == NodeKind::Span {
        out.push(Line::Note("Its attributes could not be read again from its line.".into()));
    }
    if !r.logs.is_empty() {
        out.push(Line::Head(format!("Logs ({})", r.logs.len())));
        let m = tab.model.get_untracked();
        for l in &r.logs {
            let body = m.as_ref().and_then(|m| m.full_log_of(l)).map_or_else(|| "a log record".to_string(), |l| log_says(&l));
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
        Some((_, src, true)) => link_btn("Open its line", "otel-open-line").on_press(move || go_to_line(w, src)),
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
                .child(ibtn(Lucide::X, "Close", "otel-detail-close").on_press(move || tab.span.set(None))),
        )
        .child(list)
}

pub(super) fn detail_line(w: Ws, tab: Tab, i: usize, l: Line) -> View {
    match l {
        Line::Head(t) => view().pt_2().px_2().child(cap(t)),
        Line::Note(t) => view().px_2().child(note(t, NoteTone::Hint)),
        Line::Kv(k, v) => kv_row(w, i, list_row(format!("otel-kv-{i}")), k, v),
        // A stack trace takes the whole width, under its key.
        Line::Sub(k, v) if k == STACKTRACE => stack_row(w, k, v),
        Line::Sub(k, v) => kv_row(w, i, list_row(format!("otel-kv-{i}")).indent(sp::XL), k, v),
        Line::Link { at, trace, span, read } => link_row(w, tab, at, trace, span, read),
        Line::Log(t, src) => list_row(format!("otel-detail-log-{i}"))
            .grows()
            .on_press(move || go_to_line(w, src))
            .label("Open its line in the view above")
            .child(mono(t).flex_1().min_w(px(0.0)).truncate().text_xs()),
    }
}

fn copy_value(w: Ws, v: String) {
    let _ = set_clipboard_text(v);
    w.say("Copied".to_string());
}

/// A key and its value; a press copies the value. A key the column cuts is whole in its tooltip.
fn kv_row(w: Ws, i: usize, row: ListRow, k: String, v: String) -> View {
    let copy = v.clone();
    row.grows()
        .on_press(move || copy_value(w, copy.clone()))
        .label("Click to copy the value")
        .child(
            view()
                .w(px(110.0))  // token-ok: the width of the attribute key column
                .flex_none()
                .flex_row()
                .tooltip(tip_wrapped(k.clone()))
                .test_id(&format!("otel-key-{i}"))
                .child(mono(k).flex_1().min_w(px(0.0)).truncate().text_xs().text_color(theme().muted_foreground)),
        )
        .child(mono(v).flex_1().min_w(px(0.0)).whitespace_normal().text_xs())
}

/// `exception.stacktrace`: each of its lines on a line of its own, none cut; a press copies all of it.
fn stack_row(w: Ws, k: String, v: String) -> View {
    let copy = v.clone();
    let mut text = view()
        .flex_1()
        .min_w(px(0.0))
        .flex_col()
        .test_id("otel-stacktrace")
        .child(mono(k).text_xs().text_color(theme().muted_foreground));
    for line in v.lines() {
        // A blank line keeps its height.
        let line = if line.is_empty() { " " } else { line };
        text = text.child(mono(line.to_string()).whitespace_normal().text_xs());
    }
    list_row("otel-stack")
        .indent(sp::XL)
        .grows()
        .on_press(move || copy_value(w, copy.clone()))
        .label("Click to copy the value")
        .child(text)
}

/// A link of the span. A press opens the linked span; for a trace not read it copies the ids.
fn link_row(w: Ws, tab: Tab, at: usize, trace: TraceId, span: SpanId, read: bool) -> View {
    let mut ids = view()
        .flex_1()
        .min_w(px(0.0))
        .flex_col()
        .child(mono(format!("trace {trace}")).whitespace_normal().text_xs())
        .child(mono(format!("span {span}")).whitespace_normal().text_xs());
    if !read {
        ids = ids.child(note("Trace not read: a press copies its ids", NoteTone::Hint));
    }
    list_row(format!("otel-link-{at}"))
        .grows()
        .on_press(move || {
            if read {
                show_span(tab, trace, Some(span));
            } else {
                let _ = set_clipboard_text(format!("trace id {trace}\nspan id {span}"));
                w.say("Trace not read: ids copied".to_string());
            }
        })
        .label(if read { "Open the linked span" } else { "Click to copy the ids" })
        .child(ids)
}

// ----- diagnostics, the empty state, keys --------------------------------------------

pub(super) fn diagnostics_list(w: Ws, tab: Tab) -> View {
    let groups: Vec<DiagGroup> = tab.model.get_untracked().map(|m| m.snapshot().diagnostics.to_vec()).unwrap_or_default();
    let mut v = view().flex_1().min_h(px(0.0)).flex_col().p_2().gap_1().test_id("otel-diag-list");
    v = v.child(view().flex_row().items_center().child(cap("Lines the reader took but could not read")).child(spacer()).child(link_btn("Back to the traces", "otel-diag-back").on_press(move || tab.diag_open.set(false))));
    // The plugin of each file, named with its version (task 11.3).
    let plugins: Vec<Option<String>> = w.file.with_untracked(|f| f.as_ref().map(|f| (0..f.space.files.len()).map(|i| crate::otel::file_plugin(&f.space, i).map(|n| crate::formats::plugins_page::plugin_label(&n))).collect()).unwrap_or_default());
    for (i, g) in groups.into_iter().enumerate() {
        let shown = diag_text(plugins.get(g.first.file as usize).and_then(Option::as_deref), &g);
        let at = g.first;
        let color = if g.level == Level::Error { theme().destructive } else { theme().warn_text() };
        v = v.child(
            list_row(format!("otel-diag-{i}"))
                .grows()
                .on_press(move || go_to_line(w, at))
                .label("Open the first line it happened on")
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

pub(super) fn empty_view(w: Ws, tab: Tab) -> View {
    let snap = tab.model.get_untracked().map(|m| m.snapshot());
    let errors = snap.as_ref().map_or(0, |s| s.diagnostic_count(Level::Error));
    // The most common error (spec `otel-viewer`, "Trạng thái trống").
    let top = snap.as_ref().and_then(|s| s.diagnostics.iter().filter(|g| g.level == Level::Error).max_by_key(|g| g.count).map(|g| g.to_string()));
    let missing = missing_plugin(w);
    let logs = snap.as_ref().map_or(0, |s| s.log_count);
    let text = empty_text(missing.as_deref(), errors, top.as_deref(), logs);
    let buttons = match missing {
        // Not installed: Settings › Plugins in place of the Telemetry Reader.
        Some(_) => vec![btn("Open Settings › Plugins", "otel-open-plugins").primary(true).on_press(move || crate::formats::plugins_page::open(w))],
        None => {
            let mut buttons = vec![btn(TELEMETRY_READER, "otel-telemetry-reader").primary(true).on_press(move || edit_reader(w))];
            if errors > 0 {
                buttons.push(btn("See the errors", "otel-empty-diag").on_press(move || tab.diag_open.set(true)));
            }
            buttons
        }
    };
    empty_state(text, NoteTone::Muted, "otel-empty-text", buttons).test_id("otel-empty")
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
