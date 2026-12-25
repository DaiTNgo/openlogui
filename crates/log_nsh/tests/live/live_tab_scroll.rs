//! A Live batch does not scroll the Bottom View's tabs (headless, `nsh-testing`, over a `FakeRemote`): with 13
//! Bookmarks lists, the row scrolled by hand stays where it is while lines come in (bottom-view-many-tabs 02).

use log_core::remote::server::{AuthMethod, Server, ServerStore};
use log_core::device::{self, FakeRemote, Store};
use nsh_core::element::Root;
use nsh_core::geometry::{Point, Points, Size};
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

fn line(i: usize) -> String {
    format!("2026-12-08 10:{:02}:{:02}.000 INFO api line {i}\n", i / 60, i % 60)
}

fn left(app: &Headless, id: &str) -> f32 {
    app.screen().layout(&format!("id:{id}")).unwrap().unwrap().bounds.origin.x.0
}

fn seed(root: &PathBuf) {
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", agent)).unwrap();
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    std::fs::write(root.join("cfg/bottom_tabs.tsv"), "lists\t8 9 10 11 12 13 14 15 16 17 18 19 20\nlist\t20\n").unwrap();
    assert!(Store::load().devices().iter().any(|d| d.name == "prod-2"));
}

#[test]
fn a_live_batch_leaves_the_tabs_scrolled_by_hand() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_live_tab_scroll_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // SAFETY: set before the engine starts; tests take turns (`serial`).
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
    config.viewport = Size { width: Points(1300.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);
    app.press_key("mod+o").unwrap();
    settle(&mut app, 150);
    app.clear("id:pk-input").unwrap();
    app.type_text("id:pk-input", &format!("prod-2:{APP}")).unwrap();
    until(&mut app, "typed file", |a| has(a, "app.log") && has(a, "the newest lines"));
    app.press("id:pk-follow").unwrap();
    until(&mut app, "following", |a| bar_says(a, "20 lines"));

    if !shows(&app, "bv-tab-bm") {
        app.press("id:bottom-view").unwrap();
        settle(&mut app, 200);
    }
    app.press("id:bv-tab-bm").unwrap();
    settle(&mut app, 700);
    let shown = left(&app, "fp-bookmarks-20");
    app.wheel("id:bv-strip-bm", Point { x: Points(0.0), y: Points(-300.0) }).unwrap();
    settle(&mut app, 200);
    let by_hand = left(&app, "fp-bookmarks-20");
    assert!(by_hand > shown + 100.0, "scrolled away from the open tab: {shown} → {by_hand}");
    for batch in 0..3 {
        let from = 20 + batch * 3;
        fake.grow(APP, &(from..from + 3).map(line).collect::<String>());
        let total = format!("{} lines", from + 3);
        until(&mut app, "the batch shown", |a| bar_says(a, &total));
        settle(&mut app, 300);
        assert_eq!(left(&app, "fp-bookmarks-20"), by_hand, "batch {batch}");
    }
    let _ = std::fs::remove_dir_all(&root);
}
