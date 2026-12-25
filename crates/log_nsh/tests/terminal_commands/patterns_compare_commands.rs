//! What an agent does and reads in the Bottom View's groups and in Compare (mcp-parity 08, 09, 11),
//! headless (`nsh-testing`): a group moved, a Focus Tab copied, the patterns of a log and New since of the
//! user's tab, two Runs compared with every difference, the values that differ on equal lines included.

use crate::agent_commands::{off_ui, run};
use log_nsh::mcp::view_testing as vt;
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use serde_json::{Value, json};
use std::time::Duration;

const LOG: &str = "\
2026-12-08 10:00:00.000 INFO api START checkout
2026-12-08 10:00:01.000 INFO api cart loaded items=3
2026-12-08 10:00:02.000 INFO api payment accepted
2026-12-08 10:01:00.000 INFO api START checkout
2026-12-08 10:01:01.000 INFO api cart loaded items=5
2026-12-08 10:01:03.000 ERROR api gateway timeout
";

fn ok(app: &mut Headless, view: Option<u32>, id: &str, args: Value) -> Value {
    run(app, view, id, args.clone()).unwrap_or_else(|e| panic!("{id} {args} on {view:?}: {e}"))
}

fn err(app: &mut Headless, view: Option<u32>, id: &str, args: Value) -> String {
    match run(app, view, id, args.clone()) {
        Ok(v) => panic!("{id} {args} on {view:?} ran: {v}"),
        Err(e) => e,
    }
}

/// Runs `id` again until `done` takes its answer, and gives that.
fn until_ok(app: &mut Headless, view: Option<u32>, id: &str, args: Value, done: impl Fn(&Value) -> bool) -> Value {
    let mut last = Value::Null;
    for _ in 0..80 {
        last = ok(app, view, id, args.clone());
        if done(&last) {
            return last;
        }
        app.wait(Duration::from_millis(50)).unwrap();
    }
    panic!("{id} never got there: {last}");
}

fn has(app: &Headless, t: &str) -> bool {
    app.screen().texts().into_iter().any(|x| x == t)
}

