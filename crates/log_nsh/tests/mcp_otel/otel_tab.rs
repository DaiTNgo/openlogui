//! The OpenTelemetry group of the Bottom View and its Traces tab (headless,
//! `nsh-testing`; change `otel-viewer-tab`, spec `otel-viewer`): the group is
//! there on a Log Space of OTLP lines; the trace list sorts by duration and
//! filters by a trace id's start; a trace chosen shows its spans in the
//! waterfall, an error span and a log record's dot on its bar; a span chosen
//! shows its details (attributes read again from its line); a row folds; a
//! line of a log record chosen in the Main View shows its span; the
//! splitters set the widths of the parts once let go, kept in `otel_tab.tsv`.
//! Then (change `reader-plugins`, task 11.5) a Log Space whose Log Format names
//! a Reader Plugin that is not installed: the tab says which plugin and opens
//! Settings › Plugins, listed after Log Formats.
//! Its own test binary (one test: `LOG_NSH_CONFIG_DIR` is the process's; the
//! second app starts after the first one with its own config folder).

use nsh_core::element::Root;
use nsh_core::geometry::{Point, Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::{DragOptions, Headless};
use std::time::Duration;

/// Two traces: `5b8e…` (POST /orders, 412 ms, an error, a child `charge`
/// and a log record of it) and `1111…` (GET /health, 5 ms, later).
const OTLP: &str = r#"{"resourceSpans":[{"resource":{"attributes":[{"key":"service.name","value":{"stringValue":"checkout"}}]},"scopeSpans":[{"scope":{"name":"http"},"spans":[{"traceId":"5b8efff798038103d269b633813fc60c","spanId":"eee19b7ec3c1b174","parentSpanId":"","name":"POST /orders","kind":2,"startTimeUnixNano":"1765900000000000000","endTimeUnixNano":"1765900000412000000","attributes":[{"key":"http.route","value":{"stringValue":"/orders"}}],"status":{"code":2,"message":"payment timeout"}},{"traceId":"5b8efff798038103d269b633813fc60c","spanId":"aaa19b7ec3c1b174","parentSpanId":"eee19b7ec3c1b174","name":"charge","kind":3,"startTimeUnixNano":"1765900000100000000","endTimeUnixNano":"1765900000400000000"}]}]}]}
{"resourceLogs":[{"resource":{"attributes":[{"key":"service.name","value":{"stringValue":"checkout"}}]},"scopeLogs":[{"logRecords":[{"timeUnixNano":"1765900000200000000","severityNumber":17,"body":{"stringValue":"payment slow"},"traceId":"5b8efff798038103d269b633813fc60c","spanId":"aaa19b7ec3c1b174"}]}]}]}
{"resourceSpans":[{"resource":{"attributes":[{"key":"service.name","value":{"stringValue":"health"}}]},"scopeSpans":[{"scope":{"name":"http"},"spans":[{"traceId":"11111111111111111111111111111111","spanId":"2222222222222222","parentSpanId":"","name":"GET /health","kind":2,"startTimeUnixNano":"1765900001000000000","endTimeUnixNano":"1765900001005000000"}]}]}]}
"#;

/// Whether something on screen is labelled `t`: the status bar says its line count in a label, not in text.
fn bar_says(app: &Headless, t: &str) -> bool {
    app.screen().count(&format!("label:{t}")).unwrap_or(0) > 0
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

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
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

fn start() -> Headless {
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1600.0), height: Points(1100.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 1500);
    app
}

#[test]
fn the_traces_tab_lists_draws_and_links_the_traces_of_a_log_space() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_otel_tab_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let cfg = root.join("cfg");
    std::fs::create_dir_all(&cfg).unwrap();
    let log = root.join("otel.jsonl");
    std::fs::write(&log, OTLP).unwrap();
    // SAFETY: set before the engine starts, in this test binary's only test.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", &cfg) };
    log_nsh::set_open_path(Some(log.clone()));
    let mut app = start();
    wait_until(&mut app, "read", |a| bar_says(a, "4 lines"));

    // "Log Space có span": the group is there, a tab beside the others.
    app.press("id:bottom-view").unwrap();
    wait_until(&mut app, "the group", |a| shows(a, "bv-tab-otel"));
    assert!(shows(&app, "bv-tab-insp"), "{:?}", texts(&app));
    app.press("id:bv-tab-otel").unwrap();
    wait_until(&mut app, "the traces", |a| shows(a, "otel-trace-1"));
    assert!(has(&app, "2 traces"), "{:?}", texts(&app));
    // By start: POST /orders first; it has an error.
    assert!(shows(&app, "otel-trace-error"), "{:?}", texts(&app));

    // "Sắp theo duration": the slowest first.
    app.press("id:otel-sort-duration").unwrap();
    settle(&mut app, 150);
    app.press("id:otel-trace-0").unwrap();
    wait_until(&mut app, "its spans", |a| shows(a, "otel-span-1"));
    assert!(has(&app, "POST /orders") && has(&app, "charge"), "{:?}", texts(&app));
    // "Span lỗi" and "Log trên thanh": the error bar, and the log record's dot on charge.
    assert!(shows(&app, "otel-bar-0") && shows(&app, "otel-log-1-0"), "{:?}", texts(&app));

    // "Lọc theo trace id".
    app.type_text("id:otel-filter", "5b8e").unwrap();
    wait_until(&mut app, "filtered", |a| has(a, "1 of 2 traces"));
    app.press("id:otel-filter-clear").unwrap();
    wait_until(&mut app, "cleared", |a| has(a, "2 traces"));
    app.type_text("id:otel-filter", "nothing-like-it").unwrap();
    wait_until(&mut app, "no match", |a| shows(a, "otel-no-match"));
    app.press("id:otel-no-match-clear").unwrap();
    wait_until(&mut app, "cleared again", |a| has(a, "2 traces"));

    // "Xem attribute": the root span's details, its attributes read again from its line.
    app.press("id:otel-span-0").unwrap();
    wait_until(&mut app, "details", |a| shows(a, "otel-detail"));
    assert!(has(&app, "http.route") && has(&app, "/orders"), "{:?}", texts(&app));
    assert!(has(&app, "ERROR · payment timeout") && has_part(&app, "100% of the trace"), "{:?}", texts(&app));
    assert!(shows(&app, "otel-open-line"), "{:?}", texts(&app));

    // A row folds: its child goes out of sight.
    app.press("id:otel-fold-0").unwrap();
    wait_until(&mut app, "folded", |a| !shows(a, "otel-span-1"));

    // "Từ dòng log tới span": the log record's line chosen in the Main View
    // shows its span, unfolded to.
    app.press("id:msg-3").unwrap();
    wait_until(&mut app, "the log's span", |a| shows(a, "otel-span-1") && has(a, "aaa19b7ec3c1b174"));
    assert!(has_part(&app, "payment slow"), "its log in the details: {:?}", texts(&app));

    // The splitters: a width is set once let go, and kept for the whole app.
    // The span names first (the waterfall's own splitter), while the list leaves them room.
    drag(&mut app, "otel-split-name", 40.0);
    let kept = std::fs::read_to_string(cfg.join("otel_tab.tsv")).unwrap();
    assert!(kept.contains("name\t280"), "names 240 → 280: {kept}");
    let list0 = width(&app, "otel-traces");
    assert!((list0 - 300.0).abs() < 1.0, "the list's usual width: {list0}");
    drag(&mut app, "otel-split-list", 100.0);
    let list1 = width(&app, "otel-traces");
    assert!((list1 - 400.0).abs() < 2.0, "the list follows the drag: {list0} → {list1}");
    assert!(!shows(&app, "otel-split-guide"), "the guide goes with the drag");
    let kept = std::fs::read_to_string(cfg.join("otel_tab.tsv")).unwrap();
    assert!(kept.contains("list\t400"), "{kept}");
    // Larger text (the system's text size): what is written by a bar stays in its row.
    app.set_environment("fontScale", |e| e.font_scale = 1.5).unwrap();
    settle(&mut app, 500);
    for n in 0..2 {
        if !shows(&app, &format!("otel-duration-{n}")) {
            continue;
        }
        let right = |id: String| {
            let b = app.screen().layout(&format!("id:{id}")).unwrap().unwrap().bounds;
            b.origin.x.0 + b.size.width.0
        };
        assert!(right(format!("otel-duration-{n}")) <= right(format!("otel-span-{n}")) + 0.6, "the label of span {n} leaves its lane");
    }
    app.set_environment("fontScale", |e| e.font_scale = 1.0).unwrap();
    settle(&mut app, 500);
    // The details dragged far to the left stop where the waterfall keeps its least.
    drag(&mut app, "otel-split-detail", -3000.0);
    let fall = width(&app, "otel-waterfall");
    let det = width(&app, "otel-detail");
    assert!((239.0..260.0).contains(&fall), "the waterfall keeps its room: {fall} beside {det}");
    assert!(det > 320.0, "the details took the rest: {det}");
    drop(app);

    the_details_show_events_links_and_long_keys(&root);
    the_details_show_logs_and_what_was_dropped(&root);
    a_plugin_not_installed_is_named_and_opens_settings_plugins(&root);
}

