//! Probes into the app, for tests and the frame probe. Two of them:
//!
//! - Row time ([`row`], [`switch_on`], [`take_row_time`]): what
//!   `bench/frame_probe.rs` measures inside the app, the time the Main View
//!   spends building its rows (reading them through the block cache and
//!   making their views). In every build, but off unless the probe switches
//!   it on: then one relaxed load per row built.
//! - Counts ([`Counts`], [`take`]; `testing` builds only, nothing in the
//!   app): which rows of the Main View and the Focus Pane were built, and
//!   how many times `Space::parsed` was called and a row's text tokenized
//!   for Syntax Color. Kept per thread; [`take`]
//!   reads the threads that draw rows (the UI thread, which a headless app
//!   runs on a thread of its own) and the caller's, not the reads of other
//!   threads (Search and Filter work off the UI thread; other tests run
//!   beside).
//!
//! And in `testing` builds, a switch for the frame probe: rows without
//! their test ids ([`without_row_ids`]), as the app is shipped.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

#[cfg(any(test, feature = "testing"))]
pub use counts::{Counts, take, take_exports};
#[cfg(any(test, feature = "testing"))]
pub(crate) use counts::{file_row, focus_row, main_row, ran, ruler_marks, ruler_matches};

/// Nothing is counted in the app as shipped.
#[cfg(not(any(test, feature = "testing")))]
#[inline(always)]
pub(crate) fn file_row(_: &str, _: bool) {}

static ON: AtomicBool = AtomicBool::new(false);
static ROW_NS: AtomicU64 = AtomicU64::new(0);
static ROWS: AtomicU64 = AtomicU64::new(0);
static PAINT: AtomicBool = AtomicBool::new(false);

/// Switches the row time on (the probe, before the app starts).
pub fn switch_on() {
    ON.store(true, Relaxed);
}

/// Rows of the Main View and the Focus Pane carry no test ids
/// (`grid::RowId`, and their painted Matches), as in the app shipped, in a
/// build for tests: for the frame probe and a test, which are ones.
#[cfg(any(test, feature = "testing"))]
pub fn without_row_ids() {
    NO_ROW_IDS.store(true, Relaxed);
}

#[cfg(any(test, feature = "testing"))]
static NO_ROW_IDS: AtomicBool = AtomicBool::new(false);

/// The mouse as Windows would say it is (`view/grid/held_mouse.rs`): the button down at this y in the window, or up.
#[cfg(any(test, feature = "testing"))]
pub fn hold_mouse(y: Option<f32>) {
    *HELD_MOUSE.lock().unwrap() = y;
}

#[cfg(any(test, feature = "testing"))]
pub(crate) fn held_mouse() -> Option<f32> {
    *HELD_MOUSE.lock().unwrap()
}

#[cfg(any(test, feature = "testing"))]
static HELD_MOUSE: std::sync::Mutex<Option<f32>> = std::sync::Mutex::new(None);

/// Whether rows carry their test ids (yes, unless the probe said no).
#[cfg(any(test, feature = "testing"))]
pub(crate) fn row_ids() -> bool {
    !NO_ROW_IDS.load(Relaxed)
}

/// Rows carry no test ids in the app as shipped.
#[cfg(not(any(test, feature = "testing")))]
#[inline(always)]
pub(crate) fn row_ids() -> bool {
    false
}

/// Starts the app with Text Highlights on, and Markers on many rows of no
/// shown space (the frame probe's `LOG_PROBE_PAINT=1`): what painting a
/// row costs (ticket 05 of `.scratch/nsh-core-performance`).
pub fn seed_paint() {
    PAINT.store(true, Relaxed);
}

/// Whether [`seed_paint`] was called.
pub(crate) fn paint_seeded() -> bool {
    PAINT.load(Relaxed)
}

/// Runs `f`, a row of the Main View being built, timed while the probe is on.
pub(crate) fn row<T>(f: impl FnOnce() -> T) -> T {
    if !ON.load(Relaxed) {
        return f();
    }
    let t = Instant::now();
    let out = f();
    ROW_NS.fetch_add(t.elapsed().as_nanos() as u64, Relaxed);
    ROWS.fetch_add(1, Relaxed);
    out
}

/// The time spent building rows and how many were built since the last
/// call; both start again from zero.
pub fn take_row_time() -> (Duration, u64) {
    (Duration::from_nanos(ROW_NS.swap(0, Relaxed)), ROWS.swap(0, Relaxed))
}

#[cfg(any(test, feature = "testing"))]
mod counts {
    use std::sync::Mutex;
    use std::thread::ThreadId;

