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
//! Ticket 10 added what the run counts could not show: per batch (and per
//! Filter change) the ROWS the Filter pass tested and the paint painted, the
//! rows the ruler's Level and Highlight lanes read, and the time inside the
//! pass and paint runs themselves (`log_core::filter::run_probe`,
//! `highlight::paint`, `log_core::ruler::lane_probe`; test builds only). It
//! also runs a Filter change (none -> ERROR, widened, narrowed), a new rule, the
//! rule pinned to the ruler, a stream under Filter + Highlight and again with
//! a relative time range (`-15m`, which must test every row).
//!
//! A probe, not a check: ignored, run by hand from `crates/log_nsh`:
//!
//! ```sh
//! ../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture batch_cost_time
//! ../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture batch_cost_received
//! ../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture batch_cost_file
//! # File order with the batches going to the LAST listed file (worker.log):
//! PROBE_GROW=worker ../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture batch_cost_file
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
    let mut v: Vec<String> = app.screen()
        .texts()
        .into_iter()
        .map(str::to_string)
        .collect();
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

/// The file the batches go to (`PROBE_GROW=worker` for the last one listed; default app.log, the
/// first): in File order a batch to a file with another listed after it goes in the middle of
/// the rows.
fn target() -> (&'static str, &'static str, u64) {
    if std::env::var("PROBE_GROW").as_deref() == Ok("worker") {
        (WORKER, "wrk", 5)
    } else {
        (APP, "app", 0)
    }
}

