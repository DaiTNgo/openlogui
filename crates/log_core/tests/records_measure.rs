//! Measures opening, memory and Search on an ordinary log, and on OTLP files of the same records once one a line
//! and once many a line (a row each, ADR-0055).
//!
//! Ignored: it is a measurement, not a check. Run it in release, on a quiet machine:
//!
//! ```text
//! RECORDS_MEASURE_DIR=/some/dir cargo test --release -p log_core --test records_measure -- --ignored --nocapture
//! ```
//!
//! `RECORDS_MEASURE_ONLY=ordinary` measures the files whose name starts so. The files are written there once and used again. Times are with the files in the system's page cache.

use log_core::palette::Tone;
use log_core::search::Compiled;
use log_core::space::Space;
use log_core::space::reading::LogFile;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

const RUNS: usize = 5;
const RECORDS: usize = 1_000_000;

fn ordinary(w: &mut impl Write) {
    for i in 0..3_000_000usize {
        let level = ["INFO", "INFO", "WARN", "DEBUG", "ERROR"][i * 7 % 5];
        writeln!(w, "2026-12-08 {:02}:{:02}:{:02}.{:03} {level} billing.gateway request id={i} took {}ms user=u{} path=/api/v1/orders/{}", i / 3_600_000 % 24, i / 60_000 % 60, i / 1000 % 60, i % 1000, i % 250, i % 5000, i * 7).unwrap();
    }
}

/// `RECORDS` records, `each` a line, all of the service `checkout-service`.
fn otlp(w: &mut impl Write, records: usize, each: usize) {
    for line in 0..records / each {
        write!(w, r#"{{"resourceLogs":[{{"resource":{{"attributes":[{{"key":"service.name","value":{{"stringValue":"checkout-service"}}}}]}},"scopeLogs":[{{"scope":{{"name":"libpay"}},"logRecords":["#).unwrap();
        for k in 0..each {
            let i = line * each + k;
            let (sep, level) = (if k > 0 { "," } else { "" }, ["INFO", "WARN", "ERROR"][i % 3]);
            write!(w, r#"{sep}{{"timeUnixNano":"{}","severityText":"{level}","body":{{"stringValue":"request id={i} took {}ms user=u{}"}}}}"#, 1_765_900_000_000_000_000u64 + i as u64 * 1_000_000, i % 250, i % 5000).unwrap();
        }
        writeln!(w, "]}}]}}]}}").unwrap();
    }
}

fn made(dir: &Path, name: &str, write: impl Fn(&mut BufWriter<std::fs::File>)) -> PathBuf {
    let path = dir.join(name);
    if !path.exists() {
        let part = dir.join(format!("{name}.part"));
        let mut w = BufWriter::with_capacity(1 << 20, std::fs::File::create(&part).unwrap());
        write(&mut w);
        w.flush().unwrap();
        drop(w);
        std::fs::rename(&part, &path).unwrap();
    }
    path
}

/// The best and the median of `RUNS` runs, in ms, and the last result.
fn timed<T>(mut f: impl FnMut() -> T) -> (f64, f64, T) {
    let mut ms = Vec::new();
    let mut last = None;
    for _ in 0..RUNS {
        let t = Instant::now();
        last = Some(f());
        ms.push(t.elapsed().as_secs_f64() * 1e3);
    }
    ms.sort_by(f64::total_cmp);
    (ms[0], ms[RUNS / 2], last.unwrap())
}

fn measure(path: &Path, searches: &[&str]) {
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    if std::env::var("RECORDS_MEASURE_ONLY").is_ok_and(|only| !name.starts_with(&only)) {
        return;
    }
    let size = std::fs::metadata(path).unwrap().len() as f64 / 1e6;
    let (best, mid, file) = timed(|| LogFile::open(path).unwrap());
    // On one thread (`index_source`); "open" is what the app does.
    println!("{} ({size:.0} MB): {} rows, one-thread index best {best:.0} ms, median {mid:.0} ms, {:.1} MB kept", name, file.len(), file.heap_bytes() as f64 / 1e6);
    drop(file);
    let (best, mid, space) = timed(|| Space::open("m".into(), &[path.to_path_buf()], 600, 6).unwrap());
    println!("  open           best {best:>7.1} ms  median {mid:>7.1} ms");
    let never = AtomicBool::new(false);
    for text in searches {
        let c = Compiled::compile(text, false, Tone::Light).ok().flatten().unwrap();
        let (best, mid, n) = timed(|| log_core::search_scan::scan_range(&space, 0..space.len(), &c, &never, &|_, _| {}).unwrap().len());
        println!("  {text:<28} best {best:>7.1} ms  median {mid:>7.1} ms  {n} rows");
    }
    // A screenful at each of 200 places: what a scroll by the thumb reads.
    let (best, mid, _) = timed(|| (0..200).map(|k| space.parsed(k * space.len() / 200, 60).len()).sum::<usize>());
    println!("  200 screens    best {best:>7.1} ms  median {mid:>7.1} ms");
}

#[test]
#[ignore = "a measurement"]
fn records_speed() {
    log_core::par::init_pool();
    let dir = PathBuf::from(std::env::var("RECORDS_MEASURE_DIR").expect("RECORDS_MEASURE_DIR"));
    std::fs::create_dir_all(&dir).unwrap();
    measure(&made(&dir, "ordinary.log", |w| ordinary(w)), &["zqxjvk", "error", "billing"]);
    let searches = ["zqxjvk", "user=u4999", "checkout-service", "checkout-service && u4999"];
    for each in [1, 1000] {
        measure(&made(&dir, &format!("otlp-{each}.jsonl"), |w| otlp(w, RECORDS, each)), &searches);
    }
    measure(&made(&dir, "otlp-line-of-10000.jsonl", |w| otlp(w, 10_000, 10_000)), &searches);
}