/// The root span of `5b8e…` has a long attribute key, an event without attributes,
/// an `exception` event, and two links: to the trace `1111…` (read) and to a
/// trace in no file.
const EVENTS_AND_LINKS: &str = r#"{"resourceSpans":[{"resource":{"attributes":[{"key":"service.name","value":{"stringValue":"worker"}}]},"scopeSpans":[{"scope":{"name":"queue"},"spans":[{"traceId":"5b8efff798038103d269b633813fc60c","spanId":"eee19b7ec3c1b174","parentSpanId":"","name":"consume order","kind":5,"startTimeUnixNano":"1765900000000000000","endTimeUnixNano":"1765900000412000000","attributes":[{"key":"http.response.status_code","value":{"intValue":"502"}}],"events":[{"timeUnixNano":"1765900000001000000","name":"retry"},{"timeUnixNano":"1765900000002000000","name":"exception","attributes":[{"key":"exception.type","value":{"stringValue":"CardError"}},{"key":"exception.stacktrace","value":{"stringValue":"CardError: declined\n    at charge (pay.js:12)\n    at post (orders.js:40)"}}]}],"links":[{"traceId":"11111111111111111111111111111111","spanId":"2222222222222222","attributes":[{"key":"messaging.operation","value":{"stringValue":"publish"}}]},{"traceId":"33333333333333333333333333333333","spanId":"4444444444444444"}]}]}]}]}
{"resourceSpans":[{"resource":{"attributes":[{"key":"service.name","value":{"stringValue":"producer"}}]},"scopeSpans":[{"scope":{"name":"queue"},"spans":[{"traceId":"11111111111111111111111111111111","spanId":"2222222222222222","parentSpanId":"","name":"publish order","kind":4,"startTimeUnixNano":"1765900001000000000","endTimeUnixNano":"1765900001005000000"}]}]}]}
"#;

