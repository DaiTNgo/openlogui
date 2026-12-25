//! Settings and the Log Format editor (headless, `nsh-testing`). The file
//! opened is named `app.log` with Spring Boot lines, so the built-in Spring
//! Boot format reads it. The tests share this binary's config folder and
//! open path, so they run one at a time.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_core::{AccessibilityState, Checked};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

const LOG: &str = "2026-12-07 10:05:12.481  INFO 4121 --- [nio-8080-exec-3] c.s.api.CheckoutController : POST /checkout took 182ms\n\
2026-12-07 10:05:12.733  WARN 4121 --- [pool-2-thread-1] c.s.pay.GatewayClient : retry 1/3 for order 88231\n\
2026-12-07 10:05:13.002 ERROR 4121 --- [pool-2-thread-1] c.s.pay.GatewayClient : timeout after 5000ms\n";

/// Whether something on screen is labelled `t`: the status bar says its line count in a label, not in text.
fn bar_says(app: &Headless, t: &str) -> bool {
    app.screen().count(&format!("label:{t}")).unwrap_or(0) > 0
}

fn dir() -> PathBuf {
    std::env::temp_dir().join(format!("log_nsh_settings_{}", std::process::id()))
}

fn app() -> Headless {
    app_on(Os::MacOs)
}

fn app_on(os: Os) -> Headless {
    let d = dir();
    std::fs::create_dir_all(d.join("logs")).unwrap();
    let log = d.join("logs/app.log");
    std::fs::write(&log, LOG).unwrap();
    // SAFETY: the tests of this binary run one at a time (ONE_AT_A_TIME) and all set the same values.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", d.join("config")) };
    log_nsh::set_open_path(Some(log));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    app.wait(Duration::from_millis(1500)).unwrap();
    app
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

fn checked(app: &Headless, sel: &str) -> Option<Checked> {
    let s: AccessibilityState = app.screen().accessibility_state(sel).unwrap();
    s.checked
}

fn retype(app: &mut Headless, sel: &str, text: &str) {
    app.clear(sel).unwrap();
    app.type_text(sel, text).unwrap();
    settle(app, 200);
}

#[test]
fn the_gear_opens_settings_and_search_finds_across_pages() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = app();
    assert!(bar_says(&app, "3 lines"), "{:?}", texts(&app));

    app.press("id:settings").unwrap();
    settle(&mut app, 300);
    let all = texts(&app);
    println!("SETTINGS {all:?}");
    for t in ["Log view", "Files and memory", "Devices", "Agents", "Keymap", "Log Formats", "Syntax Color", "Density"] {
        assert!(all.iter().any(|x| x == t), "{t}: {all:?}");
    }
    assert!(app.press("id:set-page-cmds").is_err(), "Terminal Commands have no page: they are in their dock");
    // Settings has only the dock icons in the status bar.
    assert!(app.press("id:errors").is_err(), "no Log Space status bar on Settings");
    assert!(app.press("id:dock-devices").is_ok());
    // The gear again shows the same tab, not a second one.
    app.press("id:settings").unwrap();
    settle(&mut app, 200);
    assert_eq!(app.screen().count("id:tab-page-settings").unwrap(), 1);

    // "window" finds Live Window, named with its page, from Log view.
    retype(&mut app, "id:settings-search", "window");
    let all = texts(&app);
    println!("WINDOW {all:?}");
    assert!(all.iter().any(|x| x == "Live Window"), "{all:?}");
    assert!(all.iter().any(|x| x == "Files and memory"), "{all:?}");
    assert!(!all.iter().any(|x| x == "Syntax Color"), "only matches: {all:?}");
    assert!(app.screen().input_text("id:set-liveWindow-input").unwrap() == Some("100,000"), "editable right there");
    retype(&mut app, "id:settings-search", "nothing like this");
    assert!(texts(&app).iter().any(|x| x.starts_with("No setting matches “nothing like this”")), "{:?}", texts(&app));
    app.clear("id:settings-search").unwrap();

    // Keymap lists the commands with their shortcuts and source.
    app.press("id:set-page-keys").unwrap();
    settle(&mut app, 300);
    retype(&mut app, "id:keys-search", "settings");
    let all = texts(&app);
    println!("KEYMAP {all:?}");
    assert!(all.iter().any(|x| x == "Workspace: Settings"), "{all:?}");
    // One cap per key; the caps together are named as the whole Shortcut.
    assert!(there(&app, "label:⌘,") && all.iter().any(|x| x == "⌘") && !all.iter().any(|x| x == "⌘,"), "{all:?}");
    assert!(all.iter().any(|x| x == "Default"), "{all:?}");

    // Log Formats lists the built-ins, Spring Boot used by the open space.
    app.press("id:set-page-formats").unwrap();
    settle(&mut app, 300);
    let all = texts(&app);
    for t in ["Spring Boot", "Logcat", "Syslog", "Nginx access", "JSON Lines", "used by app.log", "built-in"] {
        assert!(all.iter().any(|x| x == t), "{t}: {all:?}");
    }
}

#[test]
fn the_page_list_has_two_sections_and_every_page_once() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = app();
    app.press("id:settings").unwrap();
    settle(&mut app, 300);
    let order = [
        "set-page-look",
        "set-page-log",
        "set-page-files",
        "set-page-devices",
        "set-page-agents",
        "set-nav-rule",
        "set-page-keys",
        "set-page-formats",
        "set-page-plugins",
    ];
    for id in order {
        assert_eq!(app.screen().count(&format!("id:{id}")).unwrap(), 1, "{id}");
    }
    let tops: Vec<f32> = order.iter().map(|id| top(&app, id)).collect();
    assert!(tops.windows(2).all(|w| w[0] < w[1]), "in this order: {tops:?}");
    assert!(!has(&app, "Preferences") && !has(&app, "Libraries"), "{:?}", texts(&app));
    // Screen readers hear which page shows (nsh-base-components/12).
    app.press("id:set-page-files").unwrap();
    settle(&mut app, 300);
    let selected: Vec<&str> = order.into_iter().filter(|id| app.screen().accessibility_state(&format!("id:{id}")).is_ok_and(|s| s.selected)).collect();
    assert_eq!(selected, ["set-page-files"]);
}

#[test]
fn search_links_commands_and_log_formats_to_their_pages() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = app();
    app.press("id:settings").unwrap();
    settle(&mut app, 300);

    // A Command's name: a link row, and no "No setting matches".
    retype(&mut app, "id:settings-search", "workspace: settings");
    assert!(has(&app, "Workspace: Settings") && has(&app, "Keymap"), "{:?}", texts(&app));
    assert!(!texts(&app).iter().any(|x| x.starts_with("No setting matches")), "{:?}", texts(&app));
    app.press("id:set-link-cmd-app.settings").unwrap();
    settle(&mut app, 300);
    assert_eq!(app.screen().input_text("id:keys-search").unwrap(), Some("Workspace: Settings"), "filtered");
    assert_eq!(app.screen().count("id:key-app.settings").unwrap(), 1);
    assert_eq!(app.screen().input_text("id:settings-search").unwrap(), Some(""), "the search is over");

    // A Log Format's name opens its page.
    retype(&mut app, "id:settings-search", "spring boot");
    app.press("id:set-link-format-builtin-spring-boot").unwrap();
    settle(&mut app, 300);
    assert_eq!(app.screen().count("id:format-edit-builtin-spring-boot").unwrap(), 1, "{:?}", texts(&app));
}

