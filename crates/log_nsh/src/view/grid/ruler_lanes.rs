//! The overview ruler's lanes and the Marker hits over it.

use crate::kit::colors;
use crate::kit::*;
use crate::kit::tokens::{Palette, AppTheme};
use nsh_base::theme;
use crate::ws::*;
use nsh_core::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// `color` as a lane draws a stretch of `step` (1..=`STEPS`): laid over the
/// ruler's ground at an alpha that grows with the step, so a stretch with one
/// row is pale and the fullest is the lane's own color.
pub(crate) fn lane_color(p: &Palette, color: u32, step: u8) -> u32 {
    use crate::view::ruler::STEPS;
    let alpha = 0.30 + 0.70 * (step.clamp(1, STEPS) - 1) as f32 / (STEPS - 1) as f32;
    colors::mix(p.ruler(), color, alpha)
}

/// A stripe of one lane: stretch `i` of `n`, `left`/`width` pixels in from the strip's left edge.
fn lane_stripe(lane: (f32, f32), i: usize, n: usize, color: u32) -> View {
    view().absolute().left(px(lane.0)).w(px(lane.1)).top(relative(i as f32 / n as f32)).h(relative(1.0 / n as f32)).bg(rgb(color))
}

/// The rows the Filter lets through, when there is a Filter on the Log Space
/// shown (tracked: what draws from it is made again when the Filter's rows are).
/// None: no Filter, or its rows are not worked out yet for this Log Space, so
/// every row counts.
pub(crate) fn passing_rows(w: Ws) -> Option<Arc<log_core::row_set::RowSet>> {
    let key = w.file.with(|f| f.as_ref().map(|f| f.key()))?;
    w.filter.passing().with(|p| match p {
        Some(p) if p.space == key => match &p.rows {
            log_core::filter::FilterPass::Rows(r) => Some(r.clone()),
            log_core::filter::FilterPass::All { .. } => None,
        },
        _ => None,
    })
}

/// What `with_pass_levels` counted last, per Log Space (a few at a time): the
/// Filter's rows are made again on every Live batch, but the rows read before
/// stay the same while the Log Space (its key and lineage) and the Filter do,
/// so only the rows after those counted are read. Rows merged in above the end
/// (Row Order Time) cut the counts where they start to differ.
struct LevelsCache {
    build: crate::spaces::Build,
    /// The Log Space's rows when counted.
    covered: usize,
    /// The Filter `counted` was made under; None while that is not known (see below).
    filter: Option<log_core::filter::FilterState>,
    /// The rows `counted` was read from, kept so no later set can be taken for it.
    seen: Arc<log_core::row_set::RowSet>,
    counted: crate::view::ruler::PassLevels,
}

thread_local! {
    static LEVELS: std::cell::RefCell<Vec<LevelsCache>> = const { std::cell::RefCell::new(Vec::new()) };
}

const LEVELS_KEPT: usize = 4;

/// Whether the Filter's rows are numbers of another build than one of `lineage`.
fn pass_stale(w: Ws, lineage: u64) -> bool {
    w.filter.passing().with_untracked(|p| p.as_ref().is_some_and(|p| p.stale(lineage)))
}

/// How many of the first rows counted at lineage `was` (over `covered` rows) still
/// stand in `space`: all (`usize::MAX`) in the same lineage; None: count afresh.
fn standing(space: &crate::spaces::timeline::Space, was: u64, covered: usize) -> Option<usize> {
    if was == space.lineage() {
        return Some(usize::MAX);
    }
    space.rows_shared_with(was).map(|n| n.min(covered))
}

