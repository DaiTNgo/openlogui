//! Filter and Highlight Rules of the shown Log Space: their conditions, and
//! what they give (the rows that pass the Filter, the paint of each row),
//! worked out off the UI thread on `log_core::filter` and `log_core::highlight`.
//!
//! The Filter never hides a row of the Parsed View: the rows that pass are kept
//! in [`crate::filter::Filter::passing`] for the Focus Pane. A Highlight Rule paints the
//! background of every row it matches.

use crate::ws::{ViewId, Ws};

use log_core::filter::{FilterPass, FilterState, parse_time_bound, relative_seconds as relative};
pub(crate) use log_core::filter::resolve_relative as resolve;
use nsh_core::prelude::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub use crate::highlight::paint::{ColInfo, Paints, RULE_COLOR_NAMES, Rule, RuleKind, parse_rule, row_ground, rule_colors};
pub(crate) use crate::highlight::paint::paint;
#[cfg(test)]
pub(crate) use crate::highlight::paint::{row_ground_on, rule_colors_for};

/// The rows that pass the Filter in one Log Space, for the Focus Pane.
#[derive(Clone, Debug)]
pub struct Passing {
    pub space: u64,
    seq: u64,
    pub rows: FilterPass,
    /// The index's `anchor_day` the Time Range was read against (`filter::grow`).
    pub anchor: f64,
    /// The `Space::lineage` the rows are of, when the run said so.
    lineage: Option<u64>,
}

impl PartialEq for Passing {
    fn eq(&self, o: &Self) -> bool {
        self.space == o.space && self.seq == o.seq
    }
}

impl Passing {
    /// The run that worked it out: the View's latest (`ViewRuns::pass_seq`)
    /// once that run is done.
    pub fn seq(&self) -> u64 {
        self.seq
    }

    /// The rows that pass in `space`, worked out by run `seq`.
    pub fn new(space: u64, seq: u64, rows: FilterPass) -> Self {
        Passing { space, seq, rows, anchor: 0.0, lineage: None }
    }

    /// The rows are those of a build of `lineage`.
    pub fn of_lineage(mut self, lineage: u64) -> Self {
        self.lineage = Some(lineage);
        self
    }

    /// The rows are numbers of another build than one of `lineage`: its rows moved since.
    pub fn stale(&self, lineage: u64) -> bool {
        self.lineage.is_some_and(|l| l != lineage)
    }

    /// The day the Time Range was read against.
    pub fn anchored(mut self, anchor: f64) -> Self {
        self.anchor = anchor;
        self
    }
}

thread_local! {
    /// (`Paints::seq`, the `Space::lineage` painted) of the paints written last, for the ruler.
    static PAINTED: std::cell::RefCell<std::collections::VecDeque<(u64, u64)>> = const { std::cell::RefCell::new(std::collections::VecDeque::new()) };
}

/// The paints of run `seq` are of a build of `lineage`. On the UI thread.
pub(crate) fn painted(seq: u64, lineage: u64) {
    PAINTED.with(|p| {
        let mut p = p.borrow_mut();
        p.push_back((seq, lineage));
        if p.len() > 64 {
            p.pop_front();
        }
    });
}

/// The lineage the paints of run `seq` are of, when noted.
pub(crate) fn paint_lineage(seq: u64) -> Option<u64> {
    PAINTED.with(|p| p.borrow().iter().rev().find(|x| x.0 == seq).map(|x| x.1))
}

/// The flag of one run of a work off the UI thread: set, the run stops.
#[derive(Clone, Default)]
struct Flag(Arc<AtomicBool>);

impl PartialEq for Flag {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.0, &o.0)
    }
}

/// The latest run of a work (the Filter's rows, the paints, Focus Find):
/// starting one stops the one before, so a change made again while a run
/// is under way never leaves full scans queued behind each other.
#[derive(Clone, Copy)]
pub struct Latest(Signal<Flag>);

impl Latest {
    pub fn new() -> Self {
        Latest(signal(Flag::default()))
    }

    /// Stops the run under way, if any, and gives the new run's flag.
    pub fn start(self) -> Arc<AtomicBool> {
        self.0.with_untracked(|f| f.0.store(true, Ordering::Relaxed));
        let flag = Flag::default();
        let out = flag.0.clone();
        self.0.set(flag);
        out
    }

    /// Stops the run under way, if any.
    pub fn stop(self) {
        self.0.with_untracked(|f| f.0.store(true, Ordering::Relaxed));
    }
}