#[test]
fn a_switch_and_a_number_are_kept_for_the_next_start() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    {
        let mut app = app();
        app.press("id:settings").unwrap();
        settle(&mut app, 300);
        assert_eq!(checked(&app, "id:set-syntaxColor"), Some(Checked::True));
        app.press("id:set-syntaxColor").unwrap();
        settle(&mut app, 200);
        assert_eq!(checked(&app, "id:set-syntaxColor"), Some(Checked::False));
        app.press("id:set-page-files").unwrap();
        settle(&mut app, 300);
        // Not a number: kept out, said in place, the field shows the old value.
        retype(&mut app, "id:set-fullRead-input", "abc");
        app.submit("id:set-fullRead-input").unwrap();
        settle(&mut app, 200);
        assert!(texts(&app).iter().any(|x| x.starts_with("“abc” is not a whole number")), "{:?}", texts(&app));
        assert_eq!(app.screen().input_text("id:set-fullRead-input").unwrap(), Some("2,000,000"));
        retype(&mut app, "id:set-liveWindow-input", "200000");
        app.submit("id:set-liveWindow-input").unwrap();
        settle(&mut app, 200);
        assert_eq!(app.screen().input_text("id:set-liveWindow-input").unwrap(), Some("200,000"));
    }
    let kept = std::fs::read_to_string(dir().join("config/settings.tsv")).unwrap();
    assert!(kept.contains("syntaxColor\tfalse") && kept.contains("liveWindow\t200000"), "{kept}");

    let mut app = app();
    app.press("id:settings").unwrap();
    settle(&mut app, 300);
    assert_eq!(checked(&app, "id:set-syntaxColor"), Some(Checked::False), "kept across a new app");
    app.press("id:set-page-files").unwrap();
    settle(&mut app, 300);
    assert_eq!(app.screen().input_text("id:set-liveWindow-input").unwrap(), Some("200,000"));
    // ↺ puts the default back, and it is no longer kept.
    app.press("id:reset-liveWindow").unwrap();
    app.press("id:set-page-log").unwrap();
    settle(&mut app, 300);
    assert!(app.press("id:reset-syntaxColor").is_err(), "a switch has no reset");
    app.press("id:set-syntaxColor").unwrap();
    settle(&mut app, 200);
    assert_eq!(checked(&app, "id:set-syntaxColor"), Some(Checked::True));
    let kept = std::fs::read_to_string(dir().join("config/settings.tsv")).unwrap();
    assert!(kept.is_empty(), "{kept}");
}

#[test]
fn the_data_font_and_its_size_are_kept_and_a_size_out_of_range_is_refused() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    {
        let mut app = app();
        app.press("id:settings").unwrap();
        settle(&mut app, 300);
        app.press("id:set-page-look").unwrap();
        settle(&mut app, 300);
        assert_eq!(app.screen().input_text("id:set-dataFontSize-input").unwrap(), Some("12"));
        // The font is picked from a list that filters as it is typed; a name typed is used as it is.
        app.press("id:set-dataFont").unwrap();
        settle(&mut app, 500);
        assert!(has(&app, "IBM Plex Mono"), "{:?}", texts(&app));
        retype(&mut app, "id:font-input", "JetBrains Mono");
        app.submit("id:font-input").unwrap();
        settle(&mut app, 300);
        assert!(!has(&app, "Select a font"), "the list closes");
        assert!(texts(&app).iter().any(|x| x == "JetBrains Mono"), "{:?}", texts(&app));
        // − and + step the size.
        app.press("id:set-dataFontSize-plus").unwrap();
        app.press("id:set-dataFontSize-plus").unwrap();
        settle(&mut app, 300);
        assert_eq!(app.screen().input_text("id:set-dataFontSize-input").unwrap(), Some("14"));
        app.press("id:set-dataFontSize-minus").unwrap();
        app.press("id:set-dataFontSize-plus").unwrap();
        settle(&mut app, 300);
        // Out of range: the field takes no digit that would leave the range. The 9 of "99" is a size on its
        // own (a number reports on the way), so it stays and the second digit is not taken; 99 is never kept.
        retype(&mut app, "id:set-dataFontSize-input", "99");
        app.press_key("enter").unwrap();
        settle(&mut app, 200);
        assert_eq!(app.screen().input_text("id:set-dataFontSize-input").unwrap(), Some("9"));
        // Back to 14 for what the file keeps.
        retype(&mut app, "id:set-dataFontSize-input", "14");
        app.press_key("enter").unwrap();
        settle(&mut app, 200);
        assert_eq!(app.screen().input_text("id:set-dataFontSize-input").unwrap(), Some("14"));
    }
    let kept = std::fs::read_to_string(dir().join("config/settings.tsv")).unwrap();
    assert!(kept.contains("dataFont\tJetBrains Mono") && kept.contains("dataFontSize\t14"), "{kept}");

    let mut app = app();
    app.press("id:settings").unwrap();
    settle(&mut app, 300);
    app.press("id:set-page-look").unwrap();
    settle(&mut app, 300);
    assert!(texts(&app).iter().any(|x| x == "JetBrains Mono"), "kept across a new app: {:?}", texts(&app));
    // No ↺ on these two: the default font is picked in the list, the size is typed.
    assert!(app.press("id:reset-dataFont").is_err() && app.press("id:reset-dataFontSize").is_err());
    app.press("id:set-dataFont").unwrap();
    settle(&mut app, 500);
    retype(&mut app, "id:font-input", "IBM Plex Mono");
    app.submit("id:font-input").unwrap();
    settle(&mut app, 300);
    retype(&mut app, "id:set-dataFontSize-input", "12");
    app.press_key("enter").unwrap();
    settle(&mut app, 200);
    let kept = std::fs::read_to_string(dir().join("config/settings.tsv")).unwrap();
    assert!(kept.is_empty(), "{kept}");
}

#[test]
fn a_reset_replaces_what_a_rejected_number_left() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = app();
    app.press("id:settings").unwrap();
    settle(&mut app, 300);
    app.press("id:set-page-files").unwrap();
    settle(&mut app, 300);
    retype(&mut app, "id:set-liveWindow-input", "200000");
    app.submit("id:set-liveWindow-input").unwrap();
    settle(&mut app, 200);
    retype(&mut app, "id:set-liveWindow-input", "abc");
    app.submit("id:set-liveWindow-input").unwrap();
    settle(&mut app, 200);
    // What was typed is said; the field shows the value that stays.
    assert!(texts(&app).iter().any(|x| x.starts_with("“abc” is not a whole number")), "{:?}", texts(&app));
    assert_eq!(app.screen().input_text("id:set-liveWindow-input").unwrap(), Some("200,000"));
    app.press("id:reset-liveWindow").unwrap();
    settle(&mut app, 200);
    assert_eq!(app.screen().input_text("id:set-liveWindow-input").unwrap(), Some("100,000"));
    assert!(!texts(&app).iter().any(|x| x.starts_with("“abc”")), "{:?}", texts(&app));
}

