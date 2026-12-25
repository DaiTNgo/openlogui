//! The Patterns group of the Bottom View (headless, `nsh-testing`; change
//! `line-patterns`): the list of the kinds of message in a Log Space, with
//! counts, level and the sort and Find; choosing a row takes the Main View to
//! its first line; N and ⇧N step through the lines of the chosen pattern;
//! the `∅` values in the details, and Focus on one. Its own test binary: the
//! config folder and the open path are per process.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::Path;
use std::time::Duration;

/// Whether something on screen is labelled `t`: the status bar says its line count in a label, not in text.
fn bar_says(app: &Headless, t: &str) -> bool {
    app.screen().count(&format!("label:{t}")).unwrap_or(0) > 0
}

fn log_text() -> String {
    let mut s = String::new();
    let mut at = 0;
    let mut line = |level: &str, msg: &str| {
        at += 1;
        s.push_str(&format!("2026-12-08 10:00:{:02}.000 {level} api {msg}\n", at));
    };
    line("INFO", "request id=17 took 120 ms");
    line("INFO", "heartbeat ok");
    line("INFO", "request id=18 took 80 ms");
    line("ERROR", "connection to db1 lost");
    line("INFO", "heartbeat ok");
    line("INFO", "request id=19 took 95 ms");
    line("ERROR", "connection to db2 lost");
    line("INFO", "heartbeat ok");
    line("ERROR", "connection to db1 lost");
    s
}

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn has(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
}

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// The Patterns header: "3 patterns in 9 lines" and what follows it.
fn summary(app: &Headless) -> String {
    texts(app).into_iter().find(|t| t.contains("patterns in ") || t.contains("pattern in ")).unwrap_or_default()
}

/// Runs the palette command `id` (its row: `pal-` and the id with `-` for `.`).
fn palette(app: &mut Headless, q: &str, id: &str) {
    app.press_key("mod+k").unwrap();
    settle(app, 200);
    app.clear("id:pal-input").unwrap();
    app.type_text("id:pal-input", q).unwrap();
    settle(app, 150);
    let row = format!("id:pal-{}", id.replace('.', "-"));
    assert!(shows(app, &row), "{q}: {:?}", texts(app));
    app.press(&row).unwrap();
    settle(app, 400);
}

fn start(log: &Path) -> Headless {
    log_nsh::set_open_path(Some(log.to_path_buf()));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 1500);
    assert!(bar_says(&app, "9 lines"), "{:?}", texts(&app));
    app
}