    #[derive(Default, Clone, Debug)]
    pub struct Counts {
        /// The Main View's rows built, by row.
        pub main_rows: Vec<usize>,
        /// The Focus Pane's rows built, by line (0-based).
        pub focus_rows: Vec<usize>,
        /// Calls of `Space::parsed`.
        pub parsed: usize,
        /// Calls of `Space::raw` (a line read from its file).
        pub raw: usize,
        /// Error / Warn marks of the overview ruler made (`grid::ruler`).
        pub ruler_marks: usize,
        /// Match ticks of the overview ruler made.
        pub ruler_matches: usize,
        /// Times the ruler's Error / Warn marks were made again, and its Match ticks.
        pub ruler_mark_builds: usize,
        pub ruler_match_builds: usize,
        /// Times the ruler's Highlight lane, its Marker lane and its Marker press areas were made.
        pub ruler_highlight_builds: usize,
        pub ruler_marker_builds: usize,
        pub ruler_hit_builds: usize,
        /// A row's text tokenized for Syntax Color (`ParsedRow::message_syntax`,
        /// `line_syntax`: the Main View's and the Focus Pane's rows).
        pub row_syntax: usize,
        /// Times the Breaks above the rows were made (`live::ui::top_break`).
        pub top_break_builds: usize,
        /// Times the whole list of Log Spaces was put in place (`spaces::set_entries`).
        pub list_sets: usize,
        /// Times every Log Space was made into `spaces.json`'s text (`save_now`).
        pub saves_made: usize,
        /// Times the Inspector's Time band and process band were made.
        pub time_band_builds: usize,
        pub process_band_builds: usize,
        /// Times a View's Filter columns and their values were worked out (`view::filter_run`).
        pub column_builds: usize,
        /// The rows of Device Files built, by name, and those whose look was drawn again in place
        /// (its ground, its bar); a row built counts in both.
        pub file_rows: Vec<String>,
        pub file_row_looks: Vec<String>,
    }

    struct Thread {
        id: ThreadId,
        /// It has drawn a row: its counts are read whoever asks.
        draws: bool,
        counts: Counts,
    }

    static THREADS: Mutex<Vec<Thread>> = Mutex::new(Vec::new());

    fn here(f: impl FnOnce(&mut Thread)) {
        let id = std::thread::current().id();
        let mut v = THREADS.lock().unwrap_or_else(|e| e.into_inner());
        let i = v.iter().position(|t| t.id == id).unwrap_or_else(|| {
            v.push(Thread { id, draws: false, counts: Counts::default() });
            v.len() - 1
        });
        f(&mut v[i]);
    }

    /// What was counted since the last `take`, on the threads that draw rows
    /// and on the caller's; they start again.
    pub fn take() -> Counts {
        let id = std::thread::current().id();
        let mut v = THREADS.lock().unwrap_or_else(|e| e.into_inner());
        // What was read is counted by `log_core`, for the same threads.
        let draws: Vec<ThreadId> = v.iter().filter(|t| t.draws).map(|t| t.id).collect();
        let reads = log_core::space::probe::take(|t| t == id || draws.contains(&t));
        let mut all = Counts { parsed: reads.parsed, raw: reads.raw, row_syntax: reads.row_syntax, ..Counts::default() };
        for t in v.iter_mut().filter(|t| t.draws || t.id == id) {
            let c = std::mem::take(&mut t.counts);
            all.main_rows.extend(c.main_rows);
            all.focus_rows.extend(c.focus_rows);
            all.ruler_marks += c.ruler_marks;
            all.ruler_matches += c.ruler_matches;
            all.ruler_mark_builds += c.ruler_mark_builds;
            all.ruler_match_builds += c.ruler_match_builds;
            all.ruler_highlight_builds += c.ruler_highlight_builds;
            all.ruler_marker_builds += c.ruler_marker_builds;
            all.ruler_hit_builds += c.ruler_hit_builds;
            all.top_break_builds += c.top_break_builds;
            all.list_sets += c.list_sets;
            all.saves_made += c.saves_made;
            all.time_band_builds += c.time_band_builds;
            all.process_band_builds += c.process_band_builds;
            all.column_builds += c.column_builds;
            all.file_rows.extend(c.file_rows);
            all.file_row_looks.extend(c.file_row_looks);
        }
        all
    }

    pub(crate) fn main_row(n: usize) {
        here(|t| {
            t.draws = true;
            t.counts.main_rows.push(n);
        });
    }

    pub(crate) fn focus_row(n: usize) {
        here(|t| {
            t.draws = true;
            t.counts.focus_rows.push(n);
        });
    }

    /// The row `name` of Device Files: built, or (not `built`) its look drawn.
    pub(crate) fn file_row(name: &str, built: bool) {
        here(|t| {
            t.draws = true;
            let rows = if built { &mut t.counts.file_rows } else { &mut t.counts.file_row_looks };
            rows.push(name.to_string());
        });
    }

