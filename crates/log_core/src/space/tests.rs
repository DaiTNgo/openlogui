use super::*;
use super::levels::Levels;
use crate::space::reading::{GoTo, clock_ms};
use crate::log_format::{FormatChoice, LogFormat};
use crate::row_order::{RotationNumbering, RowOrder};
use crate::parsed_file::ParsedFile;
use crate::text_metrics::text_cells;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use crate::index::view_rows::ViewRows;
use std::io::Write;

struct Dir(PathBuf);
impl Dir {
    fn new(tag: &str) -> Self {
        let d = std::env::temp_dir().join(format!("log_nsh_space_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
    fn file(&self, name: &str, text: &str) -> PathBuf {
        let p = self.0.join(name);
        std::fs::File::create(&p).unwrap().write_all(text.as_bytes()).unwrap();
        p
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn merges_files_by_timestamp() {
    let d = Dir::new("merge");
    let a = d.file("app.log", "2026-12-08 10:00:01.000 INFO api one\n2026-12-08 10:00:05.000 ERROR api three\n");
    let b = d.file("gateway.log", "2026-12-08 10:00:03.000 WARN gw two\n2026-12-08 10:00:09.000 INFO gw four\n");
    let s = Space::open(space_name(&[a.clone(), b.clone()]), &[a, b], 4, 2).unwrap();
    assert!(s.name.starts_with("log_nsh_space_merge"), "{}", s.name);
    assert!(s.is_merged());
    let rows = s.parsed(0, 10);
    let msgs: Vec<_> = rows.iter().map(|r| (&*r.source, r.message())).collect();
    assert_eq!(msgs, vec![("app.log", "api one"), ("gateway.log", "gw two"), ("app.log", "api three"), ("gateway.log", "gw four")]);
    assert_eq!((s.stats.errors, s.stats.warns), (1, 1));
    assert_eq!(s.first_at_or_after(clock_ms("10:00:04").unwrap()).map(|(n, _)| n), Some(2));
    assert_eq!(s.raw(1).map(|(_, f)| f), Some("gateway.log".to_string()));
}

#[test]
fn rows_carry_their_stored_text_to_paint() {
    // What Markers and Text Highlights are found in comes with the row
    // (ticket 05): drawing it reads nothing again.
    let d = Dir::new("raw");
    let a = d.file("app.log", "2026-12-08 10:00:01.000 INFO api one\n  at Foo.bar(Foo.java:3)\n2026-12-08 10:00:05.000 ERROR api é three\n");
    let s = Space::open(space_name(&[a.clone()]), &[a], 4, 2).unwrap();
    let rows = s.parsed(0, 10);
    assert_eq!(rows.len(), 3);
    for (n, r) in rows.iter().enumerate() {
        assert_eq!(Some(r.raw.to_string()), s.raw(n).map(|(t, _)| t), "row {n}");
    }
    assert_eq!(rows[1].raw.as_str(), "  at Foo.bar(Foo.java:3)");
}

#[test]
fn goes_to_time_with_an_untimed_file_merged_in() {
    let d = Dir::new("gototime_untimed");
    // 100 rows 10:00..11:39, one a minute; the untimed file's rows come after them all.
    let a = d.file("app.log", &(0..100).map(|i| format!("2026-12-08 {}:{:02}:00.000 INFO api line {i}\n", 10 + i / 60, i % 60)).collect::<String>());
    let b = d.file("notes.txt", &(0..1000).map(|i| format!("note {i}\n")).collect::<String>());
    let s = Space::open("x".into(), &[a, b], 4, 2).unwrap();
    assert_eq!(s.len(), 1100);
    let at = |t: &str| s.first_at_or_after_by_index(clock_ms(t).unwrap()).expect("the index answers").map(|(n, _)| n);
    assert_eq!((at("09:00"), at("10:30"), at("11:39"), at("11:40")), (Some(0), Some(30), Some(99), None));
    for t in ["09:00", "10:30", "10:30:00.001", "11:39", "11:40"] {
        let t = clock_ms(t).unwrap();
        assert_eq!(s.first_at_or_after(t), s.first_at_or_after_by_reading(t), "{t}");
    }
}

#[test]
fn goes_to_time_from_the_index_as_reading_does() {
    let d = Dir::new("gototime");
    // Lines before the first time, Continuation Lines, three days, a day skipped.
    let a = d.file(
        "app.log",
        "banner\n2026-12-08 22:00:00.000 INFO a one\n  at x\n2026-12-08 23:30:00.500 WARN a two\n2026-12-09 01:00:00.000 INFO a three\n  at y\n  at z\n2026-12-09 12:00:00.000 INFO a four\n2026-12-11 05:00:00.000 INFO a five\n",
    );
    let b = d.file("gw.log", "2026-12-08 23:00:00.000 INFO g one\n2026-12-09 23:59:59.999 INFO g two\n");
    let z = d.file("zoned.log", "2026-12-08T10:00:01.000+02:00 INFO z one\n2026-12-08T10:00:05.000+02:00 INFO z two\n");
    let targets = ["00:00", "01:00", "05:00", "11:59:59.999", "12:00", "21:00", "22:00:00.001", "23:15", "23:30:00.500", "23:30:00.501", "23:59:59.999", "10:00:03", "10:00:06"];
    for paths in [vec![a.clone()], vec![a.clone(), b.clone()], vec![z.clone()]] {
        let s = Space::open("x".into(), &paths, 4, 2).unwrap();
        for t in targets {
            let t = clock_ms(t).unwrap();
            assert_eq!(s.first_at_or_after(t), s.first_at_or_after_by_reading(t), "{t} in {} files", paths.len());
        }
    }
    // Found from the index, not by reading: 23:59 is first reached on the
    // second day; 05:00 on the first (its 22:00); 23:31 never.
    let s = Space::open("x".into(), &[a.clone(), b], 4, 2).unwrap();
    let at = |t: &str| s.first_at_or_after_by_index(clock_ms(t).unwrap()).expect("the index answers");
    assert!(at("23:59").is_some_and(|(_, time)| time.starts_with("2026-12-09 23:59:59.999")), "{:?}", at("23:59"));
    let s = Space::open("x".into(), &[a], 4, 2).unwrap();
    let at = |t: &str| s.first_at_or_after_by_index(clock_ms(t).unwrap()).expect("the index answers").map(|(n, _)| n);
    assert_eq!((at("05:00"), at("23:30:00.500"), at("23:31")), (Some(1), Some(3), None));
}

/// What the status bar and the ruler count, the slow way: every row read.
fn counted_by_reading(s: &Space) -> (usize, usize, Option<u64>, Option<u64>) {
    let rows = s.parsed(0, s.len());
    let errors = rows.iter().filter(|r| r.marker == Some(crate::space::reading::ERROR_MARK)).count();
    let warns = rows.iter().filter(|r| r.marker.is_some()).count() - errors;
    let clocks: Vec<u64> = rows.iter().filter_map(|r| clock_ms(r.time())).collect();
    (errors, warns, clocks.first().copied(), clocks.last().copied())
}

#[test]
fn counts_from_the_index_as_the_rows_read_show() {
    let d = Dir::new("count");
    // A stack trace that names a level, lines before the first time, a blank line.
    let a = d.file(
        "app.log",
        "starting ERROR before any time\n\n2026-12-08 10:00:01.000 INFO api one\n2026-12-08 10:00:02.000 ERROR api two\n  at ERROR.in(Trace.java:1)\nCaused by: WARN not a level\n2026-12-08 10:00:03.500 WARN api three\n2026-12-08 10:00:04.000 FATAL api four\ntrailing WARN text\n",
    );
    let b = d.file("gw.log", "2026-12-08 10:00:02.500 WARN gw one\n2026-12-08 10:00:09.000 DEBUG gw two\n");
    for paths in [vec![a.clone()], vec![a.clone(), b.clone()]] {
        let s = Space::open("x".into(), &paths, 4, 2).unwrap();
        let st = &s.stats;
        assert_eq!((st.errors, st.warns, st.first_ms, st.last_ms), counted_by_reading(&s), "{} files", paths.len());
        assert_eq!(st.buckets.iter().map(|b| b.errors).sum::<usize>(), st.errors);
        assert_eq!(st.buckets.iter().map(|b| b.errors + b.warns + b.others).sum::<usize>(), s.len());
    }
    let s = Space::open("x".into(), &[a], 4, 2).unwrap();
    assert_eq!((s.stats.first_ms, s.stats.last_ms), (clock_ms("10:00:01"), clock_ms("10:00:04")));
}

#[test]
fn a_static_space_scrolls_as_wide_as_its_widest_message_read() {
    let d = Dir::new("widest");
    let a = d.file("app.log", "2026-12-08 10:00:01.000 INFO api one\n2026-12-08 10:00:02.000 ERROR api a much longer message here, wide\n  at a.stack.Trace(Trace.java:1) with an even longer continuation line than that\n");
    let b = d.file("gw.log", "2026-12-08 10:00:02.500 WARN gw one ✓ wide ｗｉｄｅ cells\n2026-12-08 10:00:09.000 DEBUG gw two\n");
    for paths in [vec![a.clone()], vec![a.clone(), b.clone()], vec![b.clone()]] {
        let s = Space::open("x".into(), &paths, 4, 2).unwrap();
        let read = s.parsed(0, s.len()).iter().map(|r| text_cells(r.message())).max().unwrap_or(0);
        assert_eq!(s.widest_message(), read, "{} files", paths.len());
    }
}

/// Bytes that grow, as a Live file does, and say how many bytes were read.
struct Counted {
    bytes: crate::index::BytesSource,
    read: std::sync::atomic::AtomicUsize,
}
impl Counted {
    fn new(text: &str) -> Arc<Self> {
        Arc::new(Self { bytes: crate::index::BytesSource::new(text.as_bytes().to_vec()), read: Default::default() })
    }
    /// The bytes read since the last call.
    fn taken(&self) -> usize {
        self.read.swap(0, std::sync::atomic::Ordering::Relaxed)
    }
}
impl crate::index::ByteSource for Counted {
    fn len(&self) -> std::io::Result<u64> {
        self.bytes.len()
    }
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.bytes.read_at(offset, buf)?;
        self.read.fetch_add(n, std::sync::atomic::Ordering::Relaxed);
        Ok(n)
    }
}

/// A Live Log Space of one file read from `src`, and that file.
fn live_of(src: &Arc<Counted>) -> (Space, ParsedFile) {
    let file = ParsedFile::from_indexed(crate::index::file::IndexedFile::index_now(src.clone(), Default::default()).unwrap());
    let s = Space::of_read("live".into(), vec![SpaceFile::read("app.log".into(), "h:/a".into(), file.clone())], Reading::default(), 4, 2);
    (s, file)
}

/// A file read under a Scope keeps its own line numbers, with the lines
/// the Scope dropped counted; a notch says how many are missing above a row.
#[test]
fn rows_of_a_scoped_file_keep_their_numbers_in_the_file() {
    let text: String = (0..8)
        .map(|i| format!("2026-12-08 10:00:0{i}.000 [INFO] [{}] m{i}\n", if i == 0 || i == 3 || i == 4 || i == 5 { "net" } else { "chatty" }))
        .collect();
    let read = |scope: &crate::scope::Scope| {
        let options = crate::index::indexing::IndexOptions { scope: Arc::new(scope.compile()), ..Default::default() };
        let file = ParsedFile::from_indexed(crate::index::file::IndexedFile::index_now(Counted::new(&text), options).unwrap());
        Space::of_read("s".into(), vec![SpaceFile::read("app.log".into(), "h:/a".into(), file)], Reading::default(), 4, 2)
    };
    let mut scope = crate::scope::Scope::default();
    let all = read(&scope);
    assert!(!all.file_numbered());
    assert_eq!(all.numbering(3), Some((4, 0)));
    assert_eq!(all.largest_number(), 8);

    scope.set_value("module", "chatty", crate::filter::ValueState::Hide);
    let kept = read(&scope);
    assert_eq!(kept.len(), 4);
    assert!(kept.file_numbered());
    // m0, m3, m4, m5 are lines 1, 4, 5, 6 of the file; 2 lines are missing above the second row, none above the others.
    let numbers: Vec<_> = (0..kept.len()).map(|n| kept.numbering(n).unwrap()).collect();
    assert_eq!(numbers, vec![(1, 0), (4, 2), (5, 0), (6, 0)]);
    assert_eq!(kept.numbering(4), None);
    // The Gutter needs room for line 6, though 4 rows are left.
    assert_eq!(kept.largest_number(), 6);
}

#[test]
fn rows_appended_to_a_live_space_are_counted_without_the_rows_before() {
    let mut text = String::new();
    for i in 0..20_000 {
        let level = if i % 10 == 0 { "ERROR" } else { "INFO" };
        text.push_str(&format!("2026-12-08 10:{:02}:{:02}.000 {level} api row {i} with some words to read\n", i / 60 % 60, i % 60));
    }
    let src = Counted::new(&text);
    let (s, file) = live_of(&src);
    assert_eq!((s.stats.errors, s.stats.warns), (2_000, 0));
    let had = file.len();
    // New rows: a warn, an error with a stack trace that names a level, a line with no level.
    src.bytes.append(b"2026-12-08 11:00:00.000 WARN api new one\n2026-12-08 11:00:01.000 ERROR api new two\n  at WARN.in(Trace.java:1)\n2026-12-08 11:00:02.000 DEBUG api new three\n");
    file.indexed.as_ref().unwrap().extend().unwrap();
    src.taken();
    let t = s.appended(&[had]).expect("appended");
    let read = src.taken();
    // The rows before are not read again: only the new ones and the few
    // rows the ruler's clock labels are read from.
    assert!(read < text.len() / 20, "{read} bytes read of {}", text.len());
    let st = &t.stats;
    assert_eq!((st.errors, st.warns, st.first_ms, st.last_ms), counted_by_reading(&t));
    assert_eq!((st.errors, st.warns), (2_001, 1));
    assert_eq!(st.last_ms, clock_ms("11:00:02"));
    assert_eq!(t.levels.len(), t.len());
    assert_eq!(st.buckets.iter().map(|b| b.errors + b.warns + b.others).sum::<usize>(), t.len());
}

/// Each column of `s`: its key, Coverage and each value's count (by its
/// display), in key order.
fn column_counts(s: &Space) -> Vec<(String, usize, Vec<(String, usize)>)> {
    use crate::filter_index::ViewIndex;
    let ViewIndex::Space(sp) = &s.index else { panic!("a Log Space's index") };
    let mut out: Vec<_> = sp
        .meta
        .columns
        .iter()
        .map(|c| {
            let mut v: Vec<(String, usize)> = c.values.iter().map(|v| (v.display.clone(), v.count)).collect();
            v.sort();
            (c.key.clone(), c.covered(), v)
        })
        .collect();
    out.sort();
    out
}

#[test]
fn a_live_append_adds_up_again_only_the_columns_whose_file_column_changed() {
    use crate::filter_index::ViewIndex;
    let a = Counted::new("2026-12-08 10:00:01.000 INFO api one\n2026-12-08 10:00:03.000 ERROR api two\n");
    let b = Counted::new("2026-12-08 10:00:02.000 WARN gw three\n2026-12-08 10:00:04.000 DEBUG gw four\n");
    let index = |src: &Arc<Counted>| ParsedFile::from_indexed(crate::index::file::IndexedFile::index_now(src.clone(), Default::default()).unwrap());
    let (fa, fb) = (index(&a), index(&b));
    let files = || vec![SpaceFile::read("a.log".into(), "h:/a".into(), fa.clone()), SpaceFile::read("b.log".into(), "h:/b".into(), fb.clone())];
    let s = Space::of_read("live".into(), files(), Reading::default(), 4, 2);
    // Only file a takes new lines, with values its columns have.
    a.bytes.append(b"2026-12-08 10:00:05.000 INFO api five\n2026-12-08 10:00:06.000 INFO api six\n");
    fa.indexed.as_ref().unwrap().extend().unwrap();
    let t = s.appended(&[2, 2]).expect("appended");
    assert_eq!(t.len(), 6);
    let (ViewIndex::Space(before), ViewIndex::Space(after)) = (&s.index, &t.index) else { panic!("a Log Space's index") };
    let at = |key: &str| after.meta.columns.iter().position(|c| c.key == key).unwrap();
    assert!(!before.shares_column(after, at("level")), "the level column took the new lines");
    // A column no file has a value in is the same column, not a copy.
    let empty: Vec<usize> = (0..after.meta.columns.len()).filter(|&i| after.meta.columns[i].covered() == 0 && after.meta.columns[i].values.is_empty()).collect();
    assert!(!empty.is_empty());
    // The first append adds every column up once; the next shares those its lines left alone.
    a.bytes.append(b"2026-12-08 10:00:07.000 INFO api seven\n");
    fa.indexed.as_ref().unwrap().extend().unwrap();
    let u = t.appended(&[4, 2]).expect("appended");
    let ViewIndex::Space(next) = &u.index else { panic!() };
    for &i in &empty {
        assert!(after.shares_column(next, i), "column {} copied", next.meta.columns[i].key);
    }
    assert!(!after.shares_column(next, at("level")));
    // The counts are those of a build from scratch.
    let fresh = Space::of_read("live".into(), files(), Reading::default(), 4, 2);
    assert_eq!(column_counts(&u), column_counts(&fresh));
}

#[test]
fn the_widest_message_is_kept_and_grows_with_new_lines() {
    let src = Counted::new("2026-12-08 10:00:01.000 INFO api short\n");
    let (s, file) = live_of(&src);
    let short = s.parsed(0, 1)[0].message().chars().count();
    src.taken();
    assert_eq!(s.widest_message(), short);
    assert_eq!(src.taken(), 0, "widest_message reads nothing");
    let long = "x".repeat(300);
    src.bytes.append(format!("2026-12-08 10:00:02.000 INFO api {long}\n2026-12-08 10:00:03.000 INFO api y\n").as_bytes());
    file.indexed.as_ref().unwrap().extend().unwrap();
    let t = s.appended(&[1]).expect("appended");
    // A longer line appended widens the view.
    assert_eq!(t.widest_message(), t.parsed(1, 1)[0].message().chars().count());
    assert!(t.widest_message() > s.widest_message());
    src.taken();
    assert!(t.widest_message() >= 300);
    assert_eq!(src.taken(), 0, "widest_message reads nothing");
}

/// How long a large file takes to open, and a screen of rows to read:
/// `LOG_PROBE_LINES=3000000 cargo test --lib space::tests::probe -- --ignored --nocapture`
#[test]
#[ignore]
fn probe_open_of_a_large_file() {
    use std::time::Instant;
    let lines: usize = std::env::var("LOG_PROBE_LINES").ok().and_then(|v| v.parse().ok()).unwrap_or(1_000_000);
    let d = Dir::new("probe");
    let p = d.0.join("big.log");
    {
        let mut w = std::io::BufWriter::new(std::fs::File::create(&p).unwrap());
        for i in 0..lines {
            let (s, ms) = (i / 1000, i % 1000);
            let level = match i % 97 {
                0 => "ERROR",
                1..=3 => "WARN",
                _ => "INFO",
            };
            writeln!(w, "2026-12-08 {:02}:{:02}:{:02}.{ms:03} {level} billing.gateway request id={i} took {}ms user=u{} path=/api/v1/orders/{}", s / 3600 % 24, s / 60 % 60, s % 60, i % 250, i % 5000, i * 7).unwrap();
            if i % 97 == 0 {
                writeln!(w, "  at com.example.Gateway.call(Gateway.java:{})", i % 400).unwrap();
            }
        }
    }
    let size = std::fs::metadata(&p).unwrap().len() >> 20;
    let t = Instant::now();
    let file = crate::formats::parsed_as(&p, None).unwrap();
    let indexed = t.elapsed();
    drop(file);
    let t = Instant::now();
    let s = Space::open("big".into(), std::slice::from_ref(&p), 600, 6).unwrap();
    let opened = t.elapsed();
    let t = Instant::now();
    let mut read = 0;
    for k in 0..200 {
        read += s.parsed(k * (s.len() / 200) / 64 * 64, 64).len();
    }
    let screens = t.elapsed();
    println!("{size} MB, {} rows: index {indexed:.2?}, open (index + count + widest) {opened:.2?}, {} errors, {} warns, widest {}", s.len(), s.stats.errors, s.stats.warns, s.widest_message());
    println!("a block of 64 rows read cold: {:.2?} ({read} rows)", screens / 200);
    // Go to a time near the end: from the index, then by reading (as before).
    let last = s.parsed(s.len() - 1, 1)[0].time().to_string();
    let target = clock_ms(&last).unwrap().saturating_sub(1000);
    let t = Instant::now();
    let fast = s.first_at_or_after(target);
    let by_index = t.elapsed();
    let t = Instant::now();
    let slow = s.first_at_or_after_by_reading(target);
    println!("go to {} near the end: from the index {by_index:.2?}, by reading {:.2?} (row {:?})", crate::space::reading::fmt_clock(target), t.elapsed(), fast.as_ref().map(|f| f.0));
    assert_eq!(fast, slow);
    let t = Instant::now();
    let slow = counted_by_reading(&s);
    println!("the count by reading every row (as before): {:.2?} {slow:?}", t.elapsed());
}

#[test]
fn names_a_space_by_its_files() {
    let p = |s: &str| PathBuf::from(s);
    assert_eq!(space_name(&[p("/x/payments/app.log")]), "app.log");
    assert_eq!(space_name(&[p("/x/payments/app.log"), p("/x/payments/gw.log")]), "payments");
    assert_eq!(space_name(&[p("/x/a/app.log"), p("/x/b/gw.log")]), "app");
}

#[test]
fn numbers_a_name_that_is_taken() {
    let t = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(numbered("payments", &t(&["api"])), "payments");
    assert_eq!(numbered("payments", &t(&["payments"])), "payments 2");
    assert_eq!(numbered("app.log", &t(&["app.log", "app 2.log"])), "app 3.log");
    assert_eq!(numbered("db.log.1.gz", &t(&["db.log.1.gz"])), "db 2.log.1.gz");
    assert_eq!(numbered(".env", &t(&[".env"])), ".env 2");
    let p = |s: &str| PathBuf::from(s);
    assert_eq!(file_names(&[p("/a/app.log"), p("/b/app.log"), p("/b/gw.log")], &t(&["gw.log"])), t(&["app.log", "app 2.log", "gw 2.log"]));
}

#[test]
fn new_lines_are_added_at_the_end_without_a_rebuild() {
    use crate::index::BytesSource;
    use crate::index::file::IndexedFile;
    let grow = |text: &str| {
        let src = Arc::new(BytesSource::new(text.as_bytes().to_vec()));
        let file = IndexedFile::index_now(src.clone(), Default::default()).unwrap();
        (src, ParsedFile::from_indexed(file))
    };
    let (a_src, a) = grow("2026-12-08 10:00:01.000 INFO api one\n");
    let (b_src, b) = grow("2026-12-08 10:00:02.000 WARN gw two\n");
    let files = vec![SpaceFile::read("app.log".into(), "prod-2:/a".into(), a.clone()), SpaceFile::read("gw.log".into(), "prod-2:/b".into(), b.clone())];
    let s = Space::of_read("prod-2".into(), files, Reading::default(), 4, 2);
    assert_eq!(s.len(), 2);
    a_src.append(b"2026-12-08 10:00:04.000 ERROR api four\n");
    b_src.append(b"2026-12-08 10:00:03.000 INFO gw three\n");
    a.indexed.as_ref().unwrap().extend().unwrap();
    b.indexed.as_ref().unwrap().extend().unwrap();
    let t = s.appended(&[1, 1]).expect("appended");
    let msgs: Vec<_> = t.parsed(0, 9).iter().map(|r| r.message().to_string()).collect();
    assert_eq!(msgs, vec!["api one", "gw two", "gw three", "api four"]);
    assert_eq!((t.stats.errors, t.stats.warns), (1, 1));
    assert_eq!(t.row_of(0, 1), Some(3));
    // A line older than the last row is merged in where a build from scratch puts it: a file's
    // lines keep their order, so it goes after "gw three", above the later "api four".
    b_src.append(b"2026-12-08 10:00:00.000 INFO gw early\n");
    b.indexed.as_ref().unwrap().extend().unwrap();
    let u = t.appended(&[2, 2]).expect("merged");
    assert_eq!(messages(&u), vec!["api one", "gw two", "gw three", "gw early", "api four"]);
    assert_ne!(u.lineage(), t.lineage(), "a row moved");
    assert_eq!(u.rows_shared_with(t.lineage()), Some(3));
    assert_eq!(u.rows_shared_with(s.lineage()), Some(3));
}

#[test]
fn a_file_not_there_is_kept_empty_and_missing() {
    let d = Dir::new("missing");
    let a = d.file("api.log", "2026-12-08 10:00:01.000 INFO api one\n2026-12-08 10:00:05.000 ERROR api three\n");
    let gone = d.0.join("worker.log");
    let s = Space::open_named("pay".into(), &[a, gone.clone()], &["api.log".into(), "worker.log".into()], None, 4, 2).unwrap();
    assert_eq!(s.files.iter().map(|f| (f.name.as_str(), f.missing)).collect::<Vec<_>>(), vec![("api.log", false), ("worker.log", true)]);
    assert_eq!(s.files[1].path, gone);
    assert_eq!(s.len(), 2);
    assert!(s.alone(1).unwrap().is_empty());
    assert!(s.alone(1).unwrap().files[0].missing);
}

fn lib() -> Vec<LogFormat> {
    let f = |id: &str, name: &str, template: &str, glob: &str| LogFormat { id: id.into(), name: name.into(), template: template.into(), globs: vec![glob.into()], reader: None, mapping_gone: false };
    vec![
        f("api", "api", "%{TIMESTAMP:timestamp} %{LEVEL:level} %{INT:pid} %{NOTSPACE:module} %{GREEDY:message}", "api*.log"),
        f("worker", "worker", "%{TIMESTAMP:timestamp} [%{DATA:thread}] %{LEVEL:level} %{GREEDY:message}", "worker*.log"),
    ]
}

#[test]
fn a_log_space_of_several_files_reads_them_with_its_own_format() {
    let d = Dir::new("fmt");
    let api = d.file("api.log", "2026-12-08 10:00:01.000 INFO 42 checkout api one\n2026-12-08 10:00:05.000 ERROR 42 checkout api three\n");
    let worker = d.file("worker.log", "2026-12-08 10:00:03.000 [pool-1] WARN worker two\n");
    let lib = lib();
    let names = |s: &Space| s.reading.format.as_ref().map(|f| f.name.clone());
    // One file: its own format.
    let one = Space::open_in(&lib, "w".into(), std::slice::from_ref(&worker), &[], None, 4, 2).unwrap();
    assert_eq!(names(&one), Some("worker".into()));
    assert_eq!(one.reading.fields, vec!["timestamp", "thread", "level", "message"]);
    assert_eq!(one.reading.kept, None);
    // Made from two files: the first file's format reads both, and is kept.
    let both = Space::open_in(&lib, "pay".into(), &[api.clone(), worker.clone()], &[], None, 4, 2).unwrap();
    assert_eq!(names(&both), Some("api".into()));
    assert_eq!(both.reading.kept, Some(FormatChoice::Format("api".into())));
    assert_eq!(both.reading.fields, vec!["timestamp", "level", "pid", "module", "message"]);
    // The worker's line, not matched by "api": still one row, its text in MESSAGE (rule 39).
    let rows = both.parsed(0, 9);
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().any(|r| &*r.source == "worker.log" && r.message().contains("worker two")), "{rows:?}");
    let api_row = rows.iter().find(|r| &*r.source == "api.log").unwrap();
    assert_eq!((api_row.tag(), Some(api_row.field("pid").0)), ("checkout", Some("42")));
    // Its own format, kept: "worker" reads both; a file Shown Alone reads with its own format (ADR-0029), not the Log Space's.
    let other = Space::open_in(&lib, "pay".into(), &[api.clone(), worker.clone()], &[], Some(FormatChoice::Format("worker".into())), 4, 2).unwrap();
    assert_eq!(names(&other), Some("worker".into()));
    assert_eq!(names(&other.alone(0).unwrap()), Some("api".into()));
    // One file left: its own format reads it, the Log Space's is kept.
    let left = Space::open_in(&lib, "pay".into(), std::slice::from_ref(&worker), &[], Some(FormatChoice::Format("api".into())), 4, 2).unwrap();
    assert_eq!(names(&left), Some("worker".into()));
    assert_eq!(left.reading.kept, Some(FormatChoice::Format("api".into())));
    // Auto-detect for the Log Space: every file by Auto-detect.
    let auto = Space::open_in(&lib, "pay".into(), &[api, worker], &[], Some(FormatChoice::AutoDetect), 4, 2).unwrap();
    assert_eq!((names(&auto), auto.reading.fields.len()), (None, 4));
    // The width kept is that of the MESSAGE as the space's format reads it.
    for s in [&one, &both, &other, &left, &auto] {
        let read = s.parsed(0, s.len()).iter().map(|r| text_cells(r.message())).max().unwrap_or(0);
        assert_eq!(s.widest_message(), read, "{:?}", names(s));
    }
}

#[test]
fn a_file_without_timestamps_in_the_format_sorts_last_and_is_marked() {
    let d = Dir::new("nots");
    let api = d.file("api.log", "2026-12-08 10:00:01.000 INFO 42 checkout api one\n2026-12-08 10:00:05.000 ERROR 42 checkout api three\n");
    let jobs = d.file("worker.log", "job 1 started\njob 1 done\njob 2 started\n");
    let s = Space::open_in(&lib(), "pay".into(), &[jobs, api], &["worker.log".into(), "api.log".into()], Some(FormatChoice::Format("api".into())), 4, 2).unwrap();
    let rows: Vec<_> = s.parsed(0, 9).iter().map(|r| (r.source.to_string(), r.message().to_string(), r.level().to_string(), r.tag().to_string())).collect();
    assert_eq!(rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), vec!["api.log", "api.log", "worker.log", "worker.log", "worker.log"], "{rows:?}");
    assert_eq!((rows[2].1.as_str(), rows[2].2.as_str(), rows[2].3.as_str()), ("job 1 started", "", ""));
    let marked: Vec<_> = s.files.iter().map(|f| (f.name.as_str(), f.mismatch)).collect();
    assert_eq!(marked, vec![("worker.log", true), ("api.log", false)]);
}

#[test]
fn shows_one_file_alone() {
    let d = Dir::new("alone");
    let a = d.file("app.log", "2026-12-08 10:00:01.000 INFO api one\n2026-12-08 10:00:05.000 ERROR api three\n");
    let b = d.file("gateway.log", "2026-12-08 10:00:03.000 WARN gw two\n");
    let s = Space::open_named("pay".into(), &[a, b], &["mine.log".into()], None, 4, 2).unwrap();
    assert_eq!(s.files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), vec!["mine.log", "gateway.log"]);
    let gw = s.alone(1).unwrap();
    assert!(!gw.is_merged());
    assert_eq!((gw.len(), gw.name.as_str(), gw.stats.warns, gw.stats.errors), (1, "gateway.log", 1, 0));
    assert!(Arc::ptr_eq(&gw, &s.alone(1).unwrap()), "made once");
    assert_eq!(s.alone(0).unwrap().parsed(0, 5).iter().map(|r| r.message()).collect::<Vec<_>>(), vec!["api one", "api three"]);
}

/// A Live Log Space of `files` files of `lines` lines each, read from
/// bytes that grow, and the bytes.
fn live(files: usize, lines: usize) -> (Space, Vec<(Arc<crate::index::BytesSource>, ParsedFile)>) {
    use crate::index::BytesSource;
    use crate::index::file::IndexedFile;
    let mut held = Vec::new();
    let mut read = Vec::new();
    for f in 0..files {
        let text: String = (0..lines).map(|i| format!("2026-12-08 10:{:02}:{:02}.{f:03} {} api {f} row {i}\n", i / 60 % 60, i % 60, if i % 7 == 0 { "ERROR" } else if i % 5 == 0 { "WARN" } else { "INFO" })).collect();
        let src = Arc::new(BytesSource::new(text.into_bytes()));
        let parsed = ParsedFile::from_indexed(IndexedFile::index_now(src.clone(), Default::default()).unwrap());
        read.push(SpaceFile::read(format!("f{f}.log"), format!("h:/f{f}").into(), parsed.clone()));
        held.push((src, parsed));
    }
    (Space::of_read("live".into(), read, Reading::default(), 72, 6), held)
}

#[test]
fn a_live_batch_shares_the_rows_before_it() {
    let (s, held) = live(2, 6000);
    let had: Vec<usize> = held.iter().map(|(_, p)| p.len()).collect();
    // A File View made before the batch.
    let alone = s.alone(1).unwrap();
    held[0].0.append(b"2026-12-08 11:00:00.000 ERROR api 0 new\n2026-12-08 11:00:01.000 WARN api 0 newer\n");
    held[0].1.indexed.as_ref().unwrap().extend().unwrap();
    let t = s.appended(&had).expect("appended");
    assert_eq!(t.len(), s.len() + 2);
    assert_eq!(t.lineage(), s.lineage(), "the same rows at the same places");
    // The merged rows and the levels are the build's before, not copies.
    let (ViewRows::Merged(a), ViewRows::Merged(b)) = (&s.view.rows, &t.view.rows) else { panic!("merged rows") };
    assert!(b.shares_with(a));
    assert!(t.levels.levels.shares_with(&s.levels.levels));
    // Counted as a build from scratch counts.
    let files: Vec<SpaceFile> = s.files.iter().map(SpaceFile::again).collect();
    let fresh = Space::of_read("live".into(), files, Reading::default(), 72, 6);
    assert_eq!(t.stats, fresh.stats);
    assert_ne!(fresh.lineage(), t.lineage());
    // The File View of the file that took no line is the same; the other's is made when asked.
    assert!(Arc::ptr_eq(&t.alone(1).unwrap(), &alone));
    assert_eq!(t.alone(0).unwrap().len(), 6002);
    // Shown alone, then a batch: its new rows are added to it too.
    let one = t.alone(0).unwrap();
    let had: Vec<usize> = held.iter().map(|(_, p)| p.len()).collect();
    held[0].0.append(b"2026-12-08 11:00:02.000 INFO api 0 newest\n");
    held[0].1.indexed.as_ref().unwrap().extend().unwrap();
    let u = t.appended(&had).expect("appended");
    let grown = u.alone(0).unwrap();
    assert_eq!((grown.len(), grown.lineage()), (6003, one.lineage()));
    assert_eq!(grown.parsed(6002, 1)[0].message(), "api 0 newest");
}

#[test]
fn the_ruler_counts_its_stretches_as_every_row_counted() {
    for n in [0, 1, 5, 63, 64, 65, 71, 72, 73, 1000, 4096 + 17] {
        let level = |r: usize| [0u8, 1, 2, 0, 0, 2, 1][r * 31 % 7];
        let mut levels = Levels::default();
        for r in 0..n {
            levels.push(level(r));
        }
        for buckets in [1, 4, 72] {
            let mut want = vec![crate::space::reading::Bucket::default(); buckets];
            for r in 0..n {
                let b = &mut want[r * buckets / n];
                match level(r) {
                    2 => b.errors += 1,
                    1 => b.warns += 1,
                    _ => b.others += 1,
                }
            }
            let got = levels.buckets(buckets);
            let same = got.iter().zip(&want).all(|(a, b)| (a.errors, a.warns, a.others) == (b.errors, b.warns, b.others));
            assert!(same, "{n} rows, {buckets} stretches");
        }
        // Cut and counted again.
        let mut cut = levels.clone();
        cut.truncate(n / 2);
        let mut again = Levels::default();
        for r in 0..n / 2 {
            again.push(level(r));
        }
        assert_eq!(cut.len(), n / 2);
        assert_eq!((cut.total, cut.before(n / 3)), (again.total, again.before(n / 3)));
    }
}

/// How long a Live batch takes to add to a large Live Log Space:
/// `cargo test --lib space::tests::probe_a_live_batch -- --ignored --nocapture`
#[test]
#[ignore]
fn probe_a_live_batch() {
    use std::time::Instant;
    let (mut s, held) = live(2, 250_000);
    let t = Instant::now();
    let batches = 20;
    for b in 0..batches {
        let had: Vec<usize> = held.iter().map(|(_, p)| p.len()).collect();
        let text: String = (0..50).map(|i| format!("2026-12-08 11:{:02}:{:02}.000 INFO api 0 batch {b} line {i}\n", b, i)).collect();
        held[0].0.append(text.as_bytes());
        held[0].1.indexed.as_ref().unwrap().extend().unwrap();
        s = s.appended(&had).expect("appended");
    }
    println!("{} rows: a batch of 50 lines added in {:.2?}", s.len(), t.elapsed() / batches);
}

/// A file read from bytes that grow, and the bytes.
fn growing(text: &str) -> (Arc<crate::index::BytesSource>, ParsedFile) {
    let src = Arc::new(crate::index::BytesSource::new(text.as_bytes().to_vec()));
    let file = ParsedFile::from_indexed(crate::index::file::IndexedFile::index_now(src.clone(), Default::default()).unwrap());
    (src, file)
}

/// Adds `text` to a file made by `growing`, and takes it up.
fn grow(src: &crate::index::BytesSource, file: &ParsedFile, text: &str) {
    src.append(text.as_bytes());
    file.indexed.as_ref().unwrap().extend().unwrap();
}

/// A Live Log Space in Received from the files' first tick.
fn received_of(files: Vec<SpaceFile>) -> Space {
    let first = Space::sort_tick(&files, &vec![0; files.len()]);
    let rows = ViewRows::Merged(first.iter().map(|&(f, l)| crate::index::view_rows::pack(f, l)).collect::<Vec<_>>().into());
    let n = files.len();
    Space::of_arrival_with("r".into(), files, rows, Reading::default(), vec![None; n], 4, 2)
}

fn messages(s: &Space) -> Vec<String> {
    s.parsed(0, s.len()).iter().map(|r| r.message().to_string()).collect()
}

#[test]
fn received_adds_a_lagging_device_at_the_end_with_no_clock_offset() {
    let (_, a) = growing("2026-12-08 10:00:02.000 INFO api a one\n");
    let (b_src, b) = growing("2026-12-08 10:00:00.500 WARN gw b one\n");
    let files = |offset_ms: i64| vec![SpaceFile::read("a.log".into(), "h:/a".into(), a.clone()), SpaceFile::read("b.log".into(), "h:/b".into(), b.clone()).with_clock_offset_ms(offset_ms)];
    // b has a Clock Offset of a minute: Received does not use it.
    let s = received_of(files(60_000));
    assert_eq!((s.row_order(), messages(&s)), (RowOrder::Received, vec!["gw b one".to_string(), "api a one".to_string()]));
    assert!(s.in_time_order());
    let time = Space::of_read("t".into(), files(0), Reading::default(), 4, 2);
    // b's next line is older than the last row (a one).
    grow(&b_src, &b, "2026-12-08 10:00:01.500 INFO gw b two\n");
    let merged = time.appended(&[1, 1]).expect("by time it goes above the last row: merged in");
    assert_eq!(messages(&merged), vec!["gw b one", "gw b two", "api a one"]);
    assert_eq!(merged.rows_shared_with(time.lineage()), Some(1));
    let t = s.appended_in(&[1, 1], RowOrder::Received).expect("Received adds it at the end");
    assert_eq!(messages(&t), vec!["gw b one", "api a one", "gw b two"]);
    assert_eq!((t.lineage(), t.row_order(), t.at(2)), (s.lineage(), RowOrder::Received, Some((1, 1))));
    assert!(s.appended_in(&[1, 1], RowOrder::Time).is_none(), "another order is another build");
    // Times as in the file: row 1 (10:00:02) is half a second after row 2 (10:00:01.5).
    assert_eq!(t.own_time(1).unwrap() - t.own_time(2).unwrap(), 500_000);
    assert_eq!(t.offset_us(1), 0);
    // A Late Line, how late; the others are not.
    assert_eq!((t.late(0), t.late(1), t.late(2)), (None, None, Some(0.5)));
    assert!(!t.in_time_order());
    // The earliest and the latest time, not those of the first and last row.
    assert_eq!((t.stats.first_ms, t.stats.last_ms), (clock_ms("10:00:00.500"), clock_ms("10:00:02")));
    assert!(t.has_time(GoTo::At(clock_ms("10:00:02").unwrap())).is_some());
    // Counted as a build from scratch counts.
    let fresh = received_of(files(60_000));
    assert_eq!((t.stats.first_ms, t.stats.last_ms), (fresh.stats.first_ms, fresh.stats.last_ms));
}

#[test]
fn go_to_time_reads_the_rows_in_order_over_a_late_line() {
    // a: ten lines 10:00:00..09, then one at 10:05:01. b: 10:00:00, and a Late Line at 10:04:59 after it.
    let mut a = (0..10).map(|i| format!("2026-12-08 10:00:{i:02}.000 INFO api a {i}\n")).collect::<String>();
    a.push_str("2026-12-08 10:05:01.000 INFO api a ten\n");
    let (_, a) = growing(&a);
    let (b_src, b) = growing("2026-12-08 10:00:00.000 INFO gw b zero\n");
    let files = || vec![SpaceFile::read("a.log".into(), "h:/a".into(), a.clone()), SpaceFile::read("b.log".into(), "h:/b".into(), b.clone())];
    let s = received_of(files());
    assert_eq!(s.len(), 12);
    let ten = s.row_of(0, 10).unwrap();
    assert_eq!(ten, 11);
    grow(&b_src, &b, "2026-12-08 10:04:59.000 INFO gw b late\n");
    let t = s.appended_in(&[11, 1], RowOrder::Received).expect("appended");
    assert_eq!((t.len(), t.late(12)), (13, Some(2.0)));
    assert!(!t.in_time_order());
    // Not row 12, the Late Line: the first row from the top at or after the time.
    for at in ["10:05:00", "10:04:59", "10:01:00"] {
        assert_eq!(t.first_at_or_after(clock_ms(at).unwrap()).map(|(n, _)| n), Some(ten), "{at}");
    }
    assert_eq!(t.first_at_or_after(clock_ms("10:05:02").unwrap()), None);
    // The span is the real one.
    assert_eq!((t.stats.first_ms, t.stats.last_ms), (clock_ms("10:00:00"), clock_ms("10:05:01")));
}

#[test]
fn the_span_is_the_earliest_and_the_latest_time_not_the_first_and_last_row() {
    // Received: the first row is 10:00:05, a Late Line in the middle has 10:00:01, the last row has 10:00:04.
    let a = "2026-12-08 10:00:05.000 INFO api a one\n2026-12-08 10:00:04.000 INFO api a two\n";
    let b = "2026-12-08 10:00:01.000 INFO gw b one\n";
    let files = vec![SpaceFile::read("a.log".into(), "h:/a".into(), ParsedFile::from_text(a)), SpaceFile::read("b.log".into(), "h:/b".into(), ParsedFile::from_text(b))];
    let rows = ViewRows::Merged(vec![crate::index::view_rows::pack(0, 0), crate::index::view_rows::pack(1, 0), crate::index::view_rows::pack(0, 1)].into());
    let s = Space::of_arrival_with("r".into(), files, rows, Reading::default(), vec![None, None], 4, 2);
    assert_eq!((s.stats.first_ms, s.stats.last_ms), (clock_ms("10:00:01"), clock_ms("10:00:05")));
    assert_eq!((s.late(1), s.late(2)), (Some(4.0), Some(1.0)));
    // Go to time over a minimum that is a Late Line: the first row at or after it from the top.
    assert_eq!(s.first_at_or_after(clock_ms("10:00:01").unwrap()).map(|(n, _)| n), Some(0));
}

#[test]
fn a_tick_is_sorted_by_the_lines_own_time_then_file_then_line() {
    // a: 10:00:03 with a Continuation Line, then 10:00:01. b: 10:00:02.900, then 10:00:03.
    let (a_src, a) = growing("2026-12-08 10:00:03.000 INFO a one\n  at a.Frame\n2026-12-08 10:00:01.000 INFO a two\n");
    let (b_src, b) = growing("2026-12-08 10:00:02.900 WARN b one\n2026-12-08 10:00:03.000 INFO b two\n");
    let files = vec![SpaceFile::read("a.log".into(), "h:/a".into(), a.clone()), SpaceFile::read("b.log".into(), "h:/b".into(), b.clone())];
    // The Continuation Line goes right after its parent; the same time: file order.
    assert_eq!(Space::sort_tick(&files, &[0, 0]), vec![(0, 2), (1, 0), (0, 0), (0, 1), (1, 1)]);
    // Only what came after `had`.
    assert_eq!(Space::sort_tick(&files, &[3, 1]), vec![(1, 1)]);
    assert_eq!(Space::sort_tick(&files, &[3, 2]), Vec::new());
    // A Continuation Line whose parent came in an earlier tick stays in line order, after its file's last line of the tick.
    grow(&a_src, &a, "  at b.Frame\n2026-12-08 10:00:04.000 INFO a three\n");
    grow(&b_src, &b, "2026-12-08 10:00:03.500 INFO b three\n");
    assert_eq!(Space::sort_tick(&files, &[3, 2]), vec![(1, 2), (0, 4), (0, 3)]);
}

#[test]
fn file_order_puts_a_file_after_a_file_and_marks_what_goes_back() {
    let d = Dir::new("file_order");
    let a = d.file("a.log", "2026-12-08 10:04:00.000 INFO api a1\n2026-12-08 10:05:00.000 INFO api a2\n");
    let b = d.file("b.log", "2026-12-08 10:00:00.000 INFO gw b1\n2026-12-08 10:04:30.000 INFO gw b2\n2026-12-08 10:06:00.000 INFO gw b3\n");
    let open = |order| Space::open_in_with_ordered(&[], "x".into(), &[a.clone(), b.clone()], &[], None, &BTreeMap::new(), 4, 2, order, RotationNumbering::default()).unwrap();
    let s = open(RowOrder::File);
    assert_eq!((s.row_order(), messages(&s)), (RowOrder::File, ["api a1", "api a2", "gw b1", "gw b2", "gw b3"].map(String::from).to_vec()));
    // b starts before a ends: its first two lines are Late Lines.
    assert_eq!((0..5).map(|n| s.late(n)).collect::<Vec<_>>(), vec![None, None, Some(300.0), Some(30.0), None]);
    assert!(!s.in_time_order());
    assert_eq!((s.stats.first_ms, s.stats.last_ms), (clock_ms("10:00:00"), clock_ms("10:06:00")));
    assert_eq!(s.first_at_or_after(clock_ms("10:04:15").unwrap()).map(|(n, _)| n), Some(1));
    // A static row has a key: its file's place and its line.
    assert_eq!((s.row_key(0), s.row_key(2), s.row_key(4)), (Some((0, 0)), Some((1, 0)), Some((1, 2))));
    // By time: no Late Line, and the rows go by halves.
    let t = open(RowOrder::Time);
    assert_eq!(((0..5).map(|n| t.late(n)).collect::<Vec<_>>(), t.in_time_order()), (vec![None; 5], true));
    assert_eq!(t.row_order(), RowOrder::Time);
}

#[test]
fn the_files_listed_in_another_order_are_followed_by_file_order_and_keep_their_places() {
    let d = Dir::new("listed_order");
    let a = d.file("a.log", "2026-12-08 10:04:00.000 INFO api a1\n2026-12-08 10:05:00.000 INFO api a2\n");
    let b = d.file("b.log", "2026-12-08 10:00:00.000 INFO gw b1\n2026-12-08 10:04:30.000 INFO gw b2\n");
    let open = |order, listed: &[usize]| Space::open_in_with_progress_ordered(&[], "x".into(), &[a.clone(), b.clone()], &[], None, &BTreeMap::new(), 4, 2, None, order, RotationNumbering::default(), listed, &Arc::default(), &Arc::default()).unwrap();
    // b listed first: its rows come first, and each row still names its file by its place (a is 0, b is 1).
    let s = open(RowOrder::File, &[1, 0]);
    assert_eq!(messages(&s), ["gw b1", "gw b2", "api a1", "api a2"].map(String::from).to_vec());
    assert_eq!((s.row_key(0), s.row_key(2)), (Some((1, 0)), Some((0, 0))));
    // As added: a first.
    assert_eq!(messages(&open(RowOrder::File, &[])), ["api a1", "api a2", "gw b1", "gw b2"].map(String::from).to_vec());
    // A listing that is not each place once is ignored.
    assert_eq!(messages(&open(RowOrder::File, &[1, 1])), ["api a1", "api a2", "gw b1", "gw b2"].map(String::from).to_vec());
    // By time the listing only breaks ties, so these rows do not move.
    assert_eq!(messages(&open(RowOrder::Time, &[1, 0])), ["gw b1", "api a1", "gw b2", "api a2"].map(String::from).to_vec());
}

#[test]
fn an_open_that_was_stopped_is_no_log_space() {
    let d = Dir::new("stopped");
    let a = d.file("a.log", "2026-12-08 10:04:00.000 INFO api a1\n");
    let gone = d.0.join("gone.log");
    let open = |paths: &[PathBuf], stop: bool| {
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(stop));
        Space::open_in_with_progress_ordered(&[], "x".into(), paths, &[], None, &BTreeMap::new(), 4, 2, None, RowOrder::Auto, RotationNumbering::default(), &[], &Arc::default(), &cancel).map(|s| s.len())
    };
    let paths = [a, gone];
    // A file that is not there is kept as missing; one not read since nobody wants it is not.
    assert_eq!(open(&paths, false).unwrap(), 1);
    assert_eq!(open(&paths, true).unwrap_err().kind(), std::io::ErrorKind::Interrupted);
    assert_eq!(open(&paths[1..], true).unwrap_err().kind(), std::io::ErrorKind::Interrupted);
}