fn run(order: &str) {
    let _serial = crate::serial();
    let total: usize = std::env::var("PROBE_LINES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1_000_000);
    let half = total / 2;
    let root: PathBuf =
        std::env::temp_dir().join(format!("log_nsh_batch_cost_{order}_{}", std::process::id()));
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
            total * 2,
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

    let k = std::cell::Cell::new(half);
    let shown = std::cell::Cell::new(total);
    // One batch of BATCH lines to app.log; the ms until the count shows it.
    let mut one = |app: &mut Headless| -> f64 {
        let t = Instant::now();
        {
            let (f, who, skew) = target();
            fake.grow(f, &lines(who, k.get(), BATCH, skew));
        }
        k.set(k.get() + BATCH);
        shown.set(shown.get() + BATCH);
        let want = shown.get();
        until(app, &format!("the batch shown (want {want})"), 60, |a| {
            rows(a).is_some_and(|n| n >= want)
        });
        shown.set(want.max(rows(app).unwrap_or(want)));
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
        println!(
            "[{order}] {name:<24} {}   | per 8 batches: pass started {} finished {} stopped {} committed {}; paint started {} finished {} stopped {} committed {}",
            stats(v.clone()),
            r.pass_started,
            r.pass_finished,
            r.pass_stopped,
            r.pass_committed,
            r.paint_started,
            r.paint_finished,
            r.paint_stopped,
            r.paint_committed
        );
        println!("[{order}] {name:<24} per batch: {}", work(&r, 8));
        table.push((name.to_string(), stats(v)));
    };

    phase(&mut app, "no Filter, no Highlight", &mut one);
    // The Filter: LEVEL ERROR (every 50th line).
    until(&mut app, "the Filter panel", 5, |a| shows(a, "fcol-level"));
    app.press("id:fcol-level").unwrap();
    until(&mut app, "LEVEL open", 5, |a| shows(a, "fval-level-error"));
    // A new Filter: the time until its rows are shown (the pass committed), and the rows and time of the run.
    let r = timed_change(&mut app, |a| a.press("id:fval-level-error").unwrap());
    println!("[{order}] Filter change, none -> ERROR: {r}");
    settle(&mut app, 3000);
    phase(&mut app, "Filter on", &mut one);
    let r = timed_change(&mut app, |a| a.press("id:fval-level-info").unwrap());
    println!("[{order}] Filter change, ERROR -> ERROR + INFO: {r}");
    let r = timed_change(&mut app, |a| a.press("id:fval-level-info").unwrap());
    println!("[{order}] Filter change, ERROR + INFO -> ERROR: {r}");
    settle(&mut app, 3000);
    // A Highlight Rule on top.
    app.press("id:panel-highlights").unwrap();
    until(&mut app, "hl-new", 5, |a| shows(a, "hl-new"));
    app.press("id:hl-new").unwrap();
    type_in(&mut app, "id:hl-new-input", "LEVEL = ERROR");
    let r = timed_change(&mut app, |a| a.press("id:hl-add").unwrap());
    println!("[{order}] new Highlight Rule: {r}");
    // Pinned to the ruler: its Highlight lane counts the passing rows it painted.
    let pin = (1..=20)
        .map(|i| format!("id:hl-pin-{i}"))
        .find(|id| app.screen().count(id).unwrap_or(0) > 0)
        .expect("a pin button");
    let r = timed_change(&mut app, |a| a.press(&pin).unwrap());
    println!("[{order}] pin the rule to the ruler: {r}");
    settle(&mut app, 3000);
    phase(&mut app, "Filter + Highlight", &mut one);
    // (b) A fast stream, Filter + Highlight on: BATCH lines every 50 ms for 5 s.
    stream(order, "Filter + Highlight", &mut app, &fake, &k, &shown);
    // A relative time range on top (it must still test every row).
    app.press("id:panel-filter").unwrap();
    until(&mut app, "time-from", 5, |a| shows(a, "time-from"));
    type_in(&mut app, "id:time-from", "-15m");
    settle(&mut app, 3000);
    phase(&mut app, "Filter + Highlight + -15m", &mut one);
    stream(
        order,
        "Filter + Highlight + -15m",
        &mut app,
        &fake,
        &k,
        &shown,
    );
    // Highlight alone: the Filter and range cleared.
    until(&mut app, "clear all", 5, |a| shows(a, "filter-clear-all"));
    app.press("id:filter-clear-all").unwrap();
    settle(&mut app, 3000);
    phase(&mut app, "Highlight on", &mut one);
    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

/// What the runs of a window worked: rows tested / painted / read by the ruler lanes, and the
/// time inside the Filter pass and paint runs, per `n` batches (or changes).
fn work(r: &log_nsh::diagnostics::probe::Runs, n: usize) -> String {
    let n = n.max(1) as f64;
    format!(
        "pass rows {:>9.0} in {:>7.2} ms | paint rows {:>9.0} in {:>7.2} ms | lane rows: Level {:>7.0}, Highlight {:>7.0} | Space builds: added {:.2} x {:.1} ms, from scratch {:.2} x {:.1} ms",
        r.pass_rows as f64 / n,
        r.pass_ns as f64 / 1e6 / n,
        r.paint_rows as f64 / n,
        r.paint_ns as f64 / 1e6 / n,
        r.lane_level_rows as f64 / n,
        r.lane_hit_rows as f64 / n,
        r.builds_added as f64 / n,
        r.builds_added_ns as f64 / 1e6 / (r.builds_added.max(1) as f64),
        r.builds_scratch as f64 / n,
        r.builds_scratch_ns as f64 / 1e6 / (r.builds_scratch.max(1) as f64)
    )
}

/// Runs `change` (a Filter or rule edit), then waits until a Filter pass has committed (and, if
/// a paint started, a paint) or 60 s: the wall time to the new rows, then what the runs worked.
fn timed_change(app: &mut Headless, change: impl FnOnce(&mut Headless)) -> String {
    use log_nsh::diagnostics::probe::take_runs;
    let _ = take_runs();
    let t = Instant::now();
    change(app);
    let (mut pass, mut paint, mut sum) = (0, 0, log_nsh::diagnostics::probe::Runs::default());
    while t.elapsed() < Duration::from_secs(60) {
        settle(app, 2);
        let r = take_runs();
        pass += r.pass_committed;
        paint += r.paint_committed;
        sum.pass_rows += r.pass_rows;
        sum.pass_ns += r.pass_ns;
        sum.paint_rows += r.paint_rows;
        sum.paint_ns += r.paint_ns;
        sum.lane_level_rows += r.lane_level_rows;
        sum.lane_hit_rows += r.lane_hit_rows;
        if pass + paint > 0 {
            break;
        }
    }
    let took = ms(t);
    // The ruler lanes read after the commit.
    settle(app, 500);
    let r = take_runs();
    sum.lane_level_rows += r.lane_level_rows;
    sum.lane_hit_rows += r.lane_hit_rows;
    format!(
        "first commit after {took:>8.1} ms (pass commits {pass}, paint commits {paint}) | {}",
        work(&sum, 1)
    )
}

/// A fast stream: BATCH lines every 50 ms for 5 s to app.log, the Filter and rules as they are.
fn stream(
    order: &str,
    name: &str,
    app: &mut Headless,
    fake: &Arc<FakeRemote>,
    k: &std::cell::Cell<usize>,
    shown: &std::cell::Cell<usize>,
) {
    use log_nsh::diagnostics::probe::take_runs;
    let _ = take_runs();
    let t0 = Instant::now();
    let mut sent = 0;
    while t0.elapsed() < Duration::from_secs(5) {
        {
            let (f, who, skew) = target();
            fake.grow(f, &lines(who, k.get(), BATCH, skew));
        }
        k.set(k.get() + BATCH);
        shown.set(shown.get() + BATCH);
        sent += 1;
        settle(app, 50);
    }
    let stream_s = t0.elapsed().as_secs_f64();
    let at_stop = rows(app);
    let r_stream = take_runs();
    until(app, "the stream shown", 120, |a| {
        rows(a).is_some_and(|n| n >= shown.get())
    });
    let caught_up = t0.elapsed().as_secs_f64();
    settle(app, 4000);
    let r_after = take_runs();
    println!(
        "[{order}] stream ({name}): {sent} batches of {BATCH} in {stream_s:.1} s; rows shown at the end of the stream {at_stop:?} of {}; count caught up at {caught_up:.1} s",
        shown.get()
    );
    println!("[{order}] stream ({name}) runs (during): {r_stream:?}");
    println!(
        "[{order}] stream ({name}) per batch: {}",
        work(&r_stream, sent)
    );
    println!("[{order}] stream ({name}) runs (after, until quiet): {r_after:?}");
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