#[test]
fn the_interface_text_size_grows_text_and_is_kept() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let height = |app: &Headless| bounds(app, "set-textSize-label").size.height.0;
    let mut app = app();
    app.press("id:settings").unwrap();
    settle(&mut app, 300);
    app.press("id:set-page-look").unwrap();
    settle(&mut app, 300);
    let before = height(&app);
    app.press("id:set-textSize-110").unwrap();
    settle(&mut app, 300);
    assert!(height(&app) > before, "{} > {before}", height(&app));
    let kept = std::fs::read_to_string(dir().join("config/settings.tsv")).unwrap();
    assert!(kept.contains("textSize\t110"), "{kept}");
    // Back at the default, for the tests after this one.
    app.press("id:set-textSize-100").unwrap();
    settle(&mut app, 300);
    assert_eq!(height(&app), before);
    let kept = std::fs::read_to_string(dir().join("config/settings.tsv")).unwrap();
    assert!(!kept.contains("textSize"), "{kept}");
}

#[test]
fn a_bad_template_says_why_and_closing_with_changes_asks() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = app();
    // The status bar names the format of the space and opens it.
    assert!(has(&app, "Spring Boot"), "{:?}", texts(&app));
    app.press("id:log-format").unwrap();
    settle(&mut app, 100);
    app.choose_menu_item("Log Format settings…").unwrap();
    settle(&mut app, 400);
    let all = texts(&app);
    println!("EDITOR {all:?}");
    assert!(all.iter().any(|x| x == "Saved · used by 1 open file"), "{all:?}");
    assert!(all.iter().any(|x| x == "3 of 3 lines match (100%)"), "{all:?}");
    assert!(all.iter().any(|x| x == "TIMESTAMP (fixed column)") && all.iter().any(|x| x == "New column “thread”"), "{all:?}");

    // A token that does not exist: red, with the reason; the preview keeps the last good one.
    let good = app.screen().input_text("id:format-template").unwrap().unwrap().to_string();
    retype(&mut app, "id:format-template", &good.replace("TIMESTAMP", "TIMESTMP"));
    let all = texts(&app);
    println!("BAD {all:?}");
    assert!(all.iter().any(|x| x.starts_with("TIMESTMP is not a Format Token")), "{all:?}");
    assert!(all.iter().any(|x| x == "Fix the template to save"), "{all:?}");
    assert!(all.iter().any(|x| x.starts_with("Showing last valid pattern")), "{all:?}");

    // A good change not saved; closing the tab asks. Cancel keeps it open.
    // A change adds a field (a row of Fields: the Preview moves for its content, not its state).
    let changed = good.replace(" : %{GREEDY:message}", " : %{WORD:verb} %{GREEDY:message}");
    retype(&mut app, "id:format-template", &changed);
    assert!(has(&app, "Save · re-reads 1 file"), "{:?}", texts(&app));
    app.press("id:close-tab-page-format-Spring Boot").unwrap();
    settle(&mut app, 300);
    assert!(texts(&app).iter().any(|x| x.starts_with("Spring Boot has changes that are not saved.")), "{:?}", texts(&app));
    app.press("id:ask-cancel").unwrap();
    settle(&mut app, 200);
    assert!(app.press("id:ask-cancel").is_err(), "the question went away");
    assert_eq!(app.screen().input_text("id:format-template").unwrap(), Some(changed.as_str()), "still editing");

    // Close again and Save: kept in log_formats.json, the tab closes, the space is read again.
    app.press("id:close-tab-page-format-Spring Boot").unwrap();
    settle(&mut app, 300);
    app.press("id:ask-save").unwrap();
    settle(&mut app, 800);
    assert!(app.press("id:tab-page-format-Spring Boot").is_err(), "tab closed");
    let kept = std::fs::read_to_string(dir().join("config/log_formats.json")).unwrap();
    assert!(kept.contains("%{WORD:verb}"), "{kept}");
    assert!(texts(&app).iter().any(|x| x == "Saved Spring Boot · reading 1 file again"), "{:?}", texts(&app));
    assert!(bar_says(&app, "3 lines"), "the space is back: {:?}", texts(&app));

    // Discard drops the change.
    app.press("id:log-format").unwrap();
    settle(&mut app, 100);
    app.choose_menu_item("Log Format settings…").unwrap();
    settle(&mut app, 300);
    retype(&mut app, "id:format-template", &good);
    app.press("id:close-tab-page-format-Spring Boot").unwrap();
    settle(&mut app, 300);
    app.press("id:ask-discard").unwrap();
    settle(&mut app, 300);
    assert!(app.press("id:tab-page-format-Spring Boot").is_err(), "tab closed");
    let kept = std::fs::read_to_string(dir().join("config/log_formats.json")).unwrap();
    assert!(kept.contains("%{WORD:verb}"), "discarded, the saved one stays: {kept}");
}

#[test]
fn an_old_archive_cache_setting_in_the_file_is_ignored_and_not_listed() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    // A settings file from before ADR-0028: the Archive Cache Limit, and a setting that stays.
    let file = dir().join("config/settings.tsv");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    // Keys of rows that left Settings are read over too.
    std::fs::write(&file, "archiveCache\t5\nindexCache\tfalse\nloadMore\t5\nsourceCol\tfalse\nperfMonitor\tpanel\nindexCacheLimit\t2048\n").unwrap();
    let mut app = app();

    app.press("id:settings").unwrap();
    settle(&mut app, 300);
    app.press("id:set-page-files").unwrap();
    settle(&mut app, 500);
    let all = texts(&app);
    assert!(!all.iter().any(|x| x.contains("does not use it yet")), "no row that does nothing: {all:?}");
    assert!(all.iter().any(|x| x == "Warm Tab Budget") && all.iter().any(|x| x == "Index Cache Limit"), "the memory rows still show: {all:?}");
    assert_eq!(app.screen().input_text("id:set-indexCacheLimit-input").unwrap(), Some("2,048"), "the other key is read");
    assert!(!all.iter().any(|x| x == "Archive Cache Limit" || x.contains("archive cache")), "no Archive Cache Limit, no size line: {all:?}");
    let _ = std::fs::remove_file(&file);
    assert!(matches!(app.screen().input_text("id:set-archiveCache-input"), Err(_) | Ok(None)), "no field for it");
    assert!(app.press("id:reset-archiveCache").is_err(), "nothing to reset");
}

#[test]
fn the_index_cache_has_a_limit_and_at_zero_it_is_deleted() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = app();
    // Written after the start (its sweep is over): a kept index.
    let held = dir().join("config/index-cache/00000000000000ab/index.bin");
    std::fs::create_dir_all(held.parent().unwrap()).unwrap();
    std::fs::write(&held, b"x").unwrap();

    app.press("id:settings").unwrap();
    settle(&mut app, 300);
    app.press("id:set-page-files").unwrap();
    settle(&mut app, 500);
    assert!(app.press("id:set-indexCache").is_err(), "no switch");
    assert_eq!(app.screen().input_text("id:set-indexCacheLimit-input").unwrap(), Some("1,024"), "the default, in MB");

    retype(&mut app, "id:set-indexCacheLimit-input", "0");
    app.submit("id:set-indexCacheLimit-input").unwrap();
    settle(&mut app, 500);
    let kept = std::fs::read_to_string(dir().join("config/settings.tsv")).unwrap();
    assert!(kept.contains("indexCacheLimit\t0"), "{kept}");
    assert!(!dir().join("config/index-cache").exists(), "at 0, every kept index goes");
    app.press("id:reset-indexCacheLimit").unwrap();
    settle(&mut app, 300);
    assert_eq!(app.screen().input_text("id:set-indexCacheLimit-input").unwrap(), Some("1,024"));
}

