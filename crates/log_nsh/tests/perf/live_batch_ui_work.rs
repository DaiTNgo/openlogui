//! What a Live batch leaves alone of the smaller work on the UI thread
//! (headless, `nsh-testing`, over a `FakeRemote`; `.scratch/rebuild-on-change`
//! ticket 17): the Breaks above the rows, the list of Log Spaces, the saving
//! of `spaces.json`, the Inspector's bands and the ruler's Marker lane
//! (`log_nsh::diagnostics::probe`; ticket 18). With a Search on, the Inspector's
//! text and the resource and scope under it (`.scratch/effect-listeners` ticket 01).

use log_core::remote::server::{AuthMethod, Server, ServerStore};
use log_core::device::{self, FakeRemote, Store};
use log_nsh::diagnostics::probe::take_spans;
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size, point};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

fn texts(app: &Headless) -> Vec<String> {
    let mut v: Vec<String> = app.screen().texts().into_iter().map(str::to_string).collect();
    // The status bar says its line count in a label, not in text.
    v.extend(app.screen().accessibility(Some("id:info")).ok().flatten().map(|i| i.name));
    v
}

fn has(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
}

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// Waits up to 3 s for `f`.
fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..60 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

fn line(i: usize) -> String {
    format!("2026-12-08 10:{:02}:{:02}.000 INFO api line {i}\n", i / 60, i % 60)
}

fn seed(root: &PathBuf) {
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", agent)).unwrap();
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    assert!(Store::load().devices().iter().any(|d| d.name == "prod-2"));
}

/// The app over a `FakeRemote` with the file `path` of `text`, not followed yet; its folders are under `root`.
fn start(root: &PathBuf, path: &str, text: &str, width: f32) -> (Headless, Arc<FakeRemote>) {
    let _ = std::fs::remove_dir_all(root);
    // SAFETY: set before the engine starts, in this test binary's only test running (`serial`).
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    seed(root);
    let fake = FakeRemote::new();
    fake.put(path, text);
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);

    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(width), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);
    (app, fake)
}

/// Follows the file `path`, named `name`.
fn follow(app: &mut Headless, path: &str, name: &str) {
    app.press_key("mod+o").unwrap();
    settle(app, 150);
    app.clear("id:pk-input").unwrap();
    app.type_text("id:pk-input", &format!("prod-2:{path}")).unwrap();
    until(app, "typed file", |a| has(a, name) && has(a, "the newest lines"));
    app.press("id:pk-follow").unwrap();
}

/// Types a Search; the Inspector shows after it, whatever the first Search opened in its place.
fn search_with_inspector(app: &mut Headless, text: &str) {
    app.clear("id:search").unwrap();
    app.type_text("id:search", text).unwrap();
    settle(app, 900);
    if !shows(app, "inspector-text") {
        app.press("id:bv-tab-insp").unwrap();
    }
    until(app, "the Inspector", |a| shows(a, "inspector-text"));
    settle(app, 900);
}

/// Whether the painted piece of text `id` (a Match) shows: it is a span, not an element.
fn span(app: &Headless, id: &str) -> bool {
    app.screen().span_style(&format!("id:{id}")).is_ok()
}

