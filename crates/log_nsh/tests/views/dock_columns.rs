//! The Filter and the Scope choose columns the same way (headless): a card per column in the same order, Message
//! last, a column with too many values listed but closed, and a × that clears a card's conditions and leaves the card.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

const FIELDS: usize = 40;

/// 1 100 lines: `req` differs on each, and 40 fields of two values each.
fn log() -> String {
    let mut s = String::new();
    for i in 0..1100 {
        let level = if i % 2 == 0 { "INFO" } else { "ERROR" };
        write!(s, r#"{{"time":"2026-12-08T10:{:02}:{:02}.000Z","level":"{level}","msg":"call {i}","req":"r{i:05}""#, i / 60, i % 60).unwrap();
        for f in 0..FIELDS {
            write!(s, r#","f{f:02}":"v{}""#, i % 2).unwrap();
        }
        s.push_str("}\n");
    }
    s
}

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn has(app: &Headless, t: &str) -> bool {
    app.screen().texts().into_iter().any(|x| x == t)
}

fn until(app: &mut Headless, what: &str, ok: impl Fn(&Headless) -> bool) {
    for _ in 0..80 {
        if ok(app) {
            return;
        }
        app.wait(Duration::from_millis(50)).unwrap();
    }
    panic!("never: {what}: {:?}", app.screen().texts());
}

/// The columns of the panel of `prefix`, from the top.
fn columns(app: &Headless, prefix: &str) -> Vec<String> {
    let mut keys: Vec<String> = ["source", "log_name", "level", "module", "req", "message"].map(String::from).to_vec();
    keys.extend((0..FIELDS).map(|f| format!("f{f:02}")));
    let mut out: Vec<(String, f32)> = keys.into_iter().filter_map(|k| app.screen().layout(&format!("id:{prefix}island-{k}")).unwrap().map(|l| (k, l.bounds.origin.y.0))).collect();
    out.sort_by(|a, b| a.1.total_cmp(&b.1));
    out.into_iter().map(|(k, _)| k).collect()
}

/// The head of a card: left, top, width.
fn place(app: &Headless, id: &str) -> (f32, f32, f32) {
    let b = app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} not shown")).bounds;
    (b.origin.x.0, b.origin.y.0, b.size.width.0)
}

#[test]
fn the_filter_and_the_scope_list_the_same_cards_and_a_cross_clears_one() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_dock_columns_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("calls.log");
    std::fs::write(&path, log()).unwrap();
    // SAFETY: tests take `serial()`, and this is set before the engine starts.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(Some(path));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    until(&mut app, "the Filter's cards", |a| shows(a, "fcol-f39"));

    let filter = columns(&app, "f");
    assert!(filter.len() >= FIELDS + 3 && filter.contains(&"req".to_string()), "{filter:?}");
    assert_eq!(filter.last().map(String::as_str), Some("message"));
    assert!(!shows(&app, "filter-by-column") && !filter.contains(&"source".to_string()));

    let start = Instant::now();
    app.press("id:panel-scope").unwrap();
    until(&mut app, "the Scope's cards", |a| shows(a, "scol-f39"));
    println!("{} cards in {:?}", filter.len(), start.elapsed());
    assert_eq!(columns(&app, "s"), filter, "the same columns in the same order");

    // In both: too many values to list. A press says why and does not open the card.
    for (panel, p) in [("panel-filter", "f"), ("panel-scope", "s")] {
        app.press(&format!("id:{panel}")).unwrap();
        until(&mut app, "its cards", |a| shows(a, &format!("{p}col-req")));
        assert!(has(&app, "over 1000 values"));
        app.press(&format!("id:{p}col-req")).unwrap();
        until(&mut app, "says why", |a| has(a, "Too many values to filter (at most 1000). Search for it instead."));
        assert!(!shows(&app, &format!("{p}find-req")));

        // The × shows with a condition, moves nothing, and clears it; the card stays, open, with the keyboard focus.
        let head = place(&app, &format!("{p}col-level"));
        assert!(!shows(&app, &format!("{p}clear-level")));
        app.press(&format!("id:{p}col-level")).unwrap();
        let error = format!("{p}val-level-error");
        until(&mut app, "its values", |a| shows(a, &error));
        app.press(&format!("id:{error}")).unwrap();
        until(&mut app, "the ×", |a| shows(a, &format!("{p}clear-level")) && has(a, "1 on"));
        assert_eq!(place(&app, &format!("{p}col-level")), head, "{p}: nothing moves");
        // Back from the first value's field: the field, the ×.
        app.type_text(&format!("id:{p}find-level"), " ").unwrap();
        app.press_key("shift+tab").unwrap();
        app.press_key("space").unwrap();
        until(&mut app, "cleared", |a| !shows(a, &format!("{p}clear-level")) && !has(a, "1 on"));
        assert!(shows(&app, &format!("{p}col-level")), "the card stays");
        app.wait(Duration::from_millis(200)).unwrap();
        assert!(shows(&app, &format!("{p}find-level")), "still open");
        app.press_key("space").unwrap();
        until(&mut app, "the head has the focus: Space folds the card", |a| !shows(a, &format!("{p}find-level")));
        // ⌘Z puts the condition back.
        app.press_key("mod+z").unwrap();
        until(&mut app, "Undo", |a| shows(a, &format!("{p}clear-level")) && has(a, "1 on"));
        app.press(&format!("id:{p}clear-level")).unwrap();
        until(&mut app, "cleared again", |a| !shows(a, &format!("{p}clear-level")));
    }

    // "Focus on …" from a cell opens the column's card in the Filter.
    app.press("id:panel-filter").unwrap();
    until(&mut app, "the Filter", |a| shows(a, "fcol-level"));
    assert!(!shows(&app, "ffind-level") && !shows(&app, "fclear-level"));
    app.hover("id:cell-level-2").unwrap();
    app.right_click("id:cell-level-2").unwrap();
    app.wait(Duration::from_millis(150)).unwrap();
    let menu: Vec<String> = app.menu().unwrap_or_default().into_iter().map(|e| e.label.to_string()).collect();
    let item = menu.iter().find(|l| l.starts_with("Focus on level")).unwrap_or_else(|| panic!("{menu:?}")).clone();
    app.choose_menu_item(&item).unwrap();
    until(&mut app, "the card open", |a| shows(a, "ffind-level") && shows(a, "fclear-level"));
}