/// Small random numbers, the same each run.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

/// `n` lines of a file whose clock is at `clock` (ms after 10:00): times in steps of 100 ms (so
/// files share them), some going back, some lines with stack traces under them. A line with no
/// time first continues the file's last timed line, also one of an earlier batch.
fn some_lines(rng: &mut Rng, file: usize, clock: &mut u64, n: u64) -> String {
    let mut text = String::new();
    if n > 0 && rng.below(5) == 0 {
        text.push_str("    at Late.boom(Late.java:1)\n");
    }
    for _ in 0..n {
        *clock += rng.below(3) * 100;
        let at = clock.saturating_sub(if rng.below(8) == 0 { 400 } else { 0 });
        let level = ["INFO", "ERROR", "WARN", "DEBUG"][rng.below(4) as usize];
        let what = if rng.below(3) == 0 { "boom" } else { "fine" };
        text.push_str(&format!("2026-12-08 10:{:02}:{:02}.{:03} {level} api f{file} {what} {}\n", at / 60_000 % 60, at / 1000 % 60, at % 1000, rng.below(9)));
        if rng.below(6) == 0 {
            text.push_str("    at Frame.one(F.java:1)\n    at Frame.boom(F.java:2)\n");
        }
    }
    text
}

/// What a view reads of `s` by row.
#[allow(clippy::type_complexity)]
fn by_row(s: &Space) -> Vec<(Option<(usize, usize)>, u8, Option<(Option<i64>, bool)>, Option<f64>)> {
    let ts: Vec<Option<f64>> = s.with_rows(|_, idx| (0..s.len()).map(|r| idx.effective_timestamp(r)).collect());
    (0..s.len()).map(|r| (s.at(r), s.level_at(r), s.row_time(r), ts[r])).collect()
}

