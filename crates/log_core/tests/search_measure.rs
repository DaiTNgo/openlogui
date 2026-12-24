//! Measures Search over one large file, against variants of the same scan
//! that work on whole blocks of bytes instead of line by line.
//!
//! Ignored: it is a measurement, not a check. Run it in release:
//!
//! ```text
//! SEARCH_MEASURE_FILE=/path/to/log cargo test --release -p log_core \
//!     --test search_measure -- --ignored --nocapture
//! ```
//!
//! A `SEARCH_MEASURE_FILE` that does not exist is written first: a made-up
//! service log of `SEARCH_MEASURE_LINES` lines (10 million). Times are with
//! the file in the system's page cache.

use log_core::palette::Tone;
use log_core::search::Compiled;
use log_core::space::Space;
use rayon::prelude::*;
use std::io::{BufWriter, Write};
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

const RUNS: usize = 5;

struct Lcg(u64);

impl Lcg {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

fn write_log(path: &Path, lines: usize) {
    let mut r = Lcg(42);
    let mut w = BufWriter::with_capacity(1 << 20, std::fs::File::create(path).unwrap());
    let modules = ["com.acme.payment.Gateway", "com.acme.order.Service", "com.acme.auth.Session", "io.netty.channel.Pool", "org.hibernate.SQL"];
    for i in 0..lines {
        let s = i / 200;
        let level = ["INFO ", "INFO ", "INFO ", "DEBUG", "DEBUG", "INFO ", "WARN ", "ERROR"][if r.below(50) == 0 { 7 } else { r.below(7) as usize }];
        write!(w, "2024-05-{:02} {:02}:{:02}:{:02}.{:03} {level} [worker-{}] {}: ", 1 + s / 86400, s / 3600 % 24, s / 60 % 60, s % 60, i % 200 * 5, r.below(64), modules[r.below(5) as usize]).unwrap();
        if i % 1_000_003 == 500_000 {
            writeln!(w, "settlement aborted: ledger checksum mismatch account={}", r.below(1_000_000)).unwrap();
            continue;
        }
        match r.below(8) {
            0 => writeln!(w, "charged user=u{} amount={}.{:02} took={}ms", r.below(100_000), r.below(900), r.below(100), r.below(3000)),
            1 => writeln!(w, "request completed method=GET path=/api/v1/orders/{} status=200 bytes={}", r.below(1_000_000), r.below(90_000)),
            2 => writeln!(w, "session refreshed for user=u{} from 10.{}.{}.{}", r.below(100_000), r.below(255), r.below(255), r.below(255)),
            3 => writeln!(w, "select o.id, o.total from orders o where o.customer_id={} order by o.created_at desc limit 50", r.below(1_000_000)),
            4 if r.below(20) == 0 => writeln!(w, "connection refused by upstream 10.0.{}.{} after {} retries", r.below(255), r.below(255), r.below(9)),
            5 if r.below(20) == 0 => writeln!(w, "timeout after {}ms waiting for connection from pool size={}", r.below(30_000), r.below(100)),
            6 if r.below(200) == 0 => writeln!(w, "không thể kết nối tới máy chủ id={}", r.below(1_000_000)),
            _ => writeln!(w, "cache hit key=order:{} region=eu-west-{} ttl={}s trace={:016x}", r.below(1_000_000), r.below(4), r.below(3600), r.below(u32::MAX as u64) * 7919),
        }
        .unwrap();
    }
    w.flush().unwrap();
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

/// The file in blocks of about 1 MB that end at a newline, each given to
/// `look` as bytes; the sum of what it returns (lines that match).
fn by_block(path: &Path, look: impl Fn(&[u8]) -> usize + Sync) -> usize {
    const BLOCK: u64 = 1 << 20;
    const LONGEST: usize = 64 * 1024;
    let file = std::fs::File::open(path).unwrap();
    let size = file.metadata().unwrap().len();
    (0..size.div_ceil(BLOCK) as usize)
        .into_par_iter()
        .with_max_len(1)
        .map_init(
            || vec![0u8; BLOCK as usize + LONGEST],
            |buf, b| {
                // The lines that start in this block: from after the first newline at or past `start - 1`.
                let start = b as u64 * BLOCK;
                let from = start.saturating_sub(1);
                let want = buf.len().min((size - from) as usize);
                file.read_exact_at(&mut buf[..want], from).unwrap();
                let buf = &buf[..want];
                let begin = if start == 0 { 0 } else { memchr::memchr(b'\n', buf).map_or(want, |i| i + 1) };
                let edge = ((start + BLOCK - 1).min(size) - from) as usize;
                let end = if edge >= want { want } else { memchr::memchr(b'\n', &buf[edge..]).map_or(want, |i| edge + i + 1) };
                if begin >= end { 0 } else { look(&buf[begin..end]) }
            },
        )
        .sum()
}

/// Lines of `buf` with a match of `re`, looked for over the whole block.
fn lines_hit(re: &regex::bytes::Regex, buf: &[u8]) -> usize {
    let (mut at, mut n) = (0, 0);
    while let Some(m) = re.find_at(buf, at) {
        n += 1;
        match memchr::memchr(b'\n', &buf[m.start()..]) {
            Some(i) => at = m.start() + i + 1,
            None => break,
        }
    }
    n
}

#[test]
#[ignore = "a measurement"]
fn search_speed() {
    log_core::par::init_pool();
    let path = PathBuf::from(std::env::var("SEARCH_MEASURE_FILE").expect("SEARCH_MEASURE_FILE"));
    if !path.exists() {
        let lines = std::env::var("SEARCH_MEASURE_LINES").ok().and_then(|v| v.parse().ok()).unwrap_or(10_000_000);
        write_log(&path, lines);
    }
    let size = std::fs::metadata(&path).unwrap().len() as f64;
    let t = Instant::now();
    let space = Space::open("measure".into(), &[path.clone()], 100, 5).unwrap();
    println!("{:.2} GB, {} rows, opened in {:.1} s, {} threads", size / 1e9, space.len(), t.elapsed().as_secs_f64(), rayon::current_num_threads());

    let one = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();
    let never = AtomicBool::new(false);
    let show = |what: &str, (best, mid, hits): (f64, f64, usize)| println!("  {what:<34} best {best:>7.0} ms  median {mid:>7.0} ms  {:>6.2} GB/s  {hits} lines", size / 1e6 / best);

    println!("floor");
    show("app: read + split, match nothing", timed(|| space.scan_rows(0..space.len(), &never, &|_, _| {}, &|_| false).unwrap().len()));
    show("blocks: read, count newlines", timed(|| by_block(&path, |b| memchr::memchr_iter(b'\n', b).count())));
    show("blocks: read only", timed(|| by_block(&path, |b| usize::from(b.is_empty()))));

    // Text, regex switch, and the regex that says the same for the block scan.
    let cases: &[(&str, bool, Option<&str>)] = &[
        ("zqxjvk", false, Some("zqxjvk")),
        ("ledger checksum mismatch", false, Some(r"ledger[ \t]+checksum[ \t]+mismatch")),
        ("checksum", false, Some("checksum")),
        ("exhausted", false, Some("exhausted")),
        ("error", false, Some("error")),
        ("order", false, Some("order")),
        ("connection refused", false, Some(r"connection[ \t]+refused")),
        ("không thể", false, Some(r"không[ \t]+thể")),
        ("timeout || refused || mismatch", false, Some("timeout|refused|mismatch")),
        ("payment && error && timeout", false, None),
        ("checksum", true, Some("checksum")),
        (r"timeout after \d{5}ms", true, Some(r"timeout after \d{5}ms")),
        (r"took=2\d{3}ms", true, Some(r"took=2\d{3}ms")),
        (r"\d+\.\d+\.\d+\.\d+", true, Some(r"\d+\.\d+\.\d+\.\d+")),
        (r"user=\w+ .*took=\d{4}", true, Some(r"user=\w+ .*took=\d{4}")),
    ];
    for (text, rx, same) in cases {
        println!("{}{text}", if *rx { "regex: " } else { "" });
        let c = Compiled::compile(text, *rx, Tone::Light).unwrap_or_else(|e| panic!("{}", e.message)).unwrap();
        let scan = || space.scan_rows(0..space.len(), &never, &|_, _| {}, &|l| c.is_match(l)).unwrap().len();
        show("app", timed(scan));
        show("app, 1 thread", one.install(|| timed(scan)));
        if let Some(same) = same {
            // The regex on each line, as the app runs one, but each thread with a copy of its own.
            let text_re = regex::RegexBuilder::new(same).case_insensitive(true).build().unwrap();
            let own: Vec<regex::Regex> = (0..rayon::current_num_threads()).map(|_| text_re.clone()).collect();
            show("app's scan, a regex per thread", timed(|| space.scan_rows(0..space.len(), &never, &|_, _| {}, &|l| own[rayon::current_thread_index().unwrap_or(0)].is_match(l)).unwrap().len()));
            let re = regex::bytes::RegexBuilder::new(same).case_insensitive(true).build().unwrap();
            show("whole blocks", timed(|| by_block(&path, |b| lines_hit(&re, b))));
            show("whole blocks, 1 thread", one.install(|| timed(|| by_block(&path, |b| lines_hit(&re, b)))));
        }
    }
}

/// What a scan pays to turn its matching rows into a `RowSet`: by `collect` (one insert a row),
/// and by `From<Vec>`, as `Space::scan_rows` does, which builds ascending rows a container at a time.
#[test]
#[ignore = "a measurement"]
fn row_set_build_speed() {
    use log_core::row_set::RowSet;
    let rows: Vec<usize> = (0..10_000_000).filter(|r| r % 5 != 0).collect();
    let (best, mid, a) = timed(|| rows.clone().into_iter().collect::<RowSet>());
    println!("{} rows, collect: best {best:.0} ms, median {mid:.0} ms", rows.len());
    let (best, mid, b) = timed(|| RowSet::from(rows.clone()));
    println!("{} rows, From<Vec>: best {best:.0} ms, median {mid:.0} ms", rows.len());
    assert!(a == b);
}
