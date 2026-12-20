//! Measures the first Scan of the Patterns group (change `line-patterns`,
//! task 3.4): how long masking + Drain take over a whole file, how many
//! patterns come out, and the memory the table and the process hold.
//!
//! Ignored: it is a measurement, not a check. Run it in release, one file at
//! a time:
//!
//! ```text
//! PATTERN_MEASURE_FILE=/path/to/log cargo test --release -p log_core \
//!     --test pattern_measure -- --ignored --nocapture
//! PATTERN_MEASURE_SYNTH_LINES=10000000 cargo test --release -p log_core \
//!     --test pattern_measure -- --ignored --nocapture
//! ```
//!
//! `PATTERN_MEASURE_SYNTH_LINES` writes a synthetic text log of that many
//! lines (about 3 000 message templates, some very common and a long tail,
//! with numbers, ids, addresses, users and paths in them) to the temp folder
//! first, and removes it after.

use log_core::index::file::IndexedFile;
use log_core::index::handles::HandleBudget;
use log_core::index::indexing::IndexOptions;
use log_core::index::source::DiskSource;
use log_core::pattern::drain::Drain;
use log_core::pattern::mask::Analyzed;
use log_core::pattern::scan::{LineSource, PatternScan};
use log_core::pattern::table::PatternTable;
use log_core::pattern::RwLock;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// Resident memory of this process now, in bytes (from `ps`).
fn rss() -> usize {
    let out = std::process::Command::new("ps").args(["-o", "rss=", "-p", &std::process::id().to_string()]).output().ok();
    out.and_then(|o| String::from_utf8(o.stdout).ok()).and_then(|s| s.trim().parse::<usize>().ok()).map_or(0, |kb| kb * 1024)
}

fn mb(bytes: usize) -> String {
    format!("{:.0} MB", bytes as f64 / 1e6)
}

