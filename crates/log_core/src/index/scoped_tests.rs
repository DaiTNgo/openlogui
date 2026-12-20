//! Indexing with a Scope (openspec change `main-view-scope`): only the lines
//! it keeps enter the Line Index, the metadata and the columns, a
//! Continuation Line goes with its Parent Line whichever block it is read
//! in, and a row keeps its number in the file.

use super::file::IndexedFile;
use super::indexing::{IndexOptions, Outcome, index_all};
use super::{BytesSource, ByteSource};
use crate::filter::ValueState;
use crate::scope::Scope;
use std::sync::Arc;

/// One line of the generated file and what the Scope should do with it.
struct Line {
    text: String,
    /// The line's own number in the file (1-based).
    number: usize,
    continuation: bool,
    /// Whether a Scope hiding tag `chatty` and the text `heartbeat` keeps it.
    kept: bool,
    /// Whether a Scope hiding only tag `chatty` keeps it.
    kept_by_tag: bool,
}

/// Two banner lines with no time, then parents of three tags, some saying
/// `heartbeat`, every fifth with a stack trace.
fn generate(parents: usize) -> (String, Vec<Line>) {
    let mut text = String::new();
    let mut lines = Vec::new();
    let mut add = |line: String, continuation: bool, kept: bool, kept_by_tag: bool| {
        text.push_str(&line);
        text.push('\n');
        let number = lines.len() + 1;
        lines.push(Line { text: line, number, continuation, kept, kept_by_tag });
    };
    add("banner one".into(), false, true, true);
    add("banner two".into(), false, true, true);
    for p in 0..parents {
        let tag = ["chatty", "net", "db"][p % 3];
        let message = if p % 11 == 0 { format!("heartbeat tick {p}") } else { format!("work {p}") };
        let by_tag = tag != "chatty";
        let kept = by_tag && !message.contains("heartbeat");
        let time = format!("2026-12-08 10:{:02}:{:02}.000", p / 60 % 60, p % 60);
        add(format!("{time} [INFO] [{tag}] {message}"), false, kept, by_tag);
        if p % 5 == 0 {
            for frame in 0..3 {
                add(format!("    at frame.{frame}"), true, kept, by_tag);
            }
        }
    }
    (text, lines)
}

fn scope_of(tag: bool, message: bool) -> Scope {
    let mut scope = Scope::default();
    if tag {
        scope.set_value("module", "chatty", ValueState::Hide);
    }
    if message {
        scope.add_hidden_custom("message", "heartbeat");
    }
    scope
}

fn options(scope: &Scope, block_bytes: Option<usize>) -> IndexOptions {
    IndexOptions { scope: Arc::new(scope.compile()), block_bytes, ..IndexOptions::default() }
}

/// The lines of `lines` a test says are kept, in order.
fn expected(lines: &[Line], by_tag_only: bool) -> Vec<&Line> {
    lines.iter().filter(|l| if by_tag_only { l.kept_by_tag } else { l.kept }).collect()
}

#[test]
fn only_kept_lines_enter_the_index_in_every_block_size() {
    let (text, lines) = generate(300);
    for (tag, message) in [(true, false), (true, true), (false, true)] {
        let scope = scope_of(tag, message);
        let want: Vec<&Line> = lines
            .iter()
            .filter(|l| match (tag, message) {
                (true, false) => l.kept_by_tag,
                (true, true) => l.kept,
                // Only the text: `chatty` lines are kept unless they say it.
                _ => l.text.contains("banner") || !text_group_says_heartbeat(&lines, l),
            })
            .collect();
        for block_bytes in [None, Some(37), Some(211), Some(1500)] {
            let source = BytesSource::new(text.clone().into_bytes());
            let (data, outcome) = index_all(&source, &options(&scope, block_bytes));
            assert_eq!(outcome, Outcome::Done);
            let label = format!("tag {tag} message {message} block {block_bytes:?}");
            assert_eq!(data.file.len(), want.len(), "{label}");
            assert_eq!(data.file.lines.end(), text.len() as u64, "{label}: every byte is somewhere");
            assert_eq!(data.file.skips.total() as usize, lines.len() - want.len(), "{label}");
            for (row, line) in want.iter().enumerate() {
                assert_eq!(data.file.file_line(row) as usize, line.number, "{label}: row {row}");
                let meta = data.file.meta.get(row).unwrap();
                assert_eq!(meta.parent_dist > 0, line.continuation, "{label}: row {row}");
            }
        }
    }
}