#[test]
fn the_agents_page_has_the_mcp_server_off_on_port_47821() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = app();
    app.press("id:settings").unwrap();
    settle(&mut app, 300);
    app.press("id:set-page-agents").unwrap();
    settle(&mut app, 300);
    let all = texts(&app);
    for t in ["MCP Server", "Allow control", "Port"] {
        assert!(all.iter().any(|x| x == t), "{t}: {all:?}");
    }
    assert_eq!(checked(&app, "id:set-mcpServer"), Some(Checked::False), "off by default");
    assert_eq!(checked(&app, "id:set-mcpControl"), Some(Checked::False), "off by default");
    assert_eq!(app.screen().input_text("id:set-mcpPort-input").unwrap(), Some("47821"), "a port, not grouped");
    // The Port is of a server that is on.
    set_fake(Some(Fake::Run));
    app.press("id:set-mcpServer").unwrap();
    settle(&mut app, 300);
    // Not a port: kept out, said in place.
    retype(&mut app, "id:set-mcpPort-input", "80");
    app.submit("id:set-mcpPort-input").unwrap();
    settle(&mut app, 200);
    assert!(texts(&app).iter().any(|x| x.starts_with("“80” is not a whole number from 1024 to 65535")), "{:?}", texts(&app));
    assert_eq!(app.screen().input_text("id:set-mcpPort-input").unwrap(), Some("47821"));
    retype(&mut app, "id:set-mcpPort-input", "50100");
    app.submit("id:set-mcpPort-input").unwrap();
    settle(&mut app, 200);
    let kept = std::fs::read_to_string(dir().join("config/settings.tsv")).unwrap();
    assert!(kept.contains("mcpPort\t50100"), "{kept}");
    app.press("id:reset-mcpPort").unwrap();
    settle(&mut app, 200);
    assert_eq!(app.screen().input_text("id:set-mcpPort-input").unwrap(), Some("47821"));
    mcp_defaults(&mut app);
}

fn bounds(app: &Headless, id: &str) -> nsh_core::geometry::Bounds<Points> {
    app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} is not shown")).bounds
}

fn top(app: &Headless, id: &str) -> f32 {
    bounds(app, id).origin.y.0
}

#[test]
fn settings_and_the_log_format_editor_keep_their_layout_as_state_changes() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = app();
    // The Log Format editor: a bad template, a change, the question on closing, the custom token form.
    app.press("id:log-format").unwrap();
    settle(&mut app, 100);
    app.choose_menu_item("Log Format settings…").unwrap();
    settle(&mut app, 400);
    let good = app.screen().input_text("id:format-template").unwrap().unwrap().to_string();
    let (fields, preview, revert, name) = (top(&app, "format-fields-cap"), top(&app, "format-preview"), bounds(&app, "format-revert"), bounds(&app, "format-name"));
    // Typed at the end, so the last good template (the Preview's) stays the saved one.
    app.type_text("id:format-template", " %{").unwrap();
    settle(&mut app, 200);
    assert!(app.screen().count("id:format-error").unwrap() > 0 && app.screen().count("id:format-stale").unwrap() > 0, "{:?}", texts(&app));
    assert_eq!(top(&app, "format-fields-cap"), fields, "Fields stay under a bad template");
    assert_eq!(top(&app, "format-preview"), preview, "the Preview stays under a bad template");
    // A good change (another test of this binary may have saved the template already).
    let changed = good.replacen("%{TIMESTAMP:timestamp}", "%{TIMESTAMP:timestamp} ", 1);
    retype(&mut app, "id:format-template", &changed);
    assert!(has(&app, "Save · re-reads 1 file"), "{:?}", texts(&app));
    assert_eq!(bounds(&app, "format-revert"), revert, "Revert stays as Saved becomes Save · re-reads 1 file");

    app.press("id:close-tab-page-format-Spring Boot").unwrap();
    settle(&mut app, 300);
    assert!(app.screen().count("id:format-ask").unwrap() > 0, "{:?}", texts(&app));
    assert_eq!(bounds(&app, "format-name"), name, "the question lies over the editor");
    app.press("id:ask-cancel").unwrap();
    settle(&mut app, 200);

    let link = top(&app, "custom-token");
    app.press("id:custom-token").unwrap();
    settle(&mut app, 200);
    assert!(app.screen().count("id:custom-token-name").unwrap() > 0);
    assert_eq!(top(&app, "custom-token"), link, "the form opens above the link");
    // What Add refuses is said under its field; nothing moves.
    let regex = bounds(&app, "custom-token-regex");
    app.press("id:custom-token-add").unwrap();
    settle(&mut app, 150);
    assert!(app.screen().count("id:custom-token-name-error").unwrap() > 0 && app.screen().count("id:custom-token-regex-error").unwrap() == 0, "{:?}", texts(&app));
    assert_eq!(bounds(&app, "custom-token-regex"), regex, "the field below stays");
    app.type_text("id:custom-token-name", "order").unwrap();
    app.type_text("id:custom-token-regex", "[A-Z").unwrap();
    app.press("id:custom-token-add").unwrap();
    settle(&mut app, 150);
    assert!(app.screen().count("id:custom-token-name-error").unwrap() == 0 && app.screen().count("id:custom-token-regex-error").unwrap() > 0, "{:?}", texts(&app));
    assert_eq!(app.screen().input_text("id:custom-token-regex"), Ok(Some("[A-Z")), "what was typed stays");
    app.press("id:custom-token-cancel").unwrap();
    settle(&mut app, 150);

    app.press("id:settings").unwrap();
    settle(&mut app, 300);

    // A number that is not one is said in place of the help: its row and the next do not move.
    app.press("id:set-page-files").unwrap();
    settle(&mut app, 300);
    let (field, next) = (bounds(&app, "set-liveWindow-input"), top(&app, "row-fullRead"));
    retype(&mut app, "id:set-liveWindow-input", "abc");
    app.submit("id:set-liveWindow-input").unwrap();
    settle(&mut app, 200);
    assert!(app.screen().count("id:set-liveWindow-error").unwrap() > 0, "{:?}", texts(&app));
    assert_eq!(bounds(&app, "set-liveWindow-input"), field, "the field stays");
    assert_eq!(top(&app, "row-fullRead"), next, "the row below stays");

    // Keymap: the note of a recorded key keeps its line, so the table does not move.
    app.press("id:set-page-keys").unwrap();
    settle(&mut app, 300);
    let head = top(&app, "keys-head");
    app.press("id:key-app.settings").unwrap();
    settle(&mut app, 300);
    assert_eq!(top(&app, "keys-head"), head, "recording");
    // The headless agent's key presses go to the app's shortcuts, not the
    // recorder, so the note itself is not shown here: its line keeps a
    // text line's room while empty.
    let line = bounds(&app, "keys-note-line").size.height.0;
    assert!(line > 12.0, "the empty note line keeps its room: {line}");
    app.press("id:key-app.settings").unwrap();
    settle(&mut app, 200);
}

