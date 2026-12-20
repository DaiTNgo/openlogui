//! What Search costs when a Live batch comes (`.scratch/search-live-perf`,
//! tickets 01 and 02). A probe, not a check: ignored, run by hand from
//! `crates/log_nsh`:
//!
//! ```sh
//! cargo test --release --features testing --test perf search_append_cost -- --ignored --nocapture
//! LOG_NSH_COST_LINES=200000 cargo test --release --features testing --test perf search_append_cost -- --ignored --nocapture
//! ```
//!
//! - merged: two files of `LOG_NSH_COST_LINES` lines (500000 by default), merged
//!   by time; Search scans the last rows (what an append of that many rows scans).
//! - matches: the Matches set of `LOG_NSH_COST_MATCHES` rows (1500000), a batch
//!   of 1000 rows joined to it as the append does, 20 times.

use log_core::row_set::RowSet;
use log_nsh::spaces::timeline::Space;
use std::io::Write;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

fn env(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn write_file(path: &std::path::Path, lines: usize, offset_ms: usize) {
    let mut w = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    for i in 0..lines {
        let ms = i * 10 + offset_ms;
        let (h, m, s, milli) = (10 + ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000);
        let level = if i % 50 == 0 { "ERROR" } else { "INFO" };
        writeln!(w, "2026-12-08 {h:02}:{m:02}:{s:02}.{milli:03} {level} svc request {i} handled in {} ms", i % 97).unwrap();
    }
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

#[test]
#[ignore]
fn merged_space_scan_of_the_last_rows() {
    let _serial = crate::serial();
    let n = env("LOG_NSH_COST_LINES", 500_000);
    let dir = std::env::temp_dir().join(format!("log_nsh_search_cost_{n}"));
    std::fs::create_dir_all(&dir).unwrap();
    let (a, b) = (dir.join("a.log"), dir.join("b.log"));
    if !a.exists() || !b.exists() {
        write_file(&a, n, 0);
        write_file(&b, n, 5);
    }
    let t = Instant::now();
    let s = Space::open("probe".into(), &[a, b], 64, 8).unwrap();
    println!("opened {} rows of 2 files in {:.0} ms, merged: {}", s.len(), ms(t), s.is_merged());
    let cancel = AtomicBool::new(false);
    // The Search the app compiles for what is typed (case-insensitive phrases), not a bare `contains`.
    let expr = log_core::search_expr::parse("error").ok().flatten().expect("a valid Search");
    let c = log_core::search_expr::Matcher::compile(&expr);
    let total = s.len();
    // The rows of any range are those of a full scan inside it.
    let full = s.scan_rows(0..total, &cancel, &|_, _| {}, &|line| c.is_match(line)).expect("not cancelled");
    for (from, to) in [(total - 10_000, total), (1_000, 9_000), (total / 3, total / 3 + 5_000), (0, total)] {
        let got = s.scan_rows(from..to, &cancel, &|_, _| {}, &|line| c.is_match(line)).expect("not cancelled");
        let want: Vec<usize> = full.to_vec().into_iter().filter(|r| (from..to).contains(r)).collect();
        assert_eq!(got.to_vec(), want, "rows {from}..{to}");
    }
    for batch in [1_000usize, 4_095, 4_096, 10_000, 100_000, total] {
        let mut best = f64::MAX;
        let mut hits = 0;
        for _ in 0..5 {
            let t = Instant::now();
            let rows = s.scan_rows(total - batch..total, &cancel, &|_, _| {}, &|line| c.is_match(line)).expect("not cancelled");
            best = best.min(ms(t));
            hits = rows.len();
        }
        // Lines read, counted apart so that the count does not slow the timed runs.
        let calls = std::sync::atomic::AtomicUsize::new(0);
        s.scan_rows(total - batch..total, &cancel, &|_, _| {}, &|line| {
            calls.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            c.is_match(line)
        });
        println!("scan of the last {batch:>7} rows: {best:>8.1} ms ({hits} matches, {} lines read)", calls.load(std::sync::atomic::Ordering::Relaxed));
    }
}

#[test]
#[ignore]
fn matches_joined_by_each_batch() {
    let _serial = crate::serial();
    let m = env("LOG_NSH_COST_MATCHES", 1_500_000);
    let mut base: RowSet = (0..m).map(|i| i * 3).collect();
    base.optimize();
    let mut next = m * 3;
    let mut times = Vec::new();
    let mut set = std::sync::Arc::new(base);
    for _ in 0..20 {
        let batch: RowSet = (0..1000).map(|i| next + i * 3).collect();
        next += 3000;
        let t = Instant::now();
        // As the append in `search::start`: copy the set, join the batch, optimize.
        let mut merged = (*set).clone();
        merged.union_with(&batch);
        merged.optimize();
        times.push(ms(t));
        set = std::sync::Arc::new(merged);
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!("{} matches, batch of 1000: median {:.2} ms, worst {:.2} ms ({} matches at the end)", m, times[times.len() / 2], times[times.len() - 1], set.len());
}

/// What the Matches lag by while Live batches come faster than a scan ends
/// (ticket 03 of the first fix: a batch while a scan runs). Real scans of a real
/// file, real time; the arrivals and the two policies are modelled:
/// - before: a batch while a scan runs stops it and scans from row 0;
/// - after: the scan ends, then only the rows that came meanwhile are scanned.
///
/// `LOG_NSH_COST_LINES` (3000000), `LOG_NSH_COST_BATCH` (20000 lines),
/// `LOG_NSH_COST_EVERY_MS` (100), `LOG_NSH_COST_BATCHES` (30).
#[test]
#[ignore]
fn live_batches_while_a_scan_runs() {
    let _serial = crate::serial();
    use std::sync::atomic::Ordering::Relaxed;
    use std::sync::mpsc::{channel, RecvTimeoutError};
    use std::sync::Arc;
    use std::time::Duration;

    enum Ev {
        Arrive(usize),
        Done(u64, usize, bool),
    }

    let n = env("LOG_NSH_COST_LINES", 3_000_000);
    let batch = env("LOG_NSH_COST_BATCH", 20_000);
    let every = env("LOG_NSH_COST_EVERY_MS", 100) as u64;
    let batches = env("LOG_NSH_COST_BATCHES", 30);
    let dir = std::env::temp_dir().join(format!("log_nsh_search_cost_live_{n}"));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("a.log");
    if !f.exists() {
        write_file(&f, n, 0);
    }
    let space = Arc::new(Space::open("probe".into(), &[f], 64, 8).unwrap());
    let re = regex::RegexBuilder::new(r"request \d*7 handled in (5|6)\d ms").case_insensitive(true).build().unwrap();
    let start_len = n - batches * batch;

    for after in [false, true] {
        let (tx, rx) = channel::<Ev>();
        // The arrivals, as a Live file would give them.
        let arrivals = {
            let tx = tx.clone();
            std::thread::spawn(move || {
                for i in 1..=batches {
                    std::thread::sleep(Duration::from_millis(every));
                    let _ = tx.send(Ev::Arrive(start_len + i * batch));
                }
            })
        };
        let begin = Instant::now();
        let mut len = start_len;
        let mut done = 0usize; // rows the Matches hold
        let mut running: Option<(u64, Arc<AtomicBool>)> = None;
        let mut gn = 0u64;
        let (mut full, mut append, mut lines) = (0usize, 0usize, 0usize);
        let (mut current_ms, mut samples) = (0usize, 0usize);
        let mut last_arrival = Instant::now();
        let mut caught_up: Option<f64> = None;
        let start_scan = |from: usize, to: usize, gn: u64, tx: &std::sync::mpsc::Sender<Ev>| -> Arc<AtomicBool> {
            let cancel = Arc::new(AtomicBool::new(false));
            let (space, re, tx, c2) = (space.clone(), re.clone(), tx.clone(), cancel.clone());
            std::thread::spawn(move || {
                let ok = space.scan_rows(from..to, &c2, &|_, _| {}, &|l| re.is_match(l)).is_some();
                let _ = tx.send(Ev::Done(gn, to, ok));
            });
            cancel
        };
        // The first scan, over the rows there are: done before the batches come.
        {
            let c = AtomicBool::new(false);
            let t = Instant::now();
            space.scan_rows(0..start_len, &c, &|_, _| {}, &|l| re.is_match(l)).unwrap();
            if !after {
                println!("(a full scan of {start_len} rows: {:.0} ms; batches of {batch} every {every} ms)", ms(t));
            }
            done = start_len;
        }
        let begin_live = Instant::now();
        let _ = begin;
        let mut arrived = 0;
        loop {
            match rx.recv_timeout(Duration::from_millis(10)) {
                Ok(Ev::Arrive(l)) => {
                    arrived += 1;
                    len = l;
                    last_arrival = Instant::now();
                    match (&running, after) {
                        (Some((_, c)), false) => {
                            c.store(true, Relaxed);
                            gn += 1;
                            full += 1;
                            lines += len;
                            running = Some((gn, start_scan(0, len, gn, &tx)));
                        }
                        (Some(_), true) => {}
                        (None, _) => {
                            gn += 1;
                            append += 1;
                            lines += len - done;
                            running = Some((gn, start_scan(done, len, gn, &tx)));
                        }
                    }
                }
                Ok(Ev::Done(g, to, ok)) => {
                    if running.as_ref().is_some_and(|(cur, _)| *cur == g) && ok {
                        running = None;
                        done = to;
                        if after && len > done {
                            gn += 1;
                            append += 1;
                            lines += len - done;
                            running = Some((gn, start_scan(done, len, gn, &tx)));
                        }
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if arrived > 0 {
                samples += 1;
                if done == len {
                    current_ms += 1;
                }
            }
            if arrived == batches && done == len && running.is_none() {
                caught_up = Some(ms(last_arrival));
                break;
            }
            if begin_live.elapsed() > Duration::from_secs(120) {
                break;
            }
        }
        arrivals.join().unwrap();
        println!(
            "{:>6}: {:>2} full + {:>2} append scans, {:>9} lines scanned, Matches current {:>3}% of the time, caught up {} after the last batch",
            if after { "after" } else { "before" },
            full,
            append,
            lines,
            current_ms * 100 / samples.max(1),
            caught_up.map_or("never (120 s)".to_string(), |t| format!("{t:.0} ms"))
        );
    }
}
