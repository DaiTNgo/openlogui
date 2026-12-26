//! The Patterns group of a Live Log Space (headless, `nsh-testing`, over a
//! `FakeRemote`; change `line-patterns`, tasks 3.2 and 3.3): lines that come
//! are read into the patterns without starting over, new kinds of message
//! appear, and lines that leave the Live Window leave their patterns, so the
//! list always counts the lines the Main View has. Its own test binary: the
//! config folder and the fake are per process.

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

const APP: &str = "/var/log/api/app.log";
const WORKER: &str = "/var/log/api/worker.log";

/// Whether something on screen is labelled `t`: the status bar says its line count in a label, not in text.
fn bar_says(app: &Headless, t: &str) -> bool {
    app.screen().count(&format!("label:{t}")).unwrap_or(0) > 0
}

fn texts(app: &Headless) -> Vec<String> {
    let mut v: Vec<String> = app.screen().texts().into_iter().map(str::to_string).collect();
    // The status bar says its line count in a label, not in text.
    v.extend(app.screen().accessibility(Some("id:info")).ok().flatten().map(|i| i.name));
    v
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

/// Waits up to 5 s for `f`.
fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..100 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

/// The header of the list: "3 patterns in 24 lines", as (patterns, lines).
fn summary(app: &Headless) -> Option<(usize, usize)> {
    texts(app).into_iter().find_map(|t| {
        let (p, rest) = t.split_once(" in ")?;
        let patterns: usize = p.strip_suffix(" patterns").or_else(|| p.strip_suffix(" pattern"))?.parse().ok()?;
        let lines: usize = rest.split(' ').next()?.parse().ok()?;
        Some((patterns, lines))
    })
}

/// The status bar's count of rows: "n lines", or "k of n" while a line is selected.
fn rows(app: &Headless) -> Option<usize> {
    texts(app).into_iter().find_map(|t| {
        if let Some(n) = t.strip_suffix(" lines") {
            return n.parse().ok();
        }
        t.split_once(" of ").and_then(|(k, n)| k.parse::<usize>().ok().and(n.parse().ok()))
    })
}

/// A line of `who` at `sec` seconds past 10:01.
fn at(sec: usize, who: &str, i: usize) -> String {
    format!("2026-12-08 10:01:{sec:02}.000 INFO api {who} {i}\n")
}

fn app_lines(from: usize, to: usize) -> String {
    (from..to).map(|i| at(i % 60, "app", i)).collect()
}

fn seed(root: &PathBuf) {
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", agent)).unwrap();
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    let mut store = Store::load();
    let mut p2 = store.devices().into_iter().find(|d| d.name == "prod-2").unwrap();
    p2.default_logs = "/var/log/api/".into();
    store.put("prod-2", &p2).unwrap();
    // A Live Window of 20 lines: app.log passes it.
    std::fs::write(root.join("cfg/settings.tsv"), "liveWindow\t20\nfullRead\t35\n").unwrap();
    // SAFETY: set before the engine starts; tests take turns (`serial`).
    unsafe {
        std::env::set_var("LOG_NSH_LOAD_MORE_STEP", "10");
    }
}

#[test]
fn a_live_log_space_keeps_its_patterns_with_the_lines_it_holds() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_patterns_live_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // SAFETY: set before the engine starts, in this test binary's only test.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    seed(&root);
    let fake = FakeRemote::new();
    fake.put(APP, &app_lines(0, 20));
    fake.put(WORKER, "2026-12-08 10:00:00.000 INFO api wrk 0\n");
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);

    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(700.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);

    app.press_key("mod+o").unwrap();
    settle(&mut app, 150);
    app.type_text("id:pk-input", "prod-2").unwrap();
    until(&mut app, "default logs ticked", |a| has(a, "app.log, worker.log"));
    app.press("id:pk-follow").unwrap();
    until(&mut app, "following", |a| bar_says(a, "21 lines") && has(a, "Live · prod-2"));

    // Patterns: "api app 0" and "api wrk 0" are one kind of message (api ∅ ∅).
    app.press("id:bottom-view").unwrap();
    settle(&mut app, 200);
    app.press("id:bv-tab-pat").unwrap();
    until(&mut app, "counted", |a| summary(a) == Some((1, 21)));

    // A new kind of message arrives: read into the table at once, the others not read again.
    fake.grow(APP, &(0..3).map(|i| format!("2026-12-08 10:01:{:02}.000 ERROR api disk full on sda {i}\n", 30 + i)).collect::<String>());
    until(&mut app, "a second pattern", |a| summary(a).is_some_and(|(p, _)| p == 2));
    let (_, lines) = summary(&app).unwrap();
    until(&mut app, "the same lines as the Main View", |a| rows(a) == Some(lines));

    // Far past the Live Window: the oldest lines leave the Main View and their patterns' counts with them.
    fake.grow(APP, &app_lines(33, 90));
    until(&mut app, "trimmed", |a| rows(a).is_some_and(|n| n < 21 + 3 + 57));
    settle(&mut app, 800);
    let (patterns, lines) = summary(&app).expect("the header");
    assert_eq!(Some(lines), rows(&app), "the list counts the lines the Main View has");
    assert!(patterns >= 1 && shows(&app, "id:patterns-row-0"), "{:?}", texts(&app));

    // Lines that come in count the patterns again, and move the Main View's rows on: a menu open on one stays
    // (coding-guides-review 09).
    app.press_key("mod+down").unwrap();
    settle(&mut app, 300);
    for (n, id, item) in [(0, "patterns-row-0", "Copy pattern"), (1, "msg-15", "Copy line  ⌘C")] {
        app.right_click(&format!("id:{id}")).unwrap();
        settle(&mut app, 100);
        assert!(app.menu().is_some(), "the menu of {id}");
        for step in 0..3 {
            let last = 1000 + 100 * n + 10 * step + 9;
            fake.grow(APP, &app_lines(last - 9, last + 1));
            until(&mut app, "the new lines are read", |a| shows(a, &format!("text:api app {last}")));
            settle(&mut app, 300);
            assert!(app.menu().is_some_and(|m| m.iter().any(|e| e.label == item)), "the menu of {id} is still open");
        }
        app.close_menu().unwrap();
    }
}
