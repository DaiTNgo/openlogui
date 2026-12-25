//! The Telemetry Model of a Log Space (change `otel-viewer-tab`, tasks
//! 5.1–5.4), at the level of `Space` (no window): whether a Log Space has
//! telemetry, the model built in the background from OTLP lines (found by
//! the first line, or named by the Log Format), going from a line to its
//! span, and a span read whole again. (Reader Plugins: `otel_plugin.rs`.)
//!
//! Change `reader-plugins`, task 6.5: the model's Assembler thread publishes
//! a snapshot the tab reads; it is right after many batches, a sort asked
//! for gives a new one, and a Live Log Space adds spans to the chosen trace
//! without losing it.

use log_core::log_format::{FormatChoice, LogFormat};
use log_core::parsed_file::ParsedFile;
use log_core::telemetry::assemble::NodeKind;
use log_core::telemetry::{ReaderRef, Src, TraceId};
use log_nsh::otel::{self, ListFilter, ListView, Model, Phase, Snapshot, SortBy};
use log_nsh::spaces::{Reading, Space, SpaceFile};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

const OTLP: &str = r#"{"resourceSpans":[{"resource":{"attributes":[{"key":"service.name","value":{"stringValue":"checkout"}}]},"scopeSpans":[{"scope":{"name":"http"},"spans":[{"traceId":"5b8efff798038103d269b633813fc60c","spanId":"eee19b7ec3c1b174","parentSpanId":"","name":"POST /orders","kind":2,"startTimeUnixNano":"1765900000000000000","endTimeUnixNano":"1765900000412000000","attributes":[{"key":"http.response.status_code","value":{"intValue":"500"}}],"status":{"code":2,"message":"payment timeout"}},{"traceId":"5b8efff798038103d269b633813fc60c","spanId":"aaa19b7ec3c1b174","parentSpanId":"eee19b7ec3c1b174","name":"charge","kind":3,"startTimeUnixNano":"1765900000100000000","endTimeUnixNano":"1765900000400000000"}]}]}]}
{"resourceLogs":[{"resource":{"attributes":[{"key":"service.name","value":{"stringValue":"checkout"}}]},"scopeLogs":[{"logRecords":[{"timeUnixNano":"1765900000200000000","severityNumber":17,"body":{"stringValue":"payment slow"},"traceId":"5b8efff798038103d269b633813fc60c","spanId":"aaa19b7ec3c1b174"}]}]}]}
"#;

const TRACE: &str = "5b8efff798038103d269b633813fc60c";

const PLAIN: &str = "\
2026-12-08 10:00:01.000 INFO 42 checkout.Api order placed
2026-12-08 10:00:05.000 ERROR 42 checkout.Api order failed
";

/// A team's own file: a line of its own first, then OTLP lines. Its first
/// line is not OTLP, so only a Log Format that names the OTLP reader reads it.
fn own_text() -> String {
    format!("exported by orders-svc 1.4\n{OTLP}")
}

fn trace_id() -> TraceId {
    let bytes: Vec<u8> = (0..16).map(|i| u8::from_str_radix(&TRACE[i * 2..i * 2 + 2], 16).unwrap()).collect();
    TraceId::from_slice(&bytes).unwrap()
}

