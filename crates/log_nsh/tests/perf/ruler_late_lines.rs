//! The ruler's Level lane while late lines are merged into the rows (headless,
//! `nsh-testing`, over a `FakeRemote`; `.scratch/rebuild-on-change` ticket 21):
//! two files in one Live Log Space in Row Order Time, one 300 ms behind, and a
//! Filter that hides every error. The rows that pass are never counted against
//! a build whose rows moved, so the lane never gets a mark
//! (`log_nsh::diagnostics::probe`).

use log_core::device::{self, FakeRemote, Store};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const APP: &str = "/var/log/api/app.log";
const WORKER: &str = "/var/log/api/worker.log";

fn texts(app: &Headless) -> Vec<String> {
    let mut v: Vec<String> = app.screen().texts().into_iter().map(str::to_string).collect();
    // The status bar says its line count in a label, not in text.
    v.extend(app.screen().accessibility(Some("id:info")).ok().flatten().map(|i| i.name));
    v
}

fn has(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
}

/// Whether the status bar says `n` lines (it groups the thousands with a space of its own).
fn lines_shown(app: &Headless, n: usize) -> bool {
    let want = n.to_string();
    texts(app).iter().any(|t| t.strip_suffix(" lines").is_some_and(|d| d.chars().filter(|c| c.is_ascii_digit()).collect::<String>() == want))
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

/// Lines `from..to` of `who`, 10 ms apart and `skew` ms late, an ERROR in every 5.
fn lines(who: &str, from: usize, to: usize, skew: usize) -> String {
    (from..to)
        .map(|i| {
            let ms = i * 10 + skew;
            let level = if i % 5 == 0 { "ERROR" } else { "INFO" };
            format!("2026-12-08 10:{:02}:{:02}.{:03} {level} api {who} {i}\n", ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
        })
        .collect()
}

fn seed(root: &PathBuf) {
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", agent)).unwrap();
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    let mut store = Store::load();
    let mut prod = store.devices().into_iter().find(|d| d.name == "prod-2").unwrap();
    prod.default_logs = "/var/log/api/".into();
    store.put("prod-2", &prod).unwrap();
}

#[test]
fn late_lines_never_mark_an_error_the_filter_hides() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_ruler_late_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // SAFETY: set before the engine starts, while no other test of this binary runs (`serial`).
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
        std::env::set_var(log_core::row_order::ENV_LIVE_ORDER, "time");
    }
    seed(&root);
    const HELD: usize = 200;
    let fake = FakeRemote::new();
    fake.put(APP, &lines("app", 0, HELD, 0));
    fake.put(WORKER, &lines("worker", 0, HELD, 300));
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
    app.type_text("id:pk-input", "prod-2").unwrap();
    until(&mut app, "both files listed", |a| has(a, "app.log, worker.log"));
    app.press("id:pk-follow").unwrap();
    until(&mut app, "following", |a| lines_shown(a, 2 * HELD));
    until(&mut app, "the errors on the ruler", |a| shows(a, "ruler-level"));

    // Only INFO passes: no error left on the lane.
    app.press("id:fcol-level").unwrap();
    until(&mut app, "LEVEL open", |a| shows(a, "fval-level-error"));
    app.press("id:fval-level-info").unwrap();
    until(&mut app, "no error that passes", |a| !shows(a, "ruler-level"));
    settle(&mut app, 1500);

    log_nsh::diagnostics::probe::take();
    for batch in 0..8 {
        let (from, to) = (HELD + batch * 10, HELD + batch * 10 + 10);
        // app.log's new lines are older than worker.log's last: they are merged in.
        fake.grow(APP, &lines("app", from, to, 0));
        fake.grow(WORKER, &lines("worker", from, to, 300));
        until(&mut app, "the batch shown", |a| lines_shown(a, 2 * to));
        settle(&mut app, 200);
        assert!(!shows(&app, "ruler-level"), "batch {batch}: an error the Filter hides");
    }
    settle(&mut app, 1500);
    let c = log_nsh::diagnostics::probe::take();
    assert_eq!(c.ruler_marks, 0, "marks made while the lines came: {}", c.ruler_marks);
    // SAFETY: as above.
    unsafe { std::env::remove_var(log_core::row_order::ENV_LIVE_ORDER) };
    let _ = std::fs::remove_dir_all(&root);
}
