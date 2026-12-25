//! What a Live batch leaves alone of the smaller work on the UI thread
//! (headless, `nsh-testing`, over a `FakeRemote`; `.scratch/rebuild-on-change`
//! ticket 17): the Breaks above the rows, the list of Log Spaces, the saving
//! of `spaces.json`, the Inspector's bands and the ruler's Marker lane
//! (`log_nsh::diagnostics::probe`; ticket 18).

use log_core::remote::server::{AuthMethod, Server, ServerStore};
use log_core::device::{self, FakeRemote, Store};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size, point};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

fn texts(app: &Headless) -> Vec<String> {
    let mut v: Vec<String> = app.screen().texts().into_iter().map(str::to_string).collect();
    // The status bar says its line count in a label, not in text.
    v.extend(app.screen().accessibility(Some("id:info")).ok().flatten().map(|i| i.name));
    v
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

fn seed(root: &PathBuf) {
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", agent)).unwrap();
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    assert!(Store::load().devices().iter().any(|d| d.name == "prod-2"));
}

#[test]
fn a_live_batch_runs_none_of_the_small_ui_work() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_batch_ui_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // SAFETY: set before the engine starts, in this test binary's only test running (`serial`).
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
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);

    app.press_key("mod+o").unwrap();
    settle(&mut app, 150);
    app.clear("id:pk-input").unwrap();
    app.type_text("id:pk-input", &format!("prod-2:{APP}")).unwrap();
    until(&mut app, "typed file", |a| has(a, "app.log") && has(a, "the newest lines"));
    app.press("id:pk-follow").unwrap();
    until(&mut app, "following", |a| has(a, "20 lines") && shows(a, "row-19"));

    // The Inspector on a line, with its Time band.
    app.press_key("mod+i").unwrap();
    settle(&mut app, 200);
    app.press("id:msg-20").unwrap();
    until(&mut app, "the Time band", |a| shows(a, "time-band"));
    // Past the looks back (120 ms) and the gathered save (500 ms).
    settle(&mut app, 900);

    for batch in 0..3 {
        let from = 20 + batch * 3;
        log_nsh::diagnostics::probe::take();
        fake.grow(APP, &(from..from + 3).map(line).collect::<String>());
        // With a line selected the status bar says which of how many.
        let total = format!("20 of {}", from + 3);
        until(&mut app, "the batch shown", |a| has(a, &total));
        settle(&mut app, 900);
        let c = log_nsh::diagnostics::probe::take();
        assert_eq!(c.top_break_builds, 0, "batch {batch}: the Breaks above the rows");
        assert_eq!(c.list_sets, 0, "batch {batch}: the whole list of Log Spaces");
        assert_eq!(c.saves_made, 0, "batch {batch}: spaces.json made");
        // Line 20 is the newest line: the first batch brings its "Next line", once.
        assert_eq!(c.time_band_builds, usize::from(batch == 0), "batch {batch}: the Time band");
        assert_eq!(c.process_band_builds, 0, "batch {batch}: the process band");
    }

    // What is saved still wakes the saving: a Marker, here on the first line,
    // whose stripe no batch moves.
    app.press("id:msg-1").unwrap();
    settle(&mut app, 900);
    // M marks the text selected: from the middle of the MESSAGE to its end.
    let width = app.screen().layout("id:msg-1").unwrap().expect("line 1 shows").bounds.size.width.0;
    app.drag("id:msg-1", point(Points(width / 2.0 + 20.0), Points(0.0)), Default::default()).unwrap();
    settle(&mut app, 900);
    log_nsh::diagnostics::probe::take();
    app.press_key("m").unwrap();
    until(&mut app, "the Marker on the ruler", |a| shows(a, "ruler-marker"));
    settle(&mut app, 900);
    let c = log_nsh::diagnostics::probe::take();
    assert!(c.saves_made >= 1, "a Marker: spaces.json made {} times", c.saves_made);
    assert!(c.ruler_marker_builds >= 1 && c.ruler_hit_builds >= 1, "a Marker: on the ruler at once");

    fake.grow(APP, &(29..32).map(line).collect::<String>());
    until(&mut app, "the batch shown", |a| has(a, "1 of 32"));
    settle(&mut app, 900);
    let c = log_nsh::diagnostics::probe::take();
    assert_eq!(c.ruler_marker_builds, 0, "a batch: the Marker lane");
    assert_eq!(c.ruler_hit_builds, 0, "a batch: the Marker press areas");
    assert_eq!(c.saves_made, 0, "a batch with a Marker: spaces.json made");

    // The Filter columns' values: not worked out for lines while the right dock is closed, at once when it shows.
    app.press_key("mod+alt+b").unwrap();
    settle(&mut app, 1200);
    log_nsh::diagnostics::probe::take();
    fake.grow(APP, &(32..35).map(line).collect::<String>());
    until(&mut app, "the batch shown", |a| has(a, "1 of 35"));
    settle(&mut app, 1200);
    let c = log_nsh::diagnostics::probe::take();
    assert_eq!(c.column_builds, 0, "a batch with the dock closed: the Filter columns");
    app.press_key("mod+alt+b").unwrap();
    settle(&mut app, 300);
    let c = log_nsh::diagnostics::probe::take();
    assert_eq!(c.column_builds, 1, "the dock shows again: the Filter columns");
    // Shown, a batch makes them again, the last one too.
    settle(&mut app, 1200);
    fake.grow(APP, &(35..38).map(line).collect::<String>());
    until(&mut app, "the batch shown", |a| has(a, "1 of 38"));
    settle(&mut app, 1200);
    let c = log_nsh::diagnostics::probe::take();
    assert!((1..=2).contains(&c.column_builds), "a batch with the dock shown: the Filter columns made {} times", c.column_builds);

    // What a Break says still draws it: Clear.
    app.press("id:live-clear").unwrap();
    until(&mut app, "cleared", |a| shows(a, "live-top"));
    let c = log_nsh::diagnostics::probe::take();
    assert!(c.top_break_builds >= 1, "Clear: the Breaks made {} times", c.top_break_builds);
    let _ = std::fs::remove_dir_all(&root);
}