    /// One run of what `count` counts, on this thread.
    pub(crate) fn ran(count: fn(&mut Counts) -> &mut usize) {
        here(|t| {
            t.draws = true;
            *count(&mut t.counts) += 1;
        });
    }

    /// The ruler's Error / Warn marks made again: `n` of them.
    pub(crate) fn ruler_marks(n: usize) {
        here(|t| {
            t.draws = true;
            t.counts.ruler_mark_builds += 1;
            t.counts.ruler_marks += n;
        });
    }

    /// The ruler's Match ticks made again: `n` of them.
    pub(crate) fn ruler_matches(n: usize) {
        here(|t| {
            t.draws = true;
            t.counts.ruler_match_builds += 1;
            t.counts.ruler_matches += n;
        });
    }

    /// The exports written since the last call: for each, whether it was
    /// written off the UI thread.
    pub fn take_exports() -> Vec<bool> {
        log_core::files::disk::take_exports()
    }
}

/// How often the View's Filter pass and paint run (`view::filter_run`) start,
/// finish whole, are stopped, and commit (`.scratch/rebuild-on-change` ticket
/// 05). Counted at their seams (`log_core::filter::run_probe`,
/// `highlight::paint::paint`, `compute::pass_commits` / `paint_commits`), not
/// in `filter_run.rs`. Global (the runs are on worker threads); `testing`
/// builds only, nothing in the app.
#[cfg(feature = "testing")]
pub use runs::{Runs, take_marks, take_runs};

#[cfg(feature = "testing")]
mod runs {
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    #[derive(Default, Clone, Copy, Debug, PartialEq)]
    pub struct Runs {
        pub pass_started: usize,
        pub pass_finished: usize,
        pub pass_stopped: usize,
        /// Finished runs asked to write (`pass_commits`), and how many were let.
        pub pass_asked: usize,
        pub pass_committed: usize,
        pub paint_started: usize,
        pub paint_finished: usize,
        pub paint_stopped: usize,
        pub paint_asked: usize,
        pub paint_committed: usize,
        /// Rows the Filter pass runs were asked to test, and ns inside those runs.
        pub pass_rows: usize,
        pub pass_ns: usize,
        /// Rows the paint runs were asked to paint (`rows - from`; none with no rule in force
        /// still counts the call), and ns inside those runs.
        pub paint_rows: usize,
        pub paint_ns: usize,
        /// Rows the ruler's Level and Highlight lanes read (`PassLevels` / `PassHits`).
        pub lane_level_rows: usize,
        pub lane_hit_rows: usize,
        /// `Plan::build` calls that added to the last build, those that built from scratch, and
        /// the ns inside each kind (on a worker thread).
        pub builds_added: usize,
        pub builds_added_ns: usize,
        pub builds_scratch: usize,
        pub builds_scratch_ns: usize,
    }

    static MARKS: std::sync::Mutex<Vec<(&'static str, std::time::Instant)>> = std::sync::Mutex::new(Vec::new());

    /// A named point in time (ticket 12's timeline: where the time between a press and the first
    /// commit goes); read by [`take_marks`].
    pub(crate) fn mark(name: &'static str) {
        MARKS.lock().unwrap_or_else(|e| e.into_inner()).push((name, std::time::Instant::now()));
    }

    /// The marks since the last call, in the order they were made.
    pub fn take_marks() -> Vec<(&'static str, std::time::Instant)> {
        std::mem::take(&mut *MARKS.lock().unwrap_or_else(|e| e.into_inner()))
    }

    static PAINT: [AtomicUsize; 7] = [const { AtomicUsize::new(0) }; 7];
    static PASS_COMMIT: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];

    pub(crate) fn paint_started() -> std::time::Instant {
        PAINT[0].fetch_add(1, Relaxed);
        std::time::Instant::now()
    }
    pub(crate) fn paint_ended(since: std::time::Instant, finished: bool, rows: usize) {
        PAINT[if finished { 1 } else { 2 }].fetch_add(1, Relaxed);
        PAINT[5].fetch_add(rows, Relaxed);
        PAINT[6].fetch_add(since.elapsed().as_nanos() as usize, Relaxed);
    }
    pub(crate) fn paint_commit(ok: bool) {
        PAINT[3].fetch_add(1, Relaxed);
        if ok {
            PAINT[4].fetch_add(1, Relaxed);
        }
    }
    pub(crate) fn pass_commit(ok: bool) {
        PASS_COMMIT[0].fetch_add(1, Relaxed);
        if ok {
            PASS_COMMIT[1].fetch_add(1, Relaxed);
        }
    }

