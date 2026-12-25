//! What an agent reads of a View (`get_state`, `read_rows` with `decor`) after it did what the user does there by hand
//! (mcp-parity 01, 02, 04), headless: Matches stepped through, the Search history, Markers and Text Highlights on text
//! it names, Highlight Rules moved, Highlight Templates, a column's width, the Line Selection, the Inspector, Undo.

use log_nsh::mcp::rows::{ReadRows, testing as rows};
use log_nsh::mcp::view_testing as vt;
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use serde_json::{Value, json};
use std::time::Duration;

// "payment" in rows 0, 1 and 3; WARN at row 1, ERROR at rows 3 and 5.
const LOG: &str = "2026-12-08 10:00:01.000 INFO api starting payment service\n\
2026-12-08 10:00:02.000 WARN api payment timeout on gateway\n\
2026-12-08 10:00:03.000 INFO api checkout ok\n\
2026-12-08 10:00:04.000 ERROR billing payment refused\n\
2026-12-08 10:00:05.000 INFO api timeout talking to cache\n\
2026-12-08 10:00:06.000 ERROR billing code 503 from upstream\n";

/// Runs `f` on a tokio runtime in its own thread while the app keeps going (as the server's handlers run).
fn off_ui<R: Send + 'static>(app: &mut Headless, f: impl Future<Output = R> + Send + 'static) -> R {
    let t = std::thread::spawn(move || tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap().block_on(f));
    while !t.is_finished() {
        app.wait(Duration::from_millis(20)).unwrap();
    }
    t.join().unwrap()
}

/// Command `id` on the user's tab, as an agent.
fn ok(app: &mut Headless, id: &'static str, args: Value) -> Value {
    off_ui(app, async move { vt::run_command(None, id, args.clone()).await.unwrap_or_else(|e| panic!("{id} {args}: {e}")) })
}

fn state(app: &mut Headless, args: Value) -> Value {
    off_ui(app, async move { vt::get_state(args.clone()).await.unwrap_or_else(|e| panic!("get_state {args}: {e}")) })
}

/// What row `n` carries, as `read_rows` with `decor` gives it.
fn decor(app: &mut Headless, n: u64) -> Value {
    let a = ReadRows { target: Some("user".into()), from_row: n, count: 1, decor: true, ..Default::default() };
    off_ui(app, rows::read_rows(a)).unwrap()["rows"][0]["decor"].clone()
}

/// Asks `get` until `done`, 4 s at most.
fn until(app: &mut Headless, what: &str, mut get: impl FnMut(&mut Headless) -> Value, done: impl Fn(&Value) -> bool) -> Value {
    let mut last = Value::Null;
    for _ in 0..80 {
        last = get(app);
        if done(&last) {
            return last;
        }
        app.wait(Duration::from_millis(50)).unwrap();
    }
    panic!("never: {what}: {last}");
}