#[test]
fn nothing_moves_in_settings_when_a_value_or_the_server_changes() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    set_fake(Some(Fake::Run));
    let mut app = app();
    agents(&mut app);
    let rows = ["row-mcpServer", "row-mcpPort", "row-mcpControl", "row-mcpDevices"];
    let boxes = |app: &Headless| rows.map(|r| bounds(app, r));
    let (off, block, field) = (boxes(&app), bounds(&app, "mcp-server"), bounds(&app, "set-mcpPort-input"));
    // Every row is one height, whatever its help says.
    assert!(off.iter().all(|b| b.size.height == off[0].size.height), "{off:?}");
    // MCP Server off to on, and the dependent switches, move nothing.
    app.press("id:set-mcpServer").unwrap();
    settle(&mut app, 300);
    assert!(there(&app, "id:mcp-server-url"), "{:?}", texts(&app));
    assert_eq!(boxes(&app), off);
    assert_eq!(bounds(&app, "mcp-server"), block);
    app.press("id:set-mcpControl").unwrap();
    settle(&mut app, 200);
    app.press("id:set-mcpDevices").unwrap();
    settle(&mut app, 200);
    assert_eq!(boxes(&app), off, "changed values");
    retype(&mut app, "id:set-mcpPort-input", "50100");
    app.submit("id:set-mcpPort-input").unwrap();
    settle(&mut app, 300);
    assert_eq!((boxes(&app), bounds(&app, "set-mcpPort-input")), (off, field), "a changed number");
    mcp_defaults(&mut app);

    // A server that cannot start keeps the same block.
    set_fake(Some(Fake::Fail("port 47821 is in use by another program. ".repeat(6))));
    app.press("id:set-mcpServer").unwrap();
    settle(&mut app, 300);
    assert!(there(&app, "id:mcp-server-failed"));
    assert_eq!((boxes(&app), bounds(&app, "mcp-server")), (off, block), "failed");
    mcp_defaults(&mut app);

    // The title and the first row stay from page to page, and in a search.
    let title = bounds(&app, "settings-title").origin;
    let head = bounds(&app, "settings-head").size.height;
    for page in ["look", "log", "files", "devices", "keys"] {
        app.press(&format!("id:set-page-{page}")).unwrap();
        settle(&mut app, 300);
        assert_eq!((bounds(&app, "settings-title").origin, bounds(&app, "settings-head").size.height), (title, head), "{page}");
    }
    retype(&mut app, "id:settings-search", "window");
    assert_eq!(bounds(&app, "settings-title").origin, title, "search");
    app.clear("id:settings-search").unwrap();
}

// ----- Settings › Agents: the MCP Server line (task 6.2) -----------------------
// The running and failing cases use the pretend server of
// `log_nsh::mcp::status::testing` (set_fake), which follows the MCP Server
// switch and Port like the real one.

use log_nsh::mcp::status::testing::{set_fake, Fake};

fn there(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap() > 0
}

fn agents(app: &mut Headless) {
    app.press("id:settings").unwrap();
    settle(app, 300);
    app.press("id:set-page-agents").unwrap();
    settle(app, 300);
}

/// Back to the defaults, for the next test (they share the config folder).
fn mcp_defaults(app: &mut Headless) {
    set_fake(None);
    if checked(app, "id:set-mcpServer") == Some(Checked::True) {
        app.press("id:set-mcpServer").unwrap();
        settle(app, 200);
    }
    // Not there while the port is the default.
    if there(app, "id:reset-mcpPort") {
        app.press("id:reset-mcpPort").unwrap();
        settle(app, 200);
    }
}

#[test]
fn searching_mcp_finds_the_agents_settings() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = app();
    app.press("id:settings").unwrap();
    settle(&mut app, 300);
    app.type_text("id:settings-search", "MCP").unwrap();
    settle(&mut app, 300);
    for k in ["mcpServer", "mcpControl", "mcpDevices", "mcpPort"] {
        assert!(there(&app, &format!("id:row-{k}")), "{k}: {:?}", texts(&app));
    }
    assert!(texts(&app).iter().filter(|x| *x == "Agents").count() >= 2, "each found row names its page: {:?}", texts(&app));
}

#[test]
fn the_mcp_server_off_shows_a_hint_and_no_copy() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    set_fake(None);
    let mut app = app();
    agents(&mut app);
    assert!(there(&app, "id:mcp-server-off"), "{:?}", texts(&app));
    assert!(!there(&app, "id:mcp-server-url"));
    assert!(!there(&app, "id:mcp-copy-config"), "no copy while off");
    // Allow control is under the server: blocked while it is off.
    assert!(app.screen().accessibility_state("id:set-mcpControl").unwrap().disabled, "needs the MCP Server");
    let _ = app.press("id:set-mcpControl");
    settle(&mut app, 200);
    assert_eq!(checked(&app, "id:set-mcpControl"), Some(Checked::False), "still off");
    // The permissions are set in one step under the server.
    let left = |id: &str| bounds(&app, id).origin.x.0;
    assert_eq!(left("set-mcpControl-label"), left("set-mcpDevices-label"));
    assert!(left("set-mcpControl-label") > left("set-mcpServer-label"));
}

#[test]
fn allow_devices_needs_allow_control_and_says_how_many_devices() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    set_fake(None);
    let mut app = app();
    agents(&mut app);
    set_fake(Some(Fake::Run));
    app.press("id:set-mcpServer").unwrap();
    settle(&mut app, 300);
    // Third, after MCP Server and Allow control; off, and cannot be turned on yet.
    let all = texts(&app);
    let at = |t: &str| all.iter().position(|x| x == t).unwrap_or_else(|| panic!("{t}: {all:?}"));
    assert!(at("MCP Server") < at("Allow control") && at("Allow control") < at("Allow devices"), "{all:?}");
    assert_eq!(checked(&app, "id:set-mcpDevices"), Some(Checked::False), "off by default");
    assert!(app.screen().accessibility_state("id:set-mcpDevices").unwrap().disabled, "needs Allow control");
    // A press (if the disabled switch takes one at all) changes nothing.
    let _ = app.press("id:set-mcpDevices");
    settle(&mut app, 200);
    assert_eq!(checked(&app, "id:set-mcpDevices"), Some(Checked::False), "still off");
    // No Device marked: 0, and where the box is.
    assert!(texts(&app).iter().any(|x| x.starts_with("0 Devices marked for agents") && x.contains("each Device's Settings")), "{:?}", texts(&app));
    // With Allow control on, it turns on; Allow control off takes it off.
    app.press("id:set-mcpControl").unwrap();
    settle(&mut app, 200);
    app.press("id:set-mcpDevices").unwrap();
    settle(&mut app, 200);
    assert_eq!(checked(&app, "id:set-mcpDevices"), Some(Checked::True));
    app.press("id:set-mcpControl").unwrap();
    settle(&mut app, 200);
    assert_eq!(checked(&app, "id:set-mcpControl"), Some(Checked::False));
    assert_eq!(checked(&app, "id:set-mcpDevices"), Some(Checked::False), "off with Allow control");
    // The server off takes both off.
    app.press("id:set-mcpControl").unwrap();
    settle(&mut app, 200);
    app.press("id:set-mcpDevices").unwrap();
    settle(&mut app, 200);
    app.press("id:set-mcpServer").unwrap();
    settle(&mut app, 300);
    assert_eq!(checked(&app, "id:set-mcpControl"), Some(Checked::False), "off with the server");
    assert_eq!(checked(&app, "id:set-mcpDevices"), Some(Checked::False), "off with the server");
    mcp_defaults(&mut app);
}