/// `f` over the errors and warns among `rows`, the rows the Filter lets
/// through in the Log Space shown, counted incrementally (see `LevelsCache`).
/// Equals a count of all of `rows`. A relative Time Range moves with the
/// newest line and can drop rows already counted, so it counts afresh.
///
/// While `rows` are still those of an older build (its rows moved, the pass of
/// this one has not landed), they are not read against it: `f` gets what was
/// counted last, None when nothing was.
///
/// The Filter's signal changes before its new rows arrive, and this can run
/// in between with the old rows: those are counted but not labelled with the
/// new Filter (`filter` None), so the next set, which is made under it, is
/// counted afresh and only the ones after that extend.
fn with_pass_levels<R>(w: Ws, rows: &Arc<log_core::row_set::RowSet>, f: impl FnOnce(&crate::view::ruler::PassLevels, usize) -> R) -> Option<R> {
    use crate::view::ruler::PassLevels;
    let (build, space) = w.file.with(|f| f.as_ref().map(|f| (f.build(), f.space.clone())))?;
    let total = space.len();
    let level = |r: usize| space.level_at(r);
    if pass_stale(w, build.lineage) {
        return LEVELS.with(|c| c.borrow().iter().find(|e| e.build.key == build.key).map(|e| f(&e.counted, total)));
    }
    let ranged = w.filter.time_from().with_untracked(|s| !s.is_empty()) || w.filter.time_to().with_untracked(|s| !s.is_empty());
    let filter = w.filter.filter().with_untracked(|f| f.clone());
    Some(LEVELS.with(|c| {
        let mut c = c.borrow_mut();
        let at = c.iter().position(|e| e.build.key == build.key);
        let mut prev = at.map(|i| c.remove(i));
        let extended = !ranged
            && prev.as_mut().is_some_and(|e| {
                if e.filter.as_ref() != Some(&filter) {
                    return false;
                }
                let Some(n) = standing(&space, e.build.lineage, e.covered) else { return false };
                if n < usize::MAX {
                    e.counted.cut(rows, n);
                }
                e.counted.extend(rows, total, level)
            });
        let entry = if extended {
            let mut e = prev.expect("extended");
            (e.build, e.covered, e.seen) = (build, total, rows.clone());
            e
        } else {
            // The same set as before, now under another Filter: its rows are of the old one.
            let stale = prev.as_ref().is_some_and(|e| Arc::ptr_eq(&e.seen, rows));
            let filter = (!stale && !ranged).then_some(filter);
            LevelsCache { build, covered: total, filter, seen: rows.clone(), counted: PassLevels::from_rows(rows, total, level) }
        };
        let out = f(&entry.counted, total);
        c.push(entry);
        if c.len() > LEVELS_KEPT {
            c.remove(0);
        }
        out
    }))
}

/// What `with_pass_hits` counted last, per Log Space (a few at a time), as `LevelsCache` does for
/// levels: the passing rows painted by a pinned rule, kept while nothing they were read from changed.
struct HitsCache {
    build: crate::spaces::Build,
    /// As `LevelsCache::covered`.
    covered: usize,
    /// As `LevelsCache::filter`.
    filter: Option<log_core::filter::FilterState>,
    seen: Arc<log_core::row_set::RowSet>,
    /// The paints' `base` (equal: the bytes of the rows both cover are the same) and the places of the pinned rules.
    base: u64,
    places: Vec<u8>,
    counted: log_core::ruler::PassHits,
}