#[test]
fn an_agent_works_in_the_bottom_view_and_reads_a_comparison() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_patterns_compare_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let log = root.join("checkout.log");
    std::fs::write(&log, LOG).unwrap();
    // SAFETY: set before the engine starts, behind `serial`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(Some(log.clone()));
    vt::enable();
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    app.wait(Duration::from_millis(1500)).unwrap();
    let space = off_ui(&mut app, vt::shown_space()).expect("a log tab shows");
    let agent = Some(off_ui(&mut app, vt::open_agent_tab(1, space)).expect("an Agent Tab"));
    app.wait(Duration::from_millis(500)).unwrap();

    // ----- 08: a group in a column of its own; a Focus Tab copied -------------------
    let columns = |l: &Value| l["columns"].as_array().map_or(0, Vec::len);
    let out = ok(&mut app, None, "bottom_view.move", json!({ "tab": "patterns", "to": "right" }));
    assert_eq!(columns(&out), 2, "{out}");
    assert_eq!(out["columns"][1]["groups"], json!(["patterns"]), "{out}");
    assert!(err(&mut app, None, "bottom_view.move", json!({ "tab": "patterns", "to": "column" })).contains("needs `group`"));
    let out = ok(&mut app, None, "bottom_view.move", json!({ "tab": "patterns", "to": "bottom" }));
    assert_eq!(columns(&out), 1, "{out}");
    ok(&mut app, agent, "focus_pane.find", json!({ "text": "cart" }));
    let out = ok(&mut app, agent, "focus_tab.duplicate", Value::Null);
    assert_eq!((out["tab"].as_u64(), out["open"].as_u64()), (Some(2), Some(2)), "{out}");
    assert_eq!(off_ui(&mut app, vt::focus_tabs(agent)).0[1].1, "cart");

    // ----- 09: the patterns, on the Agent Tab ----------------------------------------
    let out = until_ok(&mut app, agent, "patterns.list", json!({ "since": "10:01:02" }), |v| v["ready"] == true);
    assert_eq!((out["patterns"].as_u64(), out["lines"].as_u64()), (Some(4), Some(6)), "{out}");
    let item = |text: &str| out["items"].as_array().unwrap().iter().find(|i| i["text"].as_str().unwrap().contains(text)).cloned().unwrap_or_else(|| panic!("no {text}: {out}"));
    let cart = item("cart loaded");
    assert_eq!((&cart["count"], &cart["first_row"], &cart["last_row"], &cart["new"]), (&json!(2), &json!(1), &json!(4), &json!(false)), "{cart}");
    assert_eq!(item("gateway timeout")["new"], true);
    let out = ok(&mut app, agent, "patterns.values", json!({ "id": cart["id"] }));
    let values: Vec<&str> = out["slots"][0]["values"].as_array().unwrap().iter().filter_map(|v| v["value"].as_str()).collect();
    assert!(values.iter().any(|v| v.contains('3')) && values.iter().any(|v| v.contains('5')), "{out}");
    let out = ok(&mut app, agent, "patterns.go", json!({ "id": cart["id"], "to": "last" }));
    assert_eq!(out["selected"], 4, "{out}");

    // New since of the user's tab: the tab shows, narrowed; then all with the new ones marked; then cleared.
    assert!(err(&mut app, agent, "patterns.since", json!({ "since": "10:01:02" })).contains("tab shown"));
    assert!(err(&mut app, None, "patterns.since", Value::Null).contains("give `since` or `from`"));
    assert!(err(&mut app, None, "patterns.since", json!({ "since": "zzz" })).contains("not a time"));
    assert!(err(&mut app, None, "patterns.since", json!({ "from": "break" })).contains("no Break"));
    let out = ok(&mut app, None, "patterns.since", json!({ "since": "10:01:02" }));
    assert_eq!(out, json!({ "since": "10:01:02", "only_new": true }));
    app.wait(Duration::from_millis(1500)).unwrap();
    assert!(has(&app, "New since 10:01:02") && has(&app, "1 of 4 patterns"), "{:?}", app.screen().texts());
    off_ui(&mut app, vt::select(None, 5));
    ok(&mut app, None, "patterns.since", json!({ "from": "line", "only_new": false }));
    app.wait(Duration::from_millis(500)).unwrap();
    assert!(has(&app, "New since 10:01:03") && has(&app, "4 patterns in 6 lines"), "{:?}", app.screen().texts());
    ok(&mut app, None, "patterns.since", json!({ "since": "" }));
    app.wait(Duration::from_millis(500)).unwrap();
    assert!(has(&app, "New since…"), "{:?}", app.screen().texts());

    // ----- 11: the Runs, then every difference ---------------------------------------
    let runs = ok(&mut app, None, "compare.runs", json!({ "space": space, "keyword": "START" }));
    assert_eq!((&runs["total"], &runs["runs"][1]["has_error"]), (&json!(2), &json!(true)), "{runs}");
    assert_eq!(runs["defaults"], json!({ "left_run": 1, "right_run": 2 }));
    let id = ok(&mut app, None, "compare.new", json!({ "keyword": "START", "left_run": 1, "right_run": 2, "left": space }))["compare"].clone();
    let out = until_ok(&mut app, None, "compare.diff", json!({ "compare": id }), |v| v["phase"] == "ready");
    // One stretch of differences: "payment accepted" on the left only, "gateway timeout" on the right only.
    assert_eq!((&out["differences"], &out["value_differences"]), (&json!(1), &json!(1)), "{out}");
    let kinds: Vec<&str> = out["page"][0]["rows"].as_array().unwrap().iter().filter_map(|r| r["kind"].as_str()).collect();
    assert!(kinds.len() == 2 && kinds.contains(&"left_only") && kinds.contains(&"right_only"), "{out}");
    let out = ok(&mut app, None, "compare.diff", json!({ "compare": id, "values": true }));
    assert_eq!((&out["page"][0]["row"], &out["page"][0]["values"], &out["next_from"]), (&json!(1), &json!([["3", "5"]]), &Value::Null), "{out}");
    let out = ok(&mut app, None, "compare.update", json!({ "compare": id }));
    assert_eq!(out["compare"], id, "{out}");
    let _ = std::fs::remove_dir_all(&root);
}