#[test]
fn the_mcp_server_running_shows_its_address_and_copies_the_config() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    set_fake(Some(Fake::Run));
    let mut app = app();
    agents(&mut app);
    app.press("id:set-mcpServer").unwrap();
    settle(&mut app, 300);
    assert!(has(&app, "http://127.0.0.1:47821/mcp"), "{:?}", texts(&app));
    // The address is between the switch and the Port.
    let y = |id: &str| top(&app, id);
    assert!(y("row-mcpServer") < y("mcp-server") && y("mcp-server") < y("row-mcpPort") && y("row-mcpPort") < y("row-mcpControl"));
    assert!(!there(&app, "id:mcp-server-off"));
    app.press("id:mcp-copy-config").unwrap();
    settle(&mut app, 300);
    let clip = app.screen().clipboard().unwrap_or_default().to_string();
    assert!(clip.contains("http://127.0.0.1:47821/mcp") && clip.contains("Authorization") && clip.contains("Bearer "), "{clip}");
    let token = clip.split("Bearer ").nth(1).unwrap().split('"').next().unwrap().to_string();
    assert!(!token.is_empty());
    assert!(texts(&app).iter().all(|x| !x.contains(&token)), "the token is never on the page: {:?}", texts(&app));
    assert!(texts(&app).iter().any(|x| x.starts_with("Copied the MCP connection config")), "said in the status bar: {:?}", texts(&app));

    // A new Port: the address follows.
    retype(&mut app, "id:set-mcpPort-input", "50100");
    app.submit("id:set-mcpPort-input").unwrap();
    settle(&mut app, 300);
    assert!(has(&app, "http://127.0.0.1:50100/mcp"), "{:?}", texts(&app));
    assert!(!has(&app, "http://127.0.0.1:47821/mcp"));
    app.press("id:mcp-copy-config").unwrap();
    settle(&mut app, 300);
    assert!(app.screen().clipboard().unwrap_or_default().contains("http://127.0.0.1:50100/mcp"));

    // Off again: no address, no copy.
    app.press("id:set-mcpServer").unwrap();
    settle(&mut app, 300);
    assert!(there(&app, "id:mcp-server-off"));
    assert!(!there(&app, "id:mcp-copy-config"));
    mcp_defaults(&mut app);
}

#[test]
fn the_mcp_server_that_cannot_start_says_why() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    set_fake(Some(Fake::Fail("port 47821 is in use by another program.".into())));
    let mut app = app();
    agents(&mut app);
    app.press("id:set-mcpServer").unwrap();
    settle(&mut app, 300);
    assert!(has(&app, "The MCP Server is not running: port 47821 is in use by another program."), "{:?}", texts(&app));
    assert!(there(&app, "id:mcp-server-failed"));
    assert!(!there(&app, "id:mcp-server-url"));
    assert!(!there(&app, "id:mcp-copy-config"), "no copy when it cannot start");
    mcp_defaults(&mut app);
}

#[test]
fn the_performance_monitor_has_no_row_and_its_command_keeps_nothing() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = app();
    app.press("id:settings").unwrap();
    settle(&mut app, 300);
    app.press("id:set-page-look").unwrap();
    settle(&mut app, 300);
    assert!(!has(&app, "Performance Monitor") && !has(&app, "Diagnostics"), "{:?}", texts(&app));
    app.press_key("mod+k").unwrap();
    settle(&mut app, 300);
    app.type_text("id:pal-input", "performance monitor").unwrap();
    settle(&mut app, 300);
    app.press("id:pal-workspace-toggle_performance_monitor").unwrap();
    settle(&mut app, 300);
    let kept = std::fs::read_to_string(dir().join("config/settings.tsv")).unwrap_or_default();
    assert!(!kept.contains("perfMonitor"), "for this run only: {kept}");
}

#[test]
fn search_highlight_is_one_value_in_the_find_bar_and_in_settings() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = app();
    let kept = || std::fs::read_to_string(dir().join("config/settings.tsv")).unwrap_or_default();
    let painted = |app: &Headless| app.screen().accessibility_state("id:fp-search-highlight").unwrap().pressed == Some(Checked::True);
    if app.screen().count("id:fp-search-highlight").unwrap_or(0) == 0 {
        app.press_key("mod+j").unwrap();
        settle(&mut app, 300);
    }
    assert!(painted(&app), "on by default");
    assert!(!has(&app, "All Log Spaces") && !has(&app, "Change in Settings"), "the icon alone: {:?}", texts(&app));

    // Off in the Find bar: kept, and off on its row in Settings.
    app.press("id:fp-search-highlight").unwrap();
    settle(&mut app, 200);
    assert!(!painted(&app));
    assert!(kept().contains("searchHighlight\tfalse"), "{}", kept());
    app.press("id:settings").unwrap();
    settle(&mut app, 300);
    app.press("id:set-page-log").unwrap();
    settle(&mut app, 300);
    assert_eq!(checked(&app, "id:set-searchHighlight"), Some(Checked::False));

    // On in Settings: on in the Find bar, and no longer kept.
    app.press("id:set-searchHighlight").unwrap();
    settle(&mut app, 200);
    assert!(!kept().contains("searchHighlight"), "{}", kept());
    app.press("id:close-tab-page-settings").unwrap();
    settle(&mut app, 300);
    assert!(painted(&app));
}

fn from_palette(app: &mut Headless, typed: &str, press: &str) {
    app.press_key("mod+k").unwrap();
    settle(app, 200);
    app.type_text("id:pal-input", typed).unwrap();
    settle(app, 200);
    app.press(press).unwrap();
    settle(app, 400);
}

#[test]
fn the_command_palette_opens_settings_where_it_says() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = app();
    // The page the left list shows as chosen (none while a search shows).
    let page = |app: &Headless| {
        let on = |p: &&str| app.screen().accessibility_state(&format!("id:set-page-{p}")).unwrap().selected;
        ["look", "log", "files", "devices", "agents", "keys", "formats", "plugins"].into_iter().find(on)
    };

    // A setting: its page, as Settings opens and while it shows.
    from_palette(&mut app, "theme", "id:pal-setting-theme");
    assert_eq!(page(&app), Some("look"));
    from_palette(&mut app, "density", "id:pal-setting-density");
    assert_eq!(page(&app), Some("log"));

    // A search: the field has the words, and every match shows.
    from_palette(&mut app, "density", "id:pal-search-settings");
    assert_eq!(app.screen().input_text("id:settings-search"), Ok(Some("density")));
    assert_eq!(page(&app), None);

    // The Keymap command: its page, the search gone.
    from_palette(&mut app, "keymap", "id:pal-workspace-open_keymap");
    assert_eq!(page(&app), Some("keys"));
    assert_eq!(app.screen().input_text("id:settings-search"), Ok(Some("")));
}

