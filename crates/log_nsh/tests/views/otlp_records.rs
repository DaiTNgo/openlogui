//! Record Rows (headless, `nsh-testing`; ticket otlp-records/03): the Gutter gives a line's number once, on the
//! first of its rows shown (with and without a Scope, by time, in a Focus Tab), and each row's label says which
//! record it is; the Inspector shows the record and, once, the resource and scope of its line.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size, point};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::{Path, PathBuf};
use std::time::Duration;

const API: &str = r#"{"attributes":[{"key":"service.name","value":{"stringValue":"api"}}]}"#;
const WEB: &str = r#"{"attributes":[{"key":"service.name","value":{"stringValue":"web"}}]}"#;
const SCOPE: &str = r#"{"name":"http"}"#;

/// A record of second `second` past 15:46:00 UTC.
fn record(second: u32, severity: &str, body: &str) -> String {
    format!(r#"{{"timeUnixNano":"{}000000000","severityText":"{severity}","body":{{"stringValue":"{body}"}}}}"#, 1_765_899_960u64 + second as u64)
}

fn resource(resource: &str, records: &[String]) -> String {
    format!(r#"{{"resource":{resource},"scopeLogs":[{{"scope":{SCOPE},"logRecords":[{}]}}]}}"#, records.join(","))
}

fn request(resources: &[String]) -> String {
    format!(r#"{{"resourceLogs":[{}]}}"#, resources.join(","))
}

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn has(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
}

fn count(app: &Headless, sel: &str) -> usize {
    app.screen().count(sel).unwrap_or(0)
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// The number in the gutter of row `row` (`pre`: "fp-" for the Focus Tab's) is `said`.
fn numbered(app: &Headless, pre: &str, row: usize, said: &str) -> bool {
    count(app, &format!("id:{pre}gutter-{row} >> text:{said}")) > 0
}

/// Whether a gutter is labelled as record `record` of `of` of line `line`.
fn labelled(app: &Headless, line: usize, record: u32, of: u32) -> bool {
    count(app, &format!("label:Line {line}, record {record} of {of}. Click, drag or Shift-click to select lines")) > 0
}

fn folder(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("log_nsh_otlp_records_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    root
}

fn write(path: &Path, lines: &[String]) {
    std::fs::write(path, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
}

/// The app on `log`, with the config folder under `root`.
fn start(root: &Path, log: PathBuf) -> Headless {
    // SAFETY: set before the engine starts, behind `serial`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(Some(log));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    // Wide: the middle of a text frame, where a drag starts, is past the end of its text.
    config.viewport = Size { width: Points(2400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 1500);
    app
}

/// Three records of line 1 (two of `api`, one of `web`), one record on line 2, two on line 3.
fn log(root: &Path) -> PathBuf {
    let path = root.join("api.json");
    write(
        &path,
        &[
            request(&[resource(API, &[record(1, "ERROR", "keep a"), record(2, "INFO", "drop b")]), resource(WEB, &[record(3, "ERROR", "keep c")])]),
            request(&[resource(API, &[record(4, "INFO", "keep d")])]),
            request(&[resource(API, &[record(5, "INFO", "drop e"), record(6, "INFO", "keep f")])]),
        ],
    );
    path
}

#[test]
fn a_line_is_numbered_once_in_the_main_view_and_in_a_focus_tab() {
    let _serial = crate::serial();
    let root = folder("numbers");
    let mut app = start(&root, log(&root));
    for (row, said) in [(1, "1"), (4, "2"), (5, "3")] {
        assert!(numbered(&app, "", row, said), "row {row}: {:?}", texts(&app));
    }
    for (row, line) in [(2, "1"), (3, "1"), (6, "3")] {
        assert!(!numbered(&app, "", row, line), "row {row} says its line again");
        assert_eq!(count(&app, &format!("id:gutter-{row}")), 1, "it keeps its gutter");
    }
    for (line, record, of) in [(1, 1, 3), (1, 2, 3), (1, 3, 3), (3, 2, 2)] {
        assert!(labelled(&app, line, record, of), "line {line}, record {record}");
    }

    // A Focus Tab without the first record of line 3: its second is the first shown.
    app.press_key("mod+j").unwrap();
    settle(&mut app, 200);
    app.type_text("id:search", "keep").unwrap();
    settle(&mut app, 600);
    for (row, said) in [(1, "1"), (4, "2"), (6, "3")] {
        assert!(numbered(&app, "fp-", row, said), "row {row}: {:?}", texts(&app));
    }
    assert_eq!(count(&app, "id:fp-gutter-3"), 1, "{:?}", texts(&app));
    assert!(!numbered(&app, "fp-", 3, "1"), "the row above it in the tab is of its line");
    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_scope_leaves_the_numbers_of_the_file() {
    let _serial = crate::serial();
    let root = folder("scope");
    let path = root.join("api.json");
    write(
        &path,
        &[
            request(&[resource(API, &[record(1, "ERROR", "a"), record(2, "INFO", "b"), record(3, "ERROR", "c")])]),
            request(&[resource(API, &[record(4, "INFO", "d")])]),
            request(&[resource(API, &[record(5, "ERROR", "e")])]),
        ],
    );
    // The ★ of Auto-detect hides INFO.
    std::fs::write(
        root.join("cfg/saved_scopes.json"),
        r#"{"formats":{"auto-detect":{"default":1,"scopes":[{"id":1,"name":"Quiet","scope":{"columns":[{"column":"level","values":[],"custom":[],"hidden":["info"]}]}}]}},"next_id":1}"#,
    )
    .unwrap();
    let mut app = start(&root, path);
    settle(&mut app, 1000);
    assert!(numbered(&app, "", 1, "1") && numbered(&app, "", 3, "3"), "{:?}", texts(&app));
    assert!(!numbered(&app, "", 2, "1"), "{:?}", texts(&app));
    assert!(labelled(&app, 1, 3, 3), "the records dropped are counted");
    assert_eq!(count(&app, "id:gutter-4"), 0);
    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_line_split_by_time_is_numbered_again() {
    let _serial = crate::serial();
    let root = folder("time");
    let (first, second) = (root.join("api.json"), root.join("other.log"));
    write(&first, &[request(&[resource(API, &[record(1, "INFO", "early"), record(5, "INFO", "late")])])]);
    write(&second, &["2025-12-16 15:46:03.000 INFO api between".to_string()]);
    let mut app = start(&root, first);
    assert!(numbered(&app, "", 1, "1") && !numbered(&app, "", 2, "1"), "{:?}", texts(&app));
    app.right_click("id:space-1").unwrap();
    settle(&mut app, 100);
    app.choose_menu_item("Add files…").unwrap();
    settle(&mut app, 200);
    app.type_text("id:pk-input", &second.display().to_string()).unwrap();
    settle(&mut app, 300);
    app.submit("id:pk-input").unwrap();
    settle(&mut app, 1500);
    // early, between, late.
    assert_eq!(count(&app, "id:gutter-3"), 1, "{:?}", texts(&app));
    assert!(numbered(&app, "", 1, "1") && numbered(&app, "", 2, "1") && numbered(&app, "", 3, "1"), "{:?}", texts(&app));
    assert!(labelled(&app, 1, 2, 2));
    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_inspector_shows_the_record_then_resource_and_scope_once() {
    let _serial = crate::serial();
    let root = folder("inspector");
    let mut app = start(&root, log(&root));
    let heads = |app: &Headless| (count(app, "id:inspector-resource-head"), count(app, "id:inspector-scope-head"));
    let said = |app: &Headless, line: usize, record: u32, of: u32| count(app, &format!("id:inspector >> text:Line {line}, record {record} of {of}")) > 0;

    app.press("id:msg-1").unwrap();
    app.press_key("mod+i").unwrap();
    settle(&mut app, 600);
    assert!(said(&app, 1, 1, 3), "{:?}", texts(&app));
    assert_eq!(heads(&app), (1, 1), "{:?}", texts(&app));
    assert!(has(&app, API) && has(&app, SCOPE) && has(&app, &record(1, "ERROR", "keep a")), "{:?}", texts(&app));
    let y = |id: &str| app.screen().layout(&format!("id:{id}")).unwrap().unwrap().bounds.origin.y.0;
    assert!(y("inspector-row-1") < y("inspector-resource-head") && y("inspector-resource-head") < y("inspector-scope-head"), "the record first");

    // Selecting all of the resource copies it as the file has it.
    let c = app.screen().layout("id:inspector-resource-0").unwrap().unwrap().bounds.center();
    app.drag("id:inspector-resource-0", point(Points(-2000.0 - c.x.0), Points(-2000.0 - c.y.0)), Default::default()).unwrap();
    settle(&mut app, 100);
    app.press_key("mod+c").unwrap();
    settle(&mut app, 100);
    assert_eq!(app.screen().clipboard().unwrap_or_default(), API);

    // Another record of the line: said once still.
    app.press("id:msg-2").unwrap();
    settle(&mut app, 600);
    assert!(said(&app, 1, 2, 3) && heads(&app) == (1, 1) && has(&app, API), "{:?}", texts(&app));
    // One under another resource of the same line.
    app.press("id:msg-3").unwrap();
    settle(&mut app, 600);
    assert!(said(&app, 1, 3, 3) && heads(&app) == (1, 1) && has(&app, WEB) && !has(&app, API), "{:?}", texts(&app));

    // Pretty lays out both.
    assert_eq!((count(&app, "id:inspector-resource-1"), count(&app, "id:inspector-scope-1")), (0, 0));
    app.press("id:inspector-pretty").unwrap();
    settle(&mut app, 300);
    assert!(count(&app, "id:inspector-resource-1") == 1 && count(&app, "id:inspector-scope-1") == 1, "{:?}", texts(&app));

    // A line of one record has it all in its text.
    app.press("id:msg-4").unwrap();
    settle(&mut app, 600);
    assert_eq!(heads(&app), (0, 0), "{:?}", texts(&app));
    assert_eq!(count(&app, "id:inspector-record"), 0);
    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

/// A Bookmark on a record is on that record again when its Log Space is opened again (ticket otlp-records/05).
#[test]
fn a_bookmark_stays_on_its_record() {
    let _serial = crate::serial();
    let root = folder("bookmark");
    let mut app = start(&root, log(&root));
    app.press("id:bottom-view").unwrap();
    settle(&mut app, 200);
    app.press("id:gutter-3").unwrap();
    app.press_key("b").unwrap();
    settle(&mut app, 1200);
    log_core::files::config_file::flush();
    let written: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root.join("cfg/spaces.json")).unwrap()).unwrap();
    assert_eq!(written["spaces"][0]["bookmarks"][0]["at"], serde_json::json!([[1, 3]]), "{written}");
    app.press("id:close-tab-1").unwrap();
    settle(&mut app, 300);
    app.press("id:space-1").unwrap();
    settle(&mut app, 1500);
    // The Bookmarks group, folded to its name until it is asked for.
    app.press_key("mod+shift+b").unwrap();
    settle(&mut app, 300);
    assert_eq!((count(&app, "id:bm-1-line-1-3"), count(&app, "id:bm-card-2")), (1, 0), "{:?}", texts(&app));
    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}
