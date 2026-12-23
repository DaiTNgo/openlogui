// What a Live batch costs on a Log Space of about a million lines, and how
// often the View's Filter pass and paint runs (`view/filter_run.rs`) start,
// finish and commit during a fast stream (ticket 05 of
// `.scratch/rebuild-on-change`): headless (`nsh-testing`, over a
// `FakeRemote`), two files of 500,000 lines each in one Live Log Space.
//
// Per Row Order (one test each: the order is read from the environment as
// the Log Space opens) it measures, with 1,000-line batches to app.log:
// (a) the time from the grow to the row count shown, with no Filter, a Filter
// on (LEVEL ERROR), a Highlight Rule on, and both;
// (b) with both on, a stream of 1,000-line batches every 50 ms for 5 s: the
// counts of the Filter pass and paint runs (started, finished whole, stopped
// before they could commit, let write), from `diagnostics::probe::take_runs`.
//
// Ticket 10 added what the run counts could not show: per batch (and per
// Filter change) the ROWS the Filter pass tested and the paint painted, the
// rows the ruler's Level and Highlight lanes read, and the time inside the
// pass and paint runs themselves (`log_core::filter::run_probe`,
// `highlight::paint`, `log_core::ruler::lane_probe`; test builds only). It
// also runs a Filter change (none -> ERROR, widened, narrowed), a new rule, the
// rule pinned to the ruler, a stream under Filter + Highlight and again with
// a relative time range (`-15m`, which must test every row).
//
// A probe, not a check: ignored, run by hand from `crates/log_nsh`:
//
// ```sh
// ../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture batch_cost_time
// ../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture batch_cost_received
// ../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture batch_cost_file
// # File order with the batches going to the LAST listed file (worker.log):
// PROBE_GROW=worker ../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture batch_cost_file
// ```
//
// `PROBE_LINES` (1000000) sets the size. NOT measured: the main thread
// drawing the batch; the time is the engine's view of "the count shows the
// new rows", which includes the Live poll period of the fake.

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
    panic!(
        "never: {what}: {:?}",
        texts(app)
            .into_iter()
            .filter(|t| t.ends_with("lines"))
            .collect::<Vec<_>>()
    );
}

/// The rows the status bar counts.
fn rows(app: &Headless) -> Option<usize> {
    // The Log Space's count is the biggest "N lines" (a Filter adds its own, smaller one).
    texts(app)
        .iter()
        .filter_map(|t| t.strip_suffix(" lines"))
        .filter_map(|t| {
            t.chars()
                .filter(char::is_ascii_digit)
                .collect::<String>()
                .parse()
                .ok()
        })
        .max()
}

fn type_in(app: &mut Headless, id: &str, text: &str) {
    app.clear(id).unwrap();
    app.type_text(id, text).unwrap();
    settle(app, 100);
}

/// A time `ms` milliseconds past 10:00.
fn stamp(ms: u64) -> String {
    let (s, ms) = (ms / 1000, ms % 1000);
    format!(
        "2026-12-08 {:02}:{:02}:{:02}.{ms:03}",
        10 + s / 3600,
        (s / 60) % 60,
        s % 60
    )
}