/// On Linux: the only platform whose key presses the headless keyboard gives to a focused view.
#[test]
fn the_palettes_keyboard_button_waits_for_the_commands_new_shortcut() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = app_on(Os::Linux);

    from_palette(&mut app, "keymap", "id:pal-rebind-workspace-open_keymap");
    assert!(has(&app, "Press keys…  Esc cancels"), "{:?}", texts(&app));
    app.press_key("mod+alt+9").unwrap();
    settle(&mut app, 200);
    assert!(texts(&app).iter().any(|t| t.contains("now runs Workspace: Keymap")), "{:?}", texts(&app));
    std::fs::remove_file(dir().join("config/keymap.json")).unwrap();

    // A key another command has is heard, and does not run it (Ctrl+P would open Open Files).
    app.press("id:set-page-keys").unwrap();
    settle(&mut app, 300);
    retype(&mut app, "id:keys-search", "keymap");
    app.press("id:key-app.keymap").unwrap();
    settle(&mut app, 300);
    app.press_key("mod+p").unwrap();
    settle(&mut app, 300);
    assert!(texts(&app).iter().any(|t| t.contains("now runs Workspace: Keymap — Workspace: Open Files… no longer has it")), "{:?}", texts(&app));
    assert!(has(&app, "User"), "{:?}", texts(&app));

    // ↺ puts it back, and does not start a recording of its row.
    app.press("id:key-app.keymap-reset").unwrap();
    settle(&mut app, 300);
    assert!(has(&app, "Workspace: Keymap is back to its default."), "{:?}", texts(&app));
    assert!(!there(&app, "id:key-app.keymap-reset") && !has(&app, "Press keys…  Esc cancels"));

    // The page writes keys as the computer the test runs on does.
    let ctrl_o = if cfg!(target_os = "macos") { "⌘O" } else { "Ctrl+O" };
    // Search by pressing keys: the whole Shortcut, in quotes; Esc gives the keys back to the app.
    app.press("id:keys-find").unwrap();
    settle(&mut app, 300);
    app.press_key("mod+o").unwrap();
    settle(&mut app, 300);
    assert_eq!(app.screen().input_text("id:keys-search"), Ok(Some(format!("\"{ctrl_o}\"").as_str())));
    assert!(there(&app, "id:key-log_space.new") && !there(&app, "id:key-workspace.quick_connect"), "{:?}", texts(&app));
    app.press_key("escape").unwrap();
    settle(&mut app, 300);
    app.clear("id:keys-search").unwrap();
    app.press("id:key-log_space.new-more").unwrap();
    settle(&mut app, 200);
    app.choose_menu_item(&format!("Remove {ctrl_o}")).unwrap();
    settle(&mut app, 300);
    assert!(texts(&app).iter().any(|t| *t == format!("{ctrl_o} no longer runs Workspace: Open Files….")), "{:?}", texts(&app));
    std::fs::remove_file(dir().join("config/keymap.json")).unwrap();

    // A command the Keymap does not have says so, and nothing waits.
    from_palette(&mut app, "theme", "id:pal-rebind-theme-select");
    assert!(has(&app, "That command has no shortcut to change here."), "{:?}", texts(&app));
    assert!(!has(&app, "Press keys…  Esc cancels"));
}

// ----- Narrow windows (responsive-and-hints/02) --------------------------------

/// The window `width` wide, the Settings tab laid out again.
fn narrow(app: &mut Headless, width: f32) {
    app.set_viewport(Size { width: Points(width), height: Points(900.0) }).unwrap();
    settle(app, 300);
}

fn right(app: &Headless, id: &str) -> f32 {
    let b = bounds(app, id);
    b.origin.x.0 + b.size.width.0
}

fn bottom(app: &Headless, id: &str) -> f32 {
    let b = bounds(app, id);
    b.origin.y.0 + b.size.height.0
}

fn left(app: &Headless, id: &str) -> f32 {
    bounds(app, id).origin.x.0
}

/// Every row of a page: its key and an id of its control's far end.
const ROWS: [(&str, &[(&str, &str)]); 5] = [
    ("look", &[("theme", "set-theme"), ("appearance", "set-appearance-dark"), ("textSize", "set-textSize-110"), ("dataFont", "set-dataFont"), ("dataFontSize", "set-dataFontSize-plus")]),
    ("log", &[("syntaxColor", "set-syntaxColor"), ("valueColors", "set-valueColors"), ("searchHighlight", "set-searchHighlight"), ("density", "set-density-comfortable"), ("timeGap", "set-timeGap-input")]),
    ("files", &[("liveWindow", "set-liveWindow-input"), ("fullRead", "set-fullRead-input"), ("globFiles", "set-globFiles-input"), ("warmBudget", "set-warmBudget-input"), ("indexCacheLimit", "set-indexCacheLimit-input")]),
    ("devices", &[("downloadDir", "set-downloadDir-choose"), ("editor", "set-editor-input"), ("adbProgram", "set-adbProgram-choose"), ("adbPort", "set-adbPort-input")]),
    ("agents", &[("mcpServer", "set-mcpServer"), ("mcpPort", "set-mcpPort-input"), ("mcpControl", "set-mcpControl"), ("mcpDevices", "set-mcpDevices")]),
];

/// The rows whose control is a switch: narrow enough to stay beside its text at every width.
const SWITCHES: [&str; 6] = ["syntaxColor", "valueColors", "searchHighlight", "mcpServer", "mcpControl", "mcpDevices"];

/// Every row of every page: nothing over anything, nothing past its row.
/// `stacked`: the control is under the text, else beside it.
fn rows_fit(app: &mut Headless, width: f32, stacked: bool) {
    narrow(app, width);
    for (page, rows) in ROWS {
        app.press(&format!("id:set-page-{page}")).unwrap();
        settle(app, 300);
        for &(key, control) in rows {
            let at = format!("{key} at {width}");
            let (row, info, side, name, place) = (format!("row-{key}"), format!("set-{key}-info"), format!("set-{key}-control"), format!("set-{key}-label"), format!("set-{key}-place"));
            assert!(right(app, &row) <= width + 0.5, "{at}: the row is past the window");
            // A row with no place has none to check.
            let placed = there(app, &format!("id:{place}"));
            if placed {
                assert!(right(app, &name) <= left(app, &place) + 0.5, "{at}: the place is over the name");
                assert!(right(app, &place) <= right(app, &row) + 0.5, "{at}: the place is past its row");
            }
            for id in [name.as_str(), info.as_str(), side.as_str(), control] {
                assert!(left(app, id) >= left(app, &row) - 0.5 && right(app, id) <= right(app, &row) + 0.5, "{at}: {id} is past its row");
            }
            if stacked && !SWITCHES.contains(&key) {
                assert!(top(app, &side) >= bottom(app, &info) - 0.5, "{at}: the control is under the text");
            } else {
                assert!(left(app, &side) >= right(app, &info) - 0.5, "{at}: the control is beside the text");
            }
        }
    }
}

