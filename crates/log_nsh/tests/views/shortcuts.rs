//! The shortcuts of VS Code (ADR 0053; headless, `nsh-testing`): the Command Palette, the left
//! dock, the tabs, the jumps between errors and the text size, on macOS and on Windows.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::PathBuf;
use std::time::Duration;

const LOG: &str = "2026-12-08 10:00:01.000 INFO api starting\n\
2026-12-08 10:00:03.000 ERROR api first failure\n\
2026-12-08 10:00:05.000 WARN cache miss\n\
2026-12-08 10:00:09.000 ERROR billing charge failed\n";

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn has(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
}

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn press(app: &mut Headless, key: &str) {
    app.press_key(key).unwrap();
    app.wait(Duration::from_millis(300)).unwrap();
}

/// Waits until `done`, a few seconds at most.
fn until(app: &mut Headless, what: &str, done: impl Fn(&Headless) -> bool) {
    for _ in 0..80 {
        if done(app) {
            return;
        }
        app.wait(Duration::from_millis(50)).unwrap();
    }
    panic!("{what}: {:?}", texts(app));
}

/// The app on `api.log`, with a config folder of its own.
fn app(os: Os, tag: &str) -> (Headless, PathBuf) {
    let root = std::env::temp_dir().join(format!("log_nsh_shortcuts_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("api.log");
    std::fs::write(&path, LOG).unwrap();
    // SAFETY: set before the engine starts, under `serial()`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(Some(path));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1300.0), height: Points(860.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    until(&mut app, "the file reads", |a| a.screen().count("label:4 lines").unwrap_or(0) > 0);
    (app, root)
}

#[test]
fn the_palette_the_sidebar_and_the_errors_answer_to_the_keys_of_vs_code() {
    let _serial = crate::serial();
    let (mut app, root) = app(Os::MacOs, "keys");

    // ⇧⌘P, F1 and ⌘K: each opens the Command Palette.
    for key in ["mod+shift+p", "f1", "mod+k"] {
        press(&mut app, key);
        assert!(shows(&app, "palette"), "{key}: {:?}", texts(&app));
        press(&mut app, "escape");
        assert!(!shows(&app, "palette"), "{key}, then Esc");
    }
    assert!(has(&app, "⇧⌘P"), "the title bar names the first one: {:?}", texts(&app));

    // ⌘P: the Open picker, with what was opened lately.
    press(&mut app, "mod+p");
    assert!(shows(&app, "pk-input"), "⌘P: {:?}", texts(&app));
    press(&mut app, "escape");

    // ⌘B hides the left dock and brings it back; ⇧⌘E is its Log Spaces.
    let start = shows(&app, "space-1");
    press(&mut app, "mod+b");
    assert_eq!(shows(&app, "space-1"), !start, "⌘B: {:?}", texts(&app));
    press(&mut app, "mod+b");
    assert_eq!(shows(&app, "space-1"), start, "⌘B again: {:?}", texts(&app));
    press(&mut app, "mod+shift+e");
    assert_eq!(shows(&app, "space-1"), !start, "⇧⌘E: {:?}", texts(&app));

    // F8 and ⇧F8: the next and the previous ERROR.
    press(&mut app, "f8");
    until(&mut app, "F8", |a| has(a, "2 of 4"));
    press(&mut app, "f8");
    until(&mut app, "F8 again", |a| has(a, "4 of 4"));
    press(&mut app, "shift+f8");
    until(&mut app, "⇧F8", |a| has(a, "2 of 4"));

    // F3 goes on to the next Match, the keyboard still in the Search field.
    app.type_text("id:search", "api").unwrap();
    until(&mut app, "the Search", |a| texts(a).iter().any(|t| t.ends_with("2 matches") || t.ends_with("of 2")));
    press(&mut app, "f3");
    until(&mut app, "F3", |a| has(a, "1 of 4"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_tabs_are_changed_and_closed_from_the_keyboard() {
    let _serial = crate::serial();
    let (mut app, root) = app(Os::MacOs, "tabs");
    let page = |a: &Headless| shows(a, "settings-search");

    // Settings opens as the second tab: ⌃Tab and ⇧⌘[ go round, ⌘1 and ⌘9 go straight.
    press(&mut app, "mod+,");
    assert!(page(&app), "⌘,");
    for (key, settings) in [("ctrl+tab", false), ("ctrl+tab", true), ("ctrl+shift+tab", false), ("mod+shift+]", true), ("mod+1", false), ("mod+9", true), ("mod+3", true)] {
        press(&mut app, key);
        assert_eq!(page(&app), settings, "{key}: {:?}", texts(&app));
    }

    // A field with the keyboard does not stop them.
    app.type_text("id:settings-search", "font").unwrap();
    press(&mut app, "ctrl+tab");
    assert!(!page(&app), "⌃Tab from a field");
    press(&mut app, "ctrl+tab");

    // The keys of the log do nothing to it while Settings covers it.
    press(&mut app, "f8");
    // ⌘W closes the tab shown: Settings, not the log under it.
    press(&mut app, "mod+w");
    assert!(!page(&app) && !shows(&app, "tab-page-settings"), "⌘W: {:?}", texts(&app));
    assert!(shows(&app, "tab-1"), "the log's tab stays");
    assert!(!has(&app, "2 of 4"), "F8 in Settings moved nothing: {:?}", texts(&app));
    press(&mut app, "mod+w");
    assert!(!shows(&app, "tab-1"), "then ⌘W closes it");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_text_grows_shrinks_and_goes_back() {
    let _serial = crate::serial();
    let (mut app, root) = app(Os::MacOs, "zoom");
    app.press("id:settings").unwrap();
    app.wait(Duration::from_millis(300)).unwrap();
    app.press("id:set-page-look").unwrap();
    app.wait(Duration::from_millis(300)).unwrap();
    let size = |a: &Headless| a.screen().input_text("id:set-dataFontSize-input").unwrap().map(str::to_string);
    assert_eq!(size(&app).as_deref(), Some("12"));
    for (key, to) in [("mod+=", "13"), ("mod+shift+=", "14"), ("mod+-", "13"), ("mod+0", "12")] {
        press(&mut app, key);
        assert_eq!(size(&app).as_deref(), Some(to), "{key}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// Off macOS the tab numbers are Alt's, as in VS Code: Ctrl+1 stays free for a Terminal Command.
#[test]
fn windows_has_its_own_tab_numbers() {
    let _serial = crate::serial();
    let (mut app, root) = app(Os::Windows, "windows");
    press(&mut app, "mod+shift+p");
    assert!(shows(&app, "palette"), "Ctrl+Shift+P");
    press(&mut app, "escape");
    press(&mut app, "mod+,");
    assert!(shows(&app, "settings-search"));
    press(&mut app, "alt+1");
    assert!(!shows(&app, "settings-search"), "Alt+1: {:?}", texts(&app));
    press(&mut app, "ctrl+tab");
    assert!(shows(&app, "settings-search"), "Ctrl+Tab: {:?}", texts(&app));
    let _ = std::fs::remove_dir_all(&root);
}

/// The keys of the left hand, for what VS Code does not have.
#[test]
fn one_letter_jumps_between_errors_and_opens_the_inspector() {
    let _serial = crate::serial();
    let (mut app, root) = app(Os::MacOs, "letters");
    press(&mut app, "e");
    until(&mut app, "E", |a| has(a, "2 of 4"));
    press(&mut app, "e");
    until(&mut app, "E again", |a| has(a, "4 of 4"));
    press(&mut app, "shift+e");
    until(&mut app, "⇧E", |a| has(a, "2 of 4"));
    // B adds a Bookmark on the line, V comes back to it from another.
    app.press("id:gutter-3").unwrap();
    press(&mut app, "b");
    press(&mut app, "e");
    until(&mut app, "E from line 3", |a| has(a, "4 of 4"));
    press(&mut app, "shift+v");
    until(&mut app, "⇧V", |a| has(a, "3 of 4"));
    press(&mut app, "shift+e");
    until(&mut app, "⇧E from line 3", |a| has(a, "2 of 4"));
    press(&mut app, "v");
    until(&mut app, "V", |a| has(a, "3 of 4"));
    press(&mut app, "q");
    assert!(shows(&app, "inspector"), "Q: {:?}", texts(&app));
    press(&mut app, "q");
    assert!(!shows(&app, "inspector"), "Q again: {:?}", texts(&app));
    // In a field they are letters.
    app.type_text("id:search", "e").unwrap();
    press(&mut app, "q");
    assert!(!shows(&app, "inspector"), "Q in the Search field");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn find_takes_the_selected_text_and_next_match_follows_the_field_used_last() {
    let _serial = crate::serial();
    let (mut app, root) = app(Os::MacOs, "find");
    let held = |a: &Headless, id: &str| a.screen().input_text(id).unwrap().unwrap_or_default().to_string();

    // ⇧⌘F, the Bottom View hidden: it opens on the Find field, which has the keyboard.
    assert!(!shows(&app, "fp-find"));
    press(&mut app, "mod+shift+f");
    until(&mut app, "⇧⌘F", |a| shows(a, "fp-find"));
    app.wait(Duration::from_millis(200)).unwrap();
    assert!(!shows(&app, "focus-tab-2"), "no new Focus Tab");
    // Find looks in the lines the Search lists: 1 and 2.
    app.type_text("id:search", "api").unwrap();
    app.wait(Duration::from_millis(800)).unwrap();
    press(&mut app, "mod+shift+f");
    app.type_text("id:fp-find", "failure").unwrap();
    app.wait(Duration::from_millis(800)).unwrap();
    // ⌘G goes through the finds, then, once Search was used, through its Matches.
    press(&mut app, "mod+g");
    until(&mut app, "⌘G in Find", |a| has(a, "2 of 4"));
    press(&mut app, "mod+g");
    assert!(has(&app, "2 of 4"), "the only find: {:?}", texts(&app));
    app.clear("id:search").unwrap();
    app.type_text("id:search", "api").unwrap();
    app.wait(Duration::from_millis(800)).unwrap();
    press(&mut app, "mod+g");
    until(&mut app, "⌘G in Search", |a| has(a, "1 of 4"));

    // ⌘F with text selected in a line: Search holds it.
    app.press("id:row-2").unwrap();
    let b = app.screen().layout("id:msg-2").unwrap().unwrap().bounds;
    let to = b.size.width.0 / 2.0 + 20.0;
    app.drag("id:msg-2", nsh_core::geometry::point(Points(to), Points(0.0)), Default::default()).unwrap();
    app.wait(Duration::from_millis(100)).unwrap();
    press(&mut app, "mod+f");
    let picked = held(&app, "id:search");
    assert!(picked.len() > 3 && "api first failure".contains(&picked), "{picked:?}");
    let _ = std::fs::remove_dir_all(&root);
}