fn own_format() -> LogFormat {
    LogFormat {
        id: "fmt-own".into(),
        name: "own".into(),
        template: "%{GREEDY:message}".into(),
        globs: vec!["own*.log".into()],
        reader: Some(ReaderRef::Otlp),
        mapping_gone: false,
    }
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("log_nsh_otel_model_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A Log Space of one file of `text`, read with Auto-detect.
fn held(name: &str, text: &str) -> Arc<Space> {
    let f = SpaceFile::read(name.into(), name.into(), ParsedFile::from_text(text));
    Arc::new(Space::of_read(name.into(), vec![f], Reading::default(), 4, 2))
}

/// A Log Space of `own.log`, read with the team's Log Format.
fn own_space(tag: &str) -> Arc<Space> {
    let path = scratch(tag).join("own.log");
    std::fs::write(&path, own_text()).unwrap();
    let lib = vec![own_format()];
    let mut chosen = BTreeMap::new();
    chosen.insert(0, FormatChoice::Format("fmt-own".into()));
    Arc::new(Space::open_in_with(&lib, "own".into(), &[path], &[], Some(FormatChoice::Format("fmt-own".into())), &chosen, 4, 2).unwrap())
}

fn ready(model: &Model) {
    let t = Instant::now();
    while model.progress().phase != Phase::Ready {
        assert!(t.elapsed() < Duration::from_secs(20), "the model is still being built: {:?}", model.progress());
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The first snapshot `ok` holds for (the Assembler thread answers asks on its own time).
fn snapshot_when(model: &Model, what: &str, ok: impl Fn(&Snapshot) -> bool) -> Arc<Snapshot> {
    let t = Instant::now();
    loop {
        let s = model.snapshot();
        if ok(&s) {
            return s;
        }
        assert!(t.elapsed() < Duration::from_secs(20), "no snapshot with {what}: version {}, {} traces", s.version, s.trace_count);
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// An OTLP line of one span: ids are numbers, written as hex.
fn span_line(trace: u32, span: u32, parent: Option<u32>, name: &str, start_ms: u64, end_ms: u64, error: bool) -> String {
    let parent = parent.map_or(String::new(), |p| format!("{:016x}", p + 1));
    let status = if error { r#","status":{"code":2}"# } else { "" };
    format!(
        r#"{{"resourceSpans":[{{"resource":{{"attributes":[{{"key":"service.name","value":{{"stringValue":"svc"}}}}]}},"scopeSpans":[{{"spans":[{{"traceId":"{:032x}","spanId":"{:016x}","parentSpanId":"{parent}","name":"{name}","kind":2,"startTimeUnixNano":"{}","endTimeUnixNano":"{}"{status}}}]}}]}}]}}"#,
        trace + 1,
        span + 1,
        1_765_900_000_000_000_000u64 + start_ms * 1_000_000,
        1_765_900_000_000_000_000u64 + end_ms * 1_000_000,
    )
}

fn trace_no(n: u32) -> TraceId {
    let mut b = [0u8; 16];
    b[12..].copy_from_slice(&(n + 1).to_be_bytes());
    TraceId(b)
}

#[test]
fn a_log_space_has_telemetry_by_its_first_line_or_its_log_format() {
    let _serial = crate::serial();
    assert!(otel::has_telemetry(&held("spans.jsonl", OTLP)), "the first line is OTLP");
    assert!(!otel::has_telemetry(&held("app.log", PLAIN)), "plain lines, no reader");
    assert!(!otel::has_telemetry(&held("empty.log", "")), "no line yet");
    assert!(!otel::has_telemetry(&held("blank.log", "\n\n")), "no non-blank line yet");
    assert!(otel::has_telemetry(&held("lead.jsonl", &format!("\n  \n{OTLP}"))), "blank lines before the first one");
    assert!(!otel::has_telemetry(&held("own.log", &own_text())), "the first line is not OTLP");
    assert!(otel::has_telemetry(&own_space("has")), "its Log Format names the OTLP reader");
}

#[test]
fn otlp_lines_are_built_into_the_model_in_the_background() {
    let _serial = crate::serial();
    let space = held("spans.jsonl", OTLP);
    let model = Model::start(space.clone(), false);
    ready(&model);
    let p = model.progress();
    assert_eq!((p.lines_read, p.lines_total), (2, 2));
    assert_eq!(space.len(), 3, "each span of line 1 is a row, the log line one");
    let sums = model.summaries();
    assert_eq!(sums.len(), 1, "{sums:?}");
    assert_eq!(sums[0].trace_id, trace_id());
    assert_eq!(sums[0].span_count, 2);
    assert_eq!(&*sums[0].root_name, "POST /orders");
    assert_eq!(sums[0].error_count, 1);
    assert_eq!(model.span_count(), 2);
    assert!(model.diagnostics().is_empty(), "{:?}", model.diagnostics());

    // From a line of the Main View to its trace and span.
    let key = model.lookup(Src { file: 0, line: 2 }).expect("the log line");
    assert_eq!(key.trace_id, trace_id());
    assert_eq!(otel::src_of(&space, 2), Some(Src { file: 0, line: 2 }));
    assert_eq!(otel::row_of(&space, Src { file: 0, line: 0 }), Some(0));

    model.choose(Some(trace_id()));
    let tree = snapshot_when(&model, "the chosen trace's tree", |s| s.tree.is_some()).tree_of(trace_id()).unwrap();
    assert_eq!(tree.rows.len(), 2);
    assert_eq!(tree.rows.iter().map(|r| r.logs.len()).sum::<usize>(), 1, "the log is on its span");
}

#[test]
fn a_chosen_span_is_read_whole_again_and_kept_for_its_trace() {
    let _serial = crate::serial();
    let model = Model::start(held("spans.jsonl", OTLP), false);
    ready(&model);
    model.choose(Some(trace_id()));
    let tree = snapshot_when(&model, "the chosen trace's tree", |s| s.tree.is_some()).tree_of(trace_id()).unwrap();
    let root = tree.rows.iter().find(|r| &*r.span.name == "POST /orders").unwrap();
    let whole = model.full_span(trace_id(), &root.span).expect("read again from its line");
    assert_eq!(whole.status_message, "payment timeout");
    assert!(whole.attrs.iter().any(|(k, _)| k == "http.response.status_code"), "{:?}", whole.attrs);
    let again = model.full_span(trace_id(), &root.span).unwrap();
    assert!(Arc::ptr_eq(&whole, &again), "kept, not read again");
    let log = model.full_log(Src { file: 0, line: 2 }).expect("the log line read whole");
    assert_eq!(log.body, "payment slow");
}

#[test]
fn each_log_of_a_batched_line_is_read_with_its_own_body() {
    let _serial = crate::serial();
    let log = |body: &str| format!(r#"{{"timeUnixNano":"1765900000200000000","body":{{"stringValue":"{body}"}},"traceId":"{TRACE}","spanId":"aaa19b7ec3c1b174"}}"#);
    let spans = OTLP.lines().next().unwrap();
    let text = format!(r#"{spans}
{{"resourceLogs":[{{"scopeLogs":[{{"logRecords":[{},{}]}}]}}]}}
"#, log("payment slow"), log("payment retried"));
    let model = Model::start(held("batched.jsonl", &text), false);
    ready(&model);
    model.choose(Some(trace_id()));
    let tree = snapshot_when(&model, "the chosen trace's tree", |s| s.tree.is_some()).tree_of(trace_id()).unwrap();
    let logs: Vec<_> = tree.rows.iter().flat_map(|r| r.logs.iter()).collect();
    let bodies: Vec<String> = logs.iter().map(|l| model.full_log_of(l).expect("read again").body).collect();
    assert_eq!(bodies, ["payment slow", "payment retried"]);
}

#[test]
fn each_span_of_a_line_is_found_at_its_own_row() {
    let _serial = crate::serial();
    let model = Model::start(held("spans.jsonl", OTLP), false);
    ready(&model);
    let s = model.snapshot();
    let (first, second) = (Src { file: 0, line: 0 }, Src { file: 0, line: 1 });
    assert_eq!((s.lookup_all(first).len(), s.lookup_all(second).len()), (1, 1));
    let (root, charge) = (s.lookup(first).unwrap(), s.lookup(second).unwrap());
    assert_ne!(root.span_id, charge.span_id);
    // The span chosen before stays only when the row holds it.
    assert_eq!(s.lookup_keeping(second, Some(root)), Some(charge));
    assert_eq!(s.lookup_keeping(second, Some(charge)), Some(charge));
    assert_eq!(s.lookup_keeping(second, None), Some(charge));
}

#[test]
fn a_log_format_naming_otlp_reads_a_file_whose_first_line_is_not() {
    let _serial = crate::serial();
    let space = own_space("otlp");
    let model = Model::start(space, false);
    ready(&model);
    let sums = model.summaries();
    assert_eq!(sums.len(), 1, "{sums:?} {:?}", model.diagnostics());
    assert_eq!(sums[0].span_count, 2);
    // The OTLP lines are lines 1 and 2: the log line finds its trace.
    let key = model.lookup(Src { file: 0, line: 2 }).expect("the log line");
    assert_eq!(key.trace_id, trace_id());
    let log = model.full_log(Src { file: 0, line: 2 }).unwrap();
    assert_eq!(log.body, "payment slow");
    let p = model.progress();
    assert_eq!((p.lines_read, p.lines_total), (3, 3));
}

#[test]
fn a_build_of_another_lineage_is_not_followed() {
    let _serial = crate::serial();
    let model = Model::start(held("spans.jsonl", OTLP), false);
    assert!(!model.follow(held("spans.jsonl", OTLP)), "read again from scratch: a new model");
    ready(&model);
}

#[test]
fn the_snapshot_is_right_after_many_batches() {
    let _serial = crate::serial();
    // 3 000 lines: three OTLP batches; 300 traces of 10 spans, every third with an error.
    let mut text = String::new();
    for t in 0..300u32 {
        for k in 0..10u32 {
            let id = t * 10 + k;
            let parent = (k > 0).then_some(t * 10);
            let start = (t as u64) * 7 % 1000 * 10 + k as u64;
            text.push_str(&span_line(t, id, parent, &format!("op {t}"), start, start + 5 + (t as u64 % 13), k == 3 && t % 3 == 0));
            text.push('\n');
        }
    }
    let model = Model::start(held("many.jsonl", &text), false);
    ready(&model);
    let s = model.snapshot();
    assert_eq!((s.trace_count, s.span_count, s.len()), (300, 3000, 300));
    assert!(s.diagnostics.is_empty(), "{:?}", s.diagnostics);
    // The list as the tab asks by default: oldest first.
    let starts: Vec<u64> = s.visible().map(|t| t.start_ns).collect();
    assert!(starts.windows(2).all(|w| w[0] <= w[1]), "sorted by start");
    let errors = s.visible().filter(|t| t.error_count > 0).count();
    assert_eq!(errors, 100);
    assert!(s.visible().all(|t| t.span_count == 10 && &*t.root_name == format!("op {}", u32::from_be_bytes(t.trace_id.0[12..].try_into().unwrap()) - 1)));
    // Every line goes back to its span.
    let key = s.lookup(Src { file: 0, line: 2_345 }).expect("a span's line");
    assert_eq!(key.trace_id, trace_no(234));
}

#[test]
fn asking_for_another_sort_or_filter_gives_a_new_snapshot() {
    let _serial = crate::serial();
    let text: String = [
        span_line(0, 0, None, "quick", 0, 10, false),
        span_line(1, 1, None, "slow", 5, 500, false),
        span_line(2, 2, None, "failing", 8, 50, true),
    ]
    .join("\n");
    let model = Model::start(held("sort.jsonl", &text), false);
    ready(&model);
    let names = |s: &Snapshot| s.visible().map(|t| t.root_name.to_string()).collect::<Vec<_>>();
    let before = model.snapshot();
    assert_eq!(names(&before), ["quick", "slow", "failing"]);

    model.set_view(ListView { sort: SortBy::Duration, filter: ListFilter::default() });
    let by_duration = snapshot_when(&model, "the Duration sort", |s| s.view.sort == SortBy::Duration);
    assert!(by_duration.version > before.version);
    assert_eq!(names(&by_duration), ["slow", "failing", "quick"]);
    assert_eq!(names(&before), ["quick", "slow", "failing"], "a snapshot taken stays as it was");

    model.set_view(ListView { sort: SortBy::Errors, filter: ListFilter { text: String::new(), errors_only: true } });
    let errors_only = snapshot_when(&model, "errors only", |s| s.view.filter.errors_only);
    assert_eq!(names(&errors_only), ["failing"]);
    assert_eq!(errors_only.trace_count, 3, "the filter hides traces, it does not drop them");

    // The same ask again: nothing new to publish.
    let v = model.snapshot().version;
    model.set_view(ListView { sort: SortBy::Errors, filter: ListFilter { text: String::new(), errors_only: true } });
    std::thread::sleep(otel::PUBLISH_EVERY * 2);
    assert_eq!(model.snapshot().version, v);
}

#[test]
fn the_filter_finds_a_trace_by_a_span_below_its_root() {
    let _serial = crate::serial();
    let text = [
        span_line(0, 0, None, "POST /orders", 0, 100, false),
        span_line(0, 1, Some(0), "Charge card", 10, 20, false),
        span_line(1, 2, None, "GET /health", 200, 210, false),
    ]
    .join("\n");
    let model = Model::start(held("filter.jsonl", &text), false);
    ready(&model);
    let view = |text: &str| ListView { sort: SortBy::Start, filter: ListFilter { text: text.into(), errors_only: false } };
    let names = |s: &Snapshot| s.visible().map(|t| t.root_name.to_string()).collect::<Vec<_>>();
    model.set_view(view("charge"));
    let s = snapshot_when(&model, "the filter", |s| s.view.filter.text == "charge");
    assert_eq!(names(&s), ["POST /orders"]);
    assert_eq!((s.len(), s.trace_count), (1, 2));

    // A list of its own (`otel.traces`) matches the same way and leaves the tab's alone.
    let wait = Duration::from_secs(20);
    let listed = |text: &str| model.list(view(text), wait).expect("answered").1.iter().map(|t| t.root_name.to_string()).collect::<Vec<_>>();
    assert_eq!(listed("SVC"), ["POST /orders", "GET /health"], "the service of any span");
    assert_eq!(listed("health"), ["GET /health"]);
    assert_eq!(listed(""), ["POST /orders", "GET /health"]);
    assert!(listed("nothing-like-it").is_empty());
    assert_eq!(model.snapshot().view.filter.text, "charge");
}

/// An OTLP line of one log record: its trace and span are numbers as in
/// [`span_line`].
fn log_line(trace: Option<u32>, span: Option<u32>, body: &str, at_ms: u64) -> String {
    let trace = trace.map_or(String::new(), |t| format!("{:032x}", t + 1));
    let span = span.map_or(String::new(), |s| format!("{:016x}", s + 1));
    format!(
        r#"{{"resourceLogs":[{{"scopeLogs":[{{"logRecords":[{{"timeUnixNano":"{}","body":{{"stringValue":"{body}"}},"traceId":"{trace}","spanId":"{span}"}}]}}]}}]}}"#,
        1_765_900_000_000_000_000u64 + at_ms * 1_000_000,
    )
}

#[test]
fn the_snapshot_counts_the_logs_no_list_shows() {
    let _serial = crate::serial();
    let text = [span_line(0, 0, None, "root", 0, 100, false), log_line(Some(0), None, "on no span", 500), log_line(Some(1), None, "a trace of logs", 1), log_line(None, None, "of no trace", 2)].join("\n");
    let model = Model::start(held("left_out.jsonl", &text), false);
    ready(&model);
    let s = model.snapshot();
    assert_eq!((s.trace_count, s.log_only_traces, s.untraced_logs, s.log_count), (1, 1, 1, 3));
    model.choose(Some(trace_no(0)));
    let tree = snapshot_when(&model, "the chosen trace's tree", |s| s.tree.is_some()).tree_of(trace_no(0)).unwrap();
    let last = tree.rows.last().unwrap();
    assert_eq!((last.kind, last.logs.len()), (NodeKind::LogGroup, 1));
    // The list's times are the spans'.
    assert_eq!(s.visible().map(|t| t.duration_ns()).collect::<Vec<_>>(), [100_000_000]);
}

#[test]
fn live_adds_spans_to_the_chosen_trace_without_losing_it() {
    let _serial = crate::serial();
    use log_core::index::BytesSource;
    use log_core::index::file::IndexedFile;
    let first = [span_line(7, 0, None, "POST /orders", 0, 400, false), span_line(7, 1, Some(0), "charge", 100, 300, false), span_line(8, 2, None, "other", 0, 5, false)];
    // In a Live Log Space the last line waits for the next: it may still be being written.
    let text = format!("{}\n{}\n{}\n", first[0], first[1], first[2]);
    let bytes = Arc::new(BytesSource::new(text.into_bytes()));
    let parsed = ParsedFile::from_indexed(IndexedFile::index_now(bytes.clone(), Default::default()).unwrap());
    let space = Arc::new(Space::of_read("live".into(), vec![SpaceFile::read("live.jsonl".into(), "live.jsonl".into(), parsed.clone())], Reading::default(), 4, 2));
    let model = Model::start(space.clone(), true);
    ready(&model);
    let chosen = trace_no(7);
    model.choose(Some(chosen));
    let s = snapshot_when(&model, "the chosen trace's tree", |s| s.tree.is_some());
    let tree = s.tree_of(chosen).unwrap();
    assert_eq!(tree.rows.len(), 2);
    let charge = tree.rows.iter().find(|r| &*r.span.name == "charge").unwrap().span.span_id;

    // A Live batch: a span of the chosen trace, and a line still being written.
    let had = vec![parsed.len()];
    bytes.append(format!("{}\n{}\n", span_line(7, 3, Some(0), "refund", 310, 390, true), span_line(9, 4, None, "later", 0, 1, false)).as_bytes());
    parsed.indexed.as_ref().unwrap().extend().unwrap();
    let grown = Arc::new(space.appended(&had).expect("the lines appended"));
    assert!(model.follow(grown), "the same lineage");
    let s = snapshot_when(&model, "the new span in the chosen trace", |s| s.tree.as_ref().is_some_and(|t| t.rows.len() == 3));
    assert_eq!(s.chosen, Some(chosen), "the chosen trace is kept");
    let tree = s.tree_of(chosen).unwrap();
    assert!(tree.rows.iter().any(|r| r.span.span_id == charge), "the span chosen before is still there");
    assert!(tree.rows.iter().any(|r| &*r.span.name == "refund"));
    let sum = s.visible().find(|t| t.trace_id == chosen).unwrap();
    assert_eq!((sum.span_count, sum.error_count), (3, 1), "its summary was made again");
}

/// The `resourceSpans` or `resourceLogs` records of several one-record lines as one line.
fn one_line(kind: &str, scope: &str, records: &str, lines: &[String]) -> String {
    let all: Vec<String> = lines.iter().map(|l| {
        let v: serde_json::Value = serde_json::from_str(l).unwrap();
        v[kind][0][scope][0][records][0].to_string()
    }).collect();
    format!(r#"{{"{kind}":[{{"resource":{{"attributes":[{{"key":"service.name","value":{{"stringValue":"svc"}}}}]}},"{scope}":[{{"{records}":[{}]}}]}}]}}"#, all.join(","))
}

#[test]
fn two_spans_of_two_traces_in_one_line_each_have_their_row() {
    let _serial = crate::serial();
    let spans = [span_line(0, 0, None, "one", 0, 10, false), span_line(1, 1, None, "two", 5, 20, false)];
    let space = held("two.jsonl", &format!("{}\n", one_line("resourceSpans", "scopeSpans", "spans", &spans)));
    assert!(otel::has_telemetry(&space), "the first row is a record, its line OTLP");
    let model = Model::start(space, false);
    ready(&model);
    assert_eq!((model.summaries().len(), model.span_count()), (2, 2));
    assert!(model.diagnostics().is_empty(), "{:?}", model.diagnostics());
    for n in 0..2u32 {
        let at = Src { file: 0, line: n.into() };
        assert_eq!(model.lookup(at).unwrap().trace_id, trace_no(n));
        model.choose(Some(trace_no(n)));
        let tree = snapshot_when(&model, "the chosen trace's tree", |s| s.tree_of(trace_no(n)).is_some()).tree_of(trace_no(n)).unwrap();
        let span = &tree.rows[0].span;
        assert_eq!(span.src, at, "Go to Line leads to the record");
        let whole = model.full_span(trace_no(n), span).expect("read again from its line");
        assert_eq!((&*whole.name, whole.src, whole.service.as_str()), (["one", "two"][n as usize], at, "svc"));
    }
}

#[test]
fn the_second_log_of_a_line_is_read_with_its_resource_and_a_refused_one_keeps_its_row() {
    let _serial = crate::serial();
    let logs = [log_line(Some(0), None, "first", 1), r#"{"resourceLogs":[{"scopeLogs":[{"logRecords":[{"body":{"stringValue":"no time"}}]}]}]}"#.to_string(), log_line(Some(0), None, "third", 3)];
    let space = held("logs.jsonl", &format!("{}\n", one_line("resourceLogs", "scopeLogs", "logRecords", &logs)));
    assert_eq!(space.len(), 3);
    let model = Model::start(space, false);
    ready(&model);
    assert_eq!(model.snapshot().log_count, 2);
    let diags = model.diagnostics();
    assert_eq!(diags.iter().map(|g| (g.count, g.first.line)).collect::<Vec<_>>(), [(1, 1)], "{diags:?}");
    let third = model.full_log(Src { file: 0, line: 2 }).expect("the third record");
    assert_eq!((third.body.as_str(), third.service.as_str(), third.src.line), ("third", "svc", 2));
    assert!(model.full_log(Src { file: 0, line: 1 }).is_none(), "refused");
}

#[test]
fn records_the_scope_dropped_are_not_in_the_model() {
    let _serial = crate::serial();
    use log_core::filter::ValueState;
    use log_core::index::BytesSource;
    use log_core::index::file::IndexedFile;
    use log_core::index::indexing::IndexOptions;
    use log_core::scope::Scope;
    let logs = ["one", "two", "three"].map(|b| log_line(Some(0), None, b, 1));
    let text = format!("{}\n", one_line("resourceLogs", "scopeLogs", "logRecords", &logs));
    let mut scope = Scope::default();
    scope.set_value("message", "two", ValueState::Hide);
    let options = IndexOptions { scope: Arc::new(scope.compile()), ..IndexOptions::default() };
    let parsed = ParsedFile::from_indexed(IndexedFile::index_now(Arc::new(BytesSource::new(text.into_bytes())), options).unwrap());
    let space = Arc::new(Space::of_read("scoped".into(), vec![SpaceFile::read("s.jsonl".into(), "s.jsonl".into(), parsed)], Reading::default(), 4, 2));
    assert_eq!(space.len(), 2);
    let model = Model::start(space, false);
    ready(&model);
    assert_eq!(model.snapshot().log_count, 2);
    assert_eq!(model.full_log(Src { file: 0, line: 1 }).unwrap().body, "three", "the second row is the third record");
    let p = model.progress();
    assert_eq!((p.lines_read, p.lines_total), (1, 1));
}

#[test]
fn a_followed_file_gives_each_new_record_its_row() {
    let _serial = crate::serial();
    use log_core::index::BytesSource;
    use log_core::index::file::IndexedFile;
    let spans = |from: u32| [span_line(0, from, None, "a", 0, 10, false), span_line(0, from + 1, None, "b", 1, 2, false)];
    let line = |from: u32| one_line("resourceSpans", "scopeSpans", "spans", &spans(from));
    // The last line waits for the next.
    let bytes = Arc::new(BytesSource::new(format!("{}\n{}\n", line(0), line(2)).into_bytes()));
    let parsed = ParsedFile::from_indexed(IndexedFile::index_now(bytes.clone(), Default::default()).unwrap());
    let space = Arc::new(Space::of_read("live".into(), vec![SpaceFile::read("live.jsonl".into(), "live.jsonl".into(), parsed.clone())], Reading::default(), 4, 2));
    let model = Model::start(space.clone(), true);
    ready(&model);
    assert_eq!(model.span_count(), 2);
    let had = vec![parsed.len()];
    bytes.append(format!("{}\n", line(4)).as_bytes());
    parsed.indexed.as_ref().unwrap().extend().unwrap();
    let grown = Arc::new(space.appended(&had).expect("the lines appended"));
    assert!(model.follow(grown), "the same lineage");
    ready(&model);
    assert_eq!(model.span_count(), 4);
    let p = model.progress();
    assert_eq!((p.lines_read, p.lines_total), (2, 3));
    let s = model.snapshot();
    assert_eq!(s.lookup_all(Src { file: 0, line: 3 }).len(), 1, "the second record of the second line");
    assert_eq!(s.lookup(Src { file: 0, line: 4 }), None, "the last line waits");
}