#[test]
fn late_batches_of_several_files_equal_a_build_from_scratch() {
    use crate::filter::{FilterPass, FilterState};
    use std::sync::atomic::AtomicBool;
    for seed in 1..=6u64 {
        let mut rng = Rng(seed * 0x9E37_79B9 + 1);
        // Files 0 to 2 write at once, file 1 some 300 ms late and file 2 with a Clock Offset;
        // file 3 has no time at all.
        let mut clocks = [1_000u64, 700, 1_000];
        let mut held = Vec::new();
        for f in 0..3 {
            let first = format!("2026-12-08 10:00:0{}.000 INFO api f{f} fine start\n", if f == 1 { 0 } else { 1 });
            held.push(growing(&first));
        }
        held.push(growing("plain words\n"));
        let files: Vec<SpaceFile> = held
            .iter()
            .enumerate()
            .map(|(f, (_, p))| SpaceFile::read(format!("f{f}.log"), format!("h:/f{f}").into(), p.clone()).with_clock_offset_ms(if f == 2 { -200 } else { 0 }))
            .collect();
        let mut s = Space::of_read("live".into(), files, Reading::default(), 16, 4);

        let go = AtomicBool::new(false);
        let mut filter = FilterState::default();
        filter.add_custom("message", "boom");
        let found = |l: &str| l.contains("boom");
        let mut passing = FilterPass::from(s.with_rows(|rows, idx| filter.evaluate_since(idx, rows, 0, &go)).unwrap());
        let mut matches = s.scan_rows(0..s.len(), &go, &|_, _| {}, &found).unwrap();
        let mut merged = 0;
        for batch in 0..60 {
            let had: Vec<usize> = held.iter().map(|(_, p)| p.len()).collect();
            for f in 0..3 {
                let n = rng.below(5);
                let text = some_lines(&mut rng, f, &mut clocks[f], n);
                if !text.is_empty() {
                    grow(&held[f].0, &held[f].1, &text);
                }
            }
            if rng.below(7) == 0 {
                grow(&held[3].0, &held[3].1, "more plain words boom\n");
            }
            if held.iter().map(|(_, p)| p.len()).eq(had.iter().copied()) {
                continue;
            }
            let next = s.appended(&had).expect("few rows to merge");
            let files: Vec<SpaceFile> = s.files.iter().map(SpaceFile::again).collect();
            let fresh = Space::of_read("live".into(), files, Reading::default(), 16, 4);
            let at = format!("seed {seed} batch {batch}");
            assert_eq!(by_row(&next), by_row(&fresh), "{at}");
            assert_eq!(next.stats, fresh.stats, "{at}");
            assert_eq!(next.level_prefix(next.len()), fresh.level_prefix(fresh.len()), "{at}");
            assert!(next.peaks.rows == fresh.peaks.rows && next.peaks.files == fresh.peaks.files, "{at}");
            assert_eq!(column_counts(&next), column_counts(&fresh), "{at}");
            assert_eq!(next.widest_message(), fresh.widest_message(), "{at}");

            // What is shared with the build before is the same, row by row.
            let same = next.rows_shared_with(s.lineage()).expect("merged from it").min(s.len());
            assert_eq!(by_row(&next)[..same].iter().map(|r| r.0).collect::<Vec<_>>(), by_row(&s)[..same].iter().map(|r| r.0).collect::<Vec<_>>(), "{at}");
            if next.lineage() != s.lineage() {
                merged += 1;
            }

            // The Filter and a Search go on from the rows that stand.
            let tail = next.with_rows(|rows, idx| filter.evaluate_since(idx, rows, same, &go)).unwrap();
            passing = passing.grown(same, &tail).expect("a set is kept");
            let full = next.with_rows(|rows, idx| filter.evaluate_since(idx, rows, 0, &go)).unwrap();
            assert_eq!(passing, FilterPass::from(full), "{at}");
            matches.truncate_from_row(same);
            matches.union_with(&next.scan_rows(same..next.len(), &go, &|_, _| {}, &found).unwrap());
            assert_eq!(matches.to_vec(), next.scan_rows(0..next.len(), &go, &|_, _| {}, &found).unwrap().to_vec(), "{at}");
            s = next;
        }
        assert!(merged > 5, "seed {seed}: the batches were late only {merged} times");
    }
}