/// A new number for a work started (the passing rows, the paints, the
/// Focus Tabs' lines), of any View: never the same twice, so the result of
/// one View mirrored into the window never passes for another's.
pub(crate) fn next_work() -> u64 {
    static WORKS: AtomicU64 = AtomicU64::new(0);
    WORKS.fetch_add(1, Ordering::Relaxed) + 1
}

/// Whether a run's result may be written: its flag is not set (no newer run
/// started since) and it is the run counted last.
pub(crate) fn run_commits(cancel: &AtomicBool, current: u64, seq: u64) -> bool {
    !cancel.load(Ordering::Relaxed) && current == seq
}

/// The passing rows of run `seq` replace the ones shown: not stopped, and the last started.
pub(crate) fn pass_commits(cancel: &AtomicBool, pass_seq: u64, seq: u64) -> bool {
    let ok = run_commits(cancel, pass_seq, seq);
    crate::diagnostics::probe::pass_commit(ok);
    ok
}

/// The paints of run `seq` replace `now`: not stopped, and newer than those shown.
pub(crate) fn paint_commits(cancel: &AtomicBool, now: Option<&Paints>, seq: u64) -> bool {
    let ok = !cancel.load(Ordering::Relaxed) && now.is_none_or(|p| p.seq < seq);
    crate::diagnostics::probe::paint_commit(ok);
    ok
}

impl Default for Latest {
    fn default() -> Self {
        Self::new()
    }
}


/// What the Filter's Clear all, Time Range × and Undo read and write of one View (made from a
/// `TabView` by `view::tab_view`: the Filter folder sits below the View).
#[derive(Clone, Copy)]
pub struct ViewFilter {
    pub id: ViewId,
    pub filter: Signal<FilterState>,
    pub time_from: Signal<String>,
    pub time_to: Signal<String>,
}

impl ViewFilter {
    /// Whether the window shows the View now.
    fn on_screen(&self, w: Ws) -> bool {
        w.shown.get_untracked() == self.id
    }
}

/// The × of a pattern condition in the Filter's Patterns card: Focus on it
/// stops, with an Undo.
pub fn stop_focusing(w: Ws, v: ViewFilter, pattern: &log_core::pattern::template::Template) {
    let before = undo_point(w, v);
    if !v.filter.with_untracked(|f| f.focuses_on(pattern)) {
        return;
    }
    v.filter.update(|f| {
        f.stop_focusing(pattern);
    });
    if v.on_screen(w) {
        let short: String = pattern.text().chars().take(60).collect();
        w.did(format!("Stopped focusing on: {short}"), before);
    }
}

/// "Clear all" of View `v` (shown or not; see [`crate::filter::Filter::clear_all`]).
/// On screen the panel's columns fold, with the status bar's note and Undo.
pub fn clear_filter(w: Ws, v: ViewFilter) {
    let before = undo_point(w, v);
    v.filter.set(FilterState::default());
    v.time_from.set(String::new());
    v.time_to.set(String::new());
    if v.on_screen(w) {
        w.filter.open.set(Vec::new());
        w.did("Cleared the Filter".to_string(), before);
    }
}

/// The × of the card of column `key` (named `name`) in View `v`: its conditions go. On screen with an Undo.
pub fn clear_column(w: Ws, v: ViewFilter, key: &str, name: &str) {
    let before = undo_point(w, v);
    v.filter.update(|f| f.clear_column(key));
    if v.on_screen(w) {
        w.did(format!("Cleared {name} in the Filter"), before);
    }
}

/// The Time Range's × in View `v` (shown or not): From and To emptied. On
/// screen with an Undo.
pub fn clear_time_range(w: Ws, v: ViewFilter) {
    let before = undo_point(w, v);
    v.time_from.set(String::new());
    v.time_to.set(String::new());
    if v.on_screen(w) {
        w.did("Cleared the Time Range".to_string(), before);
    }
}

/// What Undo puts back after "Clear all" or the Time Range's × in View `v`.
pub(crate) fn undo_point(w: Ws, v: ViewFilter) -> crate::ws::Undo {
    crate::filter::Undo::Filter {
        at: crate::highlight::of_view::view_key(w),
        filter: v.filter.get_untracked(),
        from: v.time_from.get_untracked(),
        to: v.time_to.get_untracked(),
    }
    .into()
}

/// How a typed Time bound reads (View Settings: a relative bound is noted, an unreadable one skipped).
pub(crate) fn time_check(typed: &str) -> log_core::view_settings::TimeCheck {
    use log_core::view_settings::TimeCheck;
    let t = typed.trim();
    if relative(t).is_some() {
        TimeCheck::Relative
    } else if parse_time_bound(t, 0.0).is_ok() {
        TimeCheck::Ok
    } else {
        TimeCheck::Unreadable
    }
}