thread_local! {
    static HITS: std::cell::RefCell<Vec<HitsCache>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// `f` over the passing rows `rows` that the pinned rules (`places` in `paints`) painted, counted
/// incrementally: the rows after those counted are read, not all of them. Equals a count of all of
/// `rows`. Counts afresh on a relative Time Range, another Log Space, Filter, paint of all rows
/// (`Paints::base`) or pinned rules, and when `rows` is not the set grown at its end; rows merged in
/// cut the counts. Waits, as `with_pass_levels`, while `rows` or `paints` are of an older build.
fn with_pass_hits<R>(w: Ws, rows: &Arc<log_core::row_set::RowSet>, paints: &crate::highlight::paint::Paints, places: &[u8], f: impl FnOnce(&log_core::ruler::PassHits, usize) -> R) -> Option<R> {
    use log_core::ruler::PassHits;
    let (build, space) = w.file.with(|f| f.as_ref().map(|f| (f.build(), f.space.clone())))?;
    let total = crate::view::actions::line_count(w);
    let hit = |r: usize| paints.bytes().get(r).map(|b| places.contains(b));
    if pass_stale(w, build.lineage) || crate::filter::compute::paint_lineage(paints.seq).is_some_and(|l| l != build.lineage) {
        return HITS.with(|c| c.borrow().iter().find(|e| e.build.key == build.key).map(|e| f(&e.counted, total)));
    }
    let ranged = w.filter.time_from().with_untracked(|s| !s.is_empty()) || w.filter.time_to().with_untracked(|s| !s.is_empty());
    let filter = w.filter.filter().with_untracked(|f| f.clone());
    Some(HITS.with(|c| {
        let mut c = c.borrow_mut();
        let at = c.iter().position(|e| e.build.key == build.key);
        let mut prev = at.map(|i| c.remove(i));
        let extended = !ranged
            && prev.as_mut().is_some_and(|e| {
                if e.filter.as_ref() != Some(&filter) || e.base != paints.base || e.places != places {
                    return false;
                }
                let Some(n) = standing(&space, e.build.lineage, e.covered) else { return false };
                if n < usize::MAX {
                    e.counted.cut(rows, n);
                }
                e.counted.extend(rows, total, hit)
            });
        let entry = if extended {
            let mut e = prev.expect("extended");
            (e.build, e.covered, e.seen) = (build, total, rows.clone());
            e
        } else {
            let stale = prev.as_ref().is_some_and(|e| Arc::ptr_eq(&e.seen, rows));
            let filter = (!stale && !ranged).then_some(filter);
            HitsCache { build, covered: total, filter, seen: rows.clone(), base: paints.base, places: places.to_vec(), counted: PassHits::from_rows(rows, total, hit) }
        };
        let out = f(&entry.counted, total);
        c.push(entry);
        if c.len() > LEVELS_KEPT {
            c.remove(0);
        }
        out
    }))
}

/// What `all_hits` counted last, per Log Space (a few at a time): the rows a pinned rule painted
/// among all rows, kept while the paints only grow.
struct PaintedCache {
    space: u64,
    /// `Paints::seq` of the paints counted, and the lineage they are of when known.
    seq: u64,
    lineage: Option<u64>,
    /// As `HitsCache`.
    base: u64,
    places: Vec<u8>,
    counted: log_core::ruler::PaintHits,
}

thread_local! {
    static PAINTED: std::cell::RefCell<Vec<PaintedCache>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// How many of the rows the pinned rules (`places` in `paints`) painted lie in each of `n`
/// stretches, with no Filter: `with_pass_hits` over every row. Equals `count_pinned` over all of
/// `paints`, but a Live batch reads the rows it added. Counts afresh on another paint of all rows
/// (`Paints::base`) or other pinned rules, and when the paints are of a build not known to
/// continue the one counted (a trim); rows merged in cut the counts.
fn all_hits(w: Ws, paints: &crate::highlight::paint::Paints, places: &[u8], n: usize) -> Vec<u32> {
    use log_core::ruler::PaintHits;
    let lineage = crate::filter::compute::paint_lineage(paints.seq);
    // How many of the first rows counted at lineage `was` still stand in `paints`.
    let standing = |was: Option<u64>| -> Option<usize> {
        let (was, now) = (was?, lineage?);
        if was == now {
            return Some(usize::MAX);
        }
        // Only the shown build can say, so the paints must be of that one.
        w.file.with_untracked(|f| f.as_ref().filter(|f| f.key() == paints.space && f.space.lineage() == now).and_then(|f| f.space.rows_shared_with(was)))
    };
    PAINTED.with(|c| {
        let mut c = c.borrow_mut();
        let prev = c.iter().position(|e| e.space == paints.space).map(|i| c.remove(i));
        let kept = prev.filter(|e| e.base == paints.base && e.places == places).and_then(|mut e| {
            // The same paints as last time (another height, or a signal that changed nothing here): nothing to read.
            if e.seq != paints.seq {
                e.counted.cut(standing(e.lineage)?);
                e.counted.extend(paints.bytes())?;
                (e.seq, e.lineage) = (paints.seq, lineage);
            }
            Some(e)
        });
        let entry = kept.unwrap_or_else(|| {
            let _t = crate::diagnostics::probe::timed("ruler.count_pinned");
            let mut counted = PaintHits::new(places);
            counted.extend(paints.bytes());
            PaintedCache { space: paints.space, seq: paints.seq, lineage, base: paints.base, places: places.to_vec(), counted }
        });
        let out = entry.counted.stretches(paints.bytes(), n);
        c.push(entry);
        if c.len() > LEVELS_KEPT {
            c.remove(0);
        }
        out
    })
}

/// Errors and warns of the shown Log Space: of the rows the Filter lets
/// through when it has one (so a Filter on a MODULE says how many errors that
/// module has), else of all rows, from the counts made when it was read.
/// None while no Log Space is shown. Tracked.
pub(crate) fn level_totals(w: Ws) -> Option<[usize; 2]> {
    let rows = passing_rows(w);
    let whole = w.stats.with(|s| s.as_ref().map(|s| [s.errors, s.warns]));
    let Some(rows) = rows else { return whole };
    with_pass_levels(w, &rows, |p, total| {
        let all = p.before(total);
        [all[0], all[1]]
    })
}

/// The rows of the shown Log Space that hold a Marker, ascending.
fn marker_rows(w: Ws) -> impl Fn() -> Vec<usize> + Copy {
    // The key through its own computed: a Live batch writes `w.file` and wakes it, but only a
    // changed key wakes the rows below.
    let key = computed(move || w.file.with(|f| f.as_ref().map(|f| f.key())));
    let rows = computed(move || {
        let Some(space) = key.get() else { return Vec::new() };
        let mut rows: Vec<usize> = w.marks.kept().with(|k| k.markers.iter().filter(|m| m.space == space).map(|m| m.row).collect());
        rows.sort_unstable();
        rows.dedup();
        rows
    });
    move || rows.get()
}

/// How often a lane is made again while all that changes is that lines came in.
const LANE_EVERY: Duration = Duration::from_millis(1000);

/// A result that answers a choice of the user's some time after it: the
/// Filter's rows, Search's, the paints of all rows. Equal: the same one.
#[derive(Clone)]
enum Answer {
    None,
    Rows(Arc<log_core::row_set::RowSet>),
    Paint(u64),
}

impl PartialEq for Answer {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Answer::None, Answer::None) => true,
            (Answer::Rows(a), Answer::Rows(b)) => Arc::ptr_eq(a, b),
            (Answer::Paint(a), Answer::Paint(b)) => a == b,
            _ => false,
        }
    }
}