/// Samples the resident memory while it runs; the peak is read at the end.
struct Peak {
    top: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Peak {
    fn start() -> Self {
        let (top, stop) = (Arc::new(AtomicUsize::new(rss())), Arc::new(AtomicBool::new(false)));
        let (t, s) = (top.clone(), stop.clone());
        let thread = std::thread::spawn(move || {
            while !s.load(Ordering::Relaxed) {
                t.fetch_max(rss(), Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        Self { top, stop, thread: Some(thread) }
    }

    fn finish(mut self) -> usize {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        self.top.fetch_max(rss(), Ordering::Relaxed);
        self.top.load(Ordering::Relaxed)
    }
}

/// A small deterministic generator, so a run can be repeated.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// How a variable part of a message looks.
#[derive(Clone, Copy)]
enum Field {
    Number,
    Hex,
    Address,
    User,
    Path,
    Millis,
}

/// Writes `lines` lines of a made-up service log to `path`; returns its size.
fn write_synthetic(path: &Path, lines: usize) -> u64 {
    let mut rng = Lcg(42);
    let words: Vec<String> = (0..3000).map(|i| format!("{}{}", ["conn", "cache", "order", "queue", "auth", "disk", "net", "job", "sync", "page"][i % 10], ["ok", "lost", "slow", "retry", "done", "fail", "open", "close", "wait", "skip"][(i / 10) % 10])).collect();
    // About 3 000 templates of 4 to 10 tokens; each has up to three variable parts.
    let templates: Vec<Vec<Result<String, Field>>> = (0..3000)
        .map(|_| {
            let n = 4 + rng.below(7) as usize;
            let vars = 1 + rng.below(3) as usize;
            let mut parts: Vec<Result<String, Field>> = (0..n).map(|_| Ok(words[rng.below(words.len() as u64) as usize].clone())).collect();
            for _ in 0..vars {
                let at = rng.below(n as u64) as usize;
                parts[at] = Err([Field::Number, Field::Hex, Field::Address, Field::User, Field::Path, Field::Millis][rng.below(6) as usize]);
            }
            parts
        })
        .collect();
    let levels = ["INFO", "INFO", "INFO", "INFO", "DEBUG", "WARN", "ERROR"];
    let mut out = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(path).unwrap());
    for i in 0..lines {
        // A few templates are very common; the rest make a long tail.
        let r = (rng.next() as f64) / (1u64 << 31) as f64;
        let t = &templates[((r * r * r) * templates.len() as f64) as usize % templates.len()];
        let secs = i / 200;
        let mut line = format!("2026-12-08 {:02}:{:02}:{:02}.{:03} {} svc{:02} ", (secs / 3600) % 24, (secs / 60) % 60, secs % 60, (i % 200) * 5, levels[rng.below(7) as usize], rng.below(40));
        for (k, p) in t.iter().enumerate() {
            if k > 0 {
                line.push(' ');
            }
            match p {
                Ok(w) => line.push_str(w),
                Err(Field::Number) => line.push_str(&rng.below(100_000).to_string()),
                Err(Field::Hex) => line.push_str(&format!("{:08x}", rng.next())),
                Err(Field::Address) => line.push_str(&format!("10.{}.{}.{}:{}", rng.below(256), rng.below(256), rng.below(256), 1024 + rng.below(60000))),
                Err(Field::User) => line.push_str(&format!("user=u{}", rng.below(5000))),
                Err(Field::Path) => line.push_str(&format!("/api/v{}/items/{}/parts/{}", 1 + rng.below(3), rng.below(100_000), rng.below(100))),
                Err(Field::Millis) => line.push_str(&format!("{}ms", rng.below(5000))),
            }
        }
        line.push('\n');
        out.write_all(line.as_bytes()).unwrap();
    }
    out.flush().unwrap();
    std::fs::metadata(path).unwrap().len()
}

#[test]
#[ignore = "a measurement: run it in release with PATTERN_MEASURE_FILE or PATTERN_MEASURE_SYNTH_LINES set"]
fn first_scan_of_a_big_log() {
    let (path, synthetic): (PathBuf, bool) = match (std::env::var("PATTERN_MEASURE_FILE"), std::env::var("PATTERN_MEASURE_SYNTH_LINES")) {
        (Ok(p), _) => (PathBuf::from(p), false),
        (_, Ok(n)) => {
            let path = std::env::temp_dir().join(format!("pattern_measure_{}.log", std::process::id()));
            let t = Instant::now();
            let bytes = write_synthetic(&path, n.parse().expect("a number of lines"));
            eprintln!("synthetic log: {n} lines, {} written in {:.1} s", mb(bytes as usize), t.elapsed().as_secs_f64());
            (path, true)
        }
        _ => {
            eprintln!("set PATTERN_MEASURE_FILE or PATTERN_MEASURE_SYNTH_LINES");
            return;
        }
    };
    let bytes = std::fs::metadata(&path).unwrap().len();
    let base = rss();

    // The Line Index first: it is there before the Patterns group is ever shown.
    let t = Instant::now();
    let source = Arc::new(DiskSource::on_demand(&path, HandleBudget::shared()));
    let file = Arc::new(IndexedFile::index_now(source, IndexOptions::default()).expect("indexed"));
    let index_s = t.elapsed().as_secs_f64();
    let lines = file.len();
    let after_index = rss();

    // Where the time goes, one thread over the first lines: reading them, masking them, Drain.
    {
        let n = lines.min(200_000);
        let t = Instant::now();
        let mut read = Vec::with_capacity(n);
        let mut at = 0;
        while at < n {
            let end = (at + 4096).min(n);
            read.extend(file.read(at..end).expect("read").into_iter().flatten());
            at = end;
        }
        let read_s = t.elapsed().as_secs_f64();
        let t = Instant::now();
        let analyzed: Vec<_> = read.iter().map(|l| Analyzed::new(&l.message)).collect();
        let mask_s = t.elapsed().as_secs_f64();
        let t = Instant::now();
        let mut drain = Drain::new();
        for a in &analyzed {
            drain.add(a);
        }
        let drain_s = t.elapsed().as_secs_f64();
        let rate = |s: f64| analyzed.len() as f64 / s / 1e6;
        eprintln!("stages, 1 thread, first {} lines: read {read_s:.2} s ({:.2} M/s), mask {mask_s:.2} s ({:.2} M/s), Drain {drain_s:.2} s ({:.2} M/s, {} templates)", analyzed.len(), rate(read_s), rate(mask_s), rate(drain_s), drain.len());
    }

    // The first Scan: mask, tokenize, Drain, in file order.
    let peak = Peak::start();
    let table = Arc::new(RwLock::new(PatternTable::new()));
    let t = Instant::now();
    let scan = PatternScan::start(table.clone(), vec![file.clone() as Arc<dyn LineSource>]);
    let done = scan.wait();
    let scan_s = t.elapsed().as_secs_f64();
    let peak_rss = peak.finish();
    let after_scan = rss();

    let table = table.read();

    // What the group does after a Scan and at every change: the row set of each pattern, and the counts over
    // the rows counted (here every line, in file order, each line's time as its number).
    let t = Instant::now();
    let rows = table.rowsets((0..lines).map(|l| (0, l)));
    let sets_s = t.elapsed().as_secs_f64();
    let counted: log_core::row_set::RowSet = (0..lines).collect();
    let t = Instant::now();
    let rc = log_core::pattern::recount::recount(&table, &rows, &counted, &|r: usize| Some(r as f64));
    let recount_s = t.elapsed().as_secs_f64();
    eprintln!("row sets per pattern {sets_s:.2} s   recount {recount_s:.2} s  ({} patterns counted, {} lines)", rc.patterns.len(), rc.total);

    eprintln!("---- {} ({}{})", path.display(), if synthetic { "synthetic, " } else { "" }, mb(bytes as usize));
    eprintln!("lines                {lines}");
    eprintln!("threads              {}", std::thread::available_parallelism().map_or(1, |n| n.get()));
    eprintln!("Line Index           {index_s:.1} s  ({:.1} M lines/s)", lines as f64 / index_s / 1e6);
    eprintln!("first Scan           {scan_s:.1} s  ({:.2} M lines/s, {:.0} MB/s)", lines as f64 / scan_s / 1e6, bytes as f64 / scan_s / 1e6);
    eprintln!("scan ended           done={} error={:?} patterns={}", done.done, done.error, table.len());
    eprintln!("table on the heap    {}  ({:.1} bytes per line)", mb(table.heap_bytes()), table.heap_bytes() as f64 / lines.max(1) as f64);
    eprintln!("process RSS          start {}  after index {}  peak in Scan {}  after Scan {}", mb(base), mb(after_index), mb(peak_rss), mb(after_scan));
    eprintln!("Scan adds            peak {}  settled {}", mb(peak_rss.saturating_sub(after_index)), mb(after_scan.saturating_sub(after_index)));
    assert!(done.done && done.error.is_none());
    if synthetic {
        let _ = std::fs::remove_file(&path);
    }
}
