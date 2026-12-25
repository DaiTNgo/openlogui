//! The chosen span's details, the diagnostics, and the empty states.

use crate::kit::overlay::tip_wrapped;
use crate::kit::tokens::AppTheme;
use crate::kit::tokens::Palette;
use crate::otel::Model;
use crate::otel::traces::ByPtr;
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
use log_core::model::LogLevel;
use log_core::telemetry::AttrValue;
use log_core::telemetry::Attrs;
use log_core::telemetry::LogRec;
use log_core::telemetry::Severity;
use log_core::telemetry::SpanId;
use log_core::telemetry::SpanRec;
use log_core::telemetry::Src;
use log_core::telemetry::StatusCode;
use log_core::telemetry::TraceId;
use log_core::telemetry::assemble::LogRef;
use log_core::telemetry::assemble::NodeKind;
use log_core::telemetry::assemble::TraceTree;
use log_core::telemetry::assemble::TreeRow;
use log_core::telemetry::attr;
use log_core::telemetry::diag::DiagGroup;
use log_core::telemetry::diag::Level;
use nsh_base::theme;
use nsh_icon_lucide::Lucide;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Weak;

/// The attribute of an `exception` event whose value is a whole stack trace.
const STACKTRACE: &str = "exception.stacktrace";

/// Which log record a row stands for: the line it starts at, and which of that line's it is.
type LogKey = (Src, u16);

/// The logs read again for the rows drawn and opened, so a redraw reads none twice. Of one model: cleared with another.
#[derive(Clone, Default)]
struct LogsRead(Rc<RefCell<(Weak<Model>, HashMap<LogKey, Rc<LogRec>>)>>);

impl LogsRead {
    fn get(&self, tab: Tab, log: &LogRef) -> Option<Rc<LogRec>> {
        let model: ByPtr<Model> = tab.model.get_untracked()?;
        let mut kept = self.0.borrow_mut();
        if kept.0.as_ptr() != std::sync::Arc::as_ptr(&model.0) {
            *kept = (std::sync::Arc::downgrade(&model.0), HashMap::new());
        }
        let key = (log.src, log.nth);
        if let Some(l) = kept.1.get(&key) {
            return Some(l.clone());
        }
        let l = Rc::new(model.full_log_of(log)?);
        kept.1.insert(key, l.clone());
        Some(l)
    }
}

/// One line of the details: a heading, a key and its value, an attribute of the
/// event, link or log above it, a link, a log record, a log's body, or a note.
#[derive(Clone, PartialEq)]
pub(super) enum Line {
    Head(String),
    Kv(String, String),
    Sub(String, String),
    /// The `at`th link of the span; `read`: its trace is in the Log Space.
    Link { at: usize, trace: TraceId, span: SpanId, read: bool },
    /// A log record, `since` nanoseconds after the row's start. It is read when the row is drawn.
    Log { log: LogRef, since: u64 },
    /// The whole body of the opened log above.
    Body(String),
    /// A heading and a note under an event, link or log.
    SubHead(String),
    SubNote(String),
    Note(String),
}

pub(super) fn attrs_lines(out: &mut Vec<Line>, title: &str, attrs: &Attrs) {
    if attrs.is_empty() {
        return;
    }
    out.push(Line::Head(title.to_string()));
    out.extend(attrs.iter().map(|(k, v): &(String, AttrValue)| Line::Kv(k.clone(), v.to_string())));
}

/// What the SDK dropped, when it dropped any: without it the data looks whole.
fn dropped_text(n: u32, what: &str) -> Option<String> {
    (n > 0).then(|| format!("{} dropped by the SDK", plural(n, what)))
}

