//! What a Live batch costs on a Log Space of about a million lines, and how
//! often the View's Filter pass and paint runs (`view/filter_run.rs`) start,
//! finish and commit during a fast stream (ticket 05 of
//! `.scratch/rebuild-on-change`): headless (`nsh-testing`, over a
//! `FakeRemote`), two files of 500,000 lines each in one Live Log Space.
//!
//! Per Row Order (one test each: the order is read from the environment as
//! the Log Space opens) it measures, with 1,000-line batches to app.log:
//! (a) the time from the grow to the row count shown, with no Filter, a Filter
//! on (LEVEL ERROR), a Highlight Rule on, and both;
//! (b) with both on, a stream of 1,000-line batches every 50 ms for 5 s: the
//! counts of the Filter pass and paint runs (started, finished whole, stopped
//! before they could commit, let write), from `diagnostics::probe::take_runs`.
//!
//! A probe, not a check: ignored, run by hand from `crates/log_nsh`:
//!
//! ```sh
//! ../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture batch_cost_time
//! ../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture batch_cost_received
//! ../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture batch_cost_file
//! ```
//!
//! `PROBE_LINES` (1000000) sets the size. NOT measured: the main thread
//! drawing the batch; the time is the engine's view of "the count shows the
//! new rows", which includes the Live poll period of the fake.

use log_core::device::{self, FakeRemote, Store};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

const APP: &str = "/var/log/api/app.log";
const WORKER: &str = "/var/log/api/worker.log";
const BATCH: usize = 1000;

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

fn until(app: &mut Headless, what: &str, secs: u64, f: impl Fn(&Headless) -> bool) {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        if f(app) {
            return;
        }
        settle(app, 5);
    }
    panic!("never: {what}: {:?}", texts(app).into_iter().filter(|t| t.ends_with("lines")).collect::<Vec<_>>());
}

/// The rows the status bar counts.
fn rows(app: &Headless) -> Option<usize> {
    // The Log Space's count is the biggest "N lines" (a Filter adds its own, smaller one).
    texts(app).iter().filter_map(|t| t.strip_suffix(" lines")).filter_map(|t| t.chars().filter(char::is_ascii_digit).collect::<String>().parse().ok()).max()
}

fn type_in(app: &mut Headless, id: &str, text: &str) {
    app.clear(id).unwrap();
    app.type_text(id, text).unwrap();
    settle(app, 100);
}

/// A time `ms` milliseconds past 10:00.
fn stamp(ms: u64) -> String {
    let (s, ms) = (ms / 1000, ms % 1000);
    format!("2026-12-08 {:02}:{:02}:{:02}.{ms:03}", 10 + s / 3600, (s / 60) % 60, s % 60)
}