    /// What was counted since the last call; they start again.
    pub fn take_runs() -> Runs {
        let (pass_started, pass_finished, pass_stopped) = log_core::filter::run_probe::take();
        let (pass_rows, pass_ns) = log_core::filter::run_probe::take_work();
        let (lane_level_rows, lane_hit_rows) = log_core::ruler::lane_probe::take();
        let builds = log_core::live_space::take_builds();
        Runs {
            builds_added: builds.added,
            builds_added_ns: builds.added_ns,
            builds_scratch: builds.scratch,
            builds_scratch_ns: builds.scratch_ns,
            pass_rows,
            pass_ns,
            lane_level_rows,
            lane_hit_rows,
            paint_rows: PAINT[5].swap(0, Relaxed),
            paint_ns: PAINT[6].swap(0, Relaxed),
            pass_started,
            pass_finished,
            pass_stopped,
            pass_asked: PASS_COMMIT[0].swap(0, Relaxed),
            pass_committed: PASS_COMMIT[1].swap(0, Relaxed),
            paint_started: PAINT[0].swap(0, Relaxed),
            paint_finished: PAINT[1].swap(0, Relaxed),
            paint_stopped: PAINT[2].swap(0, Relaxed),
            paint_asked: PAINT[3].swap(0, Relaxed),
            paint_committed: PAINT[4].swap(0, Relaxed),
        }
    }
}

#[cfg(not(feature = "testing"))]
#[inline(always)]
pub(crate) fn mark(_: &'static str) {}
#[cfg(feature = "testing")]
pub(crate) use runs::mark;
#[cfg(not(feature = "testing"))]
#[inline(always)]
pub(crate) fn paint_started() {}
#[cfg(not(feature = "testing"))]
#[inline(always)]
pub(crate) fn paint_ended(_: (), _: bool, _: usize) {}
#[cfg(not(feature = "testing"))]
#[inline(always)]
pub(crate) fn paint_commit(_: bool) {}
#[cfg(not(feature = "testing"))]
#[inline(always)]
pub(crate) fn pass_commit(_: bool) {}
#[cfg(feature = "testing")]
pub(crate) use runs::{paint_commit, paint_ended, paint_started, pass_commit};

/// Timestamps of the hops a Live batch takes from the pump to the UI thread (ticket 11 of
/// `.scratch/rebuild-on-change`; `testing` builds only, nothing in the app): [`hop`] notes the
/// time and a name, [`take_hops`] gives them back with the times as ms since the first one.
#[cfg(feature = "testing")]
mod hops {
    use std::sync::Mutex;
    use std::time::Instant;
    static HOPS: Mutex<Vec<(Instant, String)>> = Mutex::new(Vec::new());
    pub fn hop(name: &str) {
        HOPS.lock().unwrap_or_else(|e| e.into_inner()).push((Instant::now(), name.to_string()));
    }
    /// The hops since the last call, as (the `Instant` of each, its name).
    pub fn take_hops() -> Vec<(Instant, String)> {
        std::mem::take(&mut *HOPS.lock().unwrap_or_else(|e| e.into_inner()))
    }
}
#[cfg(feature = "testing")]
pub use hops::{hop, take_hops};
#[cfg(not(feature = "testing"))]
#[inline(always)]
pub(crate) fn hop(_: &str) {}

/// How long named pieces of work on the UI thread take (`.scratch/effect-listeners`; `testing`
/// builds only, nothing in the app): [`timed`] times until what it gives is dropped,
/// [`take_spans`] gives back what was timed since the last call.
#[cfg(feature = "testing")]
mod spans {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static SPANS: Mutex<Vec<(&'static str, Duration)>> = Mutex::new(Vec::new());
    pub(crate) struct Timed(&'static str, Instant);
    impl Drop for Timed {
        fn drop(&mut self) {
            let took = self.1.elapsed();
            SPANS.lock().unwrap_or_else(|e| e.into_inner()).push((self.0, took));
        }
    }
    pub(crate) fn timed(name: &'static str) -> Timed {
        Timed(name, Instant::now())
    }
    /// The pieces since the last call, in the order they ended.
    pub fn take_spans() -> Vec<(&'static str, Duration)> {
        std::mem::take(&mut *SPANS.lock().unwrap_or_else(|e| e.into_inner()))
    }
}
#[cfg(feature = "testing")]
pub use spans::take_spans;
#[cfg(feature = "testing")]
pub(crate) use spans::timed;
#[cfg(not(feature = "testing"))]
pub(crate) struct Timed;
#[cfg(not(feature = "testing"))]
#[inline(always)]
pub(crate) fn timed(_: &'static str) -> Timed {
    Timed
}