/// How often the piece `name` ran, of what `take_spans` gave.
fn runs(spans: &[(&'static str, Duration)], name: &str) -> usize {
    spans.iter().filter(|(n, _)| *n == name).count()
}

#[test]
fn a_live_batch_runs_none_of_the_small_ui_work() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_batch_ui_{}", std::process::id()));
    const APP: &str = "/var/log/api/app.log";
    let (mut app, fake) = start(&root, APP, &(0..20).map(line).collect::<String>(), 1400.0);
    follow(&mut app, APP, "app.log");
    until(&mut app, "following", |a| has(a, "20 lines") && shows(a, "row-19"));

    // The Inspector on a line, with its Time band.
    app.press_key("mod+i").unwrap();
    settle(&mut app, 200);
    app.press("id:msg-20").unwrap();
    until(&mut app, "the Time band", |a| shows(a, "time-band"));
    // Past the looks back (120 ms) and the gathered save (500 ms).
    settle(&mut app, 900);

    for batch in 0..3 {
        let from = 20 + batch * 3;
        log_nsh::diagnostics::probe::take();
        fake.grow(APP, &(from..from + 3).map(line).collect::<String>());
        // With a line selected the status bar says which of how many.
        let total = format!("20 of {}", from + 3);
        until(&mut app, "the batch shown", |a| has(a, &total));
        settle(&mut app, 900);
        let c = log_nsh::diagnostics::probe::take();
        assert_eq!(c.top_break_builds, 0, "batch {batch}: the Breaks above the rows");
        assert_eq!(c.list_sets, 0, "batch {batch}: the whole list of Log Spaces");
        assert_eq!(c.saves_made, 0, "batch {batch}: spaces.json made");
        // Line 20 is the newest line: the first batch brings its "Next line", once.
        assert_eq!(c.time_band_builds, usize::from(batch == 0), "batch {batch}: the Time band");
        assert_eq!(c.process_band_builds, 0, "batch {batch}: the process band");
    }

    // What is saved still wakes the saving: a Marker, here on the first line,
    // whose stripe no batch moves.
    app.press("id:msg-1").unwrap();
    settle(&mut app, 900);
    // M marks the text selected: from the middle of the MESSAGE to its end.
    let width = app.screen().layout("id:msg-1").unwrap().expect("line 1 shows").bounds.size.width.0;
    app.drag("id:msg-1", point(Points(width / 2.0 + 20.0), Points(0.0)), Default::default()).unwrap();
    settle(&mut app, 900);
    log_nsh::diagnostics::probe::take();
    app.press_key("m").unwrap();
    until(&mut app, "the Marker on the ruler", |a| shows(a, "ruler-marker"));
    settle(&mut app, 900);
    let c = log_nsh::diagnostics::probe::take();
    assert!(c.saves_made >= 1, "a Marker: spaces.json made {} times", c.saves_made);
    assert!(c.ruler_marker_builds >= 1 && c.ruler_hit_builds >= 1, "a Marker: on the ruler at once");

    fake.grow(APP, &(29..32).map(line).collect::<String>());
    until(&mut app, "the batch shown", |a| has(a, "1 of 32"));
    settle(&mut app, 900);
    let c = log_nsh::diagnostics::probe::take();
    assert_eq!(c.ruler_marker_builds, 0, "a batch: the Marker lane");
    assert_eq!(c.ruler_hit_builds, 0, "a batch: the Marker press areas");
    assert_eq!(c.saves_made, 0, "a batch with a Marker: spaces.json made");

    // The Filter columns' values: not worked out for lines while the right dock is closed, at once when it shows.
    app.press_key("mod+alt+b").unwrap();
    settle(&mut app, 1200);
    log_nsh::diagnostics::probe::take();
    fake.grow(APP, &(32..35).map(line).collect::<String>());
    until(&mut app, "the batch shown", |a| has(a, "1 of 35"));
    settle(&mut app, 1200);
    let c = log_nsh::diagnostics::probe::take();
    assert_eq!(c.column_builds, 0, "a batch with the dock closed: the Filter columns");
    app.press_key("mod+alt+b").unwrap();
    settle(&mut app, 300);
    let c = log_nsh::diagnostics::probe::take();
    assert_eq!(c.column_builds, 1, "the dock shows again: the Filter columns");
    // Shown, a batch makes them again, the last one too.
    settle(&mut app, 1200);
    fake.grow(APP, &(35..38).map(line).collect::<String>());
    until(&mut app, "the batch shown", |a| has(a, "1 of 38"));
    settle(&mut app, 1200);
    let c = log_nsh::diagnostics::probe::take();
    assert!((1..=2).contains(&c.column_builds), "a batch with the dock shown: the Filter columns made {} times", c.column_builds);

    // What a Break says still draws it: Clear.
    app.press("id:live-clear").unwrap();
    until(&mut app, "cleared", |a| shows(a, "live-top"));
    let c = log_nsh::diagnostics::probe::take();
    assert!(c.top_break_builds >= 1, "Clear: the Breaks made {} times", c.top_break_builds);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_live_batch_with_a_search_leaves_the_inspector_alone() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_batch_search_{}", std::process::id()));
    const APP: &str = "/var/log/api/app.log";
    // Wide: the middle of the Inspector's text, where a drag starts, is past the end of its line.
    let (mut app, fake) = start(&root, APP, &(0..20).map(line).collect::<String>(), 2400.0);
    follow(&mut app, APP, "app.log");
    until(&mut app, "following", |a| has(a, "20 lines") && shows(a, "row-19"));
    app.press_key("mod+i").unwrap();
    settle(&mut app, 200);
    app.press("id:msg-20").unwrap();
    until(&mut app, "the Inspector", |a| shows(a, "inspector-piece-20-0"));
    // One phrase: "line 2" now, and "line 20" to "line 28" as they come. Not the current line.
    search_with_inspector(&mut app, "\"line 2\"");
    until(&mut app, "the Search's Match", |a| has(a, "1 match"));

    // The keyboard out of the Search field, or ⌘C is the field's.
    app.press("id:msg-20").unwrap();
    settle(&mut app, 400);
    // The text of the line selected, from its end to its start.
    let c = app.screen().layout("id:inspector-piece-20-0").unwrap().expect("the line shows").bounds.center();
    app.drag("id:inspector-piece-20-0", point(Points(-2000.0 - c.x.0), Points(-2000.0 - c.y.0)), Default::default()).unwrap();
    settle(&mut app, 900);
    app.press_key("mod+c").unwrap();
    settle(&mut app, 100);
    assert_eq!(app.screen().clipboard().unwrap_or_default(), line(19).trim_end(), "the text is selected");
    app.set_clipboard(None);

    for batch in 0..3 {
        let from = 20 + batch * 3;
        take_spans();
        fake.grow(APP, &(from..from + 3).map(line).collect::<String>());
        // The Search takes in the new rows.
        let found = format!("{} matches", 4 + batch * 3);
        until(&mut app, "the batch searched", |a| has(a, &found));
        settle(&mut app, 900);
        let spans = take_spans();
        assert_eq!(runs(&spans, "inspector.body"), 0, "batch {batch}: the Inspector's text: {spans:?}");
        assert_eq!(runs(&spans, "search.compile"), 0, "batch {batch}: the Search compiled again: {spans:?}");
    }
    app.press_key("mod+c").unwrap();
    settle(&mut app, 100);
    assert_eq!(app.screen().clipboard().unwrap_or_default(), line(19).trim_end(), "the text is selected still");

    // The Matches in the rows that came are painted.
    if shows(&app, "live-follow") {
        app.press("id:live-follow").unwrap();
    }
    until(&mut app, "the new rows painted", |a| span(a, "hit-28-0"));

    // Another Search makes the text again, with its Matches.
    settle(&mut app, 900);
    assert!(!span(&app, "inspector-hit-0"), "no Match in the current line");
    take_spans();
    search_with_inspector(&mut app, "api");
    let spans = take_spans();
    assert!(runs(&spans, "inspector.body") >= 1, "another Search: {spans:?}");
    assert!(span(&app, "inspector-hit-0"), "{:?}", texts(&app));
    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

/// An OTLP line of two records, `n.0` and `n.1`, of the resource `api` and the scope `http`.
fn records(n: usize) -> String {
    let record = |k: usize| format!(r#"{{"timeUnixNano":"{}000000000","severityText":"INFO","body":{{"stringValue":"said {n}.{k}"}}}}"#, 1_796_724_000 + n * 2 + k);
    let resource = r#"{"attributes":[{"key":"service.name","value":{"stringValue":"api"}}]}"#;
    format!("{{\"resourceLogs\":[{{\"resource\":{resource},\"scopeLogs\":[{{\"scope\":{{\"name\":\"http\"}},\"logRecords\":[{},{}]}}]}}]}}\n", record(0), record(1))
}

#[test]
fn a_live_batch_with_a_search_leaves_the_resource_and_scope_alone() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_batch_around_{}", std::process::id()));
    const OTLP: &str = "/var/log/api/otlp.jsonl";
    let (mut app, fake) = start(&root, OTLP, &(0..4).map(records).collect::<String>(), 1400.0);
    follow(&mut app, OTLP, "otlp.jsonl");
    until(&mut app, "following", |a| shows(a, "row-7"));
    app.press_key("mod+i").unwrap();
    settle(&mut app, 200);
    app.press("id:msg-1").unwrap();
    until(&mut app, "the resource and scope", |a| shows(a, "inspector-resource-0") && shows(a, "inspector-scope-0"));
    // In every resource, so in every record.
    search_with_inspector(&mut app, "service.name");
    until(&mut app, "the Match in the resource", |a| span(a, "inspector-around-hit-0"));
    settle(&mut app, 900);

    for batch in 0..3 {
        take_spans();
        fake.grow(OTLP, &records(4 + batch));
        // The current line is the first of the records found.
        let found = format!("1 of {}", 10 + batch * 2);
        until(&mut app, "the batch searched", |a| has(a, &found));
        settle(&mut app, 900);
        let spans = take_spans();
        assert_eq!(runs(&spans, "inspector.body"), 0, "batch {batch}: the record: {spans:?}");
        assert_eq!(runs(&spans, "inspector.around"), 0, "batch {batch}: its resource and scope: {spans:?}");
    }

    // Another Search paints them again.
    take_spans();
    search_with_inspector(&mut app, "http");
    let spans = take_spans();
    assert!(runs(&spans, "inspector.around") >= 1, "another Search: {spans:?}");
    assert!(span(&app, "inspector-around-hit-0"), "{:?}", texts(&app));
    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}