/// Spec `otel-viewer`, "Chi tiết span": event attributes, the stack trace, span links.
fn the_details_show_events_links_and_long_keys(root: &std::path::Path) {
    let cfg = root.join("cfg_details");
    std::fs::create_dir_all(&cfg).unwrap();
    let log = root.join("links.jsonl");
    std::fs::write(&log, EVENTS_AND_LINKS).unwrap();
    // SAFETY: the app before is gone; nothing else reads the environment now.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", &cfg) };
    log_nsh::set_open_path(Some(log));
    let mut app = start();
    wait_until(&mut app, "read", |a| bar_says(a, "2 lines"));
    app.press("id:bottom-view").unwrap();
    wait_until(&mut app, "the group", |a| shows(a, "bv-tab-otel"));
    app.press("id:bv-tab-otel").unwrap();
    wait_until(&mut app, "the traces", |a| shows(a, "otel-trace-1"));
    // As tall as it gets: the details' list draws only the lines in sight.
    app.drag("id:bv-splitter", Point { x: Points(0.0), y: Points(-3000.0) }, DragOptions::default()).unwrap();
    settle(&mut app, 300);
    // Only the trace of the consumer stays in the list: the one linked to still opens.
    app.type_text("id:otel-filter", "5b8e").unwrap();
    wait_until(&mut app, "filtered", |a| has(a, "1 of 2 traces"));
    app.press("id:otel-trace-0").unwrap();
    wait_until(&mut app, "its span", |a| shows(a, "otel-span-0"));
    app.press("id:otel-span-0").unwrap();
    wait_until(&mut app, "details", |a| has(a, "Links (2)"));

    // An event's attributes are under it; each line of the stack trace is kept.
    assert!(has(&app, "retry") && has(&app, "exception.type") && has(&app, "CardError"), "{:?}", texts(&app));
    assert!(has(&app, "CardError: declined") && has_part(&app, "at charge (pay.js:12)") && has_part(&app, "at post (orders.js:40)"), "{:?}", texts(&app));
    app.press("id:otel-stacktrace").unwrap();
    settle(&mut app, 200);
    assert_eq!(app.screen().clipboard().unwrap_or_default().to_string(), "CardError: declined\n    at charge (pay.js:12)\n    at post (orders.js:40)");

    // A key longer than its column is whole in its tooltip.
    let keys = |a: &Headless| texts(a).iter().filter(|t| *t == "http.response.status_code").count();
    assert_eq!(keys(&app), 1, "{:?}", texts(&app));
    // Name, kind, status, start, duration, service, trace id, span id, scope, "Attributes", then it.
    app.hover("id:otel-key-10").unwrap();
    wait_until(&mut app, "the tooltip", |a| keys(a) == 2);

    // Its links, with their attributes. One to a trace in no file only copies its ids.
    assert!(has(&app, "trace 11111111111111111111111111111111") && has(&app, "span 2222222222222222"), "{:?}", texts(&app));
    assert!(has(&app, "messaging.operation") && has(&app, "publish"), "{:?}", texts(&app));
    assert!(has(&app, "Trace not read: a press copies its ids"), "{:?}", texts(&app));
    app.press("id:otel-link-1").unwrap();
    settle(&mut app, 200);
    assert_eq!(app.screen().clipboard().unwrap_or_default().to_string(), "trace id 33333333333333333333333333333333\nspan id 4444444444444444");
    assert!(has(&app, "consume order"), "the trace stays: {:?}", texts(&app));

    // One to a trace that is read opens it with that span chosen.
    app.press("id:otel-link-0").unwrap();
    wait_until(&mut app, "the producer's span", |a| has(a, "publish order") && has(a, "2222222222222222"));
    assert!(!has(&app, "Links (2)"), "{:?}", texts(&app));
    drop(app);
}

