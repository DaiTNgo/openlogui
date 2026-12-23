//! Where the time goes between pressing a Filter chip and the first Filter pass commit, on a Log
//! Space of about a million lines (ticket 12 of `.scratch/rebuild-on-change`): headless, two
//! files of 500,000 lines, a Filter change (none -> ERROR, ERROR -> ERROR + INFO, back) repeated
//! `PROBE_REPEAT` (3) times, per Row Order (one test each).
//!
//! Each change prints a timeline in ms from the moment before `Headless::press`: the marks the
//! app makes in test builds (`diagnostics::probe::mark`: the pass effect starts, spawns, the
//! blocking job starts and is joined, `passing` is set) and when `press` returned. `press` itself
//! waits for the app to be quiet (nsh-testing's QUIET is 100 ms after the last batch), so the
//! old probe's "press to first commit" included that wait; the marks do not.
//!
//! A probe, not a check: ignored, run by hand from `crates/log_nsh`:
//!
//! ```sh
//! ../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture filter_change_latency_time
//! ```
//!
//! `PROBE_LINES` (1000000) sets the size, `PROBE_REPEAT` (3) the repeats.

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

fn until(app: &mut Headless, what: &str, secs: u64, f: impl Fn(&Headless) -> bool) {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        if f(app) {
            return;
        }
        settle(app, 5);
    }
    panic!("never: {what}");
}

fn rows(app: &Headless) -> Option<usize> {
    texts(app)
        .iter()
        .filter_map(|t| t.strip_suffix(" lines"))
        .filter_map(|t| t.chars().filter(char::is_ascii_digit).collect::<String>().parse().ok())
        .max()
}

fn stamp(ms: u64) -> String {
    let (s, ms) = (ms / 1000, ms % 1000);
    format!("2026-12-08 {:02}:{:02}:{:02}.{ms:03}", 10 + s / 3600, (s / 60) % 60, s % 60)
}

/// Lines `k..k + n` of `who`: 10 ms apart, an ERROR in every 50.
fn lines(who: &str, k: usize, n: usize, skew: u64) -> String {
    (k..k + n)
        .map(|i| format!("{} {} api {who} {i}\n", stamp(i as u64 * 10 + skew), if i % 50 == 0 { "ERROR" } else { "INFO" }))
        .collect()
}

fn ms_between(a: Instant, b: Instant) -> f64 {
    b.saturating_duration_since(a).as_secs_f64() * 1000.0
}

/// One press and what the app did meanwhile: the timeline from before the press.
struct Change {
    name: &'static str,
    /// (mark, ms from the press) in order; "press returned" is the test's own.
    marks: Vec<(&'static str, f64)>,
    pass_ms: f64,
    pass_rows: usize,
    lane_rows: usize,
}

impl Change {
    fn at(&self, mark: &str) -> Option<f64> {
        self.marks.iter().find(|(m, _)| *m == mark).map(|(_, t)| *t)
    }
}

fn timed(app: &mut Headless, name: &'static str, press: &str) -> Change {
    use log_nsh::diagnostics::probe::{take_marks, take_runs};
    let _ = (take_marks(), take_runs());
    let t0 = Instant::now();
    app.press(press).unwrap();
    let back = Instant::now();
    // A wide Filter's pass takes 130+ ms, after `press` returned: the marks are read once quiet.
    settle(app, 900);
    let mut marks: Vec<(&'static str, f64)> = take_marks().into_iter().map(|(m, t)| (m, ms_between(t0, t))).collect();
    marks.push(("press returned", ms_between(t0, back)));
    let r = take_runs();
    Change {
        name,
        marks,
        pass_ms: r.pass_ns as f64 / 1e6,
        pass_rows: r.pass_rows,
        lane_rows: r.lane_level_rows,
    }
}

fn run(order: &str) {
    let _serial = crate::serial();
    let total: usize = std::env::var("PROBE_LINES").ok().and_then(|v| v.parse().ok()).unwrap_or(1_000_000);
    let repeat: usize = std::env::var("PROBE_REPEAT").ok().and_then(|v| v.parse().ok()).unwrap_or(3);
    let half = total / 2;
    let root: PathBuf = std::env::temp_dir().join(format!("log_nsh_filter_latency_{order}_{}", std::process::id()));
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
    until(&mut app, "the whole count", 600, |a| rows(a) == Some(total));
    settle(&mut app, 1500);
    until(&mut app, "the Filter panel", 5, |a| shows(a, "fcol-level"));
    app.press("id:fcol-level").unwrap();
    until(&mut app, "LEVEL open", 5, |a| shows(a, "fval-level-error"));

    let mut all: Vec<Change> = Vec::new();
    for rep in 0..repeat {
        for (name, id) in [
            ("none -> ERROR", "id:fval-level-error"),
            ("ERROR -> ERROR+INFO", "id:fval-level-info"),
            ("ERROR+INFO -> ERROR", "id:fval-level-info"),
            ("ERROR -> none", "id:fval-level-error"),
        ] {
            let c = timed(&mut app, name, id);
            println!(
                "[{order}] #{rep} {name:<22} {} | pass {:.1} ms over {} rows, Level lane {} rows",
                c.marks.iter().map(|(m, t)| format!("{m} {t:.1}")).collect::<Vec<_>>().join(", "),
                c.pass_ms,
                c.pass_rows,
                c.lane_rows
            );
            all.push(c);
            settle(&mut app, 1000);
        }
    }
    // Medians per change and mark.
    for name in ["none -> ERROR", "ERROR -> ERROR+INFO", "ERROR+INFO -> ERROR", "ERROR -> none"] {
        let of: Vec<&Change> = all.iter().filter(|c| c.name == name).collect();
        let med = |mark: &str| {
            let mut v: Vec<f64> = of.iter().filter_map(|c| c.at(mark)).collect();
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            v.get(v.len() / 2).map_or("-".to_string(), |t| format!("{t:.1}"))
        };
        let mut pass: Vec<f64> = of.iter().map(|c| c.pass_ms).collect();
        pass.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!(
            "[{order}] MEDIAN {name:<22} effect {} | spawn {} | task {} | blocking {} | joined {} | committing {} | noted {} | set {} | press returned {} | pass run {:.1} ms",
            med("pass effect"),
            med("pass spawn"),
            med("pass task"),
            med("pass blocking"),
            med("pass joined"),
            med("pass committing"),
            med("pass done noted"),
            med("pass set"),
            med("press returned"),
            pass[pass.len() / 2]
        );
    }
    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore]
fn filter_change_latency_time() {
    run("time");
}

#[test]
#[ignore]
fn filter_change_latency_received() {
    run("received");
}

#[test]
#[ignore]
fn filter_change_latency_file() {
    run("file");
}
