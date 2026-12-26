//! A Compare tab in a window of its own (ADR-0057, `.scratch/tab-in-own-window/issues/03`): what it worked out and
//! where the user was in it stay through the move, its keys are its window's, and Open Line shows the line in the
//! main window.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::{Path, PathBuf};
use std::time::Duration;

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

fn until(app: &mut Headless, what: &str, ok: impl Fn(&Headless) -> bool) {
    for _ in 0..100 {
        if ok(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("{what} never happened: {:?}", texts(app));
}

fn start() -> Headless {
    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1300.0), height: Points(860.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 800);
    app
}

/// Two Runs of 200 steps that differ at every tenth: too long for one window.
fn log() -> String {
    let mut t = String::new();
    for run in 0..2 {
        t += &format!("2026-12-08 1{run}:00:00.000 INFO START job\n");
        for i in 0..200 {
            let what = if i % 10 == 9 { format!("{} at {i}", ["cache warmed", "queue flushed"][run]) } else { format!("step {i} of the job") };
            t += &format!("2026-12-08 1{run}:{:02}:{:02}.000 INFO {what}\n", i / 60, i % 60);
        }
    }
    t
}

/// The app with a log of two Runs open, and its files' folder.
fn setup(tag: &str) -> (Headless, PathBuf) {
    let root = std::env::temp_dir().join(format!("log_nsh_cmp_window_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let file = root.join("job.log");
    std::fs::write(&file, log()).unwrap();
    // SAFETY: set before the engine starts, under `serial()`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    let mut app = start();
    app.press("id:open-files").unwrap();
    settle(&mut app, 200);
    app.type_text("id:pk-input", &file.display().to_string()).unwrap();
    settle(&mut app, 300);
    app.press("id:pk-open").unwrap();
    until(&mut app, "the log", |a| shows(a, "id:tab-1") && shows(a, "label:402 lines"));
    (app, root)
}

/// "Compare…" on the log, with the defaults; the test id of its tab.
fn compare(app: &mut Headless) -> String {
    let before = compare_tabs(app);
    app.right_click("id:space-1").unwrap();
    settle(app, 100);
    app.choose_menu_item("Compare…").unwrap();
    until(app, "the picker", |a| shows(a, "id:compare-card"));
    app.clear("id:compare-left-keyword").unwrap();
    app.type_text("id:compare-left-keyword", "START job").unwrap();
    until(app, "two Runs", |a| shows(a, "id:compare-left-run-2") && shows(a, "id:compare-right-run-2"));
    app.press("id:compare-left-run-1").unwrap();
    app.press("id:compare-right-run-2").unwrap();
    app.press("id:compare-open").unwrap();
    until(app, "the Compare tab", |a| compare_tabs(a).len() > before.len() && shows(a, "id:compare-summary"));
    app.hover("id:compare-next").unwrap();
    until(app, "its key in the tooltip", |a| texts(a).iter().any(|t| t == "Next Difference  N"));
    compare_tabs(app).into_iter().find(|t| !before.contains(t)).unwrap()
}

/// The Compare tabs of the strip.
fn compare_tabs(app: &Headless) -> Vec<String> {
    (0..20).map(|i| format!("tab-page-compare-{i}")).filter(|t| shows(app, &format!("id:tabbar >> id:{t}"))).collect()
}

fn move_out(app: &mut Headless, tab: &str) {
    app.right_click(&format!("id:tabbar >> id:{tab}")).unwrap();
    settle(app, 100);
    app.choose_menu_item("Open in New Window").unwrap();
    settle(app, 500);
}

fn windows(app: &mut Headless) -> Vec<String> {
    app.window_ids().unwrap()
}

fn focused(app: &mut Headless, id: &str) -> bool {
    app.window_state(id).unwrap().is_some_and(|s| s.focused)
}

/// The counter of the Compare page `tab`.
fn count_of(app: &Headless, tab: &str, says: &str) -> bool {
    let page = tab.replace("tab-page-compare", "compare-page");
    shows(app, &format!("id:{page} >> text:{says}"))
}

fn top_of(app: &Headless, id: &str) -> f32 {
    app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("no {id}: {:?}", texts(app))).bounds.origin.y.0
}

#[test]
fn it_goes_to_a_window_and_back_as_it_was() {
    let _serial = crate::serial();
    let (mut app, root) = setup("move");
    let tab = compare(&mut app);
    // Down to the 12th difference: far from the first row.
    for _ in 0..12 {
        app.press_key("n").unwrap();
    }
    settle(&mut app, 300);
    assert!(count_of(&app, &tab, "12 / 20"), "{:?}", texts(&app));
    let line = "cache warmed at 119";
    assert!(has(&app, line), "{:?}", texts(&app));

    move_out(&mut app, &tab);
    assert_eq!(windows(&mut app), ["main", "page-1"]);
    assert!(compare_tabs(&app).is_empty() && shows(&app, "id:gridbox"), "{:?}", texts(&app));
    assert!(shows(&app, "id:page-window >> id:compare-summary"));
    assert!(count_of(&app, &tab, "12 / 20") && has(&app, line), "the same difference, in view: {:?}", texts(&app));

    // Its keys are its window's.
    app.press_key("n").unwrap();
    settle(&mut app, 300);
    assert!(count_of(&app, &tab, "13 / 20"), "{:?}", texts(&app));
    let line = "cache warmed at 129";
    assert!(has(&app, line));

    // Closed, the tab is back in the strip, not in front; there too it is where it was.
    app.press_window_close("page-1").unwrap();
    settle(&mut app, 300);
    assert_eq!(windows(&mut app), ["main"]);
    assert_eq!(compare_tabs(&app), [tab.clone()]);
    assert!(shows(&app, "id:gridbox"));
    app.press(&format!("id:{tab}")).unwrap();
    settle(&mut app, 300);
    assert!(count_of(&app, &tab, "13 / 20") && has(&app, line), "{:?}", texts(&app));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn enter_shows_the_line_in_the_main_window() {
    let _serial = crate::serial();
    let (mut app, root) = setup("line");
    let tab = compare(&mut app);
    move_out(&mut app, &tab);
    for _ in 0..15 {
        app.press_key("n").unwrap();
    }
    settle(&mut app, 300);
    app.press_key("enter").unwrap();
    // Run 0's step 149 is line 151 of the log.
    until(&mut app, "line 151 selected", |a| has(a, "151 of 402"));
    settle(&mut app, 300);
    assert!(focused(&mut app, "main") && windows(&mut app).len() == 2);
    assert!(shows(&app, "id:gridbox") && count_of(&app, &tab, "15 / 20"), "both stay: {:?}", texts(&app));

    // Its tab's row brings its window forward: from the main one, closed, Enter opens that again.
    app.press_window_close("main").unwrap();
    settle(&mut app, 300);
    assert_eq!(windows(&mut app), ["page-1"]);
    app.press("id:compare-next").unwrap();
    settle(&mut app, 300);
    app.press_key("enter").unwrap();
    until(&mut app, "the main window with line 161", |a| shows(a, "id:gridbox") && has(a, "161 of 402"));
    settle(&mut app, 500);
    assert_eq!(windows(&mut app).len(), 2);
    let seen = app.screen().count("id:gridbox >> text:cache warmed at 159").unwrap();
    assert!(seen > 0, "the line is in view: {:?}", texts(&app));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn two_windows_have_their_own_keys_and_go_with_their_log_space() {
    let _serial = crate::serial();
    let (mut app, root) = setup("two");
    let one = compare(&mut app);
    let two = compare(&mut app);
    move_out(&mut app, &one);
    move_out(&mut app, &two);
    assert_eq!(windows(&mut app), ["main", "page-1", "page-2"]);
    assert!(focused(&mut app, "page-2"));
    app.press_key("n").unwrap();
    app.press_key("n").unwrap();
    settle(&mut app, 300);
    assert!(count_of(&app, &two, "2 / 20") && count_of(&app, &one, "– / 20"), "{:?}", texts(&app));
    let low = |a: &Headless, t: &str| top_of(a, &t.replace("tab-page-compare", "compare-page"));
    assert!(low(&app, &one) > 0.0 && low(&app, &two) > 0.0);

    // The Log Space removed: both windows go. Undo gives the tabs back, in the strip.
    app.right_click("id:space-1").unwrap();
    settle(&mut app, 100);
    app.choose_menu_item("Remove Log Space").unwrap();
    settle(&mut app, 500);
    assert_eq!(windows(&mut app), ["main"]);
    assert!(compare_tabs(&app).is_empty());
    app.press("id:undo").unwrap();
    until(&mut app, "the tabs are back", |a| compare_tabs(a).len() == 2);
    // Not read yet: it is in the window it goes to at once.
    move_out(&mut app, &two);
    until(&mut app, "read in its window", |a| shows(a, "id:page-window >> id:compare-summary"));
    let _ = std::fs::remove_dir_all(&root);
}

fn saved(root: &Path) -> serde_json::Value {
    log_core::files::config_file::flush();
    serde_json::from_str(&std::fs::read_to_string(root.join("cfg/spaces.json")).unwrap()).unwrap()
}

#[test]
fn after_a_restart_it_is_a_tab_in_its_place() {
    let _serial = crate::serial();
    let (mut app, root) = setup("restart");
    let one = compare(&mut app);
    let two = compare(&mut app);
    move_out(&mut app, &one);
    settle(&mut app, 900);
    assert_eq!(saved(&root)["compares"].as_array().unwrap().len(), 2, "one in a window is kept too");
    drop(app);

    let mut app = start();
    until(&mut app, "the tabs", |a| compare_tabs(a).len() == 2);
    assert_eq!(windows(&mut app), ["main"]);
    let left = |a: &Headless, t: &str| a.screen().layout(&format!("id:{t}")).unwrap().unwrap().bounds.origin.x.0;
    assert!(left(&app, &one) < left(&app, &two));
    let _ = std::fs::remove_dir_all(&root);
}