/// The scope's name and version, as far as they are given.
fn scope_text(name: &str, version: &str) -> Option<String> {
    let parts: Vec<&str> = [name, version].into_iter().filter(|p| !p.is_empty()).collect();
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// What an opened log shows under its row; `span`: the span it is listed under, if that was read.
fn log_lines(out: &mut Vec<Line>, log: &LogRec, span: Option<&SpanRec>) {
    if !log.body.trim().is_empty() {
        out.push(Line::Body(log.body.clone()));
        if !log.event_name.is_empty() {
            out.push(Line::Sub("event name".into(), log.event_name.clone()));
        }
    }
    if !log.attrs.is_empty() {
        out.push(Line::SubHead("Attributes".into()));
        sub_lines(out, &log.attrs);
    }
    out.extend(dropped_text(log.dropped_attrs, "attribute").map(Line::SubNote));
    out.extend(scope_text(&log.scope, &log.scope_version).map(|s| Line::Sub("scope".into(), s)));
    // Only what the span's own resource does not already say.
    let own: Attrs = log.resource.iter().filter(|(k, v)| span.and_then(|s| attr(&s.resource, k)) != Some(v)).cloned().collect();
    if !own.is_empty() {
        out.push(Line::SubHead("Resource".into()));
        sub_lines(out, &own);
    }
    if let Some(seen) = log.observed_ns.filter(|t| *t != log.time_ns) {
        out.push(Line::Sub("observed time".into(), date_time_text(seen)));
    }
    if !log.scope_attrs.is_empty() {
        out.push(Line::SubHead("Scope attributes".into()));
        sub_lines(out, &log.scope_attrs);
    }
}

/// The attributes of an event, a link or a log, under its line.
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
/// what is read again from its line (attributes, events), then its logs. Only the
/// logs `opened` are read here; the others are when their rows are drawn.
fn detail_lines(tab: Tab, t: &TraceTree, r: &TreeRow, full: Option<&SpanRec>, opened: &[LogKey], logs: &LogsRead) -> Vec<Line> {
    let mut out = vec![Line::Head(r.span.name.to_string())];
    if let Some(h) = node_hint(r.kind) {
        out.push(Line::Note(h.to_string()));
    }
    // The group of logs is no span: it has no kind, status, duration or service.
    let of_logs = r.kind == NodeKind::LogGroup;
    if !of_logs {
        out.push(Line::Kv("kind".into(), r.span.kind.name().to_string()));
        let status = match r.span.status {
            StatusCode::Unset => "UNSET",
            StatusCode::Ok => "OK",
            StatusCode::Error => "ERROR",
        };
        let msg = full.map(|f| f.status_message.clone()).filter(|m| !m.is_empty());
        out.push(Line::Kv("status".into(), msg.map_or_else(|| status.to_string(), |m| format!("{status} · {m}"))));
    }
    out.push(Line::Kv("start".into(), date_time_text(r.start_ns)));
    if !of_logs {
        let dur = duration_text(r.end_ns.saturating_sub(r.start_ns));
        out.push(Line::Kv("duration".into(), if r.open { format!("{dur} so far (no end yet)") } else { format!("{dur} · {}% of the trace", share_of_trace(t, r)) }));
        out.push(Line::Kv("service".into(), r.span.service.to_string()));
    }
    out.push(Line::Kv("trace id".into(), t.trace_id.to_string()));
    if r.kind == NodeKind::Span {
        out.push(Line::Kv("span id".into(), r.span.span_id.to_string()));
    }
    if let Some(p) = r.span.parent {
        out.push(Line::Kv("parent".into(), p.to_string()));
    }
    if let Some(f) = full {
        out.extend(scope_text(&f.scope, &f.scope_version).map(|s| Line::Kv("scope".into(), s)));
        attrs_lines(&mut out, "Attributes", &f.attrs);
        out.extend(dropped_text(f.dropped_attrs, "attribute").map(Line::Note));
        attrs_lines(&mut out, "Resource", &f.resource);
        if !f.events.is_empty() {
            out.push(Line::Head("Events".into()));
            for e in &f.events {
                out.push(Line::Kv(format!("+{}", duration_text(e.time_ns.saturating_sub(r.start_ns))), e.name.clone()));
                sub_lines(&mut out, &e.attrs);
                out.extend(dropped_text(e.dropped_attrs, "attribute").map(Line::SubNote));
            }
        }
        out.extend(dropped_text(f.dropped_events, "event").map(Line::Note));
        if !f.links.is_empty() {
            out.push(Line::Head(format!("Links ({})", f.links.len())));
            let read = linked_traces_read(tab, f);
            for (at, l) in f.links.iter().enumerate() {
                out.push(Line::Link { at, trace: l.trace_id, span: l.span_id, read: read.contains(&l.trace_id) });
                sub_lines(&mut out, &l.attrs);
                out.extend(dropped_text(l.dropped_attrs, "attribute").map(Line::SubNote));
            }
        }
        out.extend(dropped_text(f.dropped_links, "link").map(Line::Note));
        attrs_lines(&mut out, "Scope attributes", &f.scope_attrs);
    } else if r.kind == NodeKind::Span {
        out.push(Line::Note("Its attributes could not be read again from its line.".into()));
    }
    if !r.logs.is_empty() {
        out.push(Line::Head(format!("Logs ({})", r.logs.len())));
        for l in &r.logs {
            out.push(Line::Log { log: *l, since: l.time_ns.saturating_sub(r.start_ns) });
            if opened.contains(&(l.src, l.nth)) {
                match logs.get(tab, l) {
                    Some(read) => log_lines(&mut out, &read, full),
                    None => out.push(Line::SubNote("It could not be read again from its line.".into())),
                }
            }
        }
    }
    out
}

pub(super) fn detail(w: Ws, tab: Tab) -> View {
    let opened = signal(Vec::<LogKey>::new());
    let logs = LogsRead::default();
    let for_lines = logs.clone();
    let lines = computed(move || {
        let open = opened.get();
        let key = tab.span.get()?;
        let _ = tab.seen.get().0;
        let t = tab.tree.get()?;
        let r = t.rows.iter().find(|r| fold_key(r) == key)?.clone();
        untracked(|| {
            let full = (r.kind == NodeKind::Span).then(|| tab.model.get().and_then(|m| m.full_span(t.trace_id, &r.span))).flatten();
            Some((detail_lines(tab, &t, &r, full.as_deref(), &open, &for_lines), r.span.src, r.kind == NodeKind::Span))
        })
    });
    let list = nsh_core::element::list(move || lines.with(|l| l.as_ref().map_or(0, |l| l.0.len())), move |at| {
        let i = at.index();
        let line = computed(move || lines.with(|l| l.as_ref().and_then(|l| l.0.get(i).cloned())));
        let logs = logs.clone();
        view().child(dynamic(move || match line.get() {
            Some(l) => untracked(|| detail_line(w, tab, &logs, opened, i, l)),
            None => view(),
        }))
    })
    .estimated_item_size(px(size::text_h(size::ROW_H)))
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
                .h(px(size::text_h(size::ROW_H)))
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

fn detail_line(w: Ws, tab: Tab, logs: &LogsRead, opened: Signal<Vec<LogKey>>, i: usize, l: Line) -> View {
    match l {
        Line::Head(t) => view().pt_2().px_2().child(cap(t)),
        Line::Note(t) => view().px_2().child(note(t, NoteTone::Hint)),
        Line::SubHead(t) => view().pt_1().pl(px(sp::XL)).child(cap(t)),
        Line::SubNote(t) => view().pl(px(sp::XL)).pr_2().child(note(t, NoteTone::Hint)),
        Line::Body(t) => block_row(w, "otel-body", "otel-log-body", "body".to_string(), t),
        Line::Kv(k, v) => kv_row(w, i, list_row(format!("otel-kv-{i}")), k, v),
        // A stack trace takes the whole width, under its key.
        Line::Sub(k, v) if k == STACKTRACE => stack_row(w, k, v),
        Line::Sub(k, v) => kv_row(w, i, list_row(format!("otel-kv-{i}")).indent(sp::XL), k, v),
        Line::Link { at, trace, span, read } => link_row(w, tab, at, trace, span, read),
        Line::Log { log, since } => log_row(w, tab, logs, opened, i, log, since),
    }
}

/// The level a log's severity number stands for; without a number, the level its text names.
fn level_of(severity: Severity, text: &str) -> LogLevel {
    match severity.0 {
        0 => LogLevel::from_token(text),
        1..=4 => LogLevel::Verbose,
        5..=8 => LogLevel::Debug,
        9..=12 => LogLevel::Info,
        13..=16 => LogLevel::Warn,
        17..=20 => LogLevel::Error,
        _ => LogLevel::Fatal,
    }
}

/// `severity_text` when given, else the name of the number's range; empty with neither.
fn severity_name(severity: Severity, text: &str) -> String {
    let range = match severity.0 {
        0 => "",
        1..=4 => "TRACE",
        5..=8 => "DEBUG",
        9..=12 => "INFO",
        13..=16 => "WARN",
        17..=20 => "ERROR",
        _ => "FATAL",
    };
    (if text.is_empty() { range } else { text }).to_string()
}

/// A log record: the chevron opens it in place, the row goes to its line.
fn log_row(w: Ws, tab: Tab, logs: &LogsRead, opened: Signal<Vec<LogKey>>, i: usize, log: LogRef, since: u64) -> View {
    let key = (log.src, log.nth);
    let read = logs.get(tab, &log);
    let text = read.as_ref().map_or_else(|| "a log record".to_string(), |l| log_says(l));
    let written = read.as_ref().map_or("", |l| l.severity_text.as_str());
    let severity = severity_name(log.severity, written);
    let color = rgb(level_color(&Palette::now(), level_of(log.severity, written)));
    let mut row = list_row(format!("otel-detail-log-{i}"))
        .grows()
        .on_press(move || go_to_line(w, log.src))
        .label("Open its line in the view above")
        .child(mono(format!("+{}", duration_text(since))).flex_none().text_xs().text_color(theme().muted_foreground));
    if !severity.is_empty() {
        row = row.child(mono(severity).flex_none().text_xs().text_color(color));
    }
    let row = row.child(mono(text).flex_1().min_w(px(0.0)).truncate().text_xs());
    let chevron = chevron_btn(move || opened.with(|o| o.contains(&key)), "Show the whole log", format!("otel-log-open-{i}")).on_press(move || {
        let mut open = opened.get_untracked();
        match open.iter().position(|k| *k == key) {
            Some(at) => {
                open.remove(at);
            }
            None => open.push(key),
        }
        opened.set(open);
    });
    view()
        .flex_row()
        .child(view().h(px(size::text_h(size::ROW_H))).flex_none().flex_row().items_center().pl_2().child(chevron))
        .child(view().flex_1().min_w(px(0.0)).child(row))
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

/// `exception.stacktrace`.
fn stack_row(w: Ws, k: String, v: String) -> View {
    block_row(w, "otel-stack", "otel-stacktrace", k, v)
}

/// A long value under its key: each of its lines on a line of its own, none cut; a press copies all of it.
fn block_row(w: Ws, id: &str, test_id: &str, k: String, v: String) -> View {
    let copy = v.clone();
    let mut text = view()
        .flex_1()
        .min_w(px(0.0))
        .flex_col()
        .test_id(test_id)
        .child(mono(k).text_xs().text_color(theme().muted_foreground));
    for line in v.lines() {
        // A blank line keeps its height.
        let line = if line.is_empty() { " " } else { line };
        text = text.child(mono(line.to_string()).whitespace_normal().text_xs());
    }
    list_row(id)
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

/// Why "OpenTelemetry: Show Traces" has nothing to show in a Log Space with no telemetry, with the next step: the
/// Reader Plugin of the Log Format that reads it (`choose_format` when none does).
pub fn no_telemetry(w: Ws, choose_format: fn(Ws)) -> crate::command::Refusal {
    let format = reading_format(w);
    let next: Option<(&'static str, fn(Ws))> = match (&format, w.file.with_untracked(|f| f.is_some())) {
        (Some(_), _) => Some((CHOOSE_READER, edit_reader)),
        (None, true) => Some(("Choose log format…", choose_format)),
        (None, false) => None,
    };
    crate::command::Refusal { why: no_telemetry_text(format.as_deref()), next }
}

/// "OpenTelemetry: Show Traces" on a Log Space with no telemetry: says why, with
/// "Choose a Reader Plugin…" when a Log Format reads it.
pub fn say_no_telemetry(w: Ws) {
    match reading_format(w) {
        Some(name) => w.say_with(no_telemetry_text(Some(&name)), ToastAction::Call { label: CHOOSE_READER, arg: name, run: |w, format| crate::formats::plugins_page::edit_reader(w, format) }),
        None => w.say(no_telemetry_text(None)),
    }
}