/// A hidden pattern (change `line-patterns`) drops its Parent Lines and their stack traces when read, in
/// every block size; the two banner lines before the first time are no group's and stay.
#[test]
fn a_hidden_pattern_is_tested_as_lines_are_read() {
    let (text, lines) = generate(300);
    let mut scope = Scope::default();
    assert!(scope.hide_pattern(crate::pattern::template::Template::from_text("heartbeat tick ∅")));
    let want: Vec<&Line> = lines.iter().filter(|l| l.text.contains("banner") || !text_group_says_heartbeat(&lines, l)).collect();
    assert!(want.len() < lines.len() && want.len() > 2);
    for block_bytes in [None, Some(37), Some(211), Some(1500)] {
        let source = BytesSource::new(text.clone().into_bytes());
        let (data, outcome) = index_all(&source, &options(&scope, block_bytes));
        assert_eq!(outcome, Outcome::Done);
        let label = format!("block {block_bytes:?}");
        assert_eq!(data.file.len(), want.len(), "{label}");
        assert_eq!(data.file.skips.total() as usize, lines.len() - want.len(), "{label}");
        for (row, line) in want.iter().enumerate() {
            assert_eq!(data.file.file_line(row) as usize, line.number, "{label}: row {row}");
        }
    }
}

/// Whether the group `line` belongs to has a parent saying `heartbeat`.
fn text_group_says_heartbeat(lines: &[Line], line: &Line) -> bool {
    lines[..line.number].iter().rev().find(|l| !l.continuation).is_some_and(|p| p.text.contains("heartbeat"))
}

#[test]
fn rows_read_back_have_their_file_numbers_and_parents() {
    let (text, lines) = generate(200);
    let scope = scope_of(true, true);
    let want = expected(&lines, false);
    let source: Arc<dyn ByteSource> = Arc::new(BytesSource::new(text.into_bytes()));
    let file = IndexedFile::index_now(source, options(&scope, Some(300))).unwrap();
    assert_eq!(file.len(), want.len());
    // Out of order, so a block starts with a Continuation Line too.
    for row in (0..file.len()).rev().step_by(3).chain(0..file.len()) {
        let entry = file.entry(row).unwrap();
        assert_eq!(entry.raw_line, want[row].text, "row {row}");
        assert_eq!(entry.index, want[row].number, "row {row}");
        assert_eq!(file.line_number(row).unwrap().0, want[row].number, "row {row}");
        if want[row].continuation {
            let parent = want[..row].iter().rev().find(|l| !l.continuation).unwrap();
            assert_eq!(entry.parent, Some(parent.number), "row {row}");
        } else {
            assert_eq!(entry.parent, None, "row {row}");
        }
    }
}

#[test]
fn the_columns_hold_only_the_kept_lines() {
    let (text, lines) = generate(300);
    let scope = scope_of(true, false);
    let source = BytesSource::new(text.into_bytes());
    let (data, _) = index_all(&source, &options(&scope, Some(500)));
    let read = data.filter.read();
    let tags: Vec<(String, usize)> = read.column("module").unwrap().values.iter().map(|v| (v.folded.clone(), v.count)).collect();
    assert!(tags.iter().all(|(t, _)| t != "chatty"), "{tags:?}");
    let parents = |tag: &str| lines.iter().filter(|l| !l.continuation && l.text.contains(&format!("[{tag}]"))).count();
    for tag in ["net", "db"] {
        let got = tags.iter().find(|(t, _)| t == tag).map(|(_, n)| *n);
        assert_eq!(got, Some(parents(tag)), "{tag}");
    }
}

#[test]
fn a_group_cut_by_a_block_edge_is_kept_or_dropped_whole() {
    // Every block size down to a few lines cuts some stack trace.
    let (text, lines) = generate(120);
    let scope = scope_of(true, false);
    let want = expected(&lines, true);
    for block_bytes in 20..90 {
        let source = BytesSource::new(text.clone().into_bytes());
        let (data, _) = index_all(&source, &options(&scope, Some(block_bytes)));
        let got: Vec<usize> = (0..data.file.len()).map(|r| data.file.file_line(r) as usize).collect();
        let numbers: Vec<usize> = want.iter().map(|l| l.number).collect();
        assert_eq!(got, numbers, "block of {block_bytes} bytes");
    }
}