/// One span that lost attributes and an event, and two lines of logs: the first
/// holds two records (INFO; an error with attributes, a stack trace and a resource
/// key of its own), the second one with an event name and no body.
const LOGS_AND_DROPPED: &str = r#"{"resourceSpans":[{"resource":{"attributes":[{"key":"service.name","value":{"stringValue":"checkout"}}]},"scopeSpans":[{"scope":{"name":"http","version":"1.2.0","attributes":[{"key":"lib.language","value":{"stringValue":"rust"}}]},"spans":[{"traceId":"5b8efff798038103d269b633813fc60c","spanId":"eee19b7ec3c1b174","parentSpanId":"","name":"POST /orders","kind":2,"startTimeUnixNano":"1765900000000000000","endTimeUnixNano":"1765900000412000000","droppedAttributesCount":3,"droppedEventsCount":1,"droppedLinksCount":0}]}]}]}
{"resourceLogs":[{"resource":{"attributes":[{"key":"service.name","value":{"stringValue":"checkout"}},{"key":"host.name","value":{"stringValue":"web-1"}}]},"scopeLogs":[{"scope":{"name":"payments","version":"0.3"},"logRecords":[{"timeUnixNano":"1765900000100000000","severityNumber":9,"body":{"stringValue":"cart loaded"},"traceId":"5b8efff798038103d269b633813fc60c","spanId":"eee19b7ec3c1b174"},{"timeUnixNano":"1765900000200000000","observedTimeUnixNano":"1765900000250000000","severityNumber":17,"severityText":"Error","eventName":"payment.failed","body":{"stringValue":"charge failed\nretry later"},"attributes":[{"key":"exception.type","value":{"stringValue":"CardError"}},{"key":"exception.stacktrace","value":{"stringValue":"CardError: declined\n    at charge (pay.js:12)"}}],"droppedAttributesCount":2,"traceId":"5b8efff798038103d269b633813fc60c","spanId":"eee19b7ec3c1b174"}]}]}]}
{"resourceLogs":[{"resource":{"attributes":[{"key":"service.name","value":{"stringValue":"checkout"}}]},"scopeLogs":[{"logRecords":[{"timeUnixNano":"1765900000300000000","severityNumber":13,"eventName":"cache.miss","traceId":"5b8efff798038103d269b633813fc60c","spanId":"eee19b7ec3c1b174"}]}]}]}
"#;