/// The rows the Filter lets through, as an [`Answer`]. Tracked.
fn filter_answer(w: Ws) -> Answer {
    passing_rows(w).map_or(Answer::None, Answer::Rows)
}

/// The Filter as the user set it. Tracked.
fn filter_choice(w: Ws) -> (log_core::filter::FilterState, String, String) {
    (w.filter.filter().get(), w.filter.time_from().get(), w.filter.time_to().get())
}

struct Pace<I> {
    choices: Option<I>,
    /// The results as they were when the choices last changed, until each changes.
    awaited: [Option<Answer>; 2],
    drawn: Option<nsh_core::time::Instant>,
    /// A timer for the last steps runs.
    waiting: bool,
}

/// What a lane shows of `steps`. At once when what the user chose changed
/// (`said` gives those choices, and the results that answer them: the first
/// change of each after the choices counts as theirs), and when the lane was
/// blank or goes blank. Else, as when lines come in, at most every
/// [`LANE_EVERY`], and the last steps are always shown in the end.
fn paced<T, I>(steps: Memo<T>, blank: fn(&T) -> bool, said: impl Fn() -> (I, [Answer; 2]) + 'static) -> Signal<T>
where
    T: Clone + PartialEq + Default + 'static,
    I: PartialEq + 'static,
{
    let shown = signal(T::default());
    // The timer is not the effect's: the next run of the effect would cancel it.
    let owner = Owner::current();
    let pace = Rc::new(RefCell::new(Pace::<I> { choices: None, awaited: [None, None], drawn: None, waiting: false }));
    effect(move || {
        let new = steps.get();
        let (choices, answers) = said();
        untracked(|| {
            let mut p = pace.borrow_mut();
            let mut users = false;
            if p.choices.as_ref() != Some(&choices) {
                p.choices = Some(choices);
                p.awaited = answers.map(Some);
                users = true;
            } else {
                for (answer, awaited) in answers.into_iter().zip(p.awaited.iter_mut()) {
                    if awaited.as_ref().is_some_and(|before| *before != answer) {
                        *awaited = None;
                        users = true;
                    }
                }
            }
            let old = shown.get_untracked();
            if old == new {
                return;
            }
            let now = nsh_core::time::now();
            let wait = p.drawn.map_or(Duration::ZERO, |at| LANE_EVERY.saturating_sub(now.duration_since(at)));
            if users || wait.is_zero() || blank(&old) != blank(&new) {
                p.drawn = Some(now);
                drop(p);
                shown.set(new);
            } else if !p.waiting {
                p.waiting = true;
                drop(p);
                let pace = pace.clone();
                owner.run(|| {
                    set_timeout(wait, move || {
                        {
                            let mut p = pace.borrow_mut();
                            p.waiting = false;
                            p.drawn = Some(nsh_core::time::now());
                        }
                        shown.set(steps.get_untracked());
                    });
                });
            }
        });
    });
    shown
}

/// Where each Marker's stripe goes and the row it is of, one a stretch. A memo
/// over `line_count`: a batch that moves no Marker to another stretch changes nothing.
fn marker_places(w: Ws) -> Memo<Vec<(usize, usize)>> {
    use crate::view::ruler as rl;
    let markers = marker_rows(w);
    computed(move || {
        let rows = markers();
        if rows.is_empty() {
            return Vec::new();
        }
        let total = crate::view::actions::line_count(w);
        let mut places: Vec<(usize, usize)> = rows.into_iter().map(|r| (rl::stretch_of(r, total, rl::MAX_STRETCHES), r)).collect();
        places.dedup_by_key(|p| p.0);
        places
    })
}

/// The overview ruler: four lanes, left to right (spec `overview-ruler`).
/// Highlight (the rules pinned to it, in gray), Level (Error red, Warn
/// amber), Match (Search's, the accent) and Marker (a thin stripe in the text
/// color). The first three are drawn by how much a stretch holds, in steps of
/// darkness against the fullest stretch of the lane; a Marker is a point.
/// The user's own colors (a rule's, a Marker's) are not on the ruler: dozens
/// of them cannot mix in a few pixels, and the ruler says where, not which.
///
/// The stretches follow the ruler's height (one per 2 px), counted from what
/// the app keeps per row (levels, the paint of each row, Search's rows), so
/// the cost is the pixels, not the lines. Each lane is its own View and is
/// made again only when its own steps change; while lines come in, the first
/// three at most every [`LANE_EVERY`] ([`paced`]).
/// Views, not a canvas: a canvas drew no faster (`tests/ruler_cost.rs`)
/// and has to draw again whenever the ruler's height changes.
pub fn ruler(w: Ws) -> impl IntoElement {
    use crate::view::ruler as rl;
    let Ws { stats, search, .. } = w;
    let height = signal(0.0f32);
    let stretches = computed(move || rl::stretches_for_height(height.get()));
    // Level: (step, the stretch has more errors than warns).
    let level = computed(move || {
        let n = stretches.get();
        // Counted again when the counts are (an open, a Live batch) and when the Filter's rows are.
        stats.with(|_| ());
        // The rows the Filter lets through, as the Matches are; else every row, from the levels kept.
        let b: Vec<[u32; 2]> = match passing_rows(w) {
            Some(rows) => with_pass_levels(w, &rows, |p, total| p.stretches(total, n).0).unwrap_or_default(),
            None => w.file.with(|f| f.as_ref().map(|f| f.space.level_stretches(n).iter().map(|x| [x.errors as u32, x.warns as u32]).collect())).unwrap_or_default(),
        };
        let max = b.iter().map(|x| x[0] + x[1]).max().unwrap_or(0);
        b.iter().map(|x| (rl::step(x[0] + x[1], max), x[0] >= x[1])).collect::<Vec<(u8, bool)>>()
    });
    let level = paced(level, |v| v.iter().all(|x| x.0 == 0), move || ((w.shown_key.get(), stretches.get(), filter_choice(w)), [filter_answer(w), Answer::None]));
    let matches = computed(move || {
        let n = stretches.get();
        let total = crate::view::actions::line_count(w);
        search.found().with(|m| rl::steps_of(&rl::count_by_prefix(0..total, n, |r| m.rows.partition_point(r))))
    });
    let matches = paced(matches, |v| v.iter().all(|s| *s == 0), move || {
        let found = Answer::Rows(search.found().with(|m| m.rows.clone()));
        ((w.shown_key.get(), stretches.get(), search.query().get(), search.regex().get()), [found, Answer::None])
    });
    let highlight = computed(move || {
        let n = stretches.get();
        let pinned: Vec<u64> = w.hl.rules().with(|v| v.iter().filter(|r| r.on && r.pinned).map(|r| r.id).collect());
        if pinned.is_empty() {
            return Vec::new();
        }
        // Over the rows the Filter lets through when there is a Filter, as the other lanes.
        let rows = passing_rows(w);
        w.filter.paints().with(|p| {
            p.as_ref()
                .map(|p| {
                    let places = p.places_of(&pinned);
                    match &rows {
                        Some(rows) => with_pass_hits(w, rows, p, &places, |h, total| rl::steps_of(&h.stretches(total, n))).unwrap_or_default(),
                        None => rl::steps_of(&all_hits(w, p, &places, n)),
                    }
                })
                .unwrap_or_default()
        })
    });
    let highlight = paced(highlight, |v| v.iter().all(|s| *s == 0), move || {
        let painted = w.filter.paints().with(|p| p.as_ref().map_or(Answer::None, |p| Answer::Paint(p.base)));
        ((w.shown_key.get(), stretches.get(), w.hl.rules().get(), filter_choice(w)), [filter_answer(w), painted])
    });
    let markers = marker_places(w);
    view()
        .w(px(size::RULER_W))
        .h_full()
        .flex_none()
        .relative()
        .bg(move || theme().ruler())
        .border_l(px(1.0))
        .border_color(move || theme().line_soft())
        .on_layout(move |b: &Bounds<Points>| {
            if (height.get_untracked() - b.size.height.0).abs() > 0.5 {
                height.set(b.size.height.0);
            }
        })
        .test_id("ruler")
        // Highlight: the pinned rules, in gray.
        .child(dynamic(move || {
            let steps = highlight.get();
            let n = steps.len().max(1);
            let pal = Palette::now();
            #[cfg(any(test, feature = "testing"))]
            crate::diagnostics::probe::ran(|c| &mut c.ruler_highlight_builds);
            steps.iter().enumerate().filter(|(_, s)| **s > 0).map(|(i, s)| lane_stripe(rl::LANE_HIGHLIGHT, i, n, lane_color(&pal, pal.muted(), *s))).collect::<Vec<View>>()
        }))
        // Level: errors and warns.
        .child(dynamic(move || {
            let levels = level.get();
            let n = levels.len().max(1);
            let pal = Palette::now();
            let (error, warn) = (pal.error(), pal.warn());
            let marks: Vec<View> = levels.iter().enumerate().filter(|(_, (s, _))| *s > 0).map(|(i, (s, e))| lane_stripe(rl::LANE_LEVEL, i, n, lane_color(&pal, if *e { error } else { warn }, *s)).test_id("ruler-level")).collect();
            #[cfg(any(test, feature = "testing"))]
            crate::diagnostics::probe::ruler_marks(marks.len());
            marks
        }))
        // The Matches, over the errors.
        .child(dynamic(move || {
            let steps = matches.get();
            let n = steps.len().max(1);
            let pal = Palette::now();
            let color = pal.ruler_match();
            let ticks: Vec<View> = steps.iter().enumerate().filter(|(_, s)| **s > 0).map(|(i, s)| lane_stripe(rl::LANE_MATCH, i, n, lane_color(&pal, color, *s)).test_id("ruler-match")).collect();
            #[cfg(any(test, feature = "testing"))]
            crate::diagnostics::probe::ruler_matches(ticks.len());
            ticks
        }))
        // The Markers: a stripe each, whole, on top.
        .child(dynamic(move || {
            let n = rl::MAX_STRETCHES;
            let fg = Palette::now().fg();
            #[cfg(any(test, feature = "testing"))]
            crate::diagnostics::probe::ran(|c| &mut c.ruler_marker_builds);
            markers.get().into_iter().map(|(i, _)| view().absolute().left(px(rl::LANE_MARKER.0)).w(px(rl::LANE_MARKER.1)).top(relative(i as f32 / n as f32)).h(px(rl::MARKER_H)).bg(rgb(fg)).test_id("ruler-marker")).collect::<Vec<View>>()
        }))
}

/// Over the vertical bar (which takes presses on the ruler): a press on a
/// Marker's stripe, or within 3 px above or below it, scrolls to the Marker's
/// line; anywhere else the bar keeps the press (spec `overview-ruler`, "Bấm
/// trên ruler").
pub fn ruler_marker_hits(w: Ws) -> View {
    use crate::view::ruler as rl;
    let markers = marker_places(w);
    view().absolute().top(px(0.0)).bottom(px(0.0)).left(px(0.0)).right(px(0.0)).pointer_events(PointerEvents::BoxNone).child(dynamic(move || {
        let n = rl::MAX_STRETCHES;
        #[cfg(any(test, feature = "testing"))]
        crate::diagnostics::probe::ran(|c| &mut c.ruler_hit_builds);
        markers
            .get()
            .into_iter()
            .map(|(i, row)| {
                let at = i as f32 / n as f32;
                view().absolute().top(relative(at)).left(px(rl::LANE_MARKER.0 - 2.0)).w(px(rl::LANE_MARKER.1 + 4.0)).h(px(0.0)).pointer_events(PointerEvents::BoxNone).child(
                    view()
                        .absolute()
                        .top(px(-rl::MARKER_SNAP_PX))
                        .left(px(0.0))
                        .right(px(0.0))
                        .h(px(2.0 * rl::MARKER_SNAP_PX + rl::MARKER_H))
                        .cursor_pointer()
                        .test_id("ruler-marker-hit")
                        .on_press(move || crate::spaces::show::show_line(w, row)),
                )
            })
            .collect::<Vec<View>>()
    }))
}
