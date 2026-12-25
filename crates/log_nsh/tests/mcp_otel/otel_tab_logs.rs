//! The Traces tab and what is not a span of a trace (headless, `nsh-testing`;
//! spec `otel-viewer`): the filter finds a span below the root and the head
//! counts the traces shown of all; the logs on no span are a last row of the
//! waterfall, chosen from their line in the Main View; the head says how many
//! traces have only logs and how many logs have no trace id; a file of only
//! logs says that they were read.

use nsh_core::element::Root;
use nsh_core::geometry::{Point, Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::{DragOptions, Headless};
use std::path::Path;
use std::time::Duration;

const SPANS: &str = r#"{"resourceSpans":[{"resource":{"attributes":[{"key":"service.name","value":{"stringValue":"checkout"}}]},"scopeSpans":[{"spans":[{"traceId":"5b8efff798038103d269b633813fc60c","spanId":"eee19b7ec3c1b174","name":"POST /orders","kind":2,"startTimeUnixNano":"1765900000000000000","endTimeUnixNano":"1765900000412000000"},{"traceId":"5b8efff798038103d269b633813fc60c","spanId":"aaa19b7ec3c1b174","parentSpanId":"eee19b7ec3c1b174","name":"charge card","kind":3,"startTimeUnixNano":"1765900000100000000","endTimeUnixNano":"1765900000400000000"}]}]}]}
{"resourceSpans":[{"resource":{"attributes":[{"key":"service.name","value":{"stringValue":"health"}}]},"scopeSpans":[{"spans":[{"traceId":"11111111111111111111111111111111","spanId":"2222222222222222","name":"GET /health","kind":2,"startTimeUnixNano":"1765900001000000000","endTimeUnixNano":"1765900001005000000"}]}]}]}
"#;

/// One OTLP line of one log record; an empty id is one left out.
fn log_line(trace: &str, body: &str) -> String {
    format!(r#"{{"resourceLogs":[{{"scopeLogs":[{{"logRecords":[{{"timeUnixNano":"1765900000900000000","body":{{"stringValue":"{body}"}},"traceId":"{trace}"}}]}}]}}]}}"#)
}

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn has(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
}

fn has_part(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x.contains(t))
}

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn wait_until(app: &mut Headless, what: &str, ok: impl Fn(&Headless) -> bool) {
    for _ in 0..80 {
        if ok(app) {
            return;
        }
        app.wait(Duration::from_millis(50)).unwrap();
    }
    panic!("{what}: {:?}", texts(app));
}

/// The app on `text`, its own config folder under `root`, the Traces tab open.
fn open(root: &Path, name: &str, text: &str, lines: usize) -> Headless {
    let cfg = root.join(format!("cfg_{name}"));
    std::fs::create_dir_all(&cfg).unwrap();
    let log = root.join(format!("{name}.jsonl"));
    std::fs::write(&log, text).unwrap();
    // SAFETY: under `serial()`, and no app of this test is running.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", &cfg) };
    log_nsh::set_open_path(Some(log));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1600.0), height: Points(1100.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    app.wait(Duration::from_millis(1500)).unwrap();
    let said = format!("label:{lines} lines");
    wait_until(&mut app, "read", |a| a.screen().count(&said).unwrap_or(0) > 0);
    app.press("id:bottom-view").unwrap();
    wait_until(&mut app, "the group", |a| shows(a, "bv-tab-otel"));
    app.press("id:bv-tab-otel").unwrap();
    app
}

#[test]
fn the_tab_shows_or_counts_what_is_not_a_span_of_a_trace() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_otel_tab_logs_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();

    // Lines 3, 4 and 5 (rows 4, 5 and 6: line 1 is two spans): a log of the first trace on no span, a trace of only
    // logs, a log of no trace.
    let text = format!(
        "{SPANS}{}\n{}\n{}\n",
        log_line("5b8efff798038103d269b633813fc60c", "retry queued"),
        log_line("33333333333333333333333333333333", "lost trace"),
        log_line("", "boot"),
    );
    let mut app = open(&root, "orphans", &text, 6);
    wait_until(&mut app, "the traces", |a| shows(a, "otel-trace-1"));
    // As tall as it gets: the details' list draws only the lines in sight.
    app.drag("id:bv-splitter", Point { x: Points(0.0), y: Points(-3000.0) }, DragOptions::default()).unwrap();
    app.wait(Duration::from_millis(300)).unwrap();
    assert!(has(&app, "2 traces"), "{:?}", texts(&app));
    assert!(has(&app, "1 trace with only logs · 1 log with no trace id"), "{:?}", texts(&app));

    // A span below the root is found, and the count is of all.
    app.type_text("id:otel-filter", "CHARGE").unwrap();
    wait_until(&mut app, "filtered", |a| has(a, "1 of 2 traces"));
    app.press("id:otel-filter-clear").unwrap();
    wait_until(&mut app, "cleared", |a| has(a, "2 traces"));

    // The log's line in the Main View chooses the trace and its group of logs.
    app.press("id:msg-4").unwrap();
    wait_until(&mut app, "the group of logs", |a| has(a, "These log records name no span of this trace that was read.") && has(a, "retry queued"));
    assert!(has(&app, "Logs with no span (1)") && shows(&app, "otel-log-2-0"), "{:?}", texts(&app));
    assert!(has(&app, "These log records name no span of this trace that was read."), "{:?}", texts(&app));
    assert!(!has(&app, "UNSET") && !has_part(&app, "% of the trace"), "it has no status or duration: {:?}", texts(&app));
    assert!(has_part(&app, "2 spans · 5b8efff7"), "the made-up row is no span: {:?}", texts(&app));

    // Pressed, the row is chosen and nothing is opened from it.
    app.press("id:otel-span-0").unwrap();
    wait_until(&mut app, "the root's details", |a| has(a, "eee19b7ec3c1b174"));
    app.press("id:otel-span-2").unwrap();
    wait_until(&mut app, "the group again", |a| has(a, "These log records name no span of this trace that was read."));
    assert!(!shows(&app, "otel-open-line"), "it has no line of its own: {:?}", texts(&app));
    drop(app);

    // Only logs: they were read, and the tab says so.
    let text = format!("{}\n{}\n", log_line("33333333333333333333333333333333", "a"), log_line("", "b"));
    let mut app = open(&root, "only_logs", &text, 2);
    wait_until(&mut app, "the empty tab", |a| shows(a, "otel-empty"));
    assert!(has(&app, "2 log records were read, but no spans."), "{:?}", texts(&app));
    // The TIMESTAMP cell shows the date, not the nanoseconds of the line (ticket patterns-ux/10).
    assert!(has(&app, "2025-12-16 15:46:40.900Z") && !has(&app, "1765900000900000000"), "{:?}", texts(&app));
    drop(app);

    // Two records in the first line: a row each.
    let two = log_line("", "a").replace(r#"{"timeUnixNano""#, r#"{"severityNumber":17,"body":{"stringValue":"declined"}},{"timeUnixNano""#);
    let app = open(&root, "two_logs", &format!("{two}\n{}\n", log_line("", "b")), 3);
    assert!(has(&app, "declined") && has(&app, "a") && has(&app, "b") && shows(&app, "msg-3") && !shows(&app, "more-1"), "{:?}", texts(&app));
    drop(app);
}