#[test]
fn a_merge_of_most_rows_or_of_lines_that_just_got_a_time_is_built_again() {
    let line = |s: usize, m: usize| format!("2026-12-08 10:{m:02}:{:02}.000 INFO api row {s}\n", s % 60);
    let many: String = (0..4_000).map(|i| line(i, 1 + i / 100)).collect();
    let (_, a) = growing(&many);
    let (b_src, b) = growing("2026-12-08 10:00:00.000 INFO api b\n");
    let (c_src, c) = growing("no time yet\n");
    let files = vec![SpaceFile::read("a".into(), "h:/a".into(), a), SpaceFile::read("b".into(), "h:/b".into(), b.clone()), SpaceFile::read("c".into(), "h:/c".into(), c.clone())];
    let s = Space::of_read("live".into(), files, Reading::default(), 4, 2);
    // Older than all 4,000 rows of a.
    grow(&b_src, &b, "2026-12-08 10:00:01.000 INFO api b old\n");
    assert!(s.appended(&[4_000, 1, 1]).is_none(), "more than a quarter of the rows");
    let (_, b) = growing("2026-12-08 10:59:00.000 INFO api b\n");
    let files = vec![SpaceFile::read("b".into(), "h:/b".into(), b), SpaceFile::read("c".into(), "h:/c".into(), c.clone())];
    let s = Space::of_read("live".into(), files, Reading::default(), 4, 2);
    grow(&c_src, &c, "2026-12-08 10:00:00.000 INFO api c timed\n");
    assert!(s.appended(&[1, 1]).is_none(), "the line before took its time: it moves");
}