/// Spec `otel-viewer`, "Chi tiết span": severity, a log opened in place, a log
/// without a body, and what the SDK dropped.
fn the_details_show_logs_and_what_was_dropped(root: &std::path::Path) {
    let cfg = root.join("cfg_logs");
    std::fs::create_dir_all(&cfg).unwrap();
    let log = root.join("logs.jsonl");
    std::fs::write(&log, LOGS_AND_DROPPED).unwrap();
    // SAFETY: the app before is gone; nothing else reads the environment now.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", &cfg) };
    log_nsh::set_open_path(Some(log));
    let mut app = start();
    wait_until(&mut app, "read", |a| bar_says(a, "4 lines"));
    app.press("id:bottom-view").unwrap();
    wait_until(&mut app, "the group", |a| shows(a, "bv-tab-otel"));
    app.press("id:bv-tab-otel").unwrap();
    wait_until(&mut app, "the traces", |a| shows(a, "otel-trace-0"));
    app.drag("id:bv-splitter", Point { x: Points(0.0), y: Points(-3000.0) }, DragOptions::default()).unwrap();
    settle(&mut app, 300);
    app.press("id:otel-trace-0").unwrap();
    wait_until(&mut app, "its span", |a| shows(a, "otel-span-0"));
    app.press("id:otel-span-0").unwrap();
    wait_until(&mut app, "details", |a| has(a, "Logs (3)"));

    // Each log with its severity and its own text; without a body, its event name.
    assert!(has(&app, "INFO") && has(&app, "Error") && has(&app, "WARN"), "{:?}", texts(&app));
    assert!(has(&app, "cart loaded") && has_part(&app, "charge failed") && has(&app, "cache.miss"), "{:?}", texts(&app));
    // What was dropped, only above 0.
    assert!(has(&app, "3 attributes dropped by the SDK") && has(&app, "1 event dropped by the SDK"), "{:?}", texts(&app));
    assert!(!has_part(&app, "link dropped") && !has_part(&app, "links dropped"), "{:?}", texts(&app));
    assert!(has(&app, "http 1.2.0") && has(&app, "lib.language"), "{:?}", texts(&app));
    assert!(!has(&app, "exception.type") && !has(&app, "web-1"), "closed: {:?}", texts(&app));

    // The second log (line 17 of the details) opens in place.
    app.press("id:otel-log-open-17").unwrap();
    wait_until(&mut app, "the opened log", |a| has(a, "exception.type"));
    assert!(has(&app, "charge failed") && has(&app, "retry later") && has(&app, "payment.failed"), "{:?}", texts(&app));
    assert!(has(&app, "CardError") && has(&app, "payments 0.3") && has(&app, "observed time"), "{:?}", texts(&app));
    assert!(has(&app, "2 attributes dropped by the SDK"), "{:?}", texts(&app));
    // Only the resource key the span does not have.
    assert!(has(&app, "host.name") && has(&app, "web-1"), "{:?}", texts(&app));
    assert_eq!(texts(&app).iter().filter(|t| *t == "service.name").count(), 1, "{:?}", texts(&app));
    app.press("id:otel-log-body").unwrap();
    settle(&mut app, 200);
    assert_eq!(app.screen().clipboard().unwrap_or_default().to_string(), "charge failed\nretry later");
    app.press("id:otel-stacktrace").unwrap();
    settle(&mut app, 200);
    assert_eq!(app.screen().clipboard().unwrap_or_default().to_string(), "CardError: declined\n    at charge (pay.js:12)");

    // The chevron closes it again.
    app.press("id:otel-log-open-17").unwrap();
    wait_until(&mut app, "closed", |a| !has(a, "exception.type"));
    drop(app);
}

