//! Hiding a value from a cell (headless, `nsh-testing`): the Line Menu on a
//! cell of a Filterable Column offers "Hide level “error”"; choosing it
//! reads the file again under the Scope (the line goes, the chip says so, a
//! note names what is not kept), and ⌘Z puts the Scope back and the line
//! with it. Its own test binary (the open path is one per process).

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::io::Write;
use std::time::Duration;

/// Whether something on screen is labelled `t`: the status bar says its line count in a label, not in text.
fn bar_says(app: &Headless, t: &str) -> bool {
    app.screen().count(&format!("label:{t}")).unwrap_or(0) > 0
}

fn line(i: usize) -> String {
    let level = if i == 4 { "error" } else { "info" };
    format!(r#"{{"ts":"2026-12-08T10:00:{i:02}Z","level":"{level}","msg":"api step {i}","user":"bob{i}"}}"#)
}

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn has(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// From the "Hide lines containing…" field: Saved Scopes, the headers of Log Name and LEVEL, LEVEL's "Find or add value"
/// field and its two values (info, error: the order they had when the card opened).
const TABS_TO_ERROR: usize = 6;

fn menu(app: &Headless) -> Vec<String> {
    app.menu().unwrap_or_default().into_iter().map(|e| e.label.to_string()).collect()
}

#[test]
fn hiding_a_value_from_a_cell_reads_the_file_under_the_scope_and_undo_puts_it_back() {
    let _serial = crate::serial();
    let log: String = (1..=12).map(|i| line(i) + "\n").collect();
    let path = std::env::temp_dir().join(format!("log_nsh_scope_menu_{}.log", std::process::id()));
    std::fs::File::create(&path).unwrap().write_all(log.as_bytes()).unwrap();
    // SAFETY: set before the engine starts, in this test binary's only test.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", std::env::temp_dir().join(format!("log_nsh_scope_menu_cfg_{}", std::process::id()))) };
    log_nsh::set_open_path(Some(path.clone()));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1300.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 1500);
    assert!(bar_says(&app, "12 lines"), "{:?}", texts(&app));
    assert!(!texts(&app).iter().any(|t| t.starts_with("Scope")), "no Scope, no chip: {:?}", texts(&app));

    // A right click on the level of line 4: Hide it from the Scope.
    app.hover("id:cell-level-4").unwrap();
    app.right_click("id:cell-level-4").unwrap();
    settle(&mut app, 150);
    let m = menu(&app);
    assert!(m.iter().any(|l| l == "Hide level “error”") && m.iter().any(|l| l == "Focus on level “error”"), "{m:?}");
    app.choose_menu_item("Hide level “error”").unwrap();
    settle(&mut app, 1500);
    assert!(bar_says(&app, "11 lines"), "the line went: {:?}", texts(&app));
    assert!(texts(&app).iter().any(|t| t == "Scope · 1"), "the chip: {:?}", texts(&app));
    assert!(texts(&app).iter().any(|t| t.starts_with("Not kept from now: level “error”")), "the note: {:?}", texts(&app));

    // Lines appended that the Scope drops, or nothing at all: the chip says the same, so its builder does not run again.
    let builds = log_nsh::scope_chip_builds();
    settle(&mut app, 600);
    assert_eq!(log_nsh::scope_chip_builds(), builds, "an unchanged chip is not built again");

    // The Scope section lists the condition.
    app.press("id:scope-chip").unwrap();
    settle(&mut app, 200);
    assert!(app.screen().count("id:scope-hint").unwrap() == 0, "a file is read again: no warning: {:?}", texts(&app));

    // ⌘Z: the Scope goes and the file is read again, with the line.
    app.press_key("mod+z").unwrap();
    settle(&mut app, 1500);
    assert!(bar_says(&app, "12 lines"), "{:?}", texts(&app));
    assert!(!texts(&app).iter().any(|t| t.starts_with("Scope ·")), "no chip: {:?}", texts(&app));

    // The Scope section lists the values the lines kept have: two presses on `error` hide it (Off → Show → Hide).
    app.press("id:panel-scope").unwrap();
    settle(&mut app, 200);
    app.press("id:scol-level").unwrap();
    settle(&mut app, 200);
    app.press("id:sval-level-error").unwrap();
    settle(&mut app, 1500);
    assert!(bar_says(&app, "1 lines"), "Show: only that line is kept: {:?}", texts(&app));
    app.press("id:sval-level-error").unwrap();
    settle(&mut app, 1500);
    assert!(bar_says(&app, "11 lines"), "Hide: every other line: {:?}", texts(&app));
    assert!(texts(&app).iter().any(|t| t == "Scope · 1"), "{:?}", texts(&app));

    // From the keyboard (ui-behaviors/06): off (a hidden value stays listed though no kept line has it), then Space on the value twice. The first reads the file again;
    // the box keeps the focus through it, so the second goes on from Show to Hide.
    app.press("id:sval-level-error").unwrap();
    settle(&mut app, 1500);
    assert!(bar_says(&app, "12 lines"), "Off: {:?}", texts(&app));
    app.type_text("id:scope-add-text", " ").unwrap();
    let error_box = |a: &Headless| a.screen().accessibility_state("label:error").unwrap().checked == Some(nsh_core::Checked::True);
    for _ in 0..TABS_TO_ERROR {
        app.press_key("tab").unwrap();
    }
    app.press_key("space").unwrap();
    settle(&mut app, 1500);
    assert!(error_box(&app), "Space ticks error: {:?}", texts(&app));
    assert!(bar_says(&app, "1 lines"), "Space: Show: {:?}", texts(&app));
    app.press_key("space").unwrap();
    settle(&mut app, 1500);
    assert!(bar_says(&app, "11 lines"), "Space again: Hide: {:?}", texts(&app));

    // Saved Scopes: save these conditions as "Quiet", clear them, apply "Quiet" and the line goes again.
    assert!(app.screen().accessibility_state("id:scope-saved").unwrap().has_popup, "it says that it opens a menu");
    app.press("id:scope-saved").unwrap();
    settle(&mut app, 150);
    assert_eq!(menu(&app), vec!["Save current Scope…"]);
    app.choose_menu_item("Save current Scope…").unwrap();
    settle(&mut app, 150);
    app.type_text("id:scope-name", "Quiet").unwrap();
    app.press_key("enter").unwrap();
    settle(&mut app, 300);
    assert!(texts(&app).iter().any(|t| t.starts_with("Saved Scope “Quiet” saved")), "{:?}", texts(&app));
    app.press("id:scope-clear-all").unwrap();
    settle(&mut app, 1500);
    assert!(bar_says(&app, "12 lines"), "{:?}", texts(&app));
    app.press("id:scope-saved").unwrap();
    settle(&mut app, 150);
    assert_eq!(menu(&app)[1], "Quiet > Apply", "{:?}", menu(&app));
    app.choose_menu_item("Quiet > Apply").unwrap();
    settle(&mut app, 1500);
    assert!(bar_says(&app, "11 lines"), "applied: {:?}", texts(&app));
    // ⌘Z takes the Apply back.
    app.press_key("mod+z").unwrap();
    settle(&mut app, 1500);
    assert!(bar_says(&app, "12 lines"), "{:?}", texts(&app));
}
