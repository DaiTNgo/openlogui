//! Lines that are several rows (`index::records`): each record of an OTLP line is a row whose text is the record.

use super::cache;
use super::file::{Extended, IndexedFile};
use super::indexing::{IndexOptions, IndexedData, Outcome, index_all};
use super::{ByteSource, BytesSource, index_source, read_lines};
use crate::filter::ValueState;
use crate::index::line_test::LineTest;
use crate::model::{LogEntry, LogLevel};
use crate::scope::Scope;
use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

const BLOCKS: [Option<usize>; 4] = [None, Some(37), Some(211), Some(1500)];

/// A log record `s` seconds into the minute.
fn log(s: u32, level: &str, body: &str) -> String {
    format!(r#"{{"timeUnixNano":"17659000{s:02}000000000","severityText":"{level}","body":{{"stringValue":"{body}"}}}}"#)
}

fn scope_logs(scope: &str, records: &[String]) -> String {
    format!(r#"{{"scope":{{"name":"{scope}"}},"logRecords":[{}]}}"#, records.join(","))
}

fn resource(service: &str, scopes: &[String]) -> String {
    format!(r#"{{"resource":{{"attributes":[{{"key":"service.name","value":{{"stringValue":"{service}"}}}}]}},"scopeLogs":[{}]}}"#, scopes.join(" , "))
}

fn request(resources: &[String]) -> String {
    format!(r#"{{"resourceLogs":[{}]}}"#, resources.join(","))
}

fn logs(records: &[String]) -> String {
    request(&[resource("api", &[scope_logs("lib", records)])])
}

fn options(block_bytes: Option<usize>) -> IndexOptions {
    IndexOptions { block_bytes, ..IndexOptions::default() }
}

fn indexed(text: &str, options: IndexOptions) -> IndexedFile {
    IndexedFile::index_now(Arc::new(BytesSource::new(text.as_bytes().to_vec())), options).unwrap()
}

fn data(text: &str, options: &IndexOptions) -> IndexedData {
    let (data, outcome) = index_all(&BytesSource::new(text.as_bytes().to_vec()), options);
    assert_eq!(outcome, Outcome::Done);
    data
}

fn entries(f: &IndexedFile) -> Vec<Arc<LogEntry>> {
    (0..f.len()).map(|n| f.entry(n).unwrap()).collect()
}

/// The text of every row, the same whichever reader gives it; `want` is what they are.
fn assert_texts(text: &str, want: &[&str]) {
    for block in BLOCKS {
        let f = indexed(text, options(block));
        assert_eq!(entries(&f).iter().map(|e| e.raw_line.to_string()).collect::<Vec<_>>(), want, "entry, {block:?}");
        assert_eq!(f.parse_uncached(0..f.len()).iter().map(|e| e.raw_line.to_string()).collect::<Vec<_>>(), want);
        let mut raw = Vec::new();
        f.raw_lines(0..f.len(), &mut |n, t, _| raw.push((n, t.to_string())));
        assert_eq!(raw, want.iter().map(|t| t.to_string()).enumerate().collect::<Vec<_>>());
        let data = data(text, &options(block));
        assert_eq!(read_lines(&BytesSource::new(text.as_bytes().to_vec()), &data.file, 0..want.len()).unwrap(), want);
        let seen = std::sync::Mutex::new(Vec::new());
        let every = |t: &str| {
            seen.lock().unwrap().push(t.to_string());
            true
        };
        let all: Vec<usize> = (0..want.len()).collect();
        let cancel = AtomicBool::new(false);
        assert_eq!(f.scan_raw(0..want.len(), &cancel, &|_| {}, &LineTest::each(&every)).unwrap(), all);
        assert_eq!(f.scan_selected_raw(&all, &cancel, &|_| {}, &LineTest::each(&every)).unwrap(), all);
        let mut seen = seen.into_inner().unwrap();
        let mut twice: Vec<String> = want.iter().chain(want).map(|t| t.to_string()).collect();
        seen.sort();
        twice.sort();
        assert_eq!(seen, twice, "scans, {block:?}");
    }
}

/// Every byte of the file is some row's (or before the first), and the serial index is the parallel one.
fn assert_same_index(text: &str) {
    let serial = index_source(&BytesSource::new(text.as_bytes().to_vec()), None).unwrap();
    for block in BLOCKS {
        let got = data(text, &options(block)).file;
        assert_eq!((&got.lines, &got.records, &got.skips), (&serial.lines, &serial.records, &serial.skips), "{block:?}");
        assert_eq!(got.meta.as_slice(), serial.meta.as_slice(), "{block:?}");
        assert_eq!(got.lines.end(), text.len() as u64);
    }
}

#[test]
fn a_record_row_is_called_by_its_line_and_its_place_in_it() {
    assert_eq!(super::records::record_said(4, 2, 7), "Line 4, record 2 of 7");
}

#[test]
fn each_record_of_two_resources_and_two_scopes_is_a_row() {
    let r = [log(1, "INFO", "one"), log(2, "ERROR", "two"), log(3, "WARN", "three"), log(0, "INFO", "four")];
    let line = request(&[resource("api", &[scope_logs("a", &r[..1]), scope_logs("b", &r[1..3])]), resource("db", &[scope_logs("c", &r[3..])])]);
    let text = format!("2025-12-16 15:46:39.000 INFO api before\n{line}\n2025-12-16 15:47:39.000 INFO api after\n");
    assert_texts(&text, &["2025-12-16 15:46:39.000 INFO api before", &r[0], &r[1], &r[2], &r[3], "2025-12-16 15:47:39.000 INFO api after"]);
    assert_same_index(&text);
    let f = indexed(&text, options(None));
    let e = entries(&f);
    let said: Vec<_> = e[1..5].iter().map(|e| (e.payload().to_string(), e.level, e.timestamp as u64 % 100, e.index, e.parent)).collect();
    assert_eq!(
        said,
        [("one", LogLevel::Info, 1), ("two", LogLevel::Error, 2), ("three", LogLevel::Warn, 3), ("four", LogLevel::Info, 0)].map(|(m, l, t)| (m.to_string(), l, t, 2, None))
    );
    // The lines below keep their own numbers.
    assert_eq!((e[0].index, e[5].index), (1, 3));
    assert_eq!((0..6).map(|n| f.numbering(n).unwrap()).collect::<Vec<_>>(), [1, 2, 2, 2, 2, 3].map(|n| (n, 0)));
    // Which record of which line, and where the whole line is.
    let data = f.indexed.data.read();
    let split = data.file.records.of_row(3).unwrap();
    assert_eq!((split.record_of(3), split.records, split.row, split.rows), (3, 4, 1, 4));
    assert_eq!(&text[split.start as usize..(split.start + split.len) as usize], format!("{line}\n"));
    assert!(data.file.records.of_row(0).is_none() && data.file.records.of_row(5).is_none());
}

#[test]
fn spans_and_metrics_are_rows() {
    let spans = [r#"{"name":"GET /a","startTimeUnixNano":"1765900002000000000"}"#, r#"{"name":"GET /b","startTimeUnixNano":"1765900001000000000"}"#];
    let metrics = [r#"{"name":"m1","sum":{"dataPoints":[{"timeUnixNano":"1765900005000000000"},{"timeUnixNano":"1765900004000000000"}]}}"#, r#"{"name":"m2"}"#];
    let text = format!(
        "{{\"resourceSpans\":[{{\"scopeSpans\":[{{\"spans\":[{}]}}]}}]}}\n{{\"resourceMetrics\":[{{\"scopeMetrics\":[{{\"metrics\":[{}]}}]}}]}}\n",
        spans.join(","),
        metrics.join(",")
    );
    assert_texts(&text, &[spans[0], spans[1], metrics[0], metrics[1]]);
    assert_same_index(&text);
    let f = indexed(&text, options(None));
    let said: Vec<_> = entries(&f).iter().map(|e| (e.payload().to_string(), e.time_str().to_string(), e.index)).collect();
    assert_eq!(
        said,
        [("GET /a", "2025-12-16 15:46:42.000Z", 1), ("GET /b", "2025-12-16 15:46:41.000Z", 1), ("m1", "2025-12-16 15:46:44.000Z", 2), ("m2", "", 2)]
            .map(|(m, t, n)| (m.to_string(), t.to_string(), n))
    );
}

#[test]
fn a_line_of_one_record_none_or_no_whole_json_stays_a_row() {
    let two = logs(&[log(1, "INFO", "a"), log(2, "INFO", "b")]);
    let bad = [&two.as_bytes()[..two.len() - 2], b"\xff\"}"].concat();
    for line in [logs(&[log(1, "INFO", "only")]).as_bytes(), logs(&[]).as_bytes(), two[..two.len() - 1].as_bytes(), &bad, br#"{"a":[{"timeUnixNano":"1"},{}]}"#] {
        let data = index_all(&BytesSource::new([line, b"\n"].concat()), &options(None)).0;
        assert_eq!((data.file.len(), data.file.records.is_empty()), (1, true), "{}", String::from_utf8_lossy(line));
    }
}

#[test]
fn a_file_read_by_a_plugin_or_a_template_keeps_its_lines() {
    let text = format!("{}\n", logs(&[log(1, "INFO", "a"), log(2, "ERROR", "b")]));
    let whole = indexed(&text, IndexOptions { whole_lines: true, ..options(None) });
    assert_eq!(whole.len(), 1);
    let mut format = crate::formats::built_in(crate::formats::OTLP_FORMAT_ID).unwrap();
    // As it ships, its records are rows.
    assert_eq!(indexed(&text, crate::formats::options_of(Some(&format))).len(), 2);
    format.reader = Some(crate::log_format::ReaderRef::Plugin(Default::default()));
    assert_eq!(indexed(&text, crate::formats::options_of(Some(&format))).len(), 1);
    format.reader = None;
    format.template = "{%{GREEDY:message}".into();
    assert_eq!(indexed(&text, crate::formats::options_of(Some(&format))).len(), 1);
    // A template that does not match the line leaves it to Auto-detect: `*.jsonl` opens with JSON Lines.
    let json = crate::formats::built_in("builtin-json-lines").unwrap();
    let f = indexed(&text, crate::formats::options_of(Some(&json)));
    assert_eq!((f.len(), f.entry(1).unwrap().payload().to_string(), f.entry(1).unwrap().level), (2, "b".to_string(), LogLevel::Error));
    // The two readings are not one Index Cache.
    assert_ne!(cache::content_key(&options(None)), cache::content_key(&IndexOptions { whole_lines: true, ..options(None) }));
}

#[test]
fn a_record_ends_where_its_json_does() {
    let r = [
        r#"{"body":{"stringValue":"}"},"timeUnixNano":"1765900001000000000"}"#,
        r#"{"body":{"stringValue":"a \"}]\" \\"},"attributes":[{"key":"{["}]}"#,
        r#"{ "body" : {"stringValue":"é, last"} }"#,
    ];
    let line = logs(&r.map(String::from));
    // Spaces around the line, `\r\n`, and no line break at the end.
    for text in [format!("{line}\n{line}\n"), format!("  {line}  \r\n{line}\r\n"), format!("{line}\n{line}")] {
        assert_texts(&text, &[r[0], r[1], r[2], r[0], r[1], r[2]]);
        assert_same_index(&text);
    }
    // After a byte order mark.
    let text = format!("\u{feff}{line}\n");
    let f = indexed(&text, options(None));
    assert_eq!((f.len(), f.entry(0).unwrap().raw_line.to_string()), (3, r[0].to_string()));
}

#[test]
fn a_record_continues_nothing_and_a_stack_trace_continues_the_last() {
    let timeless = r#"{"body":{"stringValue":"no time"}}"#.to_string();
    let line = logs(&[timeless.clone(), log(5, "ERROR", "boom"), timeless]);
    let text = format!("2025-12-16 15:46:39.000 INFO api before\n{line}\n    at frame\n");
    assert_same_index(&text);
    let f = indexed(&text, options(None));
    let e = entries(&f);
    assert_eq!(e.iter().map(|e| (e.index, e.parent)).collect::<Vec<_>>(), [(1, None), (2, None), (2, None), (2, None), (3, Some(2))]);
    let meta: Vec<_> = (0..5).map(|n| f.meta(n).unwrap()).collect();
    // The latest time, and none of its own.
    assert_eq!(meta[1].ts_us, meta[0].ts_us);
    assert_eq!(meta[3].ts_us, meta[2].ts_us);
    assert_eq!((meta[1].flags & super::meta::flags::OWN_TS, meta[1].parent_dist, meta[4].parent_dist), (0, 0, 1));
}

#[test]
fn the_scope_judges_each_record() {
    let bodies = ["one", "two", "three"];
    let line = logs(&bodies.map(|b| log(1, "INFO", b)));
    let text = format!("2025-12-16 15:46:39.000 INFO api before\n{line}\n    at frame\n2025-12-16 15:47:39.000 INFO api after\n");
    for hidden in [&bodies[..1], &bodies[1..2], &bodies[2..], &bodies[..2], &bodies[..]] {
        let mut scope = Scope::default();
        for b in hidden {
            scope.set_value("message", b, ValueState::Hide);
        }
        for block in BLOCKS {
            let label = format!("{hidden:?} {block:?}");
            let f = indexed(&text, IndexOptions { scope: Arc::new(scope.compile()), ..options(block) });
            let left: Vec<usize> = (0..3).filter(|i| !hidden.contains(&bodies[*i])).collect();
            let mut want = vec![("before".to_string(), 1)];
            want.extend(left.iter().map(|&i| (bodies[i].to_string(), 2)));
            // The stack trace goes with the last record.
            if left.contains(&2) {
                want.push(("at frame".into(), 3));
            }
            want.push(("after".into(), 4));
            let said: Vec<_> = entries(&f).iter().map(|e| (e.payload().trim().trim_start_matches("api ").to_string(), e.index)).collect();
            assert_eq!(said, want, "{label}");
            let data = f.indexed.data.read();
            // The whole line is dropped only with all its records.
            assert_eq!(data.file.skips.total() as usize, usize::from(left.is_empty()) + usize::from(!left.contains(&2)), "{label}");
            assert_eq!(data.file.lines.end(), text.len() as u64, "{label}");
            let places: Vec<u32> = (0..data.file.len()).filter_map(|n| data.file.records.of_row(n).map(|l| l.record_of(n) - 1)).collect();
            assert_eq!(places, left.iter().map(|&i| i as u32).collect::<Vec<_>>(), "{label}");
            if let Some(split) = data.file.records.of_row(1) {
                assert_eq!(&text[split.start as usize..(split.start + split.len) as usize], format!("{line}\n"), "{label}");
            }
        }
    }
}

#[test]
fn the_index_cache_keeps_the_records() {
    let mut scope = Scope::default();
    scope.set_value("message", "two", ValueState::Hide);
    let text = format!("{}\nplain\n", logs(&["one", "two", "three"].map(|b| log(1, "INFO", b)))).repeat(3);
    for options in [options(None), IndexOptions { scope: Arc::new(scope.compile()), ..options(None) }] {
        let built = data(&text, &options);
        let read = cache::decode(&cache::encode(&built, false)).unwrap().data;
        assert!(!built.file.records.is_empty());
        assert_eq!((&read.file.records, &read.file.lines, read.file.meta.as_slice()), (&built.file.records, &built.file.lines, built.file.meta.as_slice()));
    }
}

#[test]
fn lines_written_to_the_file_are_split_too() {
    let mut file = tempfile::NamedTempFile::new().unwrap();
    let line = logs(&[log(1, "INFO", "one"), log(2, "INFO", "two")]);
    write!(file, "2025-12-16 15:46:39.000 INFO api before\n").unwrap();
    let source: Arc<dyn ByteSource> = Arc::new(super::DiskSource::on_demand(file.path(), super::HandleBudget::shared()));
    let f = IndexedFile::index_now(source, options(None)).unwrap();
    write!(file, "{line}\n{line}").unwrap();
    assert_eq!(f.extend().unwrap(), Extended::Appended { range: 1..3, replaced_last: false, more: false });
    assert_eq!(entries(&f).iter().map(|e| (e.payload().trim_start_matches("api ").to_string(), e.index)).collect::<Vec<_>>(), [("before", 1), ("one", 2), ("two", 2)].map(|(m, n)| (m.to_string(), n)));
    // A last line of several records with no line break is read again whole.
    let source: Arc<dyn ByteSource> = Arc::new(super::DiskSource::on_demand(file.path(), super::HandleBudget::shared()));
    let f = IndexedFile::index_now(source, options(None)).unwrap();
    assert_eq!(f.len(), 5);
    write!(file, "\n").unwrap();
    assert_eq!(f.extend().unwrap(), Extended::Appended { range: 3..5, replaced_last: true, more: false });
}

#[test]
fn go_to_time_reads_records_out_of_order_from_the_top() {
    use crate::space::reading::clock_ms;
    let space = |records: &[String]| {
        let f = crate::parsed_file::ParsedFile::from_text(&format!("{}\n", logs(records)));
        crate::space::Space::of_read("t".into(), vec![crate::space::SpaceFile::read("a.json".into(), "/a".into(), f)], Default::default(), 4, 2)
    };
    let s = space(&[log(5, "INFO", "a"), log(1, "INFO", "b"), log(3, "INFO", "c")]);
    assert!(!s.in_time_order());
    assert_eq!((s.stats.first_ms, s.stats.last_ms), (clock_ms("15:46:41"), clock_ms("15:46:45")));
    assert_eq!(s.first_at_or_after(clock_ms("15:46:42").unwrap()).map(|(n, _)| n), Some(0));
    // The rows are the file's lines: none is marked as late.
    assert_eq!((0..3).map(|n| s.late(n)).collect::<Vec<_>>(), [None; 3]);
    assert!(space(&[log(1, "INFO", "a"), log(2, "INFO", "b")]).in_time_order());
}

/// An ordinary log has no table, no flag and the rows its lines are.
#[test]
fn an_ordinary_log_is_its_lines() {
    let text: String = (0..400).map(|i| if i % 9 == 4 { "    at frame\n".to_string() } else { format!("2026-12-08 10:00:{:02}.000 INFO api line {i}\r\n", i % 60) }).collect();
    assert_same_index(&text);
    let data = data(&text, &options(None));
    assert_eq!(data.file.len(), 400);
    assert!(data.file.records.is_empty() && !data.file.shifted());
    assert!(data.file.meta.as_slice().iter().all(|m| m.record().is_none()));
    let lens: Vec<u64> = text.split_inclusive('\n').map(|l| l.len() as u64).collect();
    assert_eq!(data.file.lines.lens(0, 400), lens);
}

/// The last line was read with no line break; its rows all go when the rest comes, and the row above has its own
/// length again, whatever the last line is then.
#[test]
fn a_cut_last_line_of_several_records_is_read_again_whole() {
    let line = logs(&[log(1, "INFO", "a"), log(2, "WARN", "b"), log(3, "ERROR", "c")]);
    let above = "2026-12-25 10:00:00.000 INFO api plain\n";
    for (before, rest) in [(above, "\n".to_string()), ("", "\n".into()), (above, format!("\n{line}\n{above}")), (above, " is no JSON now\n".into()), ("", format!("{line}\n"))] {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), format!("{before}{line}")).unwrap();
        let f = IndexedFile::index_now(Arc::new(super::DiskSource::on_demand(file.path(), super::HandleBudget::shared())), options(None)).unwrap();
        assert_eq!(f.len(), before.lines().count() + 3);
        std::fs::OpenOptions::new().append(true).open(file.path()).unwrap().write_all(rest.as_bytes()).unwrap();
        let first = before.lines().count();
        assert!(matches!(f.extend().unwrap(), Extended::Appended { range, replaced_last: true, .. } if range.start == first));
        let want = indexed(&format!("{before}{line}{rest}"), options(None));
        let says = |f: &IndexedFile| (0..f.len()).map(|n| (f.entry(n).unwrap().raw_line.to_string(), f.meta(n), f.line_number(n), f.record_place(n))).collect::<Vec<_>>();
        assert_eq!(says(&f), says(&want), "{before:?} {rest:?}");
        assert_eq!(f.held_lines(), want.held_lines());
    }
}

/// A line still being written is no JSON yet: it waits for its line break.
#[test]
fn a_line_being_written_is_not_shown_in_pieces() {
    let line = logs(&[log(1, "INFO", "a"), log(2, "WARN", "b")]);
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), format!("{line}\n")).unwrap();
    let f = IndexedFile::index_now(Arc::new(super::DiskSource::on_demand(file.path(), super::HandleBudget::shared())), options(None)).unwrap();
    let add = |text: &str| std::fs::OpenOptions::new().append(true).open(file.path()).unwrap().write_all(text.as_bytes()).unwrap();
    add(&line[..line.len() / 2]);
    assert_eq!(f.extend().unwrap(), Extended::Same);
    assert_eq!(f.len(), 2);
    add(&format!("{}\n", &line[line.len() / 2..]));
    assert_eq!(f.extend().unwrap(), Extended::Appended { range: 2..4, replaced_last: false, more: false });
    assert_eq!(f.line_number(3), Some((2, 0)));
}

/// The resource and scope of a record are its own, whatever its place in the line.
#[test]
fn a_record_gives_its_line_resource_and_scope() {
    let line = request(&[resource("api", &[scope_logs("a", &[log(1, "INFO", "one")]), scope_logs("b", &[log(2, "INFO", "two")])]), resource("web", &[scope_logs("a", &[log(3, "INFO", "three")])])]);
    let f = indexed(&format!("plain\n{line}\n"), options(None));
    assert_eq!(f.record_line(0).unwrap(), None);
    for (row, service, scope, body) in [(1, "api", "a", "one"), (2, "api", "b", "two"), (3, "web", "a", "three")] {
        let l = f.record_line(row).unwrap().unwrap();
        assert_eq!((l.text.as_str(), l.place, l.records), (line.as_str(), row as u32 - 1, 3));
        assert_eq!(l.text[l.record.clone()], *f.entry(row).unwrap().raw_line);
        assert!(l.text[l.record.clone()].contains(body));
        assert!(l.text[l.resource.clone().unwrap()].contains(service) && l.text[l.resource.unwrap()].starts_with("{\"attributes\""));
        assert_eq!(l.text[l.scope.unwrap()], format!(r#"{{"name":"{scope}"}}"#));
    }
    let bare = indexed(&format!("{}\n", r#"{"resourceLogs":[{"scopeLogs":[{"logRecords":[{},{}]}]}]}"#), options(None));
    let l = bare.record_line(1).unwrap().unwrap();
    assert_eq!((l.resource, l.scope), (None, None));
}

/// The rows of `text` the Search matches, by every way of scanning, which agree.
fn found(f: IndexedFile, search: &str, regex: bool) -> Vec<usize> {
    let c = crate::search::Compiled::compile(search, regex, crate::palette::Tone::Light).ok().flatten().unwrap();
    let file = crate::parsed_file::ParsedFile::from_indexed(f);
    let space = crate::space::Space::of_read("t".into(), vec![crate::space::SpaceFile::read("a.json".into(), "/a".into(), file)], Default::default(), 4, 2);
    let got = crate::search_scan::scan(&space, &c, &|| false).unwrap().to_vec();
    let all: Vec<usize> = (0..space.len()).collect();
    let cancel = AtomicBool::new(false);
    assert_eq!(space.scan_listed(&all, &cancel, &|_, _| {}, &c).unwrap(), got, "{search}: listed");
    // A block that starts inside a line reads the texts above it.
    for from in 1..space.len() {
        let part = crate::search_scan::scan_range(&space, from..space.len(), &c, &cancel, &|_, _| {}).unwrap().to_vec();
        assert_eq!(part, got.iter().copied().filter(|&n| n >= from).collect::<Vec<_>>(), "{search}: from {from}");
    }
    got
}

/// Rows: 0 plain, 1 and 2 of `checkout`, 3 and 4 of `billing`.
fn two_services() -> String {
    let checkout = resource("checkout", &[scope_logs("libpay", &[log(1, "INFO", "card declined"), log(2, "INFO", "paid")])]);
    let billing = resource("billing", &[scope_logs("libbill", &[log(3, "INFO", "declined checkout"), log(4, "INFO", "sent")])]);
    format!("plain\n{}\n", request(&[checkout, billing]))
}

#[test]
fn a_search_reads_the_resource_and_scope_of_a_record() {
    let text = two_services();
    let got = |search: &str, regex: bool| found(indexed(&text, options(None)), search, regex);
    assert_eq!(got("billing", false), [3, 4]);
    assert_eq!(got("libpay", false), [1, 2]);
    // One word in the resource, the other in the record; a word in both counts the row once.
    assert_eq!(got("checkout && declined", false), [1, 3]);
    assert_eq!(got("checkout", false), [1, 2, 3]);
    assert_eq!(got("billing && libbill && sent", false), [4]);
    assert_eq!(got("billing || paid", false), [2, 3, 4]);
    // Only what a record is under counts.
    assert_eq!(got("billing && paid", false), [0usize; 0]);
    // A phrase and a regex are in one text.
    assert_eq!(got("checkout card", false), [0usize; 0]);
    assert_eq!(got("checkout.*declined", true), [0usize; 0]);
    assert_eq!(got("check(out)", true), [1, 2, 3]);
    // The names around them are in none.
    assert_eq!(got("resourceLogs", false), [0usize; 0]);
    assert_eq!(got("scopeLogs", false), [0usize; 0]);
}

#[test]
fn a_record_found_by_its_resource_only_says_so() {
    let f = indexed(&two_services(), options(None));
    let c = |s: &str| crate::search::Compiled::compile(s, false, crate::palette::Tone::Light).ok().flatten().unwrap();
    let by = |s: &str| (0..f.len()).filter(|&n| f.found_by_resource(n, &c(s))).collect::<Vec<_>>();
    assert_eq!(by("checkout"), [1, 2]);
    assert_eq!(by("checkout && declined"), [0usize; 0]);
    assert_eq!(by("paid"), [0usize; 0]);
}

#[test]
fn a_scope_that_drops_the_first_record_of_a_resource_keeps_its_texts() {
    let mut scope = Scope::default();
    scope.set_value("message", "card declined", ValueState::Hide);
    scope.set_value("message", "declined checkout", ValueState::Hide);
    for block in BLOCKS {
        let f = indexed(&two_services(), IndexOptions { scope: Arc::new(scope.compile()), ..options(block) });
        assert_eq!(found(f, "billing", false), [2], "{block:?}");
    }
}

#[test]
fn a_line_of_one_record_is_searched_as_before() {
    let text = format!("{}\n", logs(&[log(1, "INFO", "only")]));
    assert_eq!(found(indexed(&text, options(None)), "api && only && resourceLogs", false), [0]);
}

/// A Bookmark finds its row by the line's number and the record, whatever the Scope drops.
#[test]
fn a_row_is_found_by_its_line_and_record() {
    let line = logs(&["one", "two", "three"].map(|b| log(1, "INFO", b)));
    let text = format!("before\n{line}\nafter\n");
    let f = indexed(&text, options(None));
    let of = |l, r| f.row_of_file_line(l, r);
    assert_eq!([of(1, None), of(2, Some(1)), of(2, Some(3)), of(3, None), of(4, None)], [Some(0), Some(1), Some(3), Some(4), None]);
    // Kept for the whole line: its first record. Kept for a record of a line that is one row now: that row.
    assert_eq!((of(2, None), of(3, Some(2))), (Some(1), Some(4)));
    // Kept by its row while each line was one: the first record of that line.
    assert_eq!([0, 1, 2].map(|row| f.row_of_unsplit(row)), [Some(0), Some(1), Some(4)]);

    let mut scope = Scope::default();
    scope.set_value("message", "two", ValueState::Hide);
    let f = indexed(&text, IndexOptions { scope: Arc::new(scope.compile()), ..options(None) });
    assert_eq!((f.row_of_file_line(2, Some(3)), f.row_of_file_line(2, Some(2)), f.row_of_file_line(3, None)), (Some(2), None, Some(3)));
    // What the Scope dropped then cannot be told: no row is guessed.
    assert_eq!(f.row_of_unsplit(1), None);
    // A file with no split line: its rows are as they were.
    assert_eq!(indexed("a\nb\n", options(None)).row_of_unsplit(1), Some(1));
}