/// Whether a Time field holds a time it reads (empty is fine: no bound).
pub fn time_ok(typed: &str) -> bool {
    let t = typed.trim();
    t.is_empty() || relative(t).is_some() || parse_time_bound(t, 0.0).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use log_core::palette::Tone;

    fn cols() -> Vec<ColInfo> {
        vec![ColInfo { key: "level".into(), name: "LEVEL".into(), values: vec![("ERROR".into(), "error".into(), 1)], overflow: false, lines: 1 }]
    }

    #[test]
    fn a_stopped_filter_run_never_writes_its_rows() {
        let run = AtomicBool::new(false);
        assert!(pass_commits(&run, 3, 3));
        assert!(!pass_commits(&run, 4, 3), "a newer Filter was started");
        // Stopped by another Log Space (or no Log Space), with no newer count.
        run.store(true, Ordering::Relaxed);
        assert!(!pass_commits(&run, 3, 3));
    }

    #[test]
    fn a_stopped_paint_run_never_writes_its_paints() {
        let now = |space, seq| Paints { space, seq, base: seq, rows: Arc::new(vec![1]), colors: vec![0xff0000], ids: vec![1] };
        let run = AtomicBool::new(false);
        assert!(paint_commits(&run, None, 2));
        assert!(paint_commits(&run, Some(&now(1, 1)), 2));
        assert!(!paint_commits(&run, Some(&now(2, 3)), 2), "newer paints shown");
        // The slow run of Log Space 1, stopped when Log Space 2 opened and
        // painted first: it never replaces Log Space 2's paints.
        run.store(true, Ordering::Relaxed);
        assert!(!paint_commits(&run, Some(&now(2, 1)), 2));
        assert!(!paint_commits(&run, None, 2));
    }

    #[test]
    fn reads_a_column_rule_or_an_expression() {
        let colors = rule_colors_for(Tone::Light);
        let r = parse_rule(1, "LEVEL = ERROR", colors[0], &cols()).unwrap();
        assert!(matches!(r.kind, RuleKind::Column(ref h) if h.condition.column == "level" && h.condition.values == vec!["error".to_string()]));
        assert_eq!(r.text, "LEVEL = ERROR");
        let r = parse_rule(2, "timeout && payment", colors[1], &cols()).unwrap();
        assert_eq!(r.kind, RuleKind::Expr("timeout && payment".into()));
        assert!(parse_rule(3, "  ", colors[1], &cols()).is_err());
        assert!(parse_rule(3, "(open", colors[1], &cols()).is_err());
    }

    #[test]
    fn reads_relative_times() {
        assert_eq!(relative("-15m"), Some(900.0));
        assert_eq!(resolve("-15m", Some(1000.0)), "100.000");
        assert!(time_ok("10:30") && time_ok("2026-12-08 10:30:00") && time_ok("-15m") && time_ok(""));
        assert!(!time_ok("soon"));
    }

    #[test]
    fn rule_swatches_follow_theme_tone_and_keep_contrast() {
        use log_core::color_math::contrast_ratio;
        let light = rule_colors_for(Tone::Light);
        let dark = rule_colors_for(Tone::Dark);
        assert_ne!(light, dark);
        for (l, d) in light.into_iter().zip(dark) {
            assert_ne!(l, d);
        }
        for e in log_core::zed_theme::bundled() {
            let t = &e.tokens;
            let tone = if t.dark { Tone::Dark } else { Tone::Light };
            for c in rule_colors_for(tone) {
                let g = row_ground_on(t.BG, c, t.dark);
                let r = contrast_ratio(t.FG, g);
                assert!(r >= 4.5, "{}: FG #{:06X} on rule ground #{g:06X} (swatch #{c:06X}) = {r:.2}", e.name, t.FG);
            }
        }
    }

    #[test]
    fn a_painted_row_reads_in_every_theme() {
        use log_core::color_math::contrast_ratio;
        for e in log_core::zed_theme::bundled() {
            let t = &e.tokens;
            let tone = if t.dark { Tone::Dark } else { Tone::Light };
            for c in rule_colors_for(tone) {
                let g = row_ground_on(t.BG, c, t.dark);
                for (name, ink) in [("FG", t.FG), ("ERROR", t.LV_ERROR), ("WARN", t.LV_WARN), ("STRING", t.SYN_STRING), ("KEY", t.SYN_KEY)] {
                    let r = contrast_ratio(ink, g);
                    assert!(r >= 3.0, "{}: {name} #{ink:06X} on rule ground #{g:06X} = {r:.2}", e.name);
                }
                assert!(contrast_ratio(t.FG, g) >= 4.5, "{}: text on #{g:06X}", e.name);
            }
        }
    }

}