/// Lines `k..k + n` of `who`: 10 ms apart, an ERROR in every 50.
fn lines(who: &str, k: usize, n: usize, skew: u64) -> String {
    (k..k + n).map(|i| format!("{} {} api {who} {i}\n", stamp(i as u64 * 10 + skew), if i % 50 == 0 { "ERROR" } else { "INFO" })).collect()
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn stats(mut v: Vec<f64>) -> String {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    format!("median {:>7.1} ms, worst {:>7.1} ms", v[v.len() / 2], v[v.len() - 1])
}

fn run(order: &str) {
    let _serial = crate::serial();
    let total: usize = std::env::var("PROBE_LINES").ok().and_then(|v| v.parse().ok()).unwrap_or(1_000_000);
    let half = total / 2;
    let root: PathBuf = std::env::temp_dir().join(format!("log_nsh_batch_cost_{order}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // SAFETY: set before the engine starts, in this test's own process (nextest).
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var(log_core::row_order::ENV_LIVE_ORDER, order);
    }
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", agent)).unwrap();
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    let mut store = Store::load();
    let mut p2 = store.devices().into_iter().find(|d| d.name == "prod-2").unwrap();
    p2.default_logs = "/var/log/api/".into();
    store.put("prod-2", &p2).unwrap();
    std::fs::write(root.join("cfg/settings.tsv"), format!("liveWindow\t{}\nloadMore\t100\nfullRead\t{}\n", total * 2, total * 2)).unwrap();
    let fake = FakeRemote::new();
    fake.put(APP, &lines("app", 0, half, 0));
    fake.put(WORKER, &lines("wrk", 0, half, 5));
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
    until(&mut app, "both files listed", 10, |a| has(a, "app.log, worker.log"));
    app.press("id:pk-follow").unwrap();
    let t = Instant::now();
    until(&mut app, "the whole count", 600, |a| rows(a) == Some(total));
    println!("[{order}] {total} lines open to the whole count: {:.1} s", t.elapsed().as_secs_f64());
    settle(&mut app, 1500);

    let mut k = half;
    let mut shown = total;
    // One batch of BATCH lines to app.log; the ms until the count shows it.
    let mut one = |app: &mut Headless| -> f64 {
        let t = Instant::now();
        fake.grow(APP, &lines("app", k, BATCH, 0));
        k += BATCH;
        shown += BATCH;
        until(app, &format!("the batch shown (want {shown})"), 60, |a| rows(a).is_some_and(|n| n >= shown));
        shown = shown.max(rows(app).unwrap_or(shown));
        let took = ms(t);
        settle(app, 400);
        took
    };
    let mut table: Vec<(String, String)> = Vec::new();
    let mut phase = |app: &mut Headless, name: &str, one: &mut dyn FnMut(&mut Headless) -> f64| {
        one(app); // warm up
        let _ = log_nsh::diagnostics::probe::take_runs();
        let v: Vec<f64> = (0..8).map(|_| one(app)).collect();
        let r = log_nsh::diagnostics::probe::take_runs();
        println!("[{order}] {name:<22} {}   | per 8 batches: pass started {} finished {} stopped {} committed {}; paint started {} finished {} stopped {} committed {}", stats(v.clone()), r.pass_started, r.pass_finished, r.pass_stopped, r.pass_committed, r.paint_started, r.paint_finished, r.paint_stopped, r.paint_committed);
        table.push((name.to_string(), stats(v)));
    };

    phase(&mut app, "no Filter, no Highlight", &mut one);
    // The Filter: LEVEL ERROR (every 50th line).
    until(&mut app, "the Filter panel", 5, |a| shows(a, "fcol-level"));
    app.press("id:fcol-level").unwrap();
    until(&mut app, "LEVEL open", 5, |a| shows(a, "fval-level-error"));
    app.press("id:fval-level-error").unwrap();
    settle(&mut app, 3000);
    phase(&mut app, "Filter on", &mut one);
    // A Highlight Rule on top.
    app.press("id:panel-highlights").unwrap();
    until(&mut app, "hl-new", 5, |a| shows(a, "hl-new"));
    app.press("id:hl-new").unwrap();
    type_in(&mut app, "id:hl-new-input", "LEVEL = ERROR");
    app.press("id:hl-add").unwrap();
    settle(&mut app, 3000);
    phase(&mut app, "Filter + Highlight", &mut one);
    // Highlight alone: the Filter cleared.
    app.press("id:panel-filter").unwrap();
    until(&mut app, "clear all", 5, |a| shows(a, "filter-clear-all"));
    app.press("id:filter-clear-all").unwrap();
    settle(&mut app, 3000);
    phase(&mut app, "Highlight on", &mut one);

    // (b) Both on again, then a fast stream: BATCH lines every 50 ms for 5 s.
    app.press("id:fval-level-error").ok();
    until(&mut app, "LEVEL open", 5, |a| shows(a, "fval-level-error") || shows(a, "fcol-level"));
    if !shows(&app, "fval-level-error") {
        app.press("id:fcol-level").unwrap();
        until(&mut app, "LEVEL open", 5, |a| shows(a, "fval-level-error"));
    }
    if app.screen().count("id:filter-clear-all").unwrap_or(0) == 0 {
        app.press("id:fval-level-error").unwrap();
    }
    settle(&mut app, 3000);
    let _ = log_nsh::diagnostics::probe::take_runs();
    let t0 = Instant::now();
    let mut sent = 0;
    while t0.elapsed() < Duration::from_secs(5) {
        fake.grow(APP, &lines("app", k, BATCH, 0));
        k += BATCH;
        shown += BATCH;
        sent += 1;
        settle(&mut app, 50);
    }
    let stream_s = t0.elapsed().as_secs_f64();
    let at_stop = rows(&app);
    let r_stream = log_nsh::diagnostics::probe::take_runs();
    until(&mut app, "the stream shown", 120, |a| rows(a).is_some_and(|n| n >= shown));
    let caught_up = t0.elapsed().as_secs_f64();
    settle(&mut app, 4000);
    let r_after = log_nsh::diagnostics::probe::take_runs();
    println!("[{order}] stream: {sent} batches of {BATCH} in {stream_s:.1} s; rows shown at the end of the stream {at_stop:?} of {shown}; count caught up at {caught_up:.1} s");
    println!("[{order}] stream runs (during): {r_stream:?}");
    println!("[{order}] stream runs (after, until quiet): {r_after:?}");
    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore]
fn batch_cost_time() {
    run("time");
}

#[test]
#[ignore]
fn batch_cost_received() {
    run("received");
}

#[test]
#[ignore]
fn batch_cost_file() {
    run("file");
}