#[test]
fn an_agent_reads_what_it_did_on_a_view() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_agent_reads_view_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    let path = root.join("api.log");
    std::fs::write(&path, LOG).unwrap();
    std::fs::write(root.join("cfg/history.tsv"), "search\t0\ttimeout\nsearch\t0\trefused\nfind\t0\tcache\n").unwrap();
    // SAFETY: set before the engine starts; the tests take turns (`serial`).
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(Some(path));
    vt::enable();
    rows::enable();
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1300.0), height: Points(860.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    // The window is up before the first call: it starts the bridges.
    app.wait(Duration::from_millis(1500)).unwrap();
    let app = &mut app;
    let first = until(app, "the log is read", |a| state(a, json!({})), |s| s["view"]["rows"] == 6);
    assert_eq!((&first["view"]["levels"]["errors"], &first["view"]["levels"]["warnings"]), (&json!(2), &json!(1)), "{first}");

    // ----- Search: its Matches one by one, their rows, the position; the history.
    off_ui(app, vt::select(None, 2));
    ok(app, "search.find", json!({ "text": "payment" }));
    until(app, "3 Matches", |a| state(a, json!({})), |s| s["view"]["search"]["matches"] == 3 && s["view"]["search"]["searching"] == false);
    let out = ok(app, "search.next_match", Value::Null);
    assert_eq!((&out["row"], &out["position"]), (&json!(3), &json!("3 of 3")), "{out}");
    let out = ok(app, "search.prev_match", Value::Null);
    assert_eq!((&out["row"], &out["position"]), (&json!(1), &json!("2 of 3")), "{out}");
    let s = state(app, json!({ "include": ["search_hits", "history"], "from_hit": 1 }));
    assert_eq!(s["view"]["search"]["position"], "2 of 3", "{s}");
    let hits: Vec<_> = s["search_hits"]["rows"].as_array().unwrap().iter().map(|r| r["row"].as_u64().unwrap()).collect();
    assert_eq!((hits, &s["search_hits"]["total"]), (vec![1, 3], &json!(3)), "{s}");
    assert_eq!((&s["history"]["search"][1]["text"], &s["history"]["focus_find"][0]["text"]), (&json!("refused"), &json!("cache")), "{s}");
    let out = ok(app, "search.use_history", json!({ "index": 1 }));
    assert_eq!((&out["used"]["text"], &out["history"][0]["text"]), (&json!("refused"), &json!("refused")), "{out}");
    assert_eq!(off_ui(app, vt::seen(None)).query, "refused");
    ok(app, "search.remove_history", json!({ "index": 0 }));
    assert!(!ok(app, "search.history", Value::Null).to_string().contains("refused"));
    ok(app, "focus_find.clear_history", Value::Null);
    assert_eq!(ok(app, "focus_find.history", Value::Null)["history"], json!([]));
    ok(app, "search.clear", Value::Null);

    // ----- A Marker on text it names (no selection), found again from another row, and taken back.
    let out = ok(app, "marker.add", json!({ "row": 3, "text": "refused", "color": "Green" }));
    let (from, to) = (out["from"].clone(), out["to"].clone());
    let d = decor(app, 3);
    assert_eq!((&d["markers"][0]["start"], &d["markers"][0]["end"], &d["markers"][0]["by"]), (&from, &to, &json!("test")), "{d}");
    off_ui(app, vt::select(None, 0));
    assert_eq!(ok(app, "navigate.next_marker", Value::Null)["selected"], 3);
    let s = state(app, json!({}));
    assert_eq!(s["undo"]["area"], "marks", "{s}");
    let depth = s["undo"]["depth"].as_u64().unwrap();
    assert_eq!(ok(app, "edit.undo", Value::Null)["steps_left"], depth - 1);
    assert_eq!(decor(app, 3)["markers"], Value::Null);
    // The same bytes instead of the text.
    let out = ok(app, "highlight.color", json!({ "row": 3, "start": from, "end": to, "color": "Pink" }));
    assert_eq!((&out["from"], &out["color"]), (&from, &json!("Pink")), "{out}");

    // ----- A Text Highlight: in every line, off, on, gone.
    ok(app, "highlight.add_everywhere", json!({ "row": 1, "text": "timeout" }));
    assert_eq!(decor(app, 4)["text_highlights"].as_array().map(Vec::len), Some(1));
    ok(app, "highlight.text_on", json!({ "text": "TIMEOUT", "on": false }));
    assert_eq!(decor(app, 4)["text_highlights"], Value::Null);
    let s = state(app, json!({ "include": ["highlight_rules"] }));
    assert_eq!(s["highlight_rules"]["text_highlights"][0]["on"], false, "{s}");
    ok(app, "highlight.text_remove", json!({ "text": "timeout" }));
    let s = state(app, json!({ "include": ["highlight_rules"] }));
    assert_eq!(s["highlight_rules"]["text_highlights"], json!([]), "{s}");

    // ----- A Highlight Rule moved to the top colors its row; the list kept as a Template.
    let id = ok(app, "highlight.add_rule", json!({ "rule": "refused", "color": "Blue" }))["id"].clone();
    ok(app, "highlight.move_rule", json!({ "id": id, "index": 0 }));
    let s = state(app, json!({ "include": ["highlight_rules"] }));
    assert_eq!(s["highlight_rules"]["rules"][0]["id"], id, "{s}");
    until(app, "the rule colors row 3", |a| decor(a, 3), |d| d["rule"]["id"] == id);
    let template = ok(app, "highlight_template.save_as", json!({ "name": "Refusals" }))["id"].clone();
    ok(app, "highlight_template.rename", json!({ "id": template, "name": "Payments" }));
    let s = state(app, json!({ "include": ["highlight_rules"] }));
    assert_eq!((&s["highlight_rules"]["template"]["name"], &s["highlight_rules"]["following"]), (&json!("Payments"), &json!(true)), "{s}");
    assert_eq!(ok(app, "highlight_template.only_here", Value::Null)["following"], false);
    assert_eq!(ok(app, "highlight_template.pick", json!({ "id": template }))["template"]["id"], template);
    ok(app, "highlight_template.delete", json!({ "id": template }));

    // ----- One column's width, by hand and back.
    let level = |s: &Value| s["view"]["columns"]["order"].as_array().unwrap().iter().find(|c| c["key"] == "level").unwrap()["width"].clone();
    ok(app, "columns.set_width", json!({ "column": "LEVEL", "px": 123 }));
    let w = level(&state(app, json!({})));
    assert_eq!(w["px"].as_f64(), Some(123.0), "{w}");
    ok(app, "columns.auto_fit", json!({ "column": "level" }));
    assert_eq!(level(&state(app, json!({}))), "auto");

    // ----- The Line Selection with its Δt, and the Inspector of a row that is not selected.
    ok(app, "navigate.select_rows", json!({ "from": 1, "to": 3 }));
    let s = state(app, json!({ "include": ["inspector"], "row": 5 }));
    assert_eq!((&s["view"]["selection"]["rows"], &s["view"]["selection"]["delta"]["ms"]), (&json!([1, 2, 3]), &json!(2000)), "{s}");
    assert_eq!((&s["inspector"]["row"], s["inspector"]["raw"].as_str()), (&json!(5), LOG.lines().nth(5)), "{s}");
    assert!(s["inspector"]["time_band"].as_array().unwrap().iter().any(|t| t["kind"] == "previous" && t["ms"] == 1000), "{s}");
}