/// A Log Format reading with `logcat-otel`, which is not installed. Written with the
/// key the library has now (`telemetry`; task 4.1 renames it `reader`).
const FORMATS: &str = r#"{"formats":[{"id":"user-otel-app","name":"OTel App","template":"%{GREEDY:message}","globs":["*.otel.log"],"telemetry":{"kind":"plugin","name":"logcat-otel"}}]}"#;

/// "Plugin chưa cài" (spec `otel-viewer`, "Trạng thái trống") and "Trang Plugins
/// sau Log Formats" (spec `settings`).
fn a_plugin_not_installed_is_named_and_opens_settings_plugins(root: &std::path::Path) {
    let cfg = root.join("cfg2");
    std::fs::create_dir_all(&cfg).unwrap();
    std::fs::write(cfg.join("log_formats.json"), FORMATS).unwrap();
    let log = root.join("svc.otel.log");
    std::fs::write(&log, "first line\nsecond line\n").unwrap();
    // SAFETY: the first app is gone; nothing else reads the environment now.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", &cfg) };
    log_nsh::set_open_path(Some(log));
    let mut app = start();
    wait_until(&mut app, "read", |a| bar_says(a, "2 lines"));

    // The group is there: the Log Format names a reader, and its file has a diagnostic.
    app.press("id:bottom-view").unwrap();
    wait_until(&mut app, "the group", |a| shows(a, "bv-tab-otel"));
    app.press("id:bv-tab-otel").unwrap();
    wait_until(&mut app, "the empty tab", |a| shows(a, "otel-empty"));
    assert!(has(&app, "Plugin logcat-otel is not installed"), "{:?}", texts(&app));
    assert!(shows(&app, "otel-open-plugins") && !shows(&app, "otel-telemetry-reader"), "Settings › Plugins in place of Telemetry Reader…: {:?}", texts(&app));

    // Its button opens Settings › Plugins, after Log Formats.
    app.press("id:otel-open-plugins").unwrap();
    wait_until(&mut app, "the Plugins page", |a| shows(a, "plugins-empty"));
    assert!(shows(&app, "set-page-plugins") && shows(&app, "plugin-install"), "{:?}", texts(&app));
    let y = |id: &str| app.screen().layout(&format!("id:{id}")).unwrap().unwrap().bounds.origin.y.0;
    assert!(y("set-page-formats") < y("set-page-plugins"));
}

/// The width of the view with test id `id`.
fn width(app: &Headless, id: &str) -> f32 {
    app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} not on screen")).bounds.size.width.0
}

/// Drags the splitter `id` sideways by `dx` and lets it go.
fn drag(app: &mut Headless, id: &str, dx: f32) {
    app.drag(&format!("id:{id}"), Point { x: Points(dx), y: Points(0.0) }, DragOptions::default()).unwrap();
    settle(app, 200);
}
