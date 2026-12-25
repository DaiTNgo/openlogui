//! Commands of the OpenTelemetry group for an agent: the trace list, one trace's spans, the
//! diagnostics, going to a record's line, and the Traces tab's filter and sort (ticket
//! mcp-parity/10). Reads give JSON from the Command; none is listed in the Command Palette
//! (`palette: false`, they mean nothing without `args`).
//!
//! The reads work on the Log Space of the Command's tab, an Agent Tab's too, from the
//! Telemetry Model's published snapshot: the list is filtered and sorted from its
//! `args` (`Model::list`), never through the tab's own filter. A trace's spans need its tree, which the
//! Assembler thread makes only for the trace chosen: the read chooses it, waits a moment
//! for the snapshot, and puts the tab's choice back.
//!
//! The filter box and the sort are the tab's (the window's), so `otel.filter`, `otel.sort`
//! and `otel.clear` run only on the tab shown.

use super::{ListFilter, ListView, Model, Phase, Snapshot, SortBy, model_for};
use crate::command::args::{Arg, ArgKind};
use crate::command::ctx::{Ctx, NO_LOG};
use crate::command::{Command, Scope};
use log_core::telemetry::assemble::{NodeKind, TraceSummary, TraceTree};
use log_core::telemetry::diag::Level;
use log_core::telemetry::{AttrValue, Attrs, SpanId, StatusCode, TraceId};
use serde_json::{Map, Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a read waits for the model to be read through, or for a trace's tree.
const WAIT: Duration = Duration::from_millis(1500);
/// How many traces `otel.traces` gives when `limit` is left out, and the most it gives.
const TRACES_DEFAULT: usize = 50;
const TRACES_MAX: usize = 1000;
/// The same for the rows of `otel.spans`.
const SPANS_DEFAULT: usize = 500;
const SPANS_MAX: usize = 5000;

const SORTS: &[&str] = &["start", "duration", "errors"];

const TRACES_ARGS: &[Arg] = &[
    Arg::optional("filter", ArgKind::Text, "Keeps the traces whose trace id starts with it, or that have a span whose name or service holds it (any case)."),
    Arg::optional("errors_only", ArgKind::Bool, "true: only the traces with an error span."),
    Arg::optional("sort", ArgKind::OneOf(SORTS), "start (default): oldest first; duration: slowest first; errors: most error spans first."),
    Arg::optional("limit", ArgKind::Int, "How many traces to give (default 50, at most 1000)."),
];

const SPANS_ARGS: &[Arg] = &[
    Arg::required("trace", ArgKind::Text, "A trace id from otel.traces (its first characters are enough when they name one trace)."),
    Arg::optional("span", ArgKind::Text, "A span id of the trace (its first characters are enough): gives that span only, whole (attributes, resource, events, links)."),
    Arg::optional("attributes", ArgKind::Bool, "true: every row comes with its attributes (reads each span's line again: slow on a big trace)."),
    Arg::optional("limit", ArgKind::Int, "How many rows to give (default 500, at most 5000)."),
];

const GO_TO_ARGS: &[Arg] = &[
    Arg::optional("trace", ArgKind::Text, "A trace id from otel.traces (its first characters are enough): goes to its first span's line."),
    Arg::optional("span", ArgKind::Text, "With `trace`: goes to that span's line."),
    Arg::optional("diagnostic", ArgKind::Int, "Instead of a trace: the place of a group in otel.diagnostics (from 0): goes to the first line it happened on."),
];

const FILTER_ARGS: &[Arg] = &[
    Arg::optional("text", ArgKind::Text, "The Traces tab's filter box (a trace id's start, or the name or service of any span); \"\" empties it."),
    Arg::optional("errors_only", ArgKind::Bool, "The tab's \"Errors only\" switch."),
];

const SORT_ARGS: &[Arg] = &[Arg::required("by", ArgKind::OneOf(SORTS), "start: oldest first; duration: slowest first; errors: most error spans first.")];

/// The Commands, for the Bottom View to put in the palette's registry.
pub fn commands() -> Vec<Command> {
    let c = |id: &'static str, title: &'static str, args: &'static [Arg], run: fn(&Ctx) -> Result<Value, String>| Command { log_only: true, palette: false, args, ..Command::view(id, "OpenTelemetry", title, run) };
    let on_tab = |c: Command| Command { scope: Scope::Window, ..c };
    vec![
        c("otel.traces", "List Traces", TRACES_ARGS, traces),
        c("otel.spans", "List Spans", SPANS_ARGS, spans),
        c("otel.diagnostics", "Read Diagnostics", &[], diagnostics),
        c("otel.go_to_line", "Go to Line", GO_TO_ARGS, go_to_line),
        on_tab(c("otel.filter", "Filter Traces", FILTER_ARGS, filter)),
        on_tab(c("otel.sort", "Sort Traces", SORT_ARGS, sort)),
        on_tab(c("otel.clear", "Clear Trace Filter", &[], clear)),
    ]
}

// ----- the model of the tab ----------------------------------------------------------

/// The Telemetry Model of the Log Space the tab of `cx` shows, with that Log Space.
fn model_of(cx: &Ctx) -> Result<(Arc<Model>, crate::spaces::SharedSpace), String> {
    let ss = cx.tab_view()?.file.get_untracked().ok_or_else(|| NO_LOG.to_string())?;
    if !super::has_telemetry(&ss.space) {
        return Err(super::traces::no_telemetry_text(None));
    }
    let live = crate::live::is_live(cx.w, ss.id);
    Ok((model_for(&ss.space, live), ss))
}

/// Waits (a moment) for the model to read what it has been given.
fn settle(m: &Model) {
    let start = Instant::now();
    while m.progress().phase == Phase::Building && start.elapsed() < WAIT {
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// How far the model is: an answer taken while it is `Building` is partial.
fn progress(m: &Model) -> Value {
    let p = m.progress();
    json!({ "ready": p.phase == Phase::Ready, "lines_read": p.lines_read, "lines_total": p.lines_total })
}

/// The tree of trace `id`: the one chosen is in the snapshot; for another the read chooses it,
/// waits for the snapshot, and chooses back what was asked before.
fn tree_of(m: &Model, id: TraceId) -> Result<Arc<TraceTree>, String> {
    if let Some(t) = m.tree(id) {
        return Ok(t);
    }
    let before = m.shared.wanted.lock().map(|w| w.1).unwrap_or(None);
    m.choose(Some(id));
    let start = Instant::now();
    let mut got = None;
    while start.elapsed() < WAIT {
        if let Some(t) = m.tree(id) {
            got = Some(t);
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    if before != Some(id) {
        m.choose(before);
    }
    got.ok_or_else(|| "the trace is still being assembled: ask again".to_string())
}

// ----- reading ids and values -------------------------------------------------------

/// The trace whose id starts with `text`: one only.
fn find_trace(snap: &Snapshot, text: &str) -> Result<TraceId, String> {
    let q = text.trim().to_lowercase();
    if q.is_empty() {
        return Err("`trace` is empty".into());
    }
    let hits: Vec<TraceId> = snap.all().map(|t| t.trace_id).filter(|id| id.to_string().starts_with(&q)).collect();
    match hits.as_slice() {
        [one] => Ok(*one),
        [] => Err(format!("no trace starts with {q} (otel.traces lists them)")),
        many => Err(format!("{} traces start with {q}: give more of its id", many.len())),
    }
}

/// The row of `tree` for the span whose id starts with `text`: one only.
fn find_span(tree: &TraceTree, text: &str) -> Result<usize, String> {
    let q = text.trim().to_lowercase();
    if q.is_empty() {
        return Err("`span` is empty".into());
    }
    let hits: Vec<usize> = tree.rows.iter().enumerate().filter(|(_, r)| r.kind == NodeKind::Span && r.span.span_id.to_string().starts_with(&q)).map(|(i, _)| i).collect();
    match hits.as_slice() {
        [one] => Ok(*one),
        [] => Err(format!("this trace has no span starting with {q}")),
        many => Err(format!("{} spans start with {q}: give more of its id", many.len())),
    }
}

fn ms(ns: u64) -> f64 {
    (ns as f64 / 1e6 * 1000.0).round() / 1000.0
}

/// A time of the telemetry (nanoseconds since 1970) as text, in UTC.
fn stamp(ns: u64) -> String {
    chrono::DateTime::from_timestamp_nanos(ns as i64).to_rfc3339_opts(chrono::SecondsFormat::Micros, true)
}

fn status_word(s: StatusCode) -> &'static str {
    match s {
        StatusCode::Unset => "unset",
        StatusCode::Ok => "ok",
        StatusCode::Error => "error",
    }
}

fn attr_json(v: &AttrValue) -> Value {
    match v {
        AttrValue::Str(s) => json!(s),
        AttrValue::Int(i) => json!(i),
        AttrValue::Double(d) => serde_json::Number::from_f64(*d).map_or(Value::Null, Value::Number),
        AttrValue::Bool(b) => json!(b),
        AttrValue::Array(a) => Value::Array(a.iter().map(attr_json).collect()),
    }
}

fn attrs_json(a: &Attrs) -> Value {
    Value::Object(a.iter().map(|(k, v)| (k.clone(), attr_json(v))).collect::<Map<_, _>>())
}

fn trace_json(t: &TraceSummary) -> Value {
    json!({
        "trace_id": t.trace_id.to_string(),
        "root_span": &*t.root_name,
        "service": &*t.root_service,
        "has_root": t.has_root,
        "start": stamp(t.start_ns),
        "start_ns": t.start_ns,
        "duration_ms": ms(t.duration_ns()),
        "spans": t.span_count,
        "errors": t.error_count,
    })
}

fn sort_of(word: &str) -> SortBy {
    match word {
        "duration" => SortBy::Duration,
        "errors" => SortBy::Errors,
        _ => SortBy::Start,
    }
}

// ----- reads ---------------------------------------------------------------------------

/// `otel.traces`: the trace list, filtered and sorted by its own `args`.
fn traces(cx: &Ctx) -> Result<Value, String> {
    let (m, _) = model_of(cx)?;
    settle(&m);
    let filter = ListFilter { text: cx.text("filter").unwrap_or("").to_string(), errors_only: cx.flag("errors_only").unwrap_or(false) };
    let sort = sort_of(cx.text("sort").unwrap_or("start"));
    let limit = cx.arg("limit").and_then(Value::as_u64).map_or(TRACES_DEFAULT, |n| (n as usize).clamp(1, TRACES_MAX));
    let (snap, kept) = m.list(ListView { sort, filter }, WAIT).ok_or("the traces are still being assembled: ask again")?;
    Ok(json!({
        "total": kept.len(),
        "traces": kept.iter().take(limit).map(trace_json).collect::<Vec<_>>(),
        "all_traces": snap.trace_count,
        "spans": snap.span_count,
        "traces_with_only_logs": snap.log_only_traces,
        "logs_without_trace_id": snap.untraced_logs,
        "model": progress(&m),
    }))
}

/// `otel.spans`: the rows of one trace's tree, or one span whole.
fn spans(cx: &Ctx) -> Result<Value, String> {
    let (m, _) = model_of(cx)?;
    settle(&m);
    let snap = m.snapshot();
    let id = find_trace(&snap, cx.text("trace").ok_or("missing `trace`")?)?;
    let tree = tree_of(&m, id)?;
    let one = cx.text("span").map(|s| find_span(&tree, s)).transpose()?;
    let with_attrs = one.is_some() || cx.flag("attributes").unwrap_or(false);
    let limit = cx.arg("limit").and_then(Value::as_u64).map_or(SPANS_DEFAULT, |n| (n as usize).clamp(1, SPANS_MAX));
    let row_json = |i: usize| -> Value {
        let r = &tree.rows[i];
        let kind = match r.kind {
            NodeKind::Span => "span",
            NodeKind::VirtualRoot => "missing_root",
            NodeKind::OrphanGroup => "orphans",
            NodeKind::LogGroup => "logs_without_span",
        };
        let mut o = json!({
            "span_id": r.span.span_id.to_string(),
            "parent": r.span.parent.map(|p: SpanId| p.to_string()),
            "name": &*r.span.name,
            "service": &*r.span.service,
            "row_kind": kind,
            "span_kind": r.span.kind.name(),
            "status": status_word(r.span.status),
            "depth": r.depth,
            "offset_ms": ms(r.start_ns.saturating_sub(tree.start_ns)),
            "duration_ms": ms(r.end_ns.saturating_sub(r.start_ns)),
            "open": r.open,
            "clock_skew": r.clock_skew,
            "logs": r.logs.len(),
        });
        if r.kind == NodeKind::Span && r.span.start_ns.is_some() {
            o["start"] = json!(stamp(r.start_ns));
        }
        if with_attrs && r.kind == NodeKind::Span {
            if let Some(full) = m.full_span(id, &r.span) {
                o["attributes"] = attrs_json(&full.attrs);
                if one.is_some() {
                    o["resource"] = attrs_json(&full.resource);
                    o["scope"] = json!(full.scope);
                    o["scope_version"] = json!(full.scope_version);
                    o["scope_attributes"] = attrs_json(&full.scope_attrs);
                    o["dropped_attributes"] = json!(full.dropped_attrs);
                    o["dropped_events"] = json!(full.dropped_events);
                    o["dropped_links"] = json!(full.dropped_links);
                    o["status_message"] = json!(full.status_message);
                    o["events"] = Value::Array(full.events.iter().map(|e| json!({ "name": e.name, "time": stamp(e.time_ns), "attributes": attrs_json(&e.attrs), "dropped_attributes": e.dropped_attrs })).collect());
                    o["links"] = Value::Array(full.links.iter().map(|l| json!({ "trace_id": l.trace_id.to_string(), "span_id": l.span_id.to_string(), "attributes": attrs_json(&l.attrs), "dropped_attributes": l.dropped_attrs })).collect());
                }
            }
        }
        o
    };
    let rows: Vec<Value> = match one {
        Some(i) => vec![row_json(i)],
        None => (0..tree.rows.len()).take(limit).map(row_json).collect(),
    };
    Ok(json!({
        "trace_id": id.to_string(),
        "start": stamp(tree.start_ns),
        "duration_ms": ms(tree.end_ns.saturating_sub(tree.start_ns)),
        "total_rows": tree.rows.len(),
        "rows": rows,
        "trace_logs": tree.logs.len(),
        "traces_with_only_logs": snap.log_only_traces,
        "logs_without_trace_id": snap.untraced_logs,
        "model": progress(&m),
    }))
}

/// `otel.diagnostics`: what the reader took but could not read, grouped, with the Reader Plugin of the file.
fn diagnostics(cx: &Ctx) -> Result<Value, String> {
    let (m, ss) = model_of(cx)?;
    settle(&m);
    let snap = m.snapshot();
    let groups: Vec<Value> = snap
        .diagnostics
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let plugin = crate::otel::reader::file_plugin(&ss.space, g.first.file as usize).map(|n| crate::formats::plugins_page::plugin_label(&n));
            let (line, record) = place_said(&ss.space, g.first);
            json!({
                "index": i,
                "level": if g.level == Level::Error { "error" } else { "warning" },
                "field": g.field,
                "reason": g.reason.to_string(),
                "lines": g.count,
                "first_file": g.first.file,
                "first_line": line,
                "first_record": record,
                "plugin": plugin,
                "text": super::traces::diag_text(plugin.as_deref(), g),
            })
        })
        .collect();
    Ok(json!({
        "errors": snap.diagnostic_count(Level::Error),
        "warnings": snap.diagnostic_count(Level::Warning),
        "groups": groups,
        "model": progress(&m),
    }))
}

// ----- going to a line -----------------------------------------------------------------

/// The number of the line `at` is (1-based, as read_rows gives it), and which record of it, `{n, of}`
/// (null: the whole line).
fn place_said(space: &crate::spaces::timeline::Space, at: log_core::telemetry::Src) -> (u64, Value) {
    let row = space.row_of(at.file as usize, at.line as usize);
    let line = row.and_then(|n| space.line_in_file(n)).map_or(at.line + 1, |n| n as u64);
    (line, row.and_then(|n| space.record_number(n)).map_or(Value::Null, |(n, of)| json!({ "n": n, "of": of })))
}

/// `otel.go_to_line`: the Main View of the tab goes to a trace's, a span's or a diagnostic's line.
fn go_to_line(cx: &Ctx) -> Result<Value, String> {
    let (m, ss) = model_of(cx)?;
    settle(&m);
    let snap = m.snapshot();
    let (at, what) = if let Some(n) = cx.arg("diagnostic").and_then(Value::as_u64) {
        let g = snap.diagnostics.get(n as usize).ok_or_else(|| format!("there is no diagnostic {n}: otel.diagnostics lists {}", snap.diagnostics.len()))?;
        (g.first, format!("the first line of {}", g))
    } else {
        let id = find_trace(&snap, cx.text("trace").ok_or("give `trace` (or `diagnostic`)")?)?;
        let tree = tree_of(&m, id)?;
        let i = match cx.text("span") {
            Some(s) => find_span(&tree, s)?,
            None => tree.rows.iter().position(|r| r.kind == NodeKind::Span).ok_or("this trace has no span with a line")?,
        };
        let r = &tree.rows[i];
        (r.span.src, format!("span {} of trace {id}", r.span.span_id))
    };
    let row = super::traces::jump_to(cx, at)?;
    let (line, record) = place_said(&ss.space, at);
    Ok(json!({ "row": row, "went_to": what, "file": at.file, "line": line, "record": record }))
}

// ----- the tab's filter and sort -------------------------------------------------------

/// Shows the group, or says why it cannot.
fn show_tab(cx: &Ctx) -> Result<crate::ws::Ws, String> {
    let w = cx.window()?;
    if !w.bottom.otel_here().get_untracked() {
        return Err(super::traces::no_telemetry_text(None));
    }
    w.bottom.ask_open_otel();
    Ok(w)
}

/// `otel.filter`: the Traces tab's filter box and "Errors only".
fn filter(cx: &Ctx) -> Result<Value, String> {
    let (text, errors) = (cx.text("text"), cx.flag("errors_only"));
    if text.is_none() && errors.is_none() {
        return Err("give `text` or `errors_only`".into());
    }
    let w = show_tab(cx)?;
    w.bottom.otel_list().0.update(|f| {
        if let Some(t) = text {
            f.text = t.to_string();
        }
        if let Some(e) = errors {
            f.errors_only = e;
        }
    });
    let f = w.bottom.otel_list().0.get_untracked();
    Ok(json!({ "text": f.text, "errors_only": f.errors_only }))
}

/// `otel.sort`: how the Traces tab orders its list.
fn sort(cx: &Ctx) -> Result<Value, String> {
    let by = cx.text("by").ok_or("missing `by`")?;
    let w = show_tab(cx)?;
    w.bottom.otel_list().1.set(sort_of(by));
    Ok(json!({ "by": by }))
}

/// `otel.clear`: the Traces tab's filter box and "Errors only" emptied.
fn clear(cx: &Ctx) -> Result<Value, String> {
    let w = show_tab(cx)?;
    w.bottom.otel_list().0.set(ListFilter::default());
    Ok(json!({ "text": "", "errors_only": false }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_milliseconds_to_the_microsecond() {
        assert_eq!(ms(1_234_567), 1.235);
        assert_eq!(ms(0), 0.0);
    }

    #[test]
    fn a_sort_word_is_read_and_start_is_the_default() {
        assert_eq!(sort_of("duration"), SortBy::Duration);
        assert_eq!(sort_of("errors"), SortBy::Errors);
        assert_eq!(sort_of("start"), SortBy::Start);
    }

    #[test]
    fn attributes_keep_their_types() {
        let a: Attrs = vec![("n".into(), AttrValue::Int(3)), ("ok".into(), AttrValue::Bool(true)), ("l".into(), AttrValue::Array(vec![AttrValue::Str("x".into())]))];
        assert_eq!(attrs_json(&a), json!({ "n": 3, "ok": true, "l": ["x"] }));
    }

    #[test]
    fn the_commands_are_for_agents_and_every_one_names_its_args() {
        let all = commands();
        assert!(all.iter().all(|c| !c.palette && c.id.starts_with("otel.")));
        assert!(all.iter().filter(|c| c.scope == Scope::Window).all(|c| ["otel.filter", "otel.sort", "otel.clear"].contains(&&*c.id)));
    }
}