#[test]
fn a_file_that_grows_is_read_on_under_the_scope() {
    let (text, lines) = generate(150);
    let scope = scope_of(true, true);
    let want: Vec<usize> = expected(&lines, false).iter().map(|l| l.number).collect();
    // Cut the file at several line breaks, mid-group included.
    let breaks: Vec<usize> = text.match_indices('\n').map(|(at, _)| at + 1).collect();
    for cut in [breaks[2], breaks[40], breaks[41], breaks[42], breaks[43], breaks[200]] {
        let source = Arc::new(BytesSource::new(text.as_bytes()[..cut].to_vec()));
        let file = IndexedFile::index_now(source.clone(), options(&scope, None)).unwrap();
        source.append(&text.as_bytes()[cut..]);
        while !matches!(file.extend().unwrap(), super::file::Extended::Same) {}
        let got: Vec<usize> = (0..file.len()).map(|r| file.line_number(r).unwrap().0).collect();
        assert_eq!(got, want, "grown from {cut} bytes");
        let whole = file.indexed.data.read();
        assert_eq!(whole.file.lines.end(), text.len() as u64, "grown from {cut} bytes");
    }
}

#[test]
fn a_last_line_cut_off_and_dropped_is_read_again_with_what_came() {
    let (text, lines) = generate(40);
    let scope = scope_of(true, false);
    let want: Vec<usize> = expected(&lines, true).iter().map(|l| l.number).collect();
    // Cut in the middle of a `chatty` parent's line.
    let at = text.find("[chatty]").unwrap() + 3;
    let source = Arc::new(BytesSource::new(text.as_bytes()[..at].to_vec()));
    let file = IndexedFile::index_now(source.clone(), options(&scope, None)).unwrap();
    source.append(&text.as_bytes()[at..]);
    while !matches!(file.extend().unwrap(), super::file::Extended::Same) {}
    let got: Vec<usize> = (0..file.len()).map(|r| file.line_number(r).unwrap().0).collect();
    assert_eq!(got, want);
}

#[test]
fn the_index_cache_keeps_the_skipped_lines() {
    let (text, _) = generate(100);
    let scope = scope_of(true, false);
    let source = BytesSource::new(text.into_bytes());
    let (data, _) = index_all(&source, &options(&scope, None));
    let saved = super::cache::decode(&super::cache::encode(&data, true)).ok().unwrap();
    assert_eq!(saved.data.file.skips, data.file.skips);
    assert_eq!(saved.data.group_dropped, data.group_dropped);
    assert_ne!(super::cache::content_key(&options(&scope, None)), super::cache::content_key(&IndexOptions::default()));
}

#[test]
fn an_empty_scope_changes_nothing() {
    let (text, lines) = generate(100);
    let source = BytesSource::new(text.into_bytes());
    let (data, _) = index_all(&source, &options(&Scope::default(), Some(97)));
    assert_eq!(data.file.len(), lines.len());
    assert!(data.file.skips.is_empty());
    assert!((0..lines.len()).all(|r| data.file.file_line(r) as usize == r + 1));
}

/// A log with no line that has a time has no Parent Line: each line is
/// judged alone, in every block size; so are the lines above the first
/// line with a time, which then have their groups.
#[test]
fn lines_with_no_parent_line_are_judged_line_by_line() {
    let mut scope = Scope::default();
    scope.add_hidden_custom("message", "noise");
    let plain: Vec<String> = (0..200).map(|i| if i % 3 == 0 { format!("noise {i}") } else { format!("keep {i}") }).collect();
    let mut mixed: Vec<String> = (0..7).map(|i| if i % 2 == 0 { format!("noise banner {i}") } else { format!("keep banner {i}") }).collect();
    for p in 0..60 {
        mixed.push(format!("2026-12-08 10:00:{:02}.000 [INFO] [net] {} {p}", p % 60, if p % 4 == 0 { "noise" } else { "keep" }));
        mixed.push("    at frame noise".into());
    }
    for lines in [plain, mixed] {
        let text = lines.join("\n") + "\n";
        // The kept lines: a timed line by its own message, its trace with it.
        let mut want = Vec::new();
        let mut parent: Option<bool> = None;
        for (i, l) in lines.iter().enumerate() {
            let timed = l.starts_with("2026");
            let message = l.split("[net] ").nth(1).unwrap_or(l);
            if timed || parent.is_none() {
                let keep = !message.contains("noise");
                if timed {
                    parent = Some(keep);
                }
                if keep {
                    want.push(i + 1);
                }
            } else if parent == Some(true) {
                want.push(i + 1);
            }
        }
        for block_bytes in [None, Some(23), Some(97), Some(400)] {
            let source = BytesSource::new(text.clone().into_bytes());
            let (data, _) = index_all(&source, &options(&scope, block_bytes));
            let got: Vec<usize> = (0..data.file.len()).map(|r| data.file.file_line(r) as usize).collect();
            assert_eq!(got, want, "block {block_bytes:?}");
            assert_eq!(data.file.lines.end(), text.len() as u64);
        }
    }
}

