//! A Scope change over a Live Log Space draws again the rows it shows, so a
//! line held outside the new Scope is muted at once, and "Drop N lines"
//! draws them again without it (headless, `nsh-testing`, over a
//! `FakeRemote`). Its own test binary: the config folder and the fake are
//! per process.

use log_core::remote::server::{AuthMethod, Server, ServerStore};
use log_core::device::{self, FakeRemote, Store};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// Whether something on screen is labelled `t`: the status bar says its line count in a label, not in text.
fn bar_says(app: &Headless, t: &str) -> bool {
    app.screen().count(&format!("label:{t}")).unwrap_or(0) > 0
}

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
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

/// Every fourth line is an ERROR.
fn line(i: usize) -> String {
    let level = if i % 4 == 3 { "ERROR" } else { "INFO" };
    format!("2026-12-08 10:{:02}:{:02}.000 {level} api line {i}\n", i / 60, i % 60)
}

fn seed(root: &PathBuf) {
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", agent)).unwrap();
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    assert!(Store::load().devices().iter().any(|d| d.name == "prod-2"));
}

#[test]
fn a_scope_change_draws_the_rows_shown_again() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_scope_muted_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // SAFETY: set before the engine starts, in this test binary's only test.
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    seed(&root);
    let fake = FakeRemote::new();
    const APP: &str = "/var/log/api/app.log";
    fake.put(APP, &(0..20).map(line).collect::<String>());
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);

    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(1000.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);

    app.press_key("mod+o").unwrap();
    settle(&mut app, 150);
    app.clear("id:pk-input").unwrap();
    app.type_text("id:pk-input", &format!("prod-2:{APP}")).unwrap();
    until(&mut app, "typed file", |a| has(a, "app.log") && has(a, "the newest lines"));
    app.press("id:pk-follow").unwrap();
    until(&mut app, "following", |a| bar_says(a, "20 lines") && shows(a, "row-19"));
    settle(&mut app, 400);

    // Hide the level INFO: the lines held stay, muted: the rows shown are built again.
    log_nsh::diagnostics::probe::take();
    app.hover("id:cell-level-3").unwrap();
    app.right_click("id:cell-level-3").unwrap();
    settle(&mut app, 150);
    app.choose_menu_item("Hide level “INFO”").unwrap();
    settle(&mut app, 600);
    settle(&mut app, 600);
    // The chip gives way: Copy as file stays in the bar, not under the right dock.
    let right = |id: &str| app.screen().layout(id).unwrap().map(|l| l.bounds.origin.x.0 + l.bounds.size.width.0).unwrap_or(f32::MAX);
    let dock = app.screen().layout("id:right-dock").unwrap().unwrap().bounds.origin.x.0;
    assert!(right("id:live-copy") <= dock, "Copy as file ends at {} under the dock at {dock}", right("id:live-copy"));
    // The row is filled: Copy as file ends at the bar's padding.
    assert!(right("id:viewbar") - right("id:live-copy") <= 12.0, "room is left after Copy as file: {} of {}", right("id:live-copy"), right("id:viewbar"));
    let c = log_nsh::diagnostics::probe::take();
    // Three of four lines are INFO: the rows shown are all drawn again, muted or not.
    assert!(c.main_rows.len() >= 15, "the rows shown are drawn again: built {:?}", c.main_rows);
    assert!(bar_says(&app, "20 lines"), "nothing went: {:?}", texts(&app));

    // The Scope panel's notice drops the lines: they go; the rows left are drawn again where they moved.
    log_nsh::diagnostics::probe::take();
    app.press_key("mod+alt+4").unwrap();
    settle(&mut app, 300);
    assert!(app.screen().count("id:scope-notice").unwrap() == 1, "the notice: {:?}", texts(&app));
    // Off, then on again: a narrowing, so the lines held stay until dropped (ADR-0040).
    app.press("id:scope-switch").unwrap();
    until(&mut app, "off", |a| has(a, "1 on · off") && !shows(a, "scope-notice"));
    // Turning it off reads the file again: a line read once the Scope is on again would not be held.
    settle(&mut app, 1500);
    until(&mut app, "read again", |a| bar_says(a, "20 lines"));
    app.press("id:scope-switch").unwrap();
    until(&mut app, "on again", |a| has(a, "1 on") && shows(a, "scope-drop"));
    assert!(bar_says(&app, "20 lines") && texts(&app).iter().any(|t| t.starts_with("Scope on") && t.ends_with("held stay")), "{:?}", texts(&app));
    log_nsh::diagnostics::probe::take();
    app.press("id:scope-drop").unwrap();
    until(&mut app, "the lines went", |a| bar_says(a, "5 lines"));
    settle(&mut app, 600);
    let c = log_nsh::diagnostics::probe::take();
    assert!(!c.main_rows.is_empty(), "rows drawn again after the drop");

    // A source unticked is said in the panel, which opens Sources; "Clear all" leaves it alone, so it does not show for it alone.
    assert!(shows(&app, "scope-clear-all") && !shows(&app, "scope-sources") && has(&app, "1 on"), "{:?}", texts(&app));
    app.press("id:live-state").unwrap();
    until(&mut app, "Sources", |a| shows(a, "live-source-app.log"));
    app.press("id:live-source-app.log").unwrap();
    app.press_key("escape").unwrap();
    until(&mut app, "the source is said", |a| has(a, "1 source is not kept") && has(a, "2 on"));
    app.press("id:scope-clear-all").unwrap();
    until(&mut app, "only the source is left", |a| has(a, "1 on") && !shows(a, "scope-clear-all"));
    app.press("id:scope-switch").unwrap();
    until(&mut app, "off", |a| has(a, "1 on · off") && has(a, "1 source unticked"));
    app.press("id:scope-sources").unwrap();
    until(&mut app, "Sources from the panel", |a| shows(a, "live-source-app.log"));
    // The row closes it too.
    app.hover("id:scope-sources").unwrap();
    app.press("id:scope-sources").unwrap();
    until(&mut app, "closed by its row", |a| !shows(a, "live-sources-panel"));
    app.press("id:scope-sources").unwrap();
    until(&mut app, "Sources again", |a| shows(a, "live-source-app.log"));
    // It hangs from the row that opened it, and stays when a tick takes that row away.
    let (row, card) = (app.screen().layout("id:scope-sources").unwrap().unwrap().bounds, app.screen().layout("id:live-sources-panel").unwrap().unwrap().bounds);
    let below = card.origin.y.0 - (row.origin.y.0 + row.size.height.0);
    assert!((0.0..=12.0).contains(&below), "the panel is {below} under its row: {row:?} {card:?}");
    app.press("id:live-source-app.log").unwrap();
    until(&mut app, "the row goes", |a| !shows(a, "scope-sources"));
    assert!(shows(&app, "live-source-app.log"), "the panel stays open: {:?}", texts(&app));
    let _ = std::fs::remove_dir_all(&root);
}