#[test]
fn the_fields_of_a_merged_log_space_are_those_its_lines_hold() {
    let d = Dir::new("fields");
    let auto = || Some(FormatChoice::AutoDetect);
    // Lines as Docker keeps them: `stream` is a key of the line.
    let new = d.file("svc.log", "{\"log\":\"two\",\"stream\":\"stderr\",\"user\":\"ann\",\"time\":\"2026-12-08T10:00:03Z\"}\n");
    let old = d.file("svc.log.1", "{\"log\":\"one\",\"stream\":\"stdout\",\"user\":\"bob\",\"time\":\"2026-12-08T10:00:01Z\"}\n");
    let s = Space::open_in(&[], "svc".into(), &[new, old], &[], auto(), 4, 2).unwrap();
    assert!(s.is_merged());
    let has = |fields: &[String], name: &str| fields.iter().any(|f| f == name);
    let fields = s.field_names();
    assert!(has(&fields, "stream") && has(&fields, "user"), "{fields:?}");
    // What is offered has its values in the rows.
    let cells: Vec<Vec<String>> = s.out_rows(&[0, 1], &["stream".into(), "user".into()], false).into_iter().map(|r| r.cells).collect();
    assert_eq!(cells, [["stdout", "bob"], ["stderr", "ann"]]);
    // The Log Name is a column of Filter, but no field: the line does not hold it.
    assert!(s.with_rows(|_, index| index.columns_in_use().any(|c| c.key == "log_name")));
    assert!(!has(&fields, "log_name"), "{fields:?}");
    // Nor is there a `stream` where no line has one.
    let a = d.file("a.log", "2026-12-08 10:00:00.000 INFO [A] one\n");
    let b = d.file("b.log", "2026-12-08 10:00:01.000 INFO [B] two\n");
    let fields = Space::open_in(&[], "plain".into(), &[a, b], &[], auto(), 4, 2).unwrap().field_names();
    assert!(!has(&fields, "stream") && !has(&fields, "log_name"), "{fields:?}");
}