/// The Index Cache holds the lines the Scope kept, so each Scope has a key
/// of its own; the same Scope, off, or empty share one with no Scope.
#[test]
fn the_index_cache_is_keyed_by_the_scope() {
    let key = |s: &Scope, block: Option<usize>| super::cache::content_key(&options(s, block));
    let none = key(&Scope::default(), None);
    let keys = [none.clone(), key(&scope_of(true, false), None), key(&scope_of(false, true), None), key(&scope_of(true, true), None)];
    for (i, a) in keys.iter().enumerate() {
        for b in &keys[i + 1..] {
            assert_ne!(a, b);
        }
    }
    assert_eq!(keys[1], key(&scope_of(true, false), Some(37)), "how it reads in blocks is not part of it");
    let mut off = scope_of(true, true);
    off.show_all();
    assert_eq!(key(&off, None), none, "off keeps every line, as no Scope does");
}

/// A static file read again under a wider Scope keeps what the narrow one
/// hid, and every row the narrow one kept, at the same file line.
#[test]
fn a_file_read_again_under_a_wider_scope_keeps_more() {
    let (text, lines) = generate(200);
    let read = |scope: &Scope| -> Vec<usize> {
        let source = BytesSource::new(text.clone().into_bytes());
        let (data, _) = index_all(&source, &options(scope, Some(300)));
        (0..data.file.len()).map(|r| data.file.file_line(r) as usize).collect()
    };
    let narrow = read(&scope_of(true, true));
    let wide = read(&scope_of(true, false));
    let all = read(&Scope::default());
    assert!(narrow.len() < wide.len() && wide.len() < all.len());
    assert!(narrow.iter().all(|n| wide.binary_search(n).is_ok()));
    assert!(wide.iter().all(|n| all.binary_search(n).is_ok()));
    assert_eq!(all.len(), lines.len());
}

/// Task 1.3 of `main-view-scope`: the time and memory of indexing 10,000,000
/// lines with no Scope and with a Scope hiding about half of them (one value
/// of the module column), then with a MESSAGE text no line says. Not run by
/// default: `cargo test -p log_core --release -- --ignored scope_probe --nocapture`
mod probe {
    use super::*;
    use std::io::Write;
    use std::time::Instant;

    const LINES: usize = 10_000_000;

    /// The resident memory of this process in KiB (`ps`), 0 if it cannot be read.
    fn rss_kib() -> u64 {
        std::process::Command::new("ps")
            .args(["-o", "rss=", "-p", &std::process::id().to_string()])
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0)
    }

    /// Ten million lines of two tags, one of them `chatty`: half of them.
    fn write_log(path: &std::path::Path) {
        let mut out = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
        for i in 0..LINES {
            let tag = if i % 2 == 0 { "chatty" } else { "net" };
            let secs = i / 100;
            writeln!(
                out,
                "2026-12-08 {:02}:{:02}:{:02}.{:03} [INFO] [{tag}] request {i} handled in {} ms",
                secs / 3600 % 24,
                secs / 60 % 60,
                secs % 60,
                i % 100 * 10,
                i % 997
            )
            .unwrap();
        }
        out.flush().unwrap();
    }

    fn run(label: &str, path: &std::path::Path, scope: &Scope) {
        let source: Arc<dyn ByteSource> = Arc::new(super::super::DiskSource::on_demand(path, super::super::HandleBudget::shared()));
        let before = rss_kib();
        let t = Instant::now();
        let file = IndexedFile::index_now(source, IndexOptions { scope: Arc::new(scope.compile()), ..IndexOptions::default() }).unwrap();
        let took = t.elapsed();
        let after = rss_kib();
        println!(
            "{label:<28} rows {:>10}  time {took:?}  ({:.0} lines/s)  RSS {} MiB -> {} MiB (+{} MiB)",
            file.len(),
            LINES as f64 / took.as_secs_f64(),
            before / 1024,
            after / 1024,
            after.saturating_sub(before) / 1024,
        );
    }

    #[test]
    #[ignore]
    fn scope_probe() {
        let path = std::env::temp_dir().join(format!("scope-probe-{}.log", std::process::id()));
        let t = Instant::now();
        write_log(&path);
        println!("wrote {LINES} lines, {} MiB, in {:?}", std::fs::metadata(&path).unwrap().len() / (1 << 20), t.elapsed());
        run("no Scope", &path, &Scope::default());
        run("hides chatty (~50%)", &path, &scope_of(true, false));
        run("hides a text no line says", &path, &{
            let mut scope = Scope::default();
            scope.add_hidden_custom("message", "never-said-anywhere");
            scope
        });
        std::fs::remove_file(&path).ok();
    }
}
