//! Held: the tests of the Live Log Space.

use super::*;
use super::limits::backoff;
use super::space::{CLOCK_OFFSET_MAX_MS, Plan};
use crate::space::Space;
use crate::device::Follow;
use crate::index::indexing::IndexOptions;
use crate::live::source::EarlierFile;
use crate::breaks::BreakKind;
use crate::live::{SourceCommand, SourceEvent, SourceHandle, SourceStatus};
use crate::row_order::RowOrder;
use crate::scope::SourceKind;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use crate::live::source::EarlierStart;

fn fake(window: usize) -> (LiveFile, async_channel::Sender<SourceEvent>, async_channel::Receiver<SourceCommand>) {
    let (tx, events) = async_channel::unbounded();
    let (commands, rx) = async_channel::unbounded();
    let f = LiveFile::new("app.log".into(), "prod-2".into(), Follow::File("/var/log/app.log".into()), SourceHandle { events, commands }, IndexOptions::default(), window);
    (f, tx, rx)
}

fn lines(from: usize, to: usize) -> Vec<String> {
    (from..to).map(|i| format!("2026-12-08 10:00:{:02}.000 INFO api line {i}", i % 60)).collect()
}

/// A file whose Scope hides tag `chatty`.
fn scoped(window: usize) -> LiveFile {
    let mut scope = crate::scope::Scope::default();
    scope.set_value("module", "chatty", crate::filter::ValueState::Hide);
    let (_tx, events) = async_channel::unbounded();
    let (commands, _rx) = async_channel::unbounded();
    let options = IndexOptions { scope: Arc::new(scope.compile()), ..IndexOptions::default() };
    LiveFile::new("app.log".into(), "prod-2".into(), Follow::File("/var/log/app.log".into()), SourceHandle { events, commands }, options, window)
}

/// `[tag]` lines at second `sec`.
fn tagged(sec: usize, tag: &str, msg: &str) -> String {
    format!("2026-12-08 10:00:{sec:02}.000 [INFO] [{tag}] {msg}")
}

fn held_text(f: &LiveFile) -> Vec<String> {
    String::from_utf8(f.bytes()).unwrap().lines().map(str::to_string).collect()
}

fn feed(f: &mut LiveFile, lines: Vec<String>) {
    f.apply(SourceEvent::Append { lines, bytes: vec![], streams: None, arrival_ms: None }, &Limits::default());
}

#[test]
fn lines_outside_the_scope_are_not_held_and_a_trace_goes_with_its_parent() {
    let mut f = scoped(100);
    f.apply(SourceEvent::Tail { lines: vec![tagged(1, "net", "a"), tagged(2, "chatty", "noise")], generation: 0, bytes: vec![], end_offset: 0 }, &Limits::default());
    // A trace cut between two batches goes with its Parent Line.
    feed(&mut f, vec!["    at A.b".into()]);
    feed(&mut f, vec![tagged(3, "db", "b"), "    at C.d".into(), tagged(4, "chatty", "more")]);
    feed(&mut f, vec!["    at E.f".into(), tagged(5, "net", "c")]);
    assert_eq!(held_text(&f), vec![tagged(1, "net", "a"), tagged(3, "db", "b"), "    at C.d".to_string(), tagged(5, "net", "c")]);
    assert_eq!(f.held(), 4);
    assert_eq!(f.dropped(), 4);
    assert_eq!(f.source_kind(), SourceKind::RemoteFile);
}

#[test]
fn a_file_with_no_scope_holds_every_line() {
    let (mut f, _tx, _rx) = fake(100);
    feed(&mut f, lines(0, 5));
    assert_eq!((f.held(), f.dropped()), (5, 0));
}

/// A Scope change reads only the lines that come; the lines held stay
/// until "Drop them now".
#[test]
fn a_scope_change_keeps_what_is_held_until_it_is_dropped() {
    let (mut f, _tx, _rx) = fake(100);
    let mut all = vec![];
    for i in 0..6 {
        all.push(tagged(i, if i % 2 == 0 { "net" } else { "chatty" }, &format!("m{i}")));
    }
    feed(&mut f, all.clone());
    f.breaks.insert(4, "rotated".into());
    let mut scope = crate::scope::Scope::default();
    scope.set_value("module", "chatty", crate::filter::ValueState::Hide);
    f.set_scope(Arc::new(scope.compile()));
    assert_eq!((f.held(), f.held_outside(), f.dropped()), (6, 3, 0));
    assert_eq!(held_text(&f), all);
    feed(&mut f, vec![tagged(7, "chatty", "later"), tagged(8, "db", "kept")]);
    assert_eq!((f.held(), f.dropped()), (7, 1));

    assert_eq!(f.drop_outside(), 3);
    assert_eq!(held_text(&f), vec![all[0].clone(), all[2].clone(), all[4].clone(), tagged(8, "db", "kept")]);
    assert_eq!((f.held(), f.held_outside(), f.dropped()), (4, 0, 4));
    // The Break stays above the line it was above (m4, now the third).
    assert_eq!(f.breaks.keys().copied().collect::<Vec<_>>(), vec![2]);
    assert_eq!(f.drop_outside(), 0);
    // Widened: nothing held to drop, new lines are kept again.
    scope.show_all();
    f.set_scope(Arc::new(scope.compile()));
    feed(&mut f, vec![tagged(9, "chatty", "now kept")]);
    assert_eq!((f.held(), f.held_outside()), (5, 0));
}

/// The lines held outside the Scope after a narrowing are told per row,
/// to a build already made too (the Main View draws them muted); a
/// widening or "Drop them now" clears them.
#[test]
fn rows_held_outside_the_scope_are_told_per_row() {
    let (mut api, _tx, _rx) = fake(100);
    feed(&mut api, vec![tagged(1, "net", "a"), tagged(2, "chatty", "x"), "    at A.b".into(), tagged(3, "db", "b")]);
    let mut s = LiveSpace::new("checkout".into(), Limits::default());
    s.add(api);
    // Lines fed straight into the file have no arrival order: read the rows in File order.
    s.order = RowOrder::File;
    let built = s.build(8, 2).unwrap();
    let outside = |sp: &Space| (0..sp.len()).map(|n| sp.outside_scope(n)).collect::<Vec<_>>();
    assert_eq!(outside(&built), vec![false; 4]);
    let mut scope = crate::scope::Scope::default();
    scope.set_value("module", "chatty", crate::filter::ValueState::Hide);
    assert_eq!(s.set_scope(Arc::new(scope.compile())), 2);
    // The same build tells it: a Scope change builds nothing again.
    assert_eq!(outside(&built), vec![false, true, true, false]);
    // A line that comes now is read under the Scope, so it is never outside it.
    feed(&mut s.files[0], vec![tagged(4, "net", "c")]);
    let grown = s.build(8, 2).unwrap();
    assert_eq!(outside(&grown), vec![false, true, true, false, false]);
    // Widened: what is held is inside again.
    scope.show_all();
    s.set_scope(Arc::new(scope.compile()));
    assert_eq!(outside(&grown), vec![false; 5]);
    // Narrowed again, then dropped: none is outside any more.
    scope.set_value("module", "chatty", crate::filter::ValueState::Hide);
    s.set_scope(Arc::new(scope.compile()));
    assert_eq!(outside(&grown).iter().filter(|o| **o).count(), 2);
    assert_eq!(s.drop_outside(), 2);
    assert_eq!(outside(&grown), vec![false; 5]);
}

/// A stack trace cut by a Scope change goes with the Parent Line read before it.
#[test]
fn a_trace_cut_by_a_scope_change_follows_its_parent() {
    let mut f = scoped(100);
    feed(&mut f, vec![tagged(1, "net", "a")]);
    let mut scope = crate::scope::Scope::default();
    scope.set_value("module", "net", crate::filter::ValueState::Hide);
    f.set_scope(Arc::new(scope.compile()));
    // The new Scope hides `net`, but the group of line 1 was kept: its trace is.
    feed(&mut f, vec!["    at A.b".into(), tagged(2, "net", "b"), "    at C.d".into(), tagged(3, "db", "c")]);
    assert_eq!(held_text(&f), vec![tagged(1, "net", "a"), "    at A.b".to_string(), tagged(3, "db", "c")]);
}

#[test]
fn a_space_keeps_held_lines_and_drops_them_on_request() {
    let (mut api, _tx1, _rx1) = fake(100);
    api.name = "api".into();
    let (mut wrk, _tx2, _rx2) = fake(100);
    wrk.name = "worker".into();
    wrk.what = Follow::File("/var/log/worker.log".into());
    feed(&mut api, vec![tagged(1, "net", "a"), tagged(2, "chatty", "x")]);
    feed(&mut wrk, vec![tagged(3, "chatty", "y"), tagged(4, "db", "b")]);
    let mut s = LiveSpace::new("checkout".into(), Limits::default());
    s.add(api);
    s.add(wrk);
    let mut scope = crate::scope::Scope::default();
    scope.set_value("module", "chatty", crate::filter::ValueState::Hide);
    assert_eq!(s.source_kinds(), vec![SourceKind::RemoteFile]);
    assert_eq!(s.set_scope(Arc::new(scope.compile())), 2);
    assert_eq!(s.files.iter().map(LiveFile::held).collect::<Vec<_>>(), vec![2, 2]);
    assert_eq!(s.drop_outside(), 2);
    assert_eq!((s.dropped(), s.held_outside()), (2, 0));
    let built = s.build(8, 2).unwrap();
    assert_eq!(msgs(&built), vec!["a".to_string(), "b".to_string()]);
    assert_eq!(s.drop_outside(), 0);
}