#[test]
fn a_narrow_window_puts_every_control_under_its_text() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    set_fake(Some(Fake::Run));
    let mut app = app();
    app.press("id:settings").unwrap();
    settle(&mut app, 300);
    rows_fit(&mut app, 1400.0, false);
    let full = bounds(&app, "settings-nav").size.width.0;
    rows_fit(&mut app, 960.0, true);
    assert_eq!(bounds(&app, "settings-nav").size.width.0, full, "the page list keeps its width at 960");
    rows_fit(&mut app, 720.0, true);
    assert!(bounds(&app, "settings-nav").size.width.0 < full, "and is compact at 720");

    // The MCP address gives way to the button.
    app.press("id:set-mcpServer").unwrap();
    settle(&mut app, 300);
    for width in [960.0, 720.0] {
        narrow(&mut app, width);
        assert!(right(&app, "mcp-server-url") <= left(&app, "mcp-copy-config") + 0.5, "{width}: the address is over the button");
        assert!(right(&app, "mcp-copy-config") <= width + 0.5, "{width}: the button is past the window");
    }
    mcp_defaults(&mut app);
}

#[test]
fn the_keymap_columns_never_lie_over_each_other() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = app();
    app.press("id:settings").unwrap();
    settle(&mut app, 300);
    app.press("id:set-page-keys").unwrap();
    settle(&mut app, 300);
    for width in [1400.0, 960.0, 720.0] {
        narrow(&mut app, width);
        for id in ["app.settings", "search.prev_match"] {
            let [name, keys, source] = ["name", "keys", "source"].map(|part| format!("key-{id}-{part}"));
            let side_by_side = width > 1000.0;
            if side_by_side {
                assert!(right(&app, &name) <= left(&app, &keys) + 0.5, "{width} {id}: the shortcut is over the name");
            } else {
                assert!(top(&app, &keys) >= bottom(&app, &name) - 0.5, "{width} {id}: the shortcut is under the name");
            }
            assert!(right(&app, &keys) <= left(&app, &source) + 0.5, "{width} {id}: the source is over the shortcut");
            assert!(right(&app, &source) <= width + 0.5, "{width} {id}: the source is past the window");
            if side_by_side {
                assert_eq!(left(&app, "keys-head-shortcut"), left(&app, &keys), "{width}: the head's columns are the rows'");
                assert_eq!(left(&app, "keys-head-source"), left(&app, &source), "{width}");
            } else {
                assert!(!there(&app, "id:keys-head-shortcut"), "{width}: one column, one head");
            }
        }
    }
}

// ----- Help only where the name does not say it (responsive-and-hints/08) -------

#[test]
fn a_row_shows_help_only_where_its_name_does_not_say_it() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    set_fake(None);
    let mut app = app();
    app.press("id:settings").unwrap();
    settle(&mut app, 300);
    let bare = ["theme", "appearance", "textSize", "dataFont", "dataFontSize", "syntaxColor", "valueColors", "density", "downloadDir"];
    for width in [1400.0, 720.0] {
        narrow(&mut app, width);
        // One height for the rows with help, one for those without; a switch, which never stacks, has its own two.
        let (mut with, mut without, mut with_switch, mut bare_switch) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (page, rows) in ROWS {
            app.press(&format!("id:set-page-{page}")).unwrap();
            settle(&mut app, 300);
            for &(key, _) in rows {
                let helped = there(&app, &format!("id:set-{key}-help"));
                assert_eq!(helped, !bare.contains(&key), "{key}");
                let height = bounds(&app, &format!("row-{key}")).size.height.0;
                match (helped, SWITCHES.contains(&key)) {
                    (true, false) => with.push(height),
                    (false, false) => without.push(height),
                    (true, true) => with_switch.push(height),
                    (false, true) => bare_switch.push(height),
                }
            }
        }
        for heights in [&with, &without, &with_switch, &bare_switch] {
            assert!(heights.iter().all(|h| (h - heights[0]).abs() < 0.5), "{width}: {heights:?}");
        }
        assert!(without[0] < with[0] && bare_switch[0] < with_switch[0], "{width}: {without:?} {with:?} {bare_switch:?} {with_switch:?}");
    }
}

#[test]
fn the_pages_say_little_about_themselves() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = app();
    app.press("id:settings").unwrap();
    settle(&mut app, 300);
    let says = |app: &Headless, start: &str| texts(app).iter().any(|x| x.starts_with(start));
    assert!(!says(&app, "Changes apply at once"), "{:?}", texts(&app));
    assert!(!says(&app, "How lines look"), "{:?}", texts(&app));
    for (page, about) in [("agents", "Let an AI agent"), ("formats", "Templates that turn a line into columns"), ("plugins", "Reader Plugins read a Log Format's lines")] {
        app.press(&format!("id:set-page-{page}")).unwrap();
        settle(&mut app, 300);
        assert!(says(&app, about), "{page}: {:?}", texts(&app));
    }
    app.press("id:set-page-keys").unwrap();
    settle(&mut app, 300);
    assert!(has(&app, "Click a command, then press its new shortcut. Terminal Commands keep theirs in commands.toml."), "{:?}", texts(&app));
    retype(&mut app, "id:settings-search", "window");
    assert!(!says(&app, "Settings of every page"), "{:?}", texts(&app));
}

/// Close All Tabs asks about each Log Format not saved, one after the other; Cancel keeps that one only.
#[test]
fn closing_all_tabs_asks_about_each_format_not_saved() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = app();
    app.press("id:log-format").unwrap();
    settle(&mut app, 100);
    app.choose_menu_item("Log Format settings…").unwrap();
    settle(&mut app, 400);
    app.type_text("id:format-template", " ").unwrap();
    settle(&mut app, 200);
    app.press_key("mod+,").unwrap();
    settle(&mut app, 400);
    app.press("id:set-page-formats").unwrap();
    settle(&mut app, 300);
    app.press("id:format-new").unwrap();
    settle(&mut app, 400);
    app.type_text("id:format-template", "x").unwrap();
    settle(&mut app, 200);
    let asked = |app: &Headless| texts(app).into_iter().find(|x| x.contains("has changes that are not saved."));
    app.right_click("id:tab-page-format-Spring Boot").unwrap();
    settle(&mut app, 100);
    app.choose_menu_item("Close All Tabs").unwrap();
    settle(&mut app, 400);
    let first = asked(&app).expect("the first is asked about");
    app.press("id:ask-cancel").unwrap();
    settle(&mut app, 400);
    let second = asked(&app).expect("then the second");
    assert_ne!(first, second);
    app.press("id:ask-discard").unwrap();
    settle(&mut app, 400);
    assert_eq!(asked(&app), None);
    assert!(app.screen().count("id:tab-page-format-Spring Boot").unwrap() > 0, "Cancel kept it: {:?}", texts(&app));
    assert_eq!(app.screen().count("id:tab-page-settings").unwrap(), 0, "the others closed");
}