/// Lines `k..k + n` of `who`: 10 ms apart, an ERROR in every 50.
fn lines(who: &str, k: usize, n: usize, skew: u64) -> String {
    (k..k + n)
        .map(|i| {
            format!(
                "{} {} api {who} {i}\n",
                stamp(i as u64 * 10 + skew),
                if i % 50 == 0 { "ERROR" } else { "INFO" }
            )
        })
        .collect()
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn stats(mut v: Vec<f64>) -> String {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    format!(
        "median {:>7.1} ms, worst {:>7.1} ms",
        v[v.len() / 2],
        v[v.len() - 1]
    )
}

fn run(order: &str, behind: u64) {
    let _serial = crate::serial();
    let total: usize = std::env::var("PROBE_LINES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100_000);
    let half = total / 2;
    let root: PathBuf =
        std::env::temp_dir().join(format!("log_nsh_rate_{order}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // SAFETY: set before the engine starts, in this test's own process (nextest).
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var(log_core::row_order::ENV_LIVE_ORDER, order);
    }
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent {
        socket: Default::default(),
        preferred_key: None,
    };
    servers
        .save(Server::new("prod-2", "10.20.4.12", "deploy", agent))
        .unwrap();
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    let mut store = Store::load();
    let mut p2 = store
        .devices()
        .into_iter()
        .find(|d| d.name == "prod-2")
        .unwrap();
    p2.default_logs = "/var/log/api/".into();
    store.put("prod-2", &p2).unwrap();
    std::fs::write(
        root.join("cfg/settings.tsv"),
        format!(
            "liveWindow\t{}\nloadMore\t100\nfullRead\t{}\n",
            half,
            total * 2
        ),
    )
    .unwrap();
    let fake = FakeRemote::new();
    fake.put(APP, &lines("app", 0, half, 0));
    fake.put(WORKER, &lines("wrk", 0, half, 5));
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);

    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment {
        os: Os::MacOs,
        idiom: Idiom::Desktop,
        ..Environment::default()
    };
    config.viewport = Size {
        width: Points(1400.0),
        height: Points(900.0),
    };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);
    app.press_key("mod+o").unwrap();
    settle(&mut app, 150);
    app.type_text("id:pk-input", "prod-2").unwrap();
    until(&mut app, "both files listed", 10, |a| {
        has(a, "app.log, worker.log")
    });
    app.press("id:pk-follow").unwrap();
    let t = Instant::now();
    until(&mut app, "the whole count", 600, |a| rows(a) == Some(total));
    println!(
        "[{order}] {total} lines open to the whole count: {:.1} s",
        t.elapsed().as_secs_f64()
    );
    settle(&mut app, 1500);


    let mut k = half;
    // 1,000 lines/s: 25 lines of each file every 50 ms. worker.log's times run `behind` ms behind.
    let mut go = |app: &mut Headless, name: &str, secs: u64, per: usize| {
        use log_nsh::diagnostics::probe::{take, take_runs};
        let _ = (take(), take_runs());
        let (c0, t0) = (cpu(), Instant::now());
        let (mut sent, mut n) = (0usize, 0u32);
        let mut lat: Vec<f64> = Vec::new();
        while t0.elapsed() < Duration::from_secs(secs) {
            fake.grow(APP, &lines("app", k, per, behind));
            fake.grow(WORKER, &lines("wrk", k, per, 5));
            k += per; sent += 2 * per; n += 1;
            let t = Instant::now();
            let _ = app.screen().count("id:grid");
            lat.push(ms(t));
            let due = Duration::from_millis(50) * n;
            if let Some(d) = due.checked_sub(t0.elapsed()) { settle(app, d.as_millis() as u64); }
        }
        let el = t0.elapsed().as_secs_f64();
        let (c, r, cp) = (take(), take_runs(), cpu() - c0);
        println!("[{order} behind {behind}] {name:<18} {:.0} lines/s | cpu {:.0} ms/s | builds/s added {:.1} ({:.1} ms) scratch {:.1} ({:.1} ms) | pass rows/s {:.0} | paint rows/s {:.0} | main rows drawn/s {:.0} focus {:.0} | parsed/s {:.0} | ruler level builds/s {:.1} views/s {:.0} match builds/s {:.1} views/s {:.0} | rows {:?} | following {}",
            sent as f64/el, cp*1000.0/el, r.builds_added as f64/el, r.builds_added_ns as f64/1e6/r.builds_added.max(1) as f64, r.builds_scratch as f64/el, r.builds_scratch_ns as f64/1e6/r.builds_scratch.max(1) as f64,
            r.pass_rows as f64/el, r.paint_rows as f64/el, c.main_rows.len() as f64/el, c.focus_rows.len() as f64/el, c.parsed as f64/el, c.ruler_mark_builds as f64/el, c.ruler_marks as f64/el, c.ruler_match_builds as f64/el, c.ruler_matches as f64/el, rows(app), texts(app).iter().filter(|t| t.starts_with("Follow")).cloned().collect::<Vec<_>>().join("|"));
        settle(app, 1500);
    };
    { let c0 = cpu(); let t=Instant::now(); settle(&mut app, 2000); println!("[{order}] idle cpu {:.0} ms/s", (cpu()-c0)*1000.0/t.elapsed().as_secs_f64()); }
    go(&mut app, "plain", 4, 25);
    app.press("id:fcol-level").unwrap();
    until(&mut app, "LEVEL open", 5, |a| shows(a, "fval-level-error"));
    app.press("id:fval-level-info").unwrap();
    settle(&mut app, 2000);
    go(&mut app, "Filter INFO", 4, 25);
    app.press("id:fval-level-info").unwrap();
    settle(&mut app, 300);
    app.press("id:fval-level-info").unwrap();
    settle(&mut app, 1000);
    app.type_text("id:search", "api").unwrap();
    settle(&mut app, 2500);
    go(&mut app, "Search api", 4, 25);
    println!("search pos: {:?}", texts(&app).iter().filter(|t| t.contains("match") || t.contains("Searching")).collect::<Vec<_>>());
    // Past the Live Window: 1,000 lines/s until both files trim.
    go(&mut app, "to the trim", 9, 25);
    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

/// CPU seconds of this process so far.
fn cpu() -> f64 {
    let o = std::process::Command::new("ps").args(["-o", "time=", "-p", &std::process::id().to_string()]).output().unwrap();
    String::from_utf8_lossy(&o.stdout).trim().split(':').fold(0.0, |a, x| a * 60.0 + x.replace(',', ".").parse::<f64>().unwrap_or(0.0))
}

#[test]
#[ignore]
fn rate_time_even() { run("time", 5) }
#[test]
#[ignore]
fn rate_time_behind() { run("time", 300) }
#[test]
#[ignore]
fn rate_received() { run("received", 300) }
#[test]
#[ignore]
fn rate_file() { run("file", 300) }
