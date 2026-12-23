//! Where the time of a Live batch goes between the pump and the row count on screen (ticket 11 of
//! `.scratch/rebuild-on-change`). Same setup as `batch_cost.rs` (two files, Live, headless over a
//! `FakeRemote`), no Filter; each batch is timed hop by hop with `diagnostics::probe::hop` (the
//! tick, the worker locking, `pump`, `plan`, `Plan::build`, `take_in` and its steps), and the
//! probe prints, per batch, the ms since the grow of each hop and of the count shown, and the
//! ms since the last tick started (the phase of the grow against the 150 ms `live::TICK`).
//!
//! A probe, not a check: ignored, run by hand from `crates/log_nsh`:
//!
//! ```sh
//! ../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture file_order_hops_file
//! ../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture file_order_hops_time
//! ```
//!
//! `PROBE_LINES` (1000000) sets the size, `PROBE_GROW=worker` sends the batches to the last
//! listed file, `PROBE_GAP` (ms, default 400) is the wait after each batch, `PROBE_BATCHES` (12).
//! The grow is also made at a random phase when `PROBE_GAP=jitter` (gap 400 + 0..150 ms).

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
    let mut v: Vec<String> = app.screen().texts().into_iter().map(str::to_string).collect();
    // The status bar says its line count in a label, not in text.
    v.extend(app.screen().accessibility(Some("id:info")).ok().flatten().map(|i| i.name));
    v
}

fn has(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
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
        settle(app, 2);
    }
    panic!("never: {what}");
}

/// The biggest "N lines" the status bar shows.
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

fn lines(who: &str, k: usize, n: usize, skew: u64) -> String {
    (k..k + n)
        .map(|i| format!("{} {} api {who} {i}\n", stamp(i as u64 * 10 + skew), if i % 50 == 0 { "ERROR" } else { "INFO" }))
        .collect()
}

fn env_num(k: &str, d: usize) -> usize {
    std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d)
}

fn run(order: &str) {
    let _serial = crate::serial();
    let total = env_num("PROBE_LINES", 1_000_000);
    let batches = env_num("PROBE_BATCHES", 12);
    let jitter = std::env::var("PROBE_GAP").as_deref() == Ok("jitter");
    let gap = if jitter { 400 } else { env_num("PROBE_GAP", 400) as u64 };
    let (grow_to, who, skew) = if std::env::var("PROBE_GROW").as_deref() == Ok("worker") { (WORKER, "wrk", 5) } else { (APP, "app", 0) };
    let half = total / 2;
    let root: PathBuf = std::env::temp_dir().join(format!("log_nsh_hops_{order}_{}", std::process::id()));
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
    let _ = log_nsh::diagnostics::probe::take_hops();

    let mut k = half;
    let mut shown = total;
    let mut totals = Vec::new();
    let mut rng = 12345u64;
    for b in 0..=batches {
        let t0 = Instant::now();
        fake.grow(grow_to, &lines(who, k, BATCH, skew));
        k += BATCH;
        shown += BATCH;
        let want = shown;
        until(&mut app, "the batch shown", 60, |a| rows(a).is_some_and(|n| n >= want));
        let t_shown = Instant::now();
        let mut hops = log_nsh::diagnostics::probe::take_hops();
        hops.sort_by_key(|h| h.0);
        // The last tick that started before the grow, and the ms of this grow after it.
        let rel = |t: Instant| t.saturating_duration_since(t0).as_secs_f64() * 1000.0;
        let line: Vec<String> = hops.iter().map(|(t, n)| format!("{:.0} {n}", rel(*t))).collect();
        let total_ms = t_shown.duration_since(t0).as_secs_f64() * 1000.0;
        if b > 0 {
            totals.push(total_ms);
        }
        println!("[{order}] batch {b}: shown after {total_ms:.0} ms | {}", line.join(" | "));
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let extra = if jitter { (rng >> 33) % 150 } else { 0 };
        settle(&mut app, gap + extra);
        let _ = log_nsh::diagnostics::probe::take_hops();
    }
    totals.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!("[{order}] {batches} batches (gap {gap}{}): median {:.0} ms, min {:.0}, max {:.0}", if jitter { " + jitter" } else { "" }, totals[totals.len() / 2], totals[0], totals[totals.len() - 1]);
    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore]
fn file_order_hops_file() {
    run("file");
}

#[test]
#[ignore]
fn file_order_hops_time() {
    run("time");
}