#[test]
fn the_patterns_group() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_patterns_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let log = root.join("api.log");
    std::fs::write(&log, log_text()).unwrap();
    // SAFETY: set before the engine starts, in this test binary's only test.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    let mut app = start(&log);

    // The Bottom View shows, and the Patterns tab is a group of its own, there in every Log Space.
    app.press("id:bottom-view").unwrap();
    settle(&mut app, 200);
    assert!(shows(&app, "id:bv-tab-pat"), "{:?}", texts(&app));
    app.press("id:bv-tab-pat").unwrap();
    settle(&mut app, 1200);
    assert!(shows(&app, "id:patterns"), "{:?}", texts(&app));

    // Three kinds of message and a Pattern per connection: heartbeat (3), request (3), connection lost (3).
    assert!(has(&app, "3 patterns in 9 lines") || has(&app, "3 patterns in 9 lines · counting… 100%"), "{:?}", texts(&app));
    assert!(shows(&app, "id:patterns-row-0") && shows(&app, "id:patterns-row-2") && !shows(&app, "id:patterns-row-3"), "{:?}", texts(&app));
    assert!(has(&app, "ERROR"), "the level of the worst line of a pattern: {:?}", texts(&app));

    // Sorted by Level, the pattern with the ERROR lines comes first.
    app.press("id:patterns-sort-level").unwrap();
    settle(&mut app, 200);
    // Only the list's own texts: the Main View's rows say the same words above it.
    let all: Vec<String> = texts(&app).into_iter().skip_while(|t| t != "When").collect();
    let at = |needle: &str| all.iter().position(|t| t.contains(needle)).unwrap_or_else(|| panic!("{needle}: {all:?}"));
    assert!(at("connection to") < at("heartbeat ok"), "{all:?}");

    // Find narrows the list only, by the pattern's text.
    app.type_text("id:patterns-find", "heartbeat").unwrap();
    settle(&mut app, 200);
    assert!(shows(&app, "id:patterns-row-0") && !shows(&app, "id:patterns-row-1"), "{:?}", texts(&app));
    app.clear("id:patterns-find").unwrap();
    app.type_text("id:patterns-find", "zzz").unwrap();
    settle(&mut app, 200);
    assert!(has(&app, "No pattern matches what you typed."), "{:?}", texts(&app));
    app.clear("id:patterns-find").unwrap();
    settle(&mut app, 200);

    // Choosing a row takes the Main View to the pattern's first line; N steps to the next.
    app.press("id:patterns-row-0").unwrap();
    settle(&mut app, 300);
    app.press_key("n").unwrap();
    settle(&mut app, 300);
    assert!(has(&app, "1 of 3") || has(&app, "2 of 3"), "where the current line is among the pattern's: {:?}", texts(&app));

    // Focus on pattern: the Filter keeps one pattern condition and the Focus Tab lists only its lines.
    app.type_text("id:patterns-find", "heartbeat").unwrap();
    settle(&mut app, 200);
    app.right_click("id:patterns-row-0").unwrap();
    settle(&mut app, 150);
    app.choose_menu_item("Focus on pattern").unwrap();
    settle(&mut app, 800);
    assert!(shows(&app, "id:focus"), "the Focus Tab shows: {:?}", texts(&app));
    assert!(has(&app, "3 lines"), "the Focus lists the 3 heartbeat lines: {:?}", texts(&app));
    // The Filter's Patterns card lists it; its × stops focusing, and an Undo puts it back.
    assert!(shows(&app, "id:filter-pattern-0") && has(&app, "api heartbeat ok"), "{:?}", texts(&app));
    app.press("id:filter-pattern-remove-0").unwrap();
    settle(&mut app, 800);
    assert!(!shows(&app, "id:filter-patterns") && !has(&app, "3 lines"), "{:?}", texts(&app));
    app.press_key("mod+z").unwrap();
    settle(&mut app, 800);
    assert!(shows(&app, "id:filter-pattern-0") && has(&app, "3 lines"), "{:?}", texts(&app));
    // One Undo step takes it back.
    app.press_key("mod+z").unwrap();
    settle(&mut app, 800);
    assert!(!has(&app, "3 lines"), "{:?}", texts(&app));
    // And again, then Stop focusing from the pattern's own menu.
    app.press("id:bv-tab-pat").unwrap();
    settle(&mut app, 600);
    app.type_text("id:patterns-find", "heartbeat").unwrap();
    settle(&mut app, 200);
    app.right_click("id:patterns-row-0").unwrap();
    settle(&mut app, 150);
    app.choose_menu_item("Focus on pattern").unwrap();
    settle(&mut app, 800);
    app.press("id:bv-tab-pat").unwrap();
    settle(&mut app, 600);
    app.type_text("id:patterns-find", "heartbeat").unwrap();
    settle(&mut app, 200);
    app.right_click("id:patterns-row-0").unwrap();
    settle(&mut app, 150);
    app.choose_menu_item("Stop focusing").unwrap();
    settle(&mut app, 800);
    assert!(!has(&app, "3 lines"), "{:?}", texts(&app));

    // Focus on this value: the template with that wildcard made constant (one connection, not both).
    app.press("id:bv-tab-pat").unwrap();
    settle(&mut app, 600);
    app.clear("id:patterns-find").unwrap();
    app.type_text("id:patterns-find", "connection").unwrap();
    settle(&mut app, 200);
    app.right_click("id:patterns-row-0").unwrap();
    settle(&mut app, 150);
    app.choose_menu_item("Show values").unwrap();
    settle(&mut app, 800);
    assert!(shows(&app, "id:patterns-value-0-0") && shows(&app, "id:patterns-value-0-1"), "{:?}", texts(&app));
    app.right_click("id:patterns-value-0-0").unwrap();
    settle(&mut app, 150);
    app.choose_menu_item("Focus on this value").unwrap();
    settle(&mut app, 800);
    // From the details, the Focus Tab does not come in front of them.
    assert!(shows(&app, "id:patterns-details"), "{:?}", texts(&app));
    app.press("id:focus-tab-1").unwrap();
    settle(&mut app, 600);
    assert!(has(&app, "2 lines"), "{:?}", texts(&app));

    // New since: "At a time…" opens the field; a time turns Only new on, the button says it.
    app.press("id:bv-tab-pat").unwrap();
    settle(&mut app, 600);
    assert!(!shows(&app, "id:patterns-new-0") && !shows(&app, "id:patterns-new-1") && !shows(&app, "id:patterns-new-2"), "no time, no badge");
    app.press("id:patterns-since-menu").unwrap();
    settle(&mut app, 150);
    app.press("id:patterns-since-at").unwrap();
    settle(&mut app, 200);
    app.type_text("id:patterns-since", "10:00:04").unwrap();
    settle(&mut app, 300);
    assert!(has(&app, "New since 10:00:04"), "{:?}", texts(&app));
    assert!(shows(&app, "id:patterns-new-0") && shows(&app, "id:patterns-row-0") && !shows(&app, "id:patterns-row-1"), "only the connection pattern started at 10:00:04: {:?}", texts(&app));
    // A time that cannot be read is said beside the field and changes nothing.
    app.type_text("id:patterns-since", "zzz").unwrap();
    settle(&mut app, 300);
    assert!(shows(&app, "id:patterns-since-error") && has(&app, "New since 10:00:04") && !shows(&app, "id:patterns-row-1"), "{:?}", texts(&app));
    app.press_key("escape").unwrap();
    settle(&mut app, 200);
    // "Show all, mark new": every row, the badge stays.
    app.press("id:patterns-since-menu").unwrap();
    settle(&mut app, 150);
    app.press("id:patterns-only-new").unwrap();
    settle(&mut app, 300);
    assert!(shows(&app, "id:patterns-row-2"), "{:?}", texts(&app));
    assert_eq!((0..3).filter(|i| shows(&app, &format!("id:patterns-new-{i}"))).count(), 1, "{:?}", texts(&app));
    app.press("id:patterns-since-clear").unwrap();
    settle(&mut app, 300);
    assert!(!shows(&app, "id:patterns-new-0") && !shows(&app, "id:patterns-since-clear") && has(&app, "New since…"), "{:?}", texts(&app));
    // Since the current line: the menu takes that line's time.
    app.press("id:patterns-since-menu").unwrap();
    settle(&mut app, 150);
    app.press("id:patterns-since-current").unwrap();
    settle(&mut app, 300);
    assert!(has(&app, "New since 10:00:07") && has(&app, "No pattern is new since that time.") && shows(&app, "id:patterns-since-clear"), "{:?}", texts(&app));
    app.press("id:patterns-since-clear").unwrap();
    settle(&mut app, 200);

    // The pointer over the list holds its order; a sort the user asks for still applies at once,
    // and "Re-sort" shows only when the order held differs from the sorted one (nothing came here).
    app.hover("id:patterns-list").unwrap();
    settle(&mut app, 300);
    app.press("id:patterns-sort-count").unwrap();
    settle(&mut app, 300);
    let list: Vec<String> = texts(&app).into_iter().skip_while(|t| t != "When").collect();
    let at = |needle: &str| list.iter().position(|t| t.contains(needle)).unwrap_or_else(|| panic!("{needle}: {list:?}"));
    assert!(at("heartbeat ok") < at("connection to"), "by Count: {list:?}");
    app.press("id:patterns-sort-level").unwrap();
    settle(&mut app, 300);
    let list: Vec<String> = texts(&app).into_iter().skip_while(|t| t != "When").collect();
    let at = |needle: &str| list.iter().position(|t| t.contains(needle)).unwrap_or_else(|| panic!("{needle}: {list:?}"));
    assert!(at("connection to") < at("heartbeat ok"), "by Level, at once under the pointer: {list:?}");
    assert!(!shows(&app, "id:patterns-resort"), "{list:?}");
    app.hover("id:patterns-find").unwrap();
    settle(&mut app, 200);
    assert!(!shows(&app, "id:patterns-resort"));

    // Copy pattern and Copy first line (task 6.4): the template, and the line as stored.
    app.press("id:bv-tab-pat").unwrap();
    settle(&mut app, 600);
    app.clear("id:patterns-find").unwrap();
    app.type_text("id:patterns-find", "heartbeat").unwrap();
    settle(&mut app, 200);
    app.right_click("id:patterns-row-0").unwrap();
    settle(&mut app, 150);
    app.choose_menu_item("Copy pattern").unwrap();
    settle(&mut app, 150);
    let copied = app.screen().clipboard().unwrap_or_default().to_string();
    assert!(copied.contains("heartbeat ok") && !copied.contains('\n') && !copied.contains("2026-12-08"), "the template, not a line: {copied:?}");
    app.right_click("id:patterns-row-0").unwrap();
    settle(&mut app, 150);
    app.choose_menu_item("Copy first line").unwrap();
    settle(&mut app, 150);
    let copied = app.screen().clipboard().unwrap_or_default().trim_end().to_string();
    assert_eq!(copied, "2026-12-08 10:00:02.000 INFO api heartbeat ok", "the pattern's first line as stored");
    app.clear("id:patterns-find").unwrap();
    settle(&mut app, 200);

    // Main View | Focus (task 4.3): Focus counts what the Filter and Search pass (here the two connection
    // lines left by "Focus on this value"), and the switch is kept when the tab is left and opened again.
    assert!(summary(&app).starts_with("3 patterns in 9 lines"), "Main View counts every line: {:?}", texts(&app));
    app.press("id:patterns-over-focus").unwrap();
    settle(&mut app, 800);
    assert!(summary(&app).starts_with("3 patterns in 2 lines"), "Focus counts the lines the Filter passes: {:?}", texts(&app));
    app.press("id:focus-tab-1").unwrap();
    settle(&mut app, 600);
    assert!(shows(&app, "id:focus") && !shows(&app, "id:patterns"), "the Focus Tab is in front: {:?}", texts(&app));
    app.press("id:bv-tab-pat").unwrap();
    settle(&mut app, 800);
    assert!(summary(&app).starts_with("3 patterns in 2 lines"), "Focus is kept when the tab opens again: {:?}", texts(&app));
    app.press("id:patterns-over-main").unwrap();
    settle(&mut app, 800);
    assert!(summary(&app).starts_with("3 patterns in 9 lines"), "{:?}", texts(&app));
    app.press("id:focus-tab-1").unwrap();
    settle(&mut app, 600);
    app.press("id:bv-tab-pat").unwrap();
    settle(&mut app, 800);
    assert!(summary(&app).starts_with("3 patterns in 9 lines"), "Main View is kept as well: {:?}", texts(&app));

    // The palette's "Patterns: Show" (task 4.6) brings the tab to the front of its column, and shows the Bottom View.
    app.press("id:focus-tab-1").unwrap();
    settle(&mut app, 600);
    assert!(!shows(&app, "id:patterns"), "{:?}", texts(&app));
    palette(&mut app, "patterns", "patterns.show");
    assert!(shows(&app, "id:patterns"), "the command shows the Patterns tab: {:?}", texts(&app));
    app.press("id:bottom-view").unwrap();
    settle(&mut app, 300);
    assert!(!shows(&app, "id:patterns"), "the Bottom View is hidden: {:?}", texts(&app));
    palette(&mut app, "patterns", "patterns.show");
    assert!(shows(&app, "id:patterns"), "the command shows the Bottom View again: {:?}", texts(&app));
}