/// Widening reads the files again under the new Scope; a stream only keeps new lines.
#[test]
fn widening_reads_files_again_and_streams_only_keep_new_lines() {
    let mut scope = crate::scope::Scope::default();
    scope.set_value("module", "chatty", crate::filter::ValueState::Hide);
    let hide = Arc::new(scope.compile());
    let mut file = scoped(100);
    file.name = "app.log".into();
    feed(&mut file, vec![tagged(1, "net", "a"), tagged(2, "chatty", "x")]);
    let (_tx, events) = async_channel::unbounded();
    let (commands, _rx) = async_channel::unbounded();
    let mut logcat = LiveFile::new("logcat".into(), "phone".into(), Follow::Logcat(Default::default()), SourceHandle { events, commands }, IndexOptions::default(), 100);
    logcat.set_scope(hide.clone());
    feed(&mut logcat, vec![tagged(3, "net", "b"), tagged(4, "chatty", "y")]);
    assert_eq!((file.dropped(), logcat.dropped()), (1, 1));
    let mut s = LiveSpace::new("checkout".into(), Limits::default());
    s.add(file);
    s.add(logcat);
    scope.show_all();
    let (new_tx, new_events) = async_channel::unbounded();
    let (new_commands, new_rx) = async_channel::unbounded();
    let mut handle = Some(SourceHandle { events: new_events, commands: new_commands });
    let again = s.widen_scope(Arc::new(scope.compile()), |f| {
        assert!(f.is_rereadable(), "a stream is not asked");
        handle.take()
    });
    assert_eq!(again, 1);
    // The file starts again on the new source and takes its lines under the wide Scope.
    assert_eq!(s.files[0].held(), 0);
    assert_eq!(s.files[0].dropped(), 0);
    assert_eq!(new_rx.try_recv().ok(), None);
    new_tx.try_send(SourceEvent::Tail { lines: vec![tagged(1, "net", "a"), tagged(2, "chatty", "x")], generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    new_events_next(&mut s, 0);
    assert_eq!(held_text(&s.files[0]), vec![tagged(1, "net", "a"), tagged(2, "chatty", "x")]);
    // The stream keeps what it held, drops nothing more, and does not come back for `y`.
    assert_eq!((s.files[1].held(), s.files[1].dropped()), (1, 1));
    feed(&mut s.files[1], vec![tagged(5, "chatty", "later")]);
    assert_eq!((s.files[1].held(), s.files[1].dropped()), (2, 1));
}

/// Narrowing is the same for every kind of source: the lines held stay,
/// those outside are counted, and "Drop them now" drops them.
#[test]
fn narrowing_holds_then_drops_in_a_stream_as_in_a_file() {
    let mut scope = crate::scope::Scope::default();
    scope.set_value("module", "chatty", crate::filter::ValueState::Hide);
    let hide = Arc::new(scope.compile());
    let (mut file, _tx, _rx) = fake(100);
    let (_tx2, events) = async_channel::unbounded();
    let (commands, _rx2) = async_channel::unbounded();
    let mut logcat = LiveFile::new("logcat".into(), "phone".into(), Follow::Logcat(Default::default()), SourceHandle { events, commands }, IndexOptions::default(), 100);
    for f in [&mut file, &mut logcat] {
        feed(f, vec![tagged(1, "net", "a"), tagged(2, "chatty", "x"), "    at A.b".into(), tagged(3, "db", "b")]);
        f.set_scope(hide.clone());
        assert_eq!((f.held(), f.held_outside(), f.dropped()), (4, 2, 0), "{:?}", f.source_kind());
        assert_eq!(f.drop_outside(), 2);
        assert_eq!(held_text(f), vec![tagged(1, "net", "a"), tagged(3, "db", "b")]);
    }
    assert!(file.is_rereadable() && !logcat.is_rereadable());
}

/// Takes the one event waiting on the new source of file `i` and applies it.
fn new_events_next(s: &mut LiveSpace, i: usize) {
    let ev = s.files[i].handle.events.try_recv().unwrap();
    s.files[i].apply(ev, &Limits::default());
}

/// A batch of older lines shorter than asked still says the file's first
/// line was reached, whatever the Scope kept of it.
#[test]
fn a_backfill_the_scope_thins_still_tells_the_start_was_reached() {
    let mut f = scoped(100);
    feed(&mut f, vec![tagged(30, "net", "new")]);
    f.older_left = true;
    let older: Vec<String> = (0..4).map(|i| tagged(i, "chatty", "old")).chain([tagged(5, "net", "kept")]).collect();
    f.apply(SourceEvent::Backfill { lines: older, generation: 0, bytes: vec![] }, &Limits::default());
    assert_eq!(held_text(&f), vec![tagged(5, "net", "kept"), tagged(30, "net", "new")]);
    assert!(!f.older_left, "5 lines read, 99 asked: the start of the file");
    assert_eq!(f.dropped(), 4);
}

fn msgs(sp: &Space) -> Vec<String> {
    sp.parsed(0, sp.len()).iter().map(|r| r.message().to_string()).collect()
}

/// Two Devices: `api` on prod-1 and `payment` on prod-2, whose clock is
/// 1.2 s slow (multi-device-live-space: "Sửa thứ tự gửi/nhận").
fn skewed() -> LiveSpace {
    let (mut api, tx1, _rx1) = fake(100);
    api.device = "prod-1".into();
    api.name = "api".into();
    let (mut pay, tx2, _rx2) = fake(100);
    pay.name = "payment".into();
    pay.what = Follow::File("/srv/payment/app.log".into());
    // Merged by time: the Clock Offset orders the rows only there (row-order).
    let mut s = LiveSpace::new("checkout-prod".into(), Limits::default()).with_order(RowOrder::Time);
    s.add(api);
    s.add(pay);
    tx1.try_send(SourceEvent::Tail { lines: vec!["2026-12-08 10:42:07.112 INFO api POST /api/checkout".into()], generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    tx2.try_send(SourceEvent::Tail { lines: vec!["2026-12-08 10:42:05.980 INFO payment authorize start".into()], generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    s.pump();
    // The senders are dropped here: the files keep what they held.
    s
}

/// A line at second `sec` (and `ms`) of 10:00, saying `msg`.
fn at(sec: usize, ms: usize, msg: &str) -> String {
    format!("2026-12-08 10:00:{sec:02}.{ms:03} INFO {msg}")
}

fn tail(tx: &async_channel::Sender<SourceEvent>, lines: Vec<String>) {
    tx.try_send(SourceEvent::Tail { lines, generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
}

/// The key of the row saying `msg` (live-keep-place: the Main View keys its rows by it).
fn key_of(sp: &Space, msg: &str) -> (usize, Option<(u64, i64)>) {
    let n = msgs(sp).iter().position(|m| m == msg).unwrap_or_else(|| panic!("no {msg}: {:?}", msgs(sp)));
    (n, sp.row_key(n))
}

#[test]
fn a_rows_key_stays_while_rows_move_under_it() {
    let (app, tx_app, _rx1) = fake(10);
    let (mut wrk, tx_wrk, _rx2) = fake(10);
    wrk.name = "worker.log".into();
    wrk.what = Follow::File("/var/log/worker.log".into());
    // Merged by time: a line of the other file lands above the view (in Received it would come last).
    let mut s = LiveSpace::new("api".into(), Limits { window: 10, step: 10, full: 100 }).with_order(RowOrder::Time);
    // worker.log first: taking it out moves app.log to place 0.
    s.add(wrk);
    s.add(app);
    tail(&tx_app, (1..11).map(|i| at(i, 0, &format!("app {i}"))).collect());
    s.pump();
    let first = s.build(8, 2).unwrap();
    let (row, key) = key_of(&first, "app 8");
    assert!(key.is_some(), "a Live row has a key");
    assert_ne!(first.row_key(row), first.row_key(row + 1), "each line its own key");

    // A line of the other file sorts above: the space is built again, the row moves down, its key stays.
    tail(&tx_wrk, vec![at(5, 500, "wrk 1")]);
    s.pump();
    let merged = s.build(8, 2).unwrap();
    assert_eq!(key_of(&merged, "app 8"), (row + 1, key));

    // Past the Live Window: the oldest lines of app.log leave, the row moves up, its key stays.
    tail(&tx_app, (11..15).map(|i| at(i, 0, &format!("app {i}"))).collect());
    s.pump();
    let trimmed = s.build(8, 2).unwrap();
    assert!(!msgs(&trimmed).iter().any(|m| m == "app 1"), "the oldest left: {:?}", msgs(&trimmed));
    let (moved, same) = key_of(&trimmed, "app 8");
    assert!(moved < row + 1, "row {moved}, was {}", row + 1);
    assert_eq!(same, key);

    // An earlier file taken out: the keys of the other file's rows stay.
    let wrk_row = key_of(&trimmed, "wrk 1").1;
    assert_ne!(wrk_row.map(|k| k.0), key.map(|k| k.0), "a file of its own");
    s.remove(0);
    let alone = s.build(8, 2).unwrap();
    assert_eq!(key_of(&alone, "app 8").1, key);
    // The file shown alone keys its rows the same.
    let part = trimmed.alone(1).unwrap();
    assert_eq!(key_of(&part, "app 8").1, key);
}

#[test]
fn a_clock_offset_orders_the_rows_again_and_raw_time_puts_them_back() {
    let mut s = skewed();
    let before = s.build(8, 2).unwrap();
    assert_eq!(msgs(&before), vec!["payment authorize start", "api POST /api/checkout"]);
    assert_eq!((s.clock_offset("prod-2"), s.offset_for_row(1)), (0, 0));

    // +1.2 s on prod-2: its line is after the api's. Built again, not appended.
    let version = s.version;
    assert!(s.set_clock_offset("prod-2", 1200));
    assert_eq!(s.version, version + 1, "a build under way is not taken in");
    let after = s.build(8, 2).unwrap();
    assert_eq!(msgs(&after), vec!["api POST /api/checkout", "payment authorize start"]);
    assert_eq!(s.clock_offset("prod-2"), 1200);
    assert_eq!((s.offset_for_row(0), s.offset_for_row(1)), (0, 1200));
    // The row's time is the adjusted one: 10:42:05.980 + 1.2 s = 10:42:07.180.
    assert_eq!(after.own_time(1).unwrap() - after.own_time(0).unwrap(), 68_000);

    // "Giờ như trong file": the order of the files' own times, the offset kept.
    assert!(s.set_raw_time(true));
    assert!(!s.set_raw_time(true));
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["payment authorize start", "api POST /api/checkout"]);
    assert_eq!((s.clock_offset("prod-2"), s.offset_for_row(1)), (1200, 0));
    assert!(s.set_raw_time(false));
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["api POST /api/checkout", "payment authorize start"]);

    // Back to 0: the entry goes, and so does the offset.
    assert!(s.set_clock_offset("prod-2", 0));
    assert!(s.clock_offsets.is_empty());
    assert!(!s.set_clock_offset("prod-2", 0));
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["payment authorize start", "api POST /api/checkout"]);
}

#[test]
fn a_clock_offset_is_rounded_to_100_ms_and_kept_within_an_hour() {
    let mut s = skewed();
    s.set_clock_offset("prod-1", 1234);
    assert_eq!(s.clock_offset("prod-1"), 1200);
    s.set_clock_offset("prod-1", -1260);
    assert_eq!(s.clock_offset("prod-1"), -1300);
    s.set_clock_offset("prod-1", 99_999_999);
    assert_eq!(s.clock_offset("prod-1"), CLOCK_OFFSET_MAX_MS);
    s.set_clock_offset("prod-1", i64::MIN / 4);
    assert_eq!(s.clock_offset("prod-1"), -CLOCK_OFFSET_MAX_MS);
    // 40 ms rounds to 0: no entry.
    s.set_clock_offset("prod-1", 40);
    assert!(s.clock_offsets.is_empty());
    // Kept with the Log Space and given back when it opens again; a 0 is no entry.
    s.load_clock([("prod-2".to_string(), 1200), ("prod-1".to_string(), 0)].into(), true);
    assert_eq!(s.clock_offsets.len(), 1);
    assert!(s.raw_time);
}

#[test]
fn lines_that_come_later_are_placed_by_the_adjusted_time() {
    let (mut api, tx1, _rx1) = fake(100);
    api.device = "prod-1".into();
    api.name = "api".into();
    let (mut pay, tx2, _rx2) = fake(100);
    pay.name = "payment".into();
    pay.what = Follow::File("/srv/payment/app.log".into());
    let mut s = LiveSpace::new("checkout-prod".into(), Limits::default()).with_order(RowOrder::Time);
    s.add(api);
    s.add(pay);
    s.set_clock_offset("prod-2", 1200);
    tx1.try_send(SourceEvent::Tail { lines: vec!["2026-12-08 10:42:07.112 INFO api one".into()], generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    tx2.try_send(SourceEvent::Tail { lines: vec!["2026-12-08 10:42:05.980 INFO payment two".into()], generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    s.pump();
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["api one", "payment two"]);
    // 10:42:08.000 on prod-2 is 10:42:09.200: after an api line at 10:42:08.500.
    tx2.try_send(SourceEvent::Append { lines: vec!["2026-12-08 10:42:08.000 INFO payment four".into()], bytes: vec![], streams: None, arrival_ms: None }).unwrap();
    tx1.try_send(SourceEvent::Append { lines: vec!["2026-12-08 10:42:08.500 INFO api three".into()], bytes: vec![], streams: None, arrival_ms: None }).unwrap();
    s.pump();
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["api one", "payment two", "api three", "payment four"]);
}

#[test]
fn new_lines_are_added_to_the_last_build() {
    let (f, tx, _rx) = fake(100);
    let mut s = LiveSpace::new("prod-2".into(), Limits { window: 100, step: 10, full: 1000 });
    s.add(f);
    tx.try_send(SourceEvent::Tail { lines: lines(0, 3), generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    assert!(s.pump());
    let a = s.build(8, 2).unwrap();
    assert_eq!(a.len(), 3);
    tx.try_send(SourceEvent::Append { lines: lines(3, 5), bytes: vec![], streams: None, arrival_ms: None }).unwrap();
    s.pump();
    let b = s.build(8, 2).unwrap();
    assert_eq!(msgs(&b), vec!["api line 0", "api line 1", "api line 2", "api line 3", "api line 4"]);
    assert!(s.build(8, 2).is_none(), "nothing new");
}

#[test]
fn new_rows_are_the_lines_after_a_mark_even_after_a_clear_or_older_lines() {
    let (f, tx, _rx) = fake(100);
    let mut s = LiveSpace::new("prod-2".into(), Limits { window: 100, step: 10, full: 1000 });
    s.add(f);
    tx.try_send(SourceEvent::Tail { lines: lines(5, 8), generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    s.pump();
    s.build(8, 2);
    let mark: Vec<i64> = s.files.iter().map(|f| f.next_seq()).collect();
    // Older lines read back above do not count; the two that came after the mark do.
    tx.try_send(SourceEvent::Backfill { lines: lines(3, 5), generation: 0, bytes: vec![] }).unwrap();
    tx.try_send(SourceEvent::Append { lines: lines(8, 10), bytes: vec![], streams: None, arrival_ms: None }).unwrap();
    s.pump();
    let b = s.build(8, 2).unwrap();
    assert_eq!(b.len(), 7);
    assert_eq!(s.new_rows(&mark, None), vec![5, 6]);
    // After Clear, only what comes next is new.
    let mark: Vec<i64> = s.files.iter().map(|f| f.next_seq()).collect();
    s.clear();
    tx.try_send(SourceEvent::Append { lines: lines(10, 11), bytes: vec![], streams: None, arrival_ms: None }).unwrap();
    s.pump();
    s.build(8, 2);
    assert_eq!(s.new_rows(&mark, None), vec![0]);
}

#[test]
fn a_row_is_taken_as_its_line_and_found_again_after_lines_left() {
    let (f, tx, _rx) = fake(3);
    let mut s = LiveSpace::new("prod-2".into(), Limits { window: 3, step: 2, full: 10 });
    s.add(f);
    tx.try_send(SourceEvent::Tail { lines: lines(0, 3), generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    s.pump();
    s.build(8, 2);
    let (a, b) = (s.line_at(0, None).unwrap(), s.line_at(2, None).unwrap());
    assert_eq!((a.0, a.2, b.2), (0, 1, 3));
    // Two more lines push the first two out of the Live Window.
    tx.try_send(SourceEvent::Append { lines: lines(3, 5), bytes: vec![], streams: None, arrival_ms: None }).unwrap();
    s.pump();
    // Before the build, rows are still the last build's.
    assert_eq!(s.line_at(2, None), Some(b));
    let sp = s.build(8, 2).unwrap();
    assert_eq!(msgs(&sp), vec!["api line 2", "api line 3", "api line 4"]);
    assert_eq!(s.row_held(a.0, a.1, None), None, "line 0 left");
    assert_eq!(s.row_held(b.0, b.1, None), Some(0), "line 2 is the first row now");
}

#[test]
fn a_file_removed_since_the_build_has_no_place_now() {
    let mut s = LiveSpace::new("prod-2".into(), Limits::default());
    let mut txs = Vec::new();
    for _ in 0..3 {
        let (f, tx, rx) = fake(100);
        s.add(f);
        txs.push((tx, rx));
    }
    for (i, (tx, _)) in txs.iter().enumerate() {
        tx.try_send(SourceEvent::Tail { lines: lines(i * 10, i * 10 + 2), generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    }
    s.pump();
    s.build(8, 2);
    s.remove(1);
    assert_eq!((s.file_now(0), s.file_now(1), s.file_now(2)), (Some(0), None, Some(1)));
    s.build(8, 2);
    assert_eq!(s.file_now(1), Some(1), "counted from the new build");
}

#[test]
fn a_file_edited_to_another_path_keeps_its_place_but_not_its_lines() {
    let mut s = LiveSpace::new("prod-2".into(), Limits::default());
    let (a, tx_a, _ra) = fake(100);
    let (b, tx_b, rx_b) = fake(100);
    s.add(a);
    s.add(b);
    tx_a.try_send(SourceEvent::Tail { lines: lines(0, 2), generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    tx_b.try_send(SourceEvent::Tail { lines: lines(10, 13), generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    s.pump();
    s.build(8, 2);
    let before = s.files[1].next_seq();
    let (mut c, tx_c, _rc) = fake(100);
    c.name = "worker.log".into();
    c.what = Follow::File("/var/log/worker.log".into());
    assert_eq!(s.swap(1, c), Some("app.log".to_string()));
    assert!(rx_b.try_recv().is_ok_and(|x| x == SourceCommand::Close), "the old file stops being followed");
    assert_eq!(s.files.len(), 2);
    assert_eq!(s.files[1].name, "worker.log", "in the old file's place");
    // The last build's rows of the old file are no line of the new one; the other file's are.
    let rows: Vec<_> = (0..5).map(|r| s.line_at(r, None).map(|l| l.0)).collect();
    assert_eq!(rows.iter().filter(|x| **x == Some(1)).count(), 0, "{rows:?}");
    assert_eq!(rows.iter().filter(|x| **x == Some(0)).count(), 2, "{rows:?}");
    assert_eq!(s.same_file(1), None);
    tx_c.try_send(SourceEvent::Tail { lines: lines(20, 21), generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    s.pump();
    let sp = s.build(8, 2).unwrap();
    assert_eq!(sp.len(), 3, "the old file's lines went");
    assert_eq!(s.same_file(1), Some(1), "after the build its rows are its own");
    assert_eq!(s.files[1].next_seq(), before + 1, "places go on from the old file's");
}

#[test]
fn a_new_starting_time_reads_the_same_file_again() {
    let (f, tx, rx) = fake(100);
    let mut s = LiveSpace::new("prod-2".into(), Limits::default());
    s.add(f);
    tx.try_send(SourceEvent::Tail { lines: lines(0, 3), generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    s.pump();
    s.build(8, 2);
    let line = s.line_at(0, None).unwrap();
    let (tx2, events) = async_channel::unbounded();
    let (commands, _rx2) = async_channel::unbounded();
    assert!(s.reread(0, SourceHandle { events, commands }));
    assert!(rx.try_recv().is_ok_and(|x| x == SourceCommand::Close), "the old source closes");
    assert_eq!(s.line_at(0, None).map(|l| l.0), Some(0), "still the same file");
    tx2.try_send(SourceEvent::Tail { lines: lines(0, 5), generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    s.pump();
    let sp = s.build(8, 2).unwrap();
    assert_eq!(sp.len(), 5, "read again from scratch");
    assert_eq!(s.row_held(line.0, line.1, None), None, "a line held before is no longer held: a Bookmark keeps it so");
}

#[test]
fn a_glob_edit_adds_before_it_takes_out() {
    let mut s = LiveSpace::new("prod-3".into(), Limits::default());
    let (a, _ta, _ra) = fake(100);
    s.add(a);
    let (b, _tb, _rb) = fake(100);
    let mut b = b;
    b.name = "b.log".into();
    // The only file goes, a new one comes: the space is never left empty.
    assert_eq!(s.regroup(vec![b], vec![0]), vec!["app.log".to_string()]);
    assert_eq!(s.files.iter().map(|f| f.name.clone()).collect::<Vec<_>>(), vec!["b.log".to_string()]);
    // Nothing comes: the last file stays.
    assert!(s.regroup(Vec::new(), vec![0]).is_empty());
    assert_eq!(s.files.len(), 1);
}

#[test]
fn paused_lines_wait_and_clear_drops_what_is_held() {
    let (f, tx, rx) = fake(100);
    let mut s = LiveSpace::new("prod-2".into(), Limits::default());
    s.add(f);
    tx.try_send(SourceEvent::Tail { lines: lines(0, 2), generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    s.pump();
    s.build(8, 2);
    s.pause();
    tx.try_send(SourceEvent::Append { lines: lines(2, 6), bytes: vec![], streams: None, arrival_ms: None }).unwrap();
    s.pump();
    assert_eq!(s.waiting(), 4);
    assert!(s.build(8, 2).is_none(), "the view does not change while Paused");
    s.resume();
    // What waited is applied by the next pump.
    s.pump();
    assert_eq!(s.build(8, 2).unwrap().len(), 6);
    assert_eq!(s.clear(), 6);
    assert_eq!(s.build(8, 2).unwrap().len(), 0);
    assert_eq!(rx.try_recv().unwrap(), SourceCommand::Clear);
    assert!(matches!(s.files[0].top(&s.limits), Top::Cleared { freed: 6, .. }));
    tx.try_send(SourceEvent::Append { lines: lines(6, 7), bytes: vec![], streams: None, arrival_ms: None }).unwrap();
    s.pump();
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["api line 6"]);
}

/// After a Clear the Live Window still holds, also when Load more had made it wider.
#[test]
fn a_cleared_file_keeps_to_the_live_window() {
    for more in [false, true] {
        let (f, tx, _rx) = fake(10);
        let mut s = LiveSpace::new("prod-2".into(), Limits { window: 10, step: 5, full: 100 });
        s.add(f);
        tail(&tx, lines(0, 10));
        s.pump();
        if more {
            s.files[0].older_left = true;
            assert_eq!(s.load_more(None), (1, 0));
        }
        assert_eq!(s.clear(), 10);
        append(&tx, lines(10, 20));
        s.pump();
        assert_eq!(s.files[0].held(), 10);
        assert!(matches!(s.files[0].top(&s.limits), Top::Cleared { freed: 10, left: false, .. }));
        for from in (20..200).step_by(4) {
            append(&tx, lines(from, from + 4));
            s.pump();
            assert!(s.files[0].held() <= 11, "{} lines held", s.files[0].held());
        }
        assert_eq!(msgs(&s.build(8, 2).unwrap()).last().unwrap(), "api line 199");
        assert_eq!(arrived(&s).len(), s.files[0].held());
        assert!(matches!(s.files[0].top(&s.limits), Top::Cleared { freed: 10, left: true, .. }));
    }
}

/// Lines the Scope does not keep are neither stored nor counted as waiting while Paused
/// (openspec `main-view-scope` 6.4), and what waited is not judged again on Resume.
#[test]
fn paused_lines_the_scope_drops_do_not_wait_and_are_not_counted() {
    let (f, tx, _rx) = fake(100);
    let mut s = LiveSpace::new("prod-2".into(), Limits::default());
    s.add(f);
    let mut scope = crate::scope::Scope::default();
    scope.set_value("module", "chatty", crate::filter::ValueState::Hide);
    s.set_scope(Arc::new(scope.compile()));
    s.pause();
    tx.try_send(SourceEvent::Append { lines: vec![tagged(1, "net", "a"), tagged(2, "chatty", "noise"), "    at A.b".into(), tagged(3, "db", "b")], bytes: vec![], streams: None, arrival_ms: None }).unwrap();
    s.pump();
    // The chatty line and its trace do not wait; they count as dropped.
    assert_eq!(s.waiting(), 2);
    assert_eq!(s.files[0].dropped(), 2);
    s.resume();
    s.pump();
    assert_eq!((s.files[0].held(), s.files[0].dropped()), (2, 2), "not judged a second time");
    assert_eq!(held_text(&s.files[0]), vec![tagged(1, "net", "a"), tagged(3, "db", "b")]);
}

/// A source faster than the user (architecture-review 01): what waits while Paused is held to the
/// Live Window, what left is counted, and Resume shows the newest lines under a Break that says so.
#[test]
fn what_waits_while_paused_is_held_to_the_live_window_and_what_left_is_counted() {
    let (mut s, tx, tx_quiet, a, _) = received(10);
    tail(&tx, lines(0, 10));
    tail(&tx_quiet, lines(0, 2));
    s.pump();
    s.build(8, 2);
    s.pause();
    append(&tx_quiet, lines(2, 4));
    for from in (10..210).step_by(4) {
        append(&tx, lines(from, from + 4));
        s.pump();
        assert!(s.files[0].waiting <= 10, "{} lines wait", s.files[0].waiting);
    }
    // Each file has its own Live Window: the busy one pushes none of the quiet one's out.
    assert_eq!((s.files[0].waiting, s.files[1].waiting, s.waiting(), s.left_waiting()), (10, 2, 12, 190));
    assert_eq!(s.files[0].held(), 10);
    assert!(s.build(8, 2).is_none(), "the view does not change while Paused");
    s.resume();
    // The source goes on: one more line is there already when the next pump runs.
    append(&tx, lines(210, 211));
    s.pump();
    assert_eq!((s.files[0].held(), s.files[1].held(), s.left_waiting()), (11, 4, 0));
    let newest: Vec<String> = (200..211).map(|i| format!("api line {i}")).collect();
    let sp = s.build(8, 2).unwrap();
    assert_eq!(msgs(&sp).into_iter().filter(|m| newest.contains(m)).collect::<Vec<_>>(), newest);
    let breaks = s.break_rows(&sp);
    assert_eq!(breaks.values().map(String::as_str).collect::<Vec<_>>(), ["prod-2:/var/log/app.log · 190 older lines left the Live Window"]);
    let row = *breaks.keys().next().unwrap();
    assert_eq!(msgs(&sp)[row], "api line 200", "above the oldest line that waited");
    assert_eq!(s.files[0].top(&s.limits), Top::Left);
    // Places only grow: line 0 of the ten that went is not line 200's.
    assert!(arrived(&s).contains(&(a, 10)) && !arrived(&s).contains(&(a, 0)));
    assert_eq!(arrived(&s).len(), 15);
}

/// With room in the Live Window the lines held before Pause stay, and the count stands between them
/// and those that waited; a Break just below the lines that left joins it.
#[test]
fn the_count_of_lines_that_left_while_paused_stands_where_they_were() {
    let (f, tx, _rx) = fake(10);
    let mut s = LiveSpace::new("prod-2".into(), Limits { window: 10, step: 5, full: 100 });
    s.add(f);
    tail(&tx, lines(0, 1));
    s.pump();
    s.pause();
    append(&tx, lines(1, 11));
    tx.try_send(SourceEvent::Break { kind: BreakKind::Rotated }).unwrap();
    append(&tx, lines(11, 21));
    s.pump();
    assert_eq!((s.waiting(), s.left_waiting()), (10, 10));
    s.resume();
    s.pump();
    let sp = s.build(8, 2).unwrap();
    assert_eq!(msgs(&sp), [0].into_iter().chain(11..21).map(|i| format!("api line {i}")).collect::<Vec<_>>());
    let breaks = s.break_rows(&sp);
    assert_eq!(breaks.keys().copied().collect::<Vec<_>>(), [1]);
    assert!(breaks[&1].starts_with("prod-2:/var/log/app.log · 10 older lines left the Live Window · ") && breaks[&1].contains("rotated"), "{breaks:?}");
    assert_eq!(s.files[0].top(&s.limits), Top::Start, "the first line is still held");
}

/// Lines that left between those held: the Remote Cache does not take them for lines next to each
/// other, so a Dormant tab does not work out a wrong place for its oldest line.
#[test]
fn a_gap_after_a_pause_is_a_gap_in_the_remote_cache() {
    let root = TempDir::new("pause-gap");
    let (f, tx, _rx) = cached_fake(10, &root.0);
    let mut s = LiveSpace::new("a".into(), Limits { window: 10, step: 5, full: 100 });
    s.add(f);
    let mut end = 0;
    let mut batch = |s: &mut LiveSpace, from: usize, to: usize| {
        let l = lines(from, to);
        let bytes: Vec<u32> = l.iter().map(|x| x.len() as u32 + 1).collect();
        end += bytes.iter().map(|&n| u64::from(n)).sum::<u64>();
        tx.try_send(SourceEvent::Append { lines: l, bytes, streams: None, arrival_ms: None }).unwrap();
        tx.try_send(SourceEvent::Checkpoint { generation: 0, inode: Some(3), server_end: end, head_hash: 1, tail_hash: 2 }).unwrap();
        s.pump();
        end
    };
    batch(&mut s, 0, 1);
    assert_eq!(s.files[0].resume_point().unwrap().held_start(), Some(0));
    s.pause();
    batch(&mut s, 1, 9);
    let end = batch(&mut s, 9, 31);
    s.resume();
    s.pump();
    assert_eq!(held_text(&s.files[0]), [lines(0, 1), lines(21, 31)].concat());
    let resume = s.files[0].resume_point().unwrap();
    assert_eq!((resume.server_end(), resume.held_start()), (end, None), "it reads on from the newest line, and says no place for the oldest");
}

#[test]
fn load_more_goes_on_into_rotated_files_and_breaks_name_their_own_file() {
    let (f, tx, rx) = fake(10);
    let mut s = LiveSpace::new("prod-2".into(), Limits { window: 10, step: 2, full: 20 });
    s.add(f);
    tx.try_send(SourceEvent::Tail { lines: lines(4, 6), generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    tx.try_send(SourceEvent::EarlierAvailable(Some(EarlierFile::new("app.log.1", 60, false)))).unwrap();
    s.pump();
    assert_eq!(s.files[0].top(&s.limits), Top::Generation { top: "app.log".into(), next: EarlierFile::new("app.log.1", 60, false) });
    // Load more reads on into app.log.1, here in part: Load more again reads the rest.
    assert_eq!(s.load_more(None), (1, 0));
    assert_eq!(rx.try_recv().unwrap(), SourceCommand::SetWindow(4));
    tx.try_send(SourceEvent::Earlier { start: Some(EarlierStart::new("app.log.1", None)), lines: lines(2, 4), bytes: vec![], last_line_no: Some(3), reached_start: false }).unwrap();
    tx.try_send(SourceEvent::EarlierAvailable(None)).unwrap();
    s.pump();
    assert_eq!(s.files[0].top(&s.limits), Top::Left);
    assert_eq!(s.files[0].top_file(), "app.log.1");
    assert_eq!(s.load_more(None), (1, 0));
    assert_eq!(rx.try_recv().unwrap(), SourceCommand::SetWindow(6));
    tx.try_send(SourceEvent::Earlier { start: None, lines: lines(1, 2), bytes: vec![], last_line_no: None, reached_start: true }).unwrap();
    tx.try_send(SourceEvent::EarlierAvailable(Some(EarlierFile::new("app.log.2", 30, false)))).unwrap();
    s.pump();
    // The top names the file of the oldest line held, app.log.1, not app.log.
    assert_eq!(s.files[0].top(&s.limits), Top::Generation { top: "app.log.1".into(), next: EarlierFile::new("app.log.2", 30, false) });
    // app.log.2 above: its Break says the lines below are app.log.1's.
    assert_eq!(s.load_more(None), (1, 0));
    tx.try_send(SourceEvent::Earlier { start: Some(EarlierStart::new("app.log.2", None)), lines: lines(0, 1), bytes: vec![], last_line_no: Some(1), reached_start: true }).unwrap();
    tx.try_send(SourceEvent::EarlierAvailable(None)).unwrap();
    s.pump();
    assert_eq!(s.files[0].top(&s.limits), Top::Start);
    let b = &s.files[0].breaks;
    assert!(b[&1].ends_with("app.log.2 ends here; the lines below are app.log.1"), "{b:?}");
    assert!(b[&4].ends_with("app.log.1 ends here; the lines below are app.log"), "{b:?}");
    assert_eq!(msgs(&s.build(8, 2).unwrap())[0], "api line 0");
}

#[test]
fn load_more_reads_older_lines_above() {
    let (f, tx, rx) = fake(3);
    let mut s = LiveSpace::new("prod-2".into(), Limits { window: 3, step: 2, full: 10 });
    s.add(f);
    tx.try_send(SourceEvent::Tail { lines: lines(5, 8), generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    tx.try_send(SourceEvent::Break { kind: BreakKind::LeftWindow }).unwrap();
    s.pump();
    s.build(8, 2);
    assert_eq!(s.files[0].top(&s.limits), Top::Left);
    assert_eq!(s.load_more(None), (1, 0));
    assert_eq!(rx.try_recv().unwrap(), SourceCommand::SetWindow(5));
    assert_eq!(s.files[0].top(&s.limits), Top::Loading { want: 2, got: 0 });
    tx.try_send(SourceEvent::Backfill { lines: lines(3, 5), generation: 0, bytes: vec![] }).unwrap();
    s.pump();
    assert_eq!(msgs(&s.build(8, 2).unwrap())[0], "api line 3");
    assert_eq!(s.files[0].top(&s.limits), Top::Extended);
    // New lines no longer push the older ones out; Back to Live Window does.
    tx.try_send(SourceEvent::Append { lines: lines(8, 9), bytes: vec![], streams: None, arrival_ms: None }).unwrap();
    s.pump();
    assert_eq!(s.build(8, 2).unwrap().len(), 6);
    let (tx2, events) = async_channel::unbounded();
    let (commands, _rx2) = async_channel::unbounded();
    let mut new = Some(SourceHandle { events, commands });
    s.back_to_window(|_| new.take());
    assert_eq!(rx.try_recv().unwrap(), SourceCommand::Close);
    tx2.try_send(SourceEvent::Tail { lines: lines(6, 9), generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    s.pump();
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["api line 6", "api line 7", "api line 8"]);
    assert_eq!(s.files[0].window, 3);
}

#[test]
fn a_file_opened_at_its_end_loads_more_and_still_keeps_a_whole_live_window() {
    let (f, tx, rx) = fake(10);
    let mut s = LiveSpace::new("prod-2".into(), Limits { window: 10, step: 3, full: 100 });
    s.add(f);
    // Live starts at the end: no line, older ones on the Device.
    tx.try_send(SourceEvent::Tail { lines: vec![], generation: 0, bytes: vec![], end_offset: 4096 }).unwrap();
    tx.try_send(SourceEvent::Break { kind: BreakKind::LeftWindow }).unwrap();
    tx.try_send(SourceEvent::Append { lines: lines(100, 102), bytes: vec![], streams: None, arrival_ms: None }).unwrap();
    s.pump();
    s.build(8, 2);
    assert_eq!(s.files[0].top(&s.limits), Top::Left);
    assert!(s.can_load_more());
    assert_eq!(s.load_more(None), (1, 0));
    assert_eq!(rx.try_recv().unwrap(), SourceCommand::SetWindow(5));
    tx.try_send(SourceEvent::Backfill { lines: lines(97, 100), generation: 0, bytes: vec![] }).unwrap();
    s.pump();
    assert_eq!(msgs(&s.build(8, 2).unwrap())[0], "api line 97");
    // Lines that come next push the oldest out only past the Live Window.
    tx.try_send(SourceEvent::Append { lines: lines(102, 112), bytes: vec![], streams: None, arrival_ms: None }).unwrap();
    s.pump();
    assert_eq!(s.build(8, 2).unwrap().len(), 10);
}

#[test]
fn a_build_prepared_before_a_change_is_not_taken_in() {
    let (f, tx, _rx) = fake(100);
    let mut s = LiveSpace::new("prod-2".into(), Limits::default());
    s.add(f);
    tx.try_send(SourceEvent::Tail { lines: lines(0, 3), generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    s.pump();
    let p = s.prepare(8, 2).unwrap();
    // Renamed (on the UI thread) while the build was made.
    s.version += 1;
    assert!(s.rename(None, "other".into()));
    assert!(s.commit(p).is_none());
    let p = s.prepare(8, 2).unwrap();
    assert_eq!(s.commit(p).unwrap().len(), 3);
    assert!(s.prepare(8, 2).is_none(), "nothing new");
}

#[test]
fn pause_drops_the_build_a_worker_made_and_holds_the_lines_it_pumped() {
    let (f, tx, _rx) = fake(100);
    let mut s = LiveSpace::new("prod-2".into(), Limits::default());
    s.add(f);
    tx.try_send(SourceEvent::Tail { lines: lines(0, 2), generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    s.pump();
    s.build(8, 2);
    // A worker pumps two lines and takes what to build from them...
    tx.try_send(SourceEvent::Append { lines: lines(2, 4), bytes: vec![], streams: None, arrival_ms: None }).unwrap();
    assert!(s.pump());
    let plan = s.plan().unwrap();
    // ...and Pause comes (on the UI thread) while it builds, out of the lock.
    s.version += 1;
    s.pause();
    let p = plan.build(8, 2);
    assert_eq!(p.space.len(), 4, "the worker built the lines it pumped");
    assert!(s.commit(p).is_none(), "Pause does not take in the lines pumped before it");
    // While Paused nothing builds them, more lines or not.
    tx.try_send(SourceEvent::Append { lines: lines(4, 5), bytes: vec![], streams: None, arrival_ms: None }).unwrap();
    s.pump();
    assert!(s.plan().is_none());
    assert_eq!(s.waiting(), 1);
    // Resume: the next pump and build show them all.
    s.resume();
    s.pump();
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["api line 0", "api line 1", "api line 2", "api line 3", "api line 4"]);
}

#[test]
fn following_a_file_again_changes_nothing() {
    let (f, _tx, _rx) = fake(100);
    let mut s = LiveSpace::new("prod-2".into(), Limits::default());
    s.add(f);
    s.format = Some(crate::log_format::FormatChoice::AutoDetect);
    let p = s.prepare(8, 2).unwrap();
    let version = s.version;
    // The same file again: it is followed here already, and nothing joins.
    assert!(s.follows("prod-2", &Follow::File("/var/log/app.log".into())));
    assert!(!s.follows("prod-3", &Follow::File("/var/log/app.log".into())));
    s.join(Vec::new(), true);
    assert_eq!(s.version, version, "the space is not changed");
    assert_eq!(s.format, Some(crate::log_format::FormatChoice::AutoDetect), "its Log Format stays");
    assert!(s.commit(p).is_some(), "a build under way is still taken in");
    // Another file joins: the space changes.
    let (mut g, _tx2, _rx2) = fake(100);
    g.what = Follow::File("/var/log/worker.log".into());
    let version = s.version;
    let p = s.prepare(8, 2);
    s.join(vec![g], true);
    assert_eq!(s.version, version + 1);
    assert_eq!(s.files.len(), 2);
    assert!(p.is_none_or(|p| s.commit(p).is_none()));
}

#[test]
fn a_source_files_log_format_is_kept_by_the_files_name_and_the_whole_space_ignores_it() {
    use crate::log_format::FormatChoice;
    let (f, _tx, _rx) = fake(100);
    let (mut g, _tx2, _rx2) = fake(100);
    g.what = Follow::File("/var/log/worker.log".into());
    let mut s = LiveSpace::new("prod-2".into(), Limits::default());
    s.add(f);
    s.add(g);
    assert_eq!(s.files[1].format_key(), "worker.log");
    s.format = Some(FormatChoice::AutoDetect);
    s.apply_format();
    let reading = s.reading_format_id();
    // Set by name; the Log Space still reads with its own Log Format.
    assert!(s.set_source_format("worker.log", FormatChoice::Format("fmt-worker".into())));
    assert!(!s.set_source_format("worker.log", FormatChoice::Format("fmt-worker".into())), "the same again changes nothing");
    s.apply_format();
    assert_eq!(s.reading_format_id(), reading);
    assert_eq!(s.format, Some(FormatChoice::AutoDetect));
    assert_eq!(s.source_format_of(1), Some(&FormatChoice::Format("fmt-worker".into())));
    assert_eq!(s.source_format_of(0), None);
    // The file leaves: its entry goes with it.
    assert!(s.remove(1).is_some());
    assert!(s.source_formats.is_empty());
}

#[test]
fn a_trim_past_the_live_window_happens_in_the_pump() {
    let (f, tx, _rx) = fake(10);
    let mut s = LiveSpace::new("prod-2".into(), Limits { window: 10, step: 5, full: 100 });
    s.add(f);
    tx.try_send(SourceEvent::Tail { lines: lines(0, 10), generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    s.pump();
    s.build(8, 2);
    tx.try_send(SourceEvent::Append { lines: lines(10, 25), bytes: vec![], streams: None, arrival_ms: None }).unwrap();
    assert!(s.pump());
    // The pump left the Live Window's lines; the build shows them.
    assert_eq!(s.files[0].held(), 10);
    let p = s.prepare(8, 2).unwrap();
    let sp = s.commit(p).unwrap();
    assert_eq!(msgs(&sp).first().map(String::as_str), Some("api line 15"));
    assert_eq!(sp.len(), 10);
}

// ----- Row Order (openspec `row-order`): the order the lines came in, and Received

fn append(tx: &async_channel::Sender<SourceEvent>, lines: Vec<String>) {
    tx.try_send(SourceEvent::Append { lines, bytes: vec![], streams: None, arrival_ms: None }).unwrap();
}

fn backfill(tx: &async_channel::Sender<SourceEvent>, lines: Vec<String>) {
    tx.try_send(SourceEvent::Backfill { lines, generation: 0, bytes: vec![] }).unwrap();
}

/// A Live Log Space in Received (its default) of `app.log` and `worker.log`,
/// with the sender of each one's source, and the uid of each.
fn received(window: usize) -> (LiveSpace, async_channel::Sender<SourceEvent>, async_channel::Sender<SourceEvent>, u64, u64) {
    let (app, tx_app, _r1) = fake(window);
    let (mut wrk, tx_wrk, _r2) = fake(window);
    wrk.name = "worker.log".into();
    wrk.what = Follow::File("/var/log/worker.log".into());
    let mut s = LiveSpace::new("api".into(), Limits { window, step: 10, full: 1000 });
    s.add(app);
    s.add(wrk);
    let (a, w) = (s.files[0].uid, s.files[1].uid);
    (s, tx_app, tx_wrk, a, w)
}

/// The order the lines came in, as a list.
fn arrived(s: &LiveSpace) -> Vec<(u64, i64)> {
    s.arrived.iter().copied().collect()
}

#[test]
fn a_live_space_starts_in_received_and_keeps_only_orders_it_can_have() {
    let mut s = LiveSpace::new("api".into(), Limits::default());
    assert_eq!(s.order, RowOrder::Received);
    // Auto is for a Static Log Space.
    assert!(!s.set_row_order(RowOrder::Auto));
    assert!(!s.set_row_order(RowOrder::Received), "the same order changes nothing");
    s.load_order(RowOrder::Auto);
    assert_eq!(s.order, RowOrder::Received);
    s.load_order(RowOrder::File);
    assert_eq!(s.order, RowOrder::File);
    let version = s.version;
    assert!(s.set_row_order(RowOrder::Time));
    assert_eq!((s.order, s.version, s.rebuild), (RowOrder::Time, version + 1, true));
}

#[test]
fn received_adds_a_lagging_devices_line_at_the_end_without_building_the_space_again() {
    let (mut s, tx_app, tx_wrk, a, w) = received(100);
    tail(&tx_app, vec![at(1, 0, "app 1"), at(2, 0, "app 2")]);
    s.pump();
    let first = s.build(8, 2).unwrap();
    assert_eq!(msgs(&first), vec!["app 1", "app 2"]);
    // worker.log's line is 10:00:01.500: by time it goes between the two; as received it goes last.
    append(&tx_wrk, vec![at(1, 500, "wrk 1")]);
    s.pump();
    let next = s.build(8, 2).unwrap();
    assert_eq!(msgs(&next), vec!["app 1", "app 2", "wrk 1"]);
    assert_eq!(next.lineage(), first.lineage(), "added to the last build: no rebuild");
    assert_eq!(arrived(&s), vec![(a, 0), (a, 1), (w, 0)]);
    // The row keeps the key of its line.
    assert_eq!(next.row_key(2), Some((w, 0)));
    // The same lag in Time is a space built again, with the line in its place.
    assert!(s.set_row_order(RowOrder::Time));
    let by_time = s.build(8, 2).unwrap();
    assert_eq!(msgs(&by_time), vec!["app 1", "wrk 1", "app 2"]);
    assert_ne!(by_time.lineage(), next.lineage());
}

#[test]
fn a_tick_is_sorted_by_its_own_time_then_by_file_and_goes_after_every_row() {
    let (mut s, tx_app, tx_wrk, _a, _w) = received(100);
    tail(&tx_app, vec![at(1, 0, "app 1")]);
    s.pump();
    let first = s.build(8, 2).unwrap();
    // One tick: app at :03, worker at :02.900 and at :03 too. The worker's earlier line comes
    // first; the equal times keep the file order (app.log before worker.log).
    append(&tx_app, vec![at(3, 0, "app 3")]);
    append(&tx_wrk, vec![at(3, 0, "wrk 3"), at(2, 900, "wrk 2.9")]);
    s.pump();
    let next = s.build(8, 2).unwrap();
    assert_eq!(msgs(&next), vec!["app 1", "wrk 2.9", "app 3", "wrk 3"]);
    assert_eq!(next.lineage(), first.lineage());
    // Its lines are in the sequence in that order.
    let keys: Vec<Option<(u64, i64)>> = (0..4).map(|n| next.row_key(n)).collect();
    assert_eq!(keys.iter().map(|k| k.map(|k| k.0)).collect::<Vec<_>>(), vec![Some(s.files[0].uid), Some(s.files[1].uid), Some(s.files[0].uid), Some(s.files[1].uid)]);
    assert_eq!(arrived(&s).len(), 4);
}

#[test]
fn the_order_lines_came_in_is_kept_in_time_and_found_again_in_received() {
    let (mut s, tx_app, tx_wrk, _a, _w) = received(100);
    tail(&tx_app, vec![at(1, 0, "app 1"), at(3, 0, "app 3")]);
    s.pump();
    s.build(8, 2);
    append(&tx_wrk, vec![at(2, 0, "wrk 2")]);
    s.pump();
    let received = msgs(&s.build(8, 2).unwrap());
    assert_eq!(received, vec!["app 1", "app 3", "wrk 2"]);
    // In Time the lines still arrive, and are recorded.
    assert!(s.set_row_order(RowOrder::Time));
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["app 1", "wrk 2", "app 3"]);
    append(&tx_app, vec![at(4, 0, "app 4")]);
    append(&tx_wrk, vec![at(3, 500, "wrk 3.5")]);
    s.pump();
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["app 1", "wrk 2", "app 3", "wrk 3.5", "app 4"]);
    // Back: the rows come in the order the lines came, the Time ones included.
    assert!(s.set_row_order(RowOrder::Received));
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["app 1", "app 3", "wrk 2", "wrk 3.5", "app 4"]);
    // One file after another.
    assert!(s.set_row_order(RowOrder::File));
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["app 1", "app 3", "app 4", "wrk 2", "wrk 3.5"]);
    // The files listed in another order: worker.log first. It builds again, and the keys stay on their lines.
    assert!(s.set_listed(vec![1, 0]));
    let listed = s.build(8, 2).unwrap();
    assert_eq!(msgs(&listed), vec!["wrk 2", "wrk 3.5", "app 1", "app 3", "app 4"]);
    // The same listing changes nothing; one that is not each place once is the order held.
    assert!(!s.set_listed(vec![1, 0]));
    assert!(s.set_listed(vec![1, 1]));
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["app 1", "app 3", "app 4", "wrk 2", "wrk 3.5"]);
    // In another Row Order the listing is kept and does not move the rows.
    assert!(s.set_listed(vec![1, 0]));
    assert!(s.set_row_order(RowOrder::Received));
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["app 1", "app 3", "wrk 2", "wrk 3.5", "app 4"]);
}

#[test]
fn two_pumps_before_a_build_keep_each_ticks_own_order() {
    let (mut s, tx_app, tx_wrk, _a, _w) = received(100);
    tail(&tx_app, vec![at(5, 0, "app 5")]);
    s.pump();
    s.build(8, 2);
    // Two pumps, then one build (the first was not taken in): the lines of
    // the second tick are not sorted in among those of the first.
    append(&tx_app, vec![at(7, 0, "app 7")]);
    s.pump();
    append(&tx_wrk, vec![at(6, 0, "wrk 6")]);
    s.pump();
    let sp = s.build(8, 2).unwrap();
    assert_eq!(msgs(&sp), vec!["app 5", "app 7", "wrk 6"]);
    // Built again from the sequence, the same.
    s.set_row_order(RowOrder::Time);
    s.set_row_order(RowOrder::Received);
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["app 5", "app 7", "wrk 6"]);
}

/// The rows of `sp` as (message, key of the line), to compare two builds.
fn rows_of(sp: &Space) -> Vec<(String, Option<(u64, i64)>)> {
    msgs(sp).into_iter().enumerate().map(|(n, m)| (m, sp.row_key(n))).collect()
}

/// A build made from scratch of what `s` holds now (not taken in).
fn from_scratch(s: &mut LiveSpace) -> Arc<Space> {
    let was = s.rebuild;
    s.rebuild = true;
    let p = s.prepare(8, 2).unwrap();
    s.rebuild = was;
    p.space
}

#[test]
fn several_pumps_before_a_build_in_received_add_to_the_last_build_and_equal_a_full_one() {
    let (mut s, tx_app, tx_wrk, _a, _w) = received(1000);
    tail(&tx_app, vec![at(1, 0, "app 1")]);
    s.pump();
    let first = s.build(8, 2).unwrap();
    // Three pumps, one build.
    append(&tx_app, vec![at(7, 0, "app 7")]);
    s.pump();
    append(&tx_wrk, vec![at(6, 0, "wrk 6"), at(6, 500, "wrk 6.5")]);
    s.pump();
    append(&tx_app, vec![at(2, 0, "app 2")]);
    s.pump();
    assert!(s.ticks > 1);
    let full = from_scratch(&mut s);
    let next = s.build(8, 2).unwrap();
    assert_eq!(next.lineage(), first.lineage(), "added to the last build, not built again");
    assert_eq!(msgs(&next), vec!["app 1", "app 7", "wrk 6", "wrk 6.5", "app 2"]);
    assert_eq!(rows_of(&next), rows_of(&full));
    assert_eq!(next.len(), full.len());
}

#[test]
fn file_order_adds_the_last_files_new_lines_and_equals_a_full_build() {
    let (mut s, tx_app, tx_wrk, _a, _w) = received(1000);
    assert!(s.set_row_order(RowOrder::File));
    tail(&tx_app, vec![at(1, 0, "app 1")]);
    s.pump();
    let first = s.build(8, 2).unwrap();
    // worker.log is listed last and had no line: its new lines go after the rows.
    append(&tx_wrk, vec![at(2, 0, "wrk 2")]);
    s.pump();
    let second = s.build(8, 2).unwrap();
    assert_eq!(second.lineage(), first.lineage());
    assert_eq!(msgs(&second), vec!["app 1", "wrk 2"]);
    // More in the last file: still added.
    append(&tx_wrk, vec![at(3, 0, "wrk 3"), at(3, 100, "wrk 3.1")]);
    s.pump();
    let full = from_scratch(&mut s);
    let third = s.build(8, 2).unwrap();
    assert_eq!(third.lineage(), first.lineage());
    assert_eq!(rows_of(&third), rows_of(&full));
    // A line in a file before the last one with lines goes in the middle: built again.
    append(&tx_app, vec![at(4, 0, "app 4")]);
    s.pump();
    let full = from_scratch(&mut s);
    let fourth = s.build(8, 2).unwrap();
    assert_ne!(fourth.lineage(), first.lineage());
    assert_eq!(msgs(&fourth), vec!["app 1", "app 4", "wrk 2", "wrk 3", "wrk 3.1"]);
    assert_eq!(rows_of(&fourth), rows_of(&full));
}

#[test]
fn by_time_each_row_is_followed_past_lines_that_left_and_lines_that_came_in_among_them() {
    let (mut s, tx_app, tx_wrk, _, _) = received(10);
    s.set_row_order(RowOrder::Time);
    tail(&tx_app, (1..11).map(|i| at(i, 0, &format!("app {i}"))).collect());
    append(&tx_wrk, vec![at(3, 500, "wrk 1"), at(4, 500, "wrk 2")]);
    s.pump();
    let mut before = s.build(8, 2).unwrap();
    // wrk is behind: its lines come in among app's; app's trims come at some of the batches.
    let (mut trims, mut among) = (0, 0);
    for k in 0..12 {
        append(&tx_app, vec![at(11 + k, 0, &format!("app {}", 11 + k))]);
        append(&tx_wrk, vec![at(5 + k, 500, &format!("wrk {}", 3 + k)), at(5 + k, 600, &format!("wrk {}.5", 3 + k))]);
        s.pump();
        let now = s.build(8, 2).unwrap();
        let moved = now.rows_moved(&before).unwrap();
        let want: Vec<Option<usize>> = (0..before.len()).map(|n| (0..now.len()).find(|&m| now.row_key(m) == before.row_key(n))).collect();
        assert_eq!((0..before.len()).map(|n| moved.now_at(n)).collect::<Vec<_>>(), want, "{:?} to {:?}", msgs(&before), msgs(&now));
        let some: Vec<usize> = (0..before.len()).step_by(3).collect();
        assert_eq!(moved.now_of(&some), some.iter().filter_map(|&n| want[n]).collect::<Vec<_>>());
        assert_eq!(moved.trimmed(), want.contains(&None));
        trims += usize::from(moved.trimmed());
        among += usize::from(want.iter().flatten().zip(want.iter().flatten().skip(1)).any(|(a, b)| b - a > 1));
        before = now;
    }
    assert!(trims > 2 && among > 5, "{trims} trims, {among} times among older lines");
}

#[test]
fn a_trim_drops_only_the_lines_that_left_and_keeps_the_order_of_the_rest() {
    let (mut s, tx_app, tx_wrk, a, w) = received(10);
    tail(&tx_app, (1..7).map(|i| at(i, 0, &format!("app {i}"))).collect());
    s.pump();
    s.build(8, 2);
    append(&tx_wrk, vec![at(3, 500, "wrk 1"), at(4, 500, "wrk 2")]);
    s.pump();
    let before = s.build(8, 2).unwrap();
    assert_eq!(msgs(&before), vec!["app 1", "app 2", "app 3", "app 4", "app 5", "app 6", "wrk 1", "wrk 2"]);
    let key = before.row_key(5);
    // app.log holds 12 lines, past its Live Window of 10 and a tenth: app 1 and app 2 leave.
    append(&tx_app, (7..13).map(|i| at(i, 0, &format!("app {i}"))).collect());
    s.pump();
    assert_eq!(s.files[0].held(), 10);
    let after = s.build(8, 2).unwrap();
    assert_eq!(msgs(&after), vec!["app 3", "app 4", "app 5", "app 6", "wrk 1", "wrk 2", "app 7", "app 8", "app 9", "app 10", "app 11", "app 12"]);
    // Where each row went, for those who keep rows by number.
    let moved = after.rows_moved(&before).unwrap();
    assert_eq!((moved.now_at(0), moved.now_at(1), moved.now_at(2), moved.now_at(7)), (None, None, Some(0), Some(5)));
    assert_eq!(moved.now_of(&[0, 1, 3, 6]), vec![1, 4]);
    assert!(moved.trimmed());
    assert_eq!(before.rows_moved(&after), None, "older lines came back");
    // The row of app 6 moved up two, its key stayed.
    assert_eq!((after.row_key(3), key), (key, Some((a, 5))));
    assert!(arrived(&s).iter().all(|&(u, seq)| u != a || seq >= 2), "{:?}", arrived(&s));
    assert_eq!(arrived(&s).iter().filter(|&&(u, _)| u == w).count(), 2);
    // Built again from the sequence (a switch there and back): the same rows.
    s.set_row_order(RowOrder::Time);
    // Another order of the same lines.
    let by_time = s.build(8, 2).unwrap();
    assert_eq!(by_time.rows_moved(&before), None);
    s.set_row_order(RowOrder::Received);
    assert_eq!(msgs(&s.build(8, 2).unwrap()), msgs(&after));
}

#[test]
fn older_lines_go_on_top_as_one_block_in_file_order_the_oldest_generation_above() {
    let (mut s, tx_app, tx_wrk, a, w) = received(100);
    tail(&tx_app, vec![at(10, 0, "app 10")]);
    tail(&tx_wrk, vec![at(11, 0, "wrk 11")]);
    s.pump();
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["app 10", "wrk 11"]);
    // Load more: both files read older lines; app.log reads twice in one pump, the second read older.
    backfill(&tx_app, vec![at(8, 0, "app 8"), at(9, 0, "app 9")]);
    backfill(&tx_app, vec![at(6, 0, "app 6"), at(7, 0, "app 7")]);
    backfill(&tx_wrk, vec![at(7, 500, "wrk 7.5")]);
    s.pump();
    let sp = s.build(8, 2).unwrap();
    // One block (app.log's lines, then worker.log's) above the rows there were, which did not move.
    assert_eq!(msgs(&sp), vec!["app 6", "app 7", "app 8", "app 9", "wrk 7.5", "app 10", "wrk 11"]);
    assert_eq!(arrived(&s), vec![(a, -4), (a, -3), (a, -2), (a, -1), (w, -1), (a, 0), (w, 0)]);
    // The keys of the lines there were are the same.
    assert_eq!((sp.row_key(5), sp.row_key(6)), (Some((a, 0)), Some((w, 0))));
    // A new line still goes at the end.
    append(&tx_wrk, vec![at(5, 0, "wrk 5")]);
    s.pump();
    assert_eq!(msgs(&s.build(8, 2).unwrap()).last().map(String::as_str), Some("wrk 5"));
}

#[test]
fn paused_lines_are_added_when_resumed_in_the_order_they_came() {
    let (mut s, tx_app, _tx_wrk, a, _w) = received(100);
    tail(&tx_app, vec![at(1, 0, "app 1")]);
    s.pump();
    s.build(8, 2);
    s.pause();
    append(&tx_app, vec![at(2, 0, "app 2")]);
    append(&tx_app, vec![at(3, 0, "app 3")]);
    s.pump();
    // Pause does not touch the order: what waits is not in it yet.
    assert_eq!(arrived(&s), vec![(a, 0)]);
    assert!(s.plan().is_none());
    s.resume();
    s.pump();
    assert_eq!(arrived(&s), vec![(a, 0), (a, 1), (a, 2)]);
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["app 1", "app 2", "app 3"]);
}

#[test]
fn a_file_swapped_removed_cleared_or_read_again_leaves_the_order() {
    let (mut s, tx_app, tx_wrk, a, w) = received(100);
    tail(&tx_app, vec![at(1, 0, "app 1"), at(2, 0, "app 2")]);
    s.pump();
    s.build(8, 2);
    tail(&tx_wrk, vec![at(1, 500, "wrk 1")]);
    s.pump();
    s.build(8, 2);
    assert_eq!(arrived(&s), vec![(a, 0), (a, 1), (w, 0)]);
    // Edit… swaps worker.log for another file: its lines go, the new file starts fresh.
    let (mut c, tx_c, _rc) = fake(100);
    c.name = "other.log".into();
    c.what = Follow::File("/var/log/other.log".into());
    let c_uid = c.uid;
    assert_eq!(s.swap(1, c), Some("worker.log".to_string()));
    assert_eq!(arrived(&s), vec![(a, 0), (a, 1)]);
    tail(&tx_c, vec![at(4, 0, "other 4")]);
    s.pump();
    assert_eq!(arrived(&s), vec![(a, 0), (a, 1), (c_uid, 1)], "places go on from the old file's");
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["app 1", "app 2", "other 4"]);
    // The file read again from scratch (a new Starting Time) starts again; the other file's lines stay.
    let (tx2, events) = async_channel::unbounded();
    let (commands, _r2) = async_channel::unbounded();
    assert!(s.reread(0, SourceHandle { events, commands }));
    assert_eq!(arrived(&s), vec![(c_uid, 1)]);
    tx2.try_send(SourceEvent::Tail { lines: vec![at(9, 0, "app 9")], generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    s.pump();
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["other 4", "app 9"]);
    // A file taken out takes its lines.
    assert!(s.remove(1).is_some());
    assert_eq!(arrived(&s).len(), 1);
    assert!(arrived(&s).iter().all(|&(u, _)| u == a));
    // Clear: the sequence starts again.
    assert_eq!(s.clear(), 1);
    assert!(arrived(&s).is_empty());
    append(&tx2, vec![at(10, 0, "app 10")]);
    s.pump();
    assert_eq!(arrived(&s).len(), 1);
}

#[test]
fn a_dormant_space_keeps_the_order_lines_came_in() {
    let (mut s, tx_app, tx_wrk, _a, _w) = received(100);
    tail(&tx_app, vec![at(2, 0, "app 2")]);
    s.pump();
    s.build(8, 2);
    let before = arrived(&s);
    // No tab reads it: its sources are Paused and it reads nothing; the order stays.
    assert!(s.set_hidden(true));
    s.pump();
    assert_eq!(arrived(&s), before);
    assert!(s.set_hidden(false));
    // A line sent meanwhile comes with the next pump, after the rows there are.
    append(&tx_wrk, vec![at(1, 0, "wrk 1")]);
    s.pump();
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["app 2", "wrk 1"]);
}

#[test]
fn the_clock_offset_is_kept_but_applies_only_in_time() {
    let (mut s, tx_app, tx_wrk, _a, _w) = received(100);
    // api.log is on prod-1, worker.log on prod-2 (whose clock is 1.2 s slow).
    s.files[0].device = "prod-1".into();
    tail(&tx_app, vec!["2026-12-08 10:42:07.112 INFO api one".into()]);
    s.pump();
    s.build(8, 2);
    tail(&tx_wrk, vec!["2026-12-08 10:42:05.980 INFO payment two".into()]);
    s.pump();
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["api one", "payment two"]);
    // Received: set and kept, but it neither orders the rows nor shows (no build is asked for).
    assert!(s.set_clock_offset("prod-2", 1200));
    assert_eq!(s.clock_offset("prod-2"), 1200);
    assert_eq!((s.offset_for_row(0), s.offset_for_row(1)), (0, 0));
    assert!(s.build(8, 2).is_none());
    // Time: the offset applies as it was set; raw time takes it off, still kept.
    assert!(s.set_row_order(RowOrder::Time));
    assert_eq!((s.offset_for_row(0), s.offset_for_row(1)), (0, 1200));
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["api one", "payment two"]);
    assert!(s.set_raw_time(true));
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["payment two", "api one"]);
    assert!(s.set_raw_time(false));
    s.build(8, 2);
    // Back in Received it is ignored again, and still there.
    assert!(s.set_row_order(RowOrder::Received));
    assert_eq!((s.clock_offset("prod-2"), s.offset_for_row(1)), (1200, 0));
    assert_eq!(msgs(&s.build(8, 2).unwrap()), vec!["api one", "payment two"]);
}

#[test]
fn a_live_space_is_sent_to_a_worker_and_back() {
    fn send<T: Send + 'static>() {}
    send::<std::sync::Arc<std::sync::Mutex<LiveSpace>>>();
    send::<Prepared>();
    send::<Plan>();
}

#[test]
fn a_lost_connection_counts_its_tries_and_leaves_a_break() {
    let (f, tx, _rx) = fake(100);
    let mut s = LiveSpace::new("prod-2".into(), Limits::default());
    s.add(f);
    tx.try_send(SourceEvent::Tail { lines: lines(0, 2), generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    tx.try_send(SourceEvent::Status(SourceStatus::Live)).unwrap();
    tx.try_send(SourceEvent::Break { kind: BreakKind::Disconnected }).unwrap();
    tx.try_send(SourceEvent::Status(SourceStatus::Reconnecting)).unwrap();
    tx.try_send(SourceEvent::Status(SourceStatus::Reconnecting)).unwrap();
    s.pump();
    assert_eq!(s.files[0].lost.as_ref().map(|l| l.tries), Some(2));
    assert_eq!(backoff(2), Duration::from_secs(2));
    assert_eq!(backoff(9), Duration::from_secs(30));
    tx.try_send(SourceEvent::Status(SourceStatus::Live)).unwrap();
    tx.try_send(SourceEvent::Append { lines: lines(2, 3), bytes: vec![], streams: None, arrival_ms: None }).unwrap();
    s.pump();
    let sp = s.build(8, 2).unwrap();
    let rows = s.break_rows(&sp);
    assert!(rows.get(&2).is_some_and(|t| t.starts_with("prod-2 · connection lost")), "{rows:?}");
}

#[test]
fn a_problem_shows_in_the_view_not_the_toast() {
    let (f, tx, _rx) = fake(100);
    let mut s = LiveSpace::new("prod-2".into(), Limits::default());
    s.add(f);
    tx.try_send(SourceEvent::Tail { lines: lines(0, 2), generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
    tx.try_send(SourceEvent::Status(SourceStatus::Live)).unwrap();
    // Connected: a Break after the lines held.
    tx.try_send(SourceEvent::Problem("resume not supported".into())).unwrap();
    s.pump();
    assert!(s.files[0].breaks.get(&2).is_some_and(|t| t.contains("resume not supported")), "{:?}", s.files[0].breaks);
    // Lost: why the last try failed, in the lost strip; no Break more,
    // and the next try keeps it.
    tx.try_send(SourceEvent::Status(SourceStatus::Reconnecting)).unwrap();
    tx.try_send(SourceEvent::Problem("auth failed".into())).unwrap();
    tx.try_send(SourceEvent::Status(SourceStatus::Reconnecting)).unwrap();
    s.pump();
    assert_eq!(s.files[0].lost.as_ref().and_then(|l| l.why.as_deref()), Some("auth failed"));
    assert_eq!(s.files[0].breaks.len(), 1, "{:?}", s.files[0].breaks);
}

// ── Remote Cache (live-remote-cache 2.6) ─────────────────────────────

/// A folder of its own under the temp folder, removed when dropped.
struct TempDir(std::path::PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("log_nsh-held-{tag}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn file_target() -> crate::remote::cache::CacheTarget {
    crate::remote::cache::CacheTarget::File { path: "prod-2\0/var/log/app.log".into() }
}

/// `fake(window)` keeping its lines in a Remote Cache under `root`.
fn cached_fake(window: usize, root: &std::path::Path) -> (LiveFile, async_channel::Sender<SourceEvent>, async_channel::Receiver<SourceCommand>) {
    let (f, tx, rx) = fake(window);
    let f = f.with_cache(&root.join("1").join("app"), file_target(), "1", (window / 10).max(1));
    assert!(f.cached());
    (f, tx, rx)
}

/// What a space shows: its rows, its Breaks by row, and each file's
/// place among every line it held and the Break above its oldest line.
fn shown(s: &mut LiveSpace) -> (Vec<String>, BTreeMap<usize, String>, Vec<i64>, Vec<Top>) {
    let sp = s.build(8, 2).unwrap_or_else(|| s.built.clone().unwrap());
    let limits = s.limits;
    (msgs(&sp), s.break_rows(&sp), s.files.iter().map(|f| f.first).collect(), s.files.iter().map(|f| f.top(&limits)).collect())
}

#[test]
fn a_remote_cache_shows_the_same_rows_as_memory() {
    let root = TempDir::new("same");
    let limits = Limits { window: 20, step: 10, full: 1_000 };
    let (mem, tx_m, _rx_m) = fake(20);
    let (disk, tx_d, _rx_d) = cached_fake(20, &root.0);
    let mut a = LiveSpace::new("a".into(), limits);
    let mut b = LiveSpace::new("b".into(), limits);
    a.add(mem);
    b.add(disk);
    let lens = |l: &[String]| l.iter().map(|x| x.len() as u32 + 1).collect::<Vec<_>>();
    let both = |ev: SourceEvent, a: &mut LiveSpace, b: &mut LiveSpace| {
        tx_m.try_send(ev.clone()).unwrap();
        tx_d.try_send(ev).unwrap();
        a.pump();
        b.pump();
        let (x, y) = (shown(a), shown(b));
        assert_eq!(x, y);
        x
    };
    let l = lines(100, 105);
    both(SourceEvent::Tail { lines: l.clone(), generation: 0, bytes: lens(&l), end_offset: 0 }, &mut a, &mut b);
    let l = lines(95, 100);
    both(SourceEvent::Backfill { lines: l.clone(), generation: 0, bytes: lens(&l) }, &mut a, &mut b);
    let l = lines(105, 112);
    both(SourceEvent::Append { lines: l.clone(), bytes: lens(&l), streams: None, arrival_ms: None }, &mut a, &mut b);
    both(SourceEvent::Checkpoint { generation: 0, inode: Some(1), server_end: 999, head_hash: 1, tail_hash: 2 }, &mut a, &mut b);
    let l = lines(90, 92);
    both(SourceEvent::Earlier { start: Some(EarlierStart::new("app.log.1", None)), lines: l.clone(), bytes: lens(&l), last_line_no: Some(2), reached_start: true }, &mut a, &mut b);
    both(SourceEvent::Break { kind: BreakKind::Rotated }, &mut a, &mut b);
    // Past the Live Window (20 × 1.1): the oldest lines leave, from the Rotated File first.
    let l = lines(112, 125);
    let (rows, _, first, top) = both(SourceEvent::Append { lines: l.clone(), bytes: lens(&l), streams: None, arrival_ms: None }, &mut a, &mut b);
    assert_eq!(rows.len(), 20, "{rows:?}");
    assert!(first[0] > 0);
    assert_eq!(top[0], Top::Left);
    // Load more reads older lines above.
    a.load_more(Some(3));
    b.load_more(Some(3));
    let l = lines(85, 88);
    let (rows, ..) = both(SourceEvent::Backfill { lines: l.clone(), generation: 0, bytes: lens(&l) }, &mut a, &mut b);
    assert_eq!(rows.len(), 23);
    // Clear, then a new line.
    a.clear();
    b.clear();
    assert_eq!(shown(&mut a), shown(&mut b));
    let l = lines(125, 126);
    let (rows, _, _, top) = both(SourceEvent::Append { lines: l.clone(), bytes: lens(&l), streams: None, arrival_ms: None }, &mut a, &mut b);
    assert_eq!(rows.len(), 1);
    assert!(matches!(top[0], Top::Cleared { .. }));
}

#[test]
fn a_remote_caches_lines_are_not_in_memory() {
    let root = TempDir::new("ram");
    let (mut f, tx, _rx) = cached_fake(100, &root.0);
    tail(&tx, lines(0, 50));
    let limits = Limits::default();
    while let Ok(ev) = f.handle.events.try_recv() {
        f.apply(ev, &limits);
    }
    assert_eq!(f.held(), 50);
    assert_eq!(f.held_bytes(), 0, "the text is on disk");
    assert!(f.cache_dir().is_some_and(|d| d.join("meta.json").exists()));
    // The same lines in memory count their bytes.
    let (mut m, tx, _rx) = fake(100);
    tail(&tx, lines(0, 50));
    while let Ok(ev) = m.handle.events.try_recv() {
        m.apply(ev, &limits);
    }
    assert!(m.held_bytes() > 0);
    assert_eq!(f.bytes(), m.bytes(), "read back from disk as written");
}

#[cfg(unix)]
#[test]
fn a_remote_cache_that_cannot_be_written_stops_the_file_and_keeps_its_rows() {
    use std::os::unix::fs::PermissionsExt as _;
    let root = TempDir::new("ro");
    let (f, tx, rx) = cached_fake(20, &root.0);
    let mut s = LiveSpace::new("a".into(), Limits { window: 20, step: 10, full: 1_000 });
    s.add(f);
    tail(&tx, lines(0, 2));
    s.pump();
    let before = shown(&mut s).0;
    assert_eq!(before.len(), 2);
    // Its Generation's folder can no longer be written: the next segment cannot be made.
    let gen_dir = s.files[0].cache_dir().unwrap().join("gen-0");
    std::fs::set_permissions(&gen_dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    tail(&tx, lines(2, 4));
    tail(&tx, lines(4, 6));
    s.pump();
    std::fs::set_permissions(&gen_dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    let notices = s.take_notices();
    assert_eq!(notices.len(), 1, "said once: {notices:?}");
    assert!(notices[0].starts_with("app.log is not read any further: could not write its Remote Cache ("), "{}", notices[0]);
    assert!(s.take_notices().is_empty());
    assert!(matches!(s.files[0].status, SourceStatus::Error(_)));
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).any(|c| c == SourceCommand::Close));
    // What it had stays shown; nothing more is taken in.
    assert_eq!(shown(&mut s).0, before);
    tail(&tx, lines(6, 8));
    s.pump();
    assert_eq!(shown(&mut s).0.len(), 2);
}

#[cfg(unix)]
#[test]
fn a_remote_cache_that_cannot_be_opened_says_so() {
    use std::os::unix::fs::PermissionsExt as _;
    let root = TempDir::new("noopen");
    std::fs::set_permissions(&root.0, std::fs::Permissions::from_mode(0o500)).unwrap();
    let (f, _tx, rx) = fake(20);
    let mut f = f.with_cache(&root.0.join("1").join("app"), file_target(), "1", 2);
    std::fs::set_permissions(&root.0, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(!f.cached());
    assert!(f.notice.take().is_some_and(|n| n.contains("could not write its Remote Cache")));
    assert!(matches!(f.status, SourceStatus::Error(_)));
    assert_eq!(rx.try_recv().ok(), Some(SourceCommand::Close));
}

/// `fake(100)` for `path`, keeping its lines in a Remote Cache under `root`.
fn cached_at(root: &std::path::Path, path: &str, dir: &str) -> (LiveFile, async_channel::Sender<SourceEvent>, async_channel::Receiver<SourceCommand>) {
    let (mut f, tx, rx) = fake(100);
    f.what = Follow::File(path.into());
    f.name = key_of_path(path);
    let target = crate::remote::cache::CacheTarget::File { path: format!("prod-2\0{path}") };
    let f = f.with_cache(&root.join("1").join(dir), target, "1", 10);
    (f, tx, rx)
}

#[test]
fn a_file_leaving_its_log_space_takes_its_remote_cache_with_it() {
    let root = TempDir::new("leave");
    let (a, tx_a, _ra) = cached_at(&root.0, "/var/log/a.log", "a");
    let (b, tx_b, _rb) = cached_at(&root.0, "/var/log/b.log", "b");
    let (c, tx_c, _rc) = cached_at(&root.0, "/var/log/c.log", "c");
    let (dir_a, dir_b, dir_c) = (a.cache_dir().unwrap(), b.cache_dir().unwrap(), c.cache_dir().unwrap());
    let mut s = LiveSpace::new("x".into(), Limits::default());
    s.add(a);
    s.add(b);
    s.add(c);
    for tx in [&tx_a, &tx_b, &tx_c] {
        tail(tx, lines(0, 5));
    }
    s.pump();
    // Remove from Log Space: its folder goes.
    assert_eq!(s.remove(1), Some("b.log".to_string()));
    assert!(!dir_b.exists() && dir_a.is_dir() && dir_c.is_dir());
    // Edit… to another path: the old file's folder goes, the new one has its own.
    let (d, _td, _rd) = cached_at(&root.0, "/var/log/d.log", "d");
    let dir_d = d.cache_dir().unwrap();
    assert_eq!(s.swap(1, d), Some("c.log".to_string()));
    assert!(!dir_c.exists() && dir_d.is_dir());
    // Edit… of the Starting Time only: the same folder, emptied, read again.
    let (events, _tx2) = {
        let (tx, events) = async_channel::unbounded();
        (events, tx)
    };
    let (commands, _rx2) = async_channel::unbounded();
    assert!(s.reread(0, SourceHandle { events, commands }));
    assert!(dir_a.is_dir());
    assert_eq!(s.files[0].held(), 0);
    assert_eq!(crate::remote::cache::read_meta(&dir_a).map(|m| m.generations.iter().map(|g| g.lines()).sum::<usize>()).unwrap_or(0), 0);
}

#[test]
fn a_sleeping_space_keeps_its_lines_on_disk_and_reads_on_from_its_checkpoint() {
    let root = TempDir::new("sleep");
    let (f, tx, _rx) = cached_fake(20, &root.0);
    let mut s = LiveSpace::new("a".into(), Limits { window: 20, step: 10, full: 1_000 });
    s.add(f);
    let l = lines(0, 5);
    let lens: Vec<u32> = l.iter().map(|x| x.len() as u32 + 1).collect();
    let end: u64 = lens.iter().map(|&n| u64::from(n)).sum();
    tx.try_send(SourceEvent::Tail { lines: l, generation: 0, bytes: lens, end_offset: end }).unwrap();
    tx.try_send(SourceEvent::Checkpoint { generation: 0, inode: Some(3), server_end: end, head_hash: 1, tail_hash: 2 }).unwrap();
    // Two lines after the Checkpoint: the next source sends them again.
    tail(&tx, lines(5, 7));
    s.pump();
    let before = shown(&mut s).0;
    assert_eq!(before.len(), 7);
    assert!(s.can_sleep());
    s.sleep();
    assert!(s.dormant && s.plan().is_none() && !s.pump());
    assert_eq!(s.files[0].held(), 5, "the lines after the Checkpoint went");
    assert_eq!(s.files[0].parsed.len(), 0, "no Line Index while Dormant");
    // Woken: indexed again from disk; the new source reads on from the Checkpoint.
    let mut asked = None;
    s.wake(|_, resume| {
        asked = resume;
        let (_tx, events) = async_channel::unbounded();
        let (commands, _rx) = async_channel::unbounded();
        Ok(SourceHandle { events, commands })
    }, || None);
    let resume = asked.expect("a resume point");
    assert_eq!(resume.server_end(), end);
    assert_eq!(resume.held_start(), Some(0), "held from the file's first byte");
    assert_eq!(shown(&mut s).0, before[..5].to_vec());
    assert_eq!(s.files[0].first, 0, "places kept");
}

#[test]
fn a_checkpoint_waiting_for_its_time_is_written_on_pause_hide_sleep_and_close() {
    let root = TempDir::new("checkpoint");
    let (f, tx, _rx) = cached_fake(20, &root.0);
    let dir = f.cache_dir().unwrap();
    let on_file = || crate::remote::cache::read_meta(&dir).unwrap().generations.last().map_or(0, |g| g.checkpoint.server_end);
    let mut s = LiveSpace::new("a".into(), Limits { window: 20, step: 10, full: 1_000 });
    s.add(f);
    // Lines and the Checkpoint after them, taken in by a pump that writes nothing of it.
    let batch = |s: &mut LiveSpace, at: u64| {
        tail(&tx, lines(0, 2));
        tx.try_send(SourceEvent::Checkpoint { generation: 0, inode: Some(3), server_end: at, head_hash: 1, tail_hash: 2 }).unwrap();
        s.pump();
    };
    batch(&mut s, 100);
    assert_eq!(on_file(), 0);
    s.pause();
    assert_eq!(on_file(), 100, "on Pause");
    s.resume();
    batch(&mut s, 200);
    assert!(s.set_hidden(true));
    assert!(s.flags.hidden());
    assert_eq!(on_file(), 200, "when no tab reads it");
    assert!(s.set_hidden(false));
    batch(&mut s, 300);
    s.sleep();
    assert!(s.flags.dormant() && !s.flags.hidden());
    assert_eq!(on_file(), 300, "on going Dormant");
    s.wake(|_, _| Err("no Device".into()), || None);
    assert!(!s.flags.dormant());
    // The source that could not be made sends nothing: the file's own handle is kept.
    batch(&mut s, 400);
    s.close();
    drop(s);
    assert_eq!(on_file(), 400, "on close");
}

/// Task 6.1 of live-remote-cache: memory and timings of a Live File of
/// `PROBE_LINES` lines (default 1.000.000) with a Live Window of
/// `PROBE_WINDOW` (default 100.000), its text in memory or (`PROBE_CACHE=1`)
/// in a Remote Cache. Run one at a time:
/// `PROBE_CACHE=1 cargo test --lib probe_remote_cache -- --ignored --nocapture`.
#[test]
#[ignore]
fn probe_remote_cache() {
    fn rss_mb() -> f64 {
        let out = std::process::Command::new("ps").args(["-o", "rss=", "-p", &std::process::id().to_string()]).output().unwrap();
        String::from_utf8_lossy(&out.stdout).trim().parse::<f64>().unwrap_or(0.0) / 1024.0
    }
    let env = |k: &str, d: usize| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (total, window) = (env("PROBE_LINES", 1_000_000), env("PROBE_WINDOW", 100_000));
    let cache = std::env::var("PROBE_CACHE").is_ok_and(|v| v == "1");
    let root = TempDir::new("probe");
    let limits = Limits { window, step: window, full: total * 2 };
    let (f, tx, _rx) = if cache { cached_fake(window, &root.0) } else { fake(window) };
    let mut s = LiveSpace::new("probe".into(), limits);
    s.add(f);
    let start_rss = rss_mb();
    let t = std::time::Instant::now();
    let (mut end, mut cuts, mut cut_ms) = (0u64, 0usize, Vec::new());
    let batch = 10_000;
    for at in (0..total).step_by(batch) {
        let l = lines(at, (at + batch).min(total));
        let lens: Vec<u32> = l.iter().map(|x| x.len() as u32 + 1).collect();
        end += lens.iter().map(|&n| u64::from(n)).sum::<u64>();
        tx.try_send(SourceEvent::Tail { lines: l, generation: 0, bytes: lens, end_offset: end }).unwrap();
        tx.try_send(SourceEvent::Checkpoint { generation: 0, inode: Some(3), server_end: end, head_hash: 1, tail_hash: 2 }).unwrap();
        let before = s.files[0].held();
        let p = std::time::Instant::now();
        s.pump();
        if s.files[0].held() < before + batch {
            cuts += 1;
            cut_ms.push(p.elapsed().as_secs_f64() * 1000.0);
        }
    }
    let fill = t.elapsed();
    let _ = s.build(64, 8);
    let held_rss = rss_mb();
    let worst = cut_ms.iter().cloned().fold(0.0, f64::max);
    let mean = if cut_ms.is_empty() { 0.0 } else { cut_ms.iter().sum::<f64>() / cut_ms.len() as f64 };
    println!(
        "probe {} lines={total} window={window}: held={} fill={:.0} ms, cuts={cuts} (pump with cut: mean {mean:.0} ms, worst {worst:.0} ms), rss {start_rss:.0} -> {held_rss:.0} MB (+{:.0}), held_bytes={}",
        if cache { "cache" } else { "memory" },
        s.files[0].held(),
        fill.as_secs_f64() * 1000.0,
        held_rss - start_rss,
        s.files[0].held_bytes()
    );
    if cache {
        let t = std::time::Instant::now();
        s.sleep();
        let slept = t.elapsed();
        let asleep_rss = rss_mb();
        let t = std::time::Instant::now();
        s.wake(|_, _| {
            let (_tx, events) = async_channel::unbounded();
            let (commands, _rx) = async_channel::unbounded();
            Ok(SourceHandle { events, commands })
        }, || None);
        let woke = t.elapsed();
        let t = std::time::Instant::now();
        let built = s.build(64, 8).map(|b| b.len()).unwrap_or(0);
        let build = t.elapsed();
        println!(
            "probe cache sleep {:.0} ms (rss {asleep_rss:.0} MB), wake (index again) {:.0} ms, first build {:.0} ms of {built} rows, rss {:.0} MB",
            slept.as_secs_f64() * 1000.0,
            woke.as_secs_f64() * 1000.0,
            build.as_secs_f64() * 1000.0,
            rss_mb()
        );
    }
}

// ---- A Logcat with Advanced options (openspec logcat-advanced).

fn logcat_fake(spec: crate::device::LogcatSpec) -> (LiveFile, async_channel::Sender<SourceEvent>, async_channel::Receiver<SourceCommand>) {
    let (tx, events) = async_channel::unbounded();
    let (commands, rx) = async_channel::unbounded();
    let f = LiveFile::new("logcat".into(), "pixel-7".into(), Follow::Logcat(spec), SourceHandle { events, commands }, IndexOptions::default(), 100);
    (f, tx, rx)
}

fn lost_and_back(spec: crate::device::LogcatSpec) -> String {
    let (f, tx, _rx) = logcat_fake(spec);
    let mut s = LiveSpace::new("pixel-7".into(), Limits::default());
    s.add(f);
    tx.try_send(SourceEvent::Status(SourceStatus::Live)).unwrap();
    tx.try_send(SourceEvent::Status(SourceStatus::Reconnecting)).unwrap();
    tx.try_send(SourceEvent::Status(SourceStatus::Live)).unwrap();
    s.pump();
    s.files[0].breaks.values().next().cloned().unwrap_or_default()
}

#[test]
fn a_logcat_with_no_dates_says_it_reads_from_now_on_after_a_lost_connection() {
    use crate::logcat::{LogcatAdvanced, LogcatLayout, LogcatTime};
    let with = |advanced| crate::device::LogcatSpec { advanced, ..Default::default() };
    for advanced in [
        LogcatAdvanced { layout: LogcatLayout::Brief, ..Default::default() },
        LogcatAdvanced { layout: LogcatLayout::Raw, ..Default::default() },
        LogcatAdvanced { time: LogcatTime::SinceBoot, ..Default::default() },
    ] {
        let text = lost_and_back(with(advanced));
        assert!(text.starts_with("pixel-7 · connection lost") && text.ends_with("it reads from now on: lines in between may be missing"), "{text}");
    }
    // With dates it resumes by time, as before.
    for advanced in [LogcatAdvanced::default(), LogcatAdvanced { layout: LogcatLayout::Time, time: LogcatTime::Us, ..Default::default() }] {
        let text = lost_and_back(with(advanced));
        assert!(text.ends_with("it read on where it stopped"), "{text}");
    }
}

#[test]
fn editing_a_logcat_leaves_a_break_with_what_it_reads_now() {
    use crate::logcat::LogcatAdvanced;
    let (f, tx, _rx) = logcat_fake(crate::device::LogcatSpec::default());
    let mut s = LiveSpace::new("pixel-7".into(), Limits::default());
    s.add(f);
    tx.try_send(SourceEvent::Append { lines: vec!["I/tag( 1): before".into()], bytes: vec![], streams: None, arrival_ms: None }).unwrap();
    s.pump();
    // Edit… gave the Logcat its new options; the source then says the command changed.
    s.files[0].what = Follow::Logcat(crate::device::LogcatSpec { advanced: LogcatAdvanced { device_filter: "OkHttp:D *:S".into(), ..Default::default() }, ..Default::default() });
    tx.try_send(SourceEvent::CommandChanged { from: "pixel-7:logcat".into(), to: "pixel-7:logcat · advanced".into() }).unwrap();
    assert!(s.pump());
    let text = s.files[0].breaks.get(&1).cloned().unwrap_or_default();
    assert!(text.ends_with("now reads main, system, crash · filtered on the device: OkHttp:D *:S"), "{text}");
    // A Command that is not a Logcat has no such Break (its Break comes from its own Edit…).
    let (f, tx, _rx) = fake(100);
    let mut s = LiveSpace::new("prod-2".into(), Limits::default());
    s.add(f);
    tx.try_send(SourceEvent::CommandChanged { from: "a".into(), to: "b".into() }).unwrap();
    s.pump();
    assert!(s.files[0].breaks.is_empty());
}

#[test]
fn a_log_terminals_runs_leave_breaks_in_their_own_words() {
    let (f, tx, _rx) = fake(100);
    let mut s = LiveSpace::new("This Mac".into(), Limits::default());
    s.add(f);
    let marker = |text: &str, starts_generation| SourceEvent::Marker { text: text.into(), starts_generation };
    tx.try_send(marker("▶ docker logs -f api · ~/app", true)).unwrap();
    tx.try_send(SourceEvent::Append { lines: vec!["a1".into(), "a2".into()], bytes: vec![], streams: None, arrival_ms: Some(0) }).unwrap();
    tx.try_send(marker("stopped · exit 130", false)).unwrap();
    tx.try_send(marker("▶ docker logs -f worker · ~/app", true)).unwrap();
    tx.try_send(SourceEvent::Append { lines: vec!["w1".into()], bytes: vec![], streams: None, arrival_ms: Some(1) }).unwrap();
    s.pump();
    let breaks = &s.files[0].breaks;
    assert_eq!(breaks.get(&0).map(String::as_str), Some("▶ docker logs -f api · ~/app"), "{breaks:?}");
    // The end of one Run and the start of the next sit on one Break, above the new lines.
    assert_eq!(breaks.get(&2).map(String::as_str), Some("stopped · exit 130 · ▶ docker logs -f worker · ~/app"), "{breaks:?}");
    assert_eq!(s.files[0].held(), 3);
}

#[test]
fn whole_runs_go_to_the_next_break() {
    let breaks: BTreeMap<usize, String> = [(0, "a".to_string()), (5, "b".to_string()), (10, "c".to_string())].into();
    // 3 lines over: the first Run (5 lines) goes whole.
    assert_eq!(whole_runs(&breaks, 3, 15), 5);
    // Exactly at a Break: that many.
    assert_eq!(whole_runs(&breaks, 5, 15), 5);
    // Past the last Break: the Run that runs now is all that is left, so just what is over.
    assert_eq!(whole_runs(&breaks, 12, 15), 12);
    // No Breaks: just what is over.
    assert_eq!(whole_runs(&BTreeMap::new(), 4, 15), 4);
}

#[test]
fn a_log_terminal_keeps_whole_runs_in_its_live_window() {
    let (tx, events) = async_channel::unbounded();
    let (commands, _rx) = async_channel::unbounded();
    let f = LiveFile::new("Terminal".into(), "This computer".into(), Follow::Terminal, SourceHandle { events, commands }, IndexOptions::default(), 10);
    let mut s = LiveSpace::new("Terminal".into(), Limits { window: 10, step: 10, full: 100 });
    s.add(f);
    let marker = |text: &str| SourceEvent::Marker { text: text.into(), starts_generation: true };
    let append = |from: usize, to: usize| SourceEvent::Append { lines: (from..to).map(|i| format!("l{i}")).collect(), bytes: vec![], streams: None, arrival_ms: Some(0) };
    // Three Runs of five lines: 15 held is past the window (10 and a tenth).
    tx.try_send(marker("▶ one")).unwrap();
    tx.try_send(append(0, 5)).unwrap();
    tx.try_send(marker("▶ two")).unwrap();
    tx.try_send(append(5, 10)).unwrap();
    tx.try_send(marker("▶ three")).unwrap();
    tx.try_send(append(10, 15)).unwrap();
    s.pump();
    let breaks: Vec<(usize, &str)> = s.files[0].breaks.iter().map(|(at, t)| (*at, t.as_str())).collect();
    assert_eq!(breaks.len(), 2, "the first Run left whole, with its Break: {breaks:?}");
    assert!(breaks[0].0 == 0 && breaks[0].1.contains("two") && breaks[1].0 == 5 && breaks[1].1.contains("three"), "{breaks:?}");
    assert_eq!(s.files[0].held(), 10);
}

#[test]
fn clear_on_a_log_terminal_can_be_put_back_below_what_was_written_since() {
    let (tx, events) = async_channel::unbounded();
    let (commands, _rx) = async_channel::unbounded();
    let f = LiveFile::new("Terminal".into(), "This computer".into(), Follow::Terminal, SourceHandle { events, commands }, IndexOptions::default(), 100);
    let mut s = LiveSpace::new("Terminal".into(), Limits { window: 100, step: 10, full: 1000 });
    s.add(f);
    let marker = |text: &str| SourceEvent::Marker { text: text.into(), starts_generation: true };
    let append = |lines: &[&str]| SourceEvent::Append { lines: lines.iter().map(|l| l.to_string()).collect(), bytes: vec![], streams: None, arrival_ms: Some(0) };
    tx.try_send(marker("▶ one")).unwrap();
    tx.try_send(append(&["a1", "a2", "a3"])).unwrap();
    s.pump();
    let kept = s.text_to_keep();
    assert_eq!(kept.len(), 1);
    assert_eq!(s.clear(), 3);
    assert_eq!(s.files[0].held(), 0);
    // The command that still runs writes on.
    tx.try_send(append(&["b1", "b2"])).unwrap();
    s.pump();
    assert_eq!(s.files[0].held(), 2);
    assert_eq!(s.put_back(&kept), 3);
    assert_eq!(s.files[0].held(), 5);
    let text = String::from_utf8(s.files[0].bytes()).unwrap();
    assert!(text.contains("a1") && text.find("a3").unwrap() < text.find("b1").unwrap(), "{text:?}");
    assert_eq!(s.files[0].breaks.get(&0).map(String::as_str), Some("▶ one"), "{:?}", s.files[0].breaks);
    // Nothing to put back for a file that is not a Log Terminal.
    let (f2, _tx2, _rx2) = fake(100);
    let mut s2 = LiveSpace::new("api".into(), Limits::default());
    s2.add(f2);
    assert!(s2.text_to_keep().is_empty());
}

/// What a build says: each row's text, level and key, the rows a Filter passes, each column's values
/// with their counts, the times and the counts.
fn all_said(sp: &Space) -> String {
    let rows: Vec<String> = sp.parsed(0, sp.len()).iter().enumerate().map(|(n, r)| format!("{} {:?} {:?}", r.message(), r.level_kind, sp.row_key(n))).collect();
    let mut filter = crate::filter::FilterState::default();
    filter.set_value("level", "error", crate::filter::ValueState::Show);
    let said = sp.with_rows(|bound, idx| {
        let passing = filter.evaluate(idx, bound).to_vec();
        let columns: BTreeMap<String, String> = idx.columns_in_use().map(|c| (c.key.clone(), format!("{:?}", crate::hl_rule::ColInfo::of(c)))).collect();
        format!("{rows:#?}\n{passing:?}\n{columns:#?}\n{:?}", idx.time_span())
    });
    format!("{said}\n{:?}", sp.stats)
}

/// After each trim of the Live Window (rebuild-on-change 13) the build says what a build over Line
/// Indexes made from scratch says: lines in memory and in a Remote Cache, one file and two, in
/// Received, Time and File order, in batches of random sizes, with Continuation Lines at some cuts
/// and values that leave the window.
#[test]
fn a_trimmed_line_index_builds_what_one_from_scratch_builds() {
    for (order, files, cached) in [
        (RowOrder::Received, 1, false),
        (RowOrder::Received, 2, true),
        (RowOrder::Time, 1, true),
        (RowOrder::Time, 2, false),
        (RowOrder::File, 2, false),
    ] {
        let root = TempDir::new("trim");
        let window = 60;
        let mut s = LiveSpace::new("api".into(), Limits { window, step: 10, full: 1000 }).with_order(order);
        let mut senders = Vec::new();
        for i in 0..files {
            let (mut f, tx, rx) = if cached { cached_fake(window, &root.0.join(i.to_string())) } else { fake(window) };
            f.name = format!("app{i}.log");
            f.what = Follow::File(format!("/var/log/app{i}.log"));
            s.add(f);
            senders.push((tx, rx, 0usize));
        }
        let mut seed = 7u64;
        let mut random = move |n: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) % n
        };
        let mut trims = 0;
        for round in 0..40 {
            for (i, (tx, _rx, next)) in senders.iter_mut().enumerate() {
                let mut batch = Vec::new();
                for _ in 0..random(25) {
                    let at = *next;
                    *next += 1;
                    if random(6) == 0 {
                        batch.push(format!("    at frame {at}"));
                        continue;
                    }
                    let level = ["INFO", "WARN", "ERROR"][random(3) as usize];
                    batch.push(format!("2026-12-08 10:{:02}:{:02}.{}{i}0 {level} [m{}] file {i} line {at}", at / 600, at / 10 % 60, at % 10, at / 40));
                }
                tx.try_send(SourceEvent::Append { lines: batch, bytes: vec![], streams: None, arrival_ms: None }).unwrap();
            }
            let firsts: Vec<i64> = s.files.iter().map(|f| f.first).collect();
            s.pump();
            trims += usize::from(s.files.iter().map(|f| f.first).ne(firsts));
            let Some(built) = s.build(8, 2) else { continue };
            let said = all_said(&built);
            for f in &mut s.files {
                f.parsed = LiveFile::index(f.text.source(), &f.options);
            }
            s.force_rebuild();
            let scratch = s.build(8, 2).unwrap();
            assert_eq!(said, all_said(&scratch), "{order:?}, {files} files, cached {cached}, round {round}");
        }
        assert!(trims > 3, "{order:?}, {files} files: {trims} trims");
    }
}

/// Many lines held take another Log Format at once and are indexed later: their text reads with it
/// in between, and lines that come while they are indexed are neither lost nor read twice.
#[test]
fn many_lines_read_with_another_log_format_before_they_are_indexed_again() {
    use crate::log_format::FormatChoice;
    // Each a second after the one before: in the order of their time as they came.
    let lines = |from: usize, to: usize| -> Vec<String> { (from..to).map(|i| format!("2026-12-08 {:02}:{:02}:{:02}.000 INFO api line {i}", i / 3600, i / 60 % 60, i % 60)).collect() };
    let (f, tx, _rx) = fake(100_000);
    let mut s = LiveSpace::new("prod-2".into(), Limits::default());
    s.add(f);
    s.apply_format();
    append(&tx, lines(0, 5_000));
    assert!(s.pump());
    let before = s.build(8, 2).unwrap();
    assert_eq!(before.parsed(7, 1)[0].level(), "INFO");

    // The file's own choice in this Log Space: raw, which has no column.
    s.set_source_format("app.log", FormatChoice::Format("builtin-raw".into()));
    assert!(s.reread_percent().is_some(), "marked, not indexed here");
    let shown = before.read_as(s.reading().clone(), s.alone_formats(), 7);
    assert!(shown.is_provisional());
    assert_eq!((shown.len(), shown.parsed(7, 1)[0].level()), (5_000, ""));
    assert_eq!(shown.parsed(7, 1)[0].message(), lines(7, 8)[0]);

    assert!(s.prepare(8, 2).is_none(), "nothing is built of lines indexed with the format before");
    // Taken, then lines come before it is given back.
    let done: Vec<_> = s.rereads().into_iter().map(Reread::run).collect();
    append(&tx, lines(5_000, 5_010));
    assert!(s.pump());
    s.take_rereads(done);
    assert!(s.reread_percent().is_none());
    let p = s.prepare(8, 2).unwrap();
    let after = s.commit(p).unwrap();
    assert!(!after.is_provisional());
    assert_eq!(after.len(), 5_010);
    assert_eq!(after.parsed(5_009, 1)[0].message(), lines(5_009, 5_010)[0]);

    // Picked again while one is indexed: what was read for the first is not taken.
    s.set_source_format("app.log", FormatChoice::AutoDetect);
    let old: Vec<_> = s.rereads().into_iter().map(Reread::run).collect();
    s.set_source_format("app.log", FormatChoice::Format("builtin-raw".into()));
    s.take_rereads(old);
    assert!(s.reread_percent().is_some());
    reread(|f| f(&mut s));
    assert!(s.reread_percent().is_none());
    let p = s.prepare(8, 2).unwrap();
    assert_eq!(s.commit(p).unwrap().parsed(0, 1)[0].level(), "");
}

// ── OTLP lines of several records (otlp-records/02) ─────────────────────────

/// An OTLP line of the log records `(second, level, body)`.
fn otlp(records: &[(usize, &str, &str)]) -> String {
    let records: Vec<String> = records.iter().map(|(sec, level, body)| format!(r#"{{"timeUnixNano":"{}000000000","severityText":"{level}","body":{{"stringValue":"{body}"}}}}"#, 1_796_724_000 + sec)).collect();
    format!(r#"{{"resourceLogs":[{{"resource":{{}},"scopeLogs":[{{"scope":{{}},"logRecords":[{}]}}]}}]}}"#, records.join(","))
}

/// Line `n`: three INFO records `n.0` to `n.2`, a second each.
fn three(n: usize) -> String {
    let says: Vec<String> = (0..3).map(|i| format!("{n}.{i}")).collect();
    otlp(&[(n * 3, "INFO", &says[0]), (n * 3 + 1, "INFO", &says[1]), (n * 3 + 2, "INFO", &says[2])])
}

fn otlp_space(window: usize) -> (LiveSpace, async_channel::Sender<SourceEvent>, async_channel::Receiver<SourceCommand>) {
    let (f, tx, rx) = fake(window);
    let mut s = LiveSpace::new("api".into(), Limits { window, step: 6, full: 1000 });
    s.add(f);
    (s, tx, rx)
}

/// What the index of a file says, against one built from scratch.
fn same_as_from_scratch(f: &LiveFile) {
    let (has, want) = (f.parsed.indexed.as_ref().unwrap(), LiveFile::index(f.text.source(), &f.options).indexed.unwrap());
    let says = |x: &crate::index::file::IndexedFile| (0..x.len()).map(|n| (x.meta(n), x.line_number(n), x.record_place(n))).collect::<Vec<_>>();
    assert_eq!(says(has), says(&want));
}

#[test]
fn the_live_window_drops_whole_lines_of_several_records() {
    let (mut s, tx, _rx) = otlp_space(10);
    append(&tx, (0..4).map(three).collect());
    s.pump();
    assert_eq!(s.files[0].held(), 9, "12 rows are over the window by two: the oldest line goes whole");
    let sp = s.build(8, 2).unwrap();
    assert_eq!(msgs(&sp).first().unwrap(), "1.0");
    assert_eq!(s.files[0].first, 3);
    assert_eq!(s.arrived.len(), 9);
    same_as_from_scratch(&s.files[0]);
    // A plain line above, one record below: the cut is at a line of one row too.
    append(&tx, vec![lines(0, 1).remove(0), three(4)]);
    s.pump();
    let sp = s.build(8, 2).unwrap();
    assert_eq!(s.files[0].held(), 10);
    assert_eq!(msgs(&sp).first().unwrap(), "2.0");
    same_as_from_scratch(&s.files[0]);
}

#[test]
fn a_line_with_more_records_than_the_window_is_shown_whole() {
    let (mut s, tx, _rx) = otlp_space(2);
    append(&tx, vec![three(0), three(1)]);
    s.pump();
    assert_eq!(msgs(&s.build(8, 2).unwrap()), ["1.0", "1.1", "1.2"]);
    assert!(s.files[0].older_left, "the Break above says older lines are left");
    assert!(!s.files[0].keep_window(&s.limits), "nothing more to drop, pump after pump");
}

#[test]
fn load_more_puts_the_rows_of_older_lines_above_and_the_row_in_view_keeps_its_place() {
    let (mut s, tx, rx) = otlp_space(100);
    append(&tx, vec![three(8), three(9)]);
    tx.try_send(SourceEvent::Break { kind: BreakKind::LeftWindow }).unwrap();
    s.pump();
    let sp = s.build(8, 2).unwrap();
    let (row, key) = key_of(&sp, "9.1");
    assert_eq!(row, 4);
    // Six rows more: the source counts lines, so it is asked for as many more lines.
    assert_eq!(s.load_more(None), (1, 0));
    assert_eq!(rx.try_recv().unwrap(), SourceCommand::SetWindow(8));
    s.files[0].breaks.insert(3, "here".into());
    backfill(&tx, (2..8).map(three).collect());
    s.pump();
    let sp = s.build(8, 2).unwrap();
    assert_eq!(msgs(&sp).len(), 24);
    assert_eq!(key_of(&sp, "9.1"), (22, key));
    assert_eq!(s.files[0].breaks.keys().copied().collect::<Vec<_>>(), [21], "the Break stays above line 9");
    assert!(s.files[0].loading.is_none() && s.files[0].older_left);
    same_as_from_scratch(&s.files[0]);
}

/// Lines of several records give the rows Load more was to read before the
/// source read all the lines it was asked for: it is told to stop.
#[test]
fn load_more_stops_the_source_once_it_has_its_rows() {
    let batch = crate::live::remote::BACKFILL_BATCH;
    let (mut f, _tx, rx) = fake(100);
    feed(&mut f, vec![three(3 * batch)]);
    (f.window, f.source_window, f.loading) = (12_003, 12_001, Some((3, 12_000)));
    f.apply(SourceEvent::Backfill { lines: (0..batch).map(three).collect(), generation: 0, bytes: vec![] }, &Limits::default());
    assert_eq!(f.held(), 3 * batch + 3);
    assert!(f.loading.is_none() && f.older_left);
    assert_eq!(rx.try_recv().unwrap(), SourceCommand::SetWindow(batch + 1));
}

#[test]
fn received_takes_every_record_once_by_its_own_time() {
    let (mut s, tx, tx2, _, _) = received(100);
    append(&tx, vec![otlp(&[(1, "INFO", "a1"), (3, "INFO", "a3"), (5, "INFO", "a5")])]);
    append(&tx2, vec![otlp(&[(2, "INFO", "b2"), (4, "INFO", "b4")])]);
    s.pump();
    assert_eq!(msgs(&s.build(8, 2).unwrap()), ["a1", "b2", "a3", "b4", "a5"]);
    append(&tx, vec![three(0)]);
    s.pump();
    assert_eq!(msgs(&s.build(8, 2).unwrap())[5..], ["0.0", "0.1", "0.2"], "a later tick goes last");
}

/// A file whose Scope hides INFO.
fn no_info(f: &mut LiveFile) {
    let mut scope = crate::scope::Scope::default();
    scope.set_value("level", "INFO", crate::filter::ValueState::Hide);
    f.set_scope(Arc::new(scope.compile()));
}

fn rows_said(f: &LiveFile) -> Vec<(String, Option<u32>)> {
    let x = f.parsed.indexed.as_ref().unwrap();
    (0..x.len()).map(|n| (x.entry(n).unwrap().payload().to_string(), x.record_place(n))).collect()
}

#[test]
fn a_scope_drops_records_of_a_line_as_they_come() {
    let mixed = |n: usize| otlp(&[(n, "INFO", &format!("i{n}")), (n + 1, "ERROR", &format!("e{n}")), (n + 2, "INFO", "noise"), (n + 3, "WARN", &format!("w{n}"))]);
    let (mut f, _tx, _rx) = fake(100);
    no_info(&mut f);
    feed(&mut f, vec![three(0), mixed(10), "    at A.b".into()]);
    let want = |ns: &[usize]| ns.iter().flat_map(|n| [(format!("e{n}"), Some(1)), (format!("w{n}"), Some(3))]).collect::<Vec<_>>();
    let mut has = rows_said(&f);
    assert_eq!(has.pop().unwrap().1, None, "a line after a record kept goes with it");
    assert_eq!(has, want(&[10]));
    assert_eq!((f.dropped(), f.held(), f.held_outside()), (1, 3, 0));
    // Older lines above, and the window: what was dropped stays dropped.
    f.apply(SourceEvent::Backfill { lines: vec![mixed(4), mixed(7)], generation: 0, bytes: vec![] }, &Limits::default());
    assert_eq!(rows_said(&f)[..6], want(&[4, 7, 10]));
    same_as_from_scratch(&f);
    assert!(f.drop_oldest(1));
    assert_eq!(rows_said(&f)[..4], want(&[7, 10]));
    same_as_from_scratch(&f);
}

#[test]
fn a_narrowed_scope_drops_the_records_held_when_asked() {
    let (mut f, _tx, _rx) = fake(100);
    feed(&mut f, vec![otlp(&[(1, "INFO", "a"), (2, "ERROR", "b")]), three(2), otlp(&[(9, "WARN", "c"), (10, "INFO", "d")])]);
    f.breaks.insert(5, "here".into());
    no_info(&mut f);
    assert_eq!((f.held(), f.held_outside()), (7, 5));
    let outside: Vec<bool> = (0..7).map(|n| super::file::is_outside(f.uid, f.first + n)).collect();
    assert_eq!(outside, [true, false, true, true, true, false, true]);
    assert_eq!(f.drop_outside(), 5);
    assert_eq!(rows_said(&f), [("b".to_string(), Some(1)), ("c".to_string(), Some(0))]);
    assert_eq!(f.breaks.keys().copied().collect::<Vec<_>>(), [1]);
    assert_eq!(f.held_outside(), 0);
}

#[test]
fn records_dropped_while_paused_stay_dropped_when_resumed() {
    let (mut s, tx, _rx) = otlp_space(100);
    no_info(&mut s.files[0]);
    append(&tx, vec![lines(0, 1).remove(0), otlp(&[(1, "ERROR", "first")])]);
    s.pump();
    s.pause();
    append(&tx, vec![three(1), otlp(&[(9, "INFO", "a"), (10, "ERROR", "b")])]);
    s.pump();
    s.resume();
    s.pump();
    assert_eq!(rows_said(&s.files[0]), [("first".to_string(), None), ("b".to_string(), Some(1))]);
}

/// A Log Format's template reads whole lines: the rows, their Breaks and the
/// order the lines came in follow, both ways.
#[test]
fn a_log_format_change_makes_other_rows_of_the_same_lines() {
    let (mut s, tx, _rx) = otlp_space(100);
    append(&tx, vec![three(0), three(1)]);
    s.pump();
    s.files[0].breaks.insert(3, "between".into());
    let next = s.files[0].next_seq();
    let whole = IndexOptions { whole_lines: true, ..s.files[0].options.clone() };
    let parsed = LiveFile::index(s.files[0].text.source(), &whole);
    s.files[0].reshape(parsed);
    s.follow_reshaped();
    assert_eq!((s.files[0].held(), s.files[0].breaks.keys().copied().collect::<Vec<_>>()), (2, vec![1]));
    assert_eq!(arrived(&s).iter().map(|a| a.1).collect::<Vec<_>>(), [next, next + 1], "no place means another row");
    s.files[0].reindex();
    let parsed = LiveFile::index(s.files[0].text.source(), &whole);
    s.files[0].parsed = parsed;
    let split = LiveFile::index(s.files[0].text.source(), &s.files[0].options);
    s.files[0].reshape(split);
    s.follow_reshaped();
    assert_eq!((s.files[0].held(), s.files[0].breaks.keys().copied().collect::<Vec<_>>()), (6, vec![3]));
    assert_eq!(s.arrived.len(), 6);
}

#[test]
fn a_sleeping_file_of_records_wakes_with_the_same_rows() {
    let dir = TempDir::new("otlp-sleep");
    let (f, tx, _rx) = cached_fake(100, &dir.0);
    let mut s = LiveSpace::new("api".into(), Limits { window: 100, step: 6, full: 1000 });
    s.add(f);
    append(&tx, vec![three(0), three(1)]);
    tx.try_send(SourceEvent::Checkpoint { generation: 0, inode: Some(1), server_end: 1, head_hash: 1, tail_hash: 1 }).unwrap();
    append(&tx, vec![three(2)]);
    s.pump();
    let before = rows_said(&s.files[0]);
    s.sleep();
    assert_eq!(s.files[0].held(), 6, "the line after the Checkpoint is sent again");
    s.files[0].wake(Err("no source".into()), false, 100);
    assert_eq!(rows_said(&s.files[0]), before[..6]);
}
