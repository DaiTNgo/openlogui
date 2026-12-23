//! The Filter's and the Highlight Rules' work on a View: its Filter columns, the rows that pass and
//! the paint of each row, worked out whenever its Log Space, Filter or Rules change. It reads the
//! Log Space ([`SharedSpace`]), which the filter folder sits below, so it is the View's (ticket 18).

use crate::filter::compute::{self, ColInfo, Paints, Passing, Rule, paint};
use crate::filter::grow::{Grow, Kept};
use crate::filter::worked::{Answer, Build, PaintInputs, PassInputs};
use crate::highlight::grow;
use crate::view::TabView;
use crate::spaces::timeline::Space;
use crate::ws::{Page, Ws};
use log_core::filter::{FilterPass, FilterState};
use nsh_core::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// While lines only come in, the Filter columns are worked out at most this often.
const COLUMNS_EVERY: Duration = Duration::from_secs(1);

/// What the Filter columns of one View were last worked out from, and when.
#[derive(Default)]
struct ColumnsPace {
    made: Option<ColumnsOf>,
    at: Option<Instant>,
    /// Somebody could read them at the last look.
    read: bool,
    /// A timer for the lines that came in since runs.
    waiting: bool,
    /// The runs started, and the last one that wrote: an older one never writes over it.
    started: u64,
    written: u64,
}

#[derive(PartialEq)]
struct ColumnsOf {
    key: u64,
    lineage: u64,
    rows: usize,
    filter: FilterState,
}

fn columns_of(space: &Space) -> Vec<ColInfo> {
    space.with_rows(|_, idx| idx.columns_in_use().filter(|c| c.key != "stream").map(ColInfo::of).collect())
}

/// View `v`'s Filter columns as of now, for what reads them once (a command, Copy View): the signal is not
/// kept up with the lines while nothing shows them.
pub(crate) fn columns_now(v: TabView) -> Vec<ColInfo> {
    match v.file.get_untracked() {
        Some(sp) => columns_of(&sp.space),
        None => v.columns.get_untracked(),
    }
}

/// Whether the right dock shows (`shell/right_dock.rs`): each of its panels reads the columns. Tracked.
fn dock_shows(w: Ws) -> bool {
    w.side.get() && !w.tabs.with(|t| t.is_empty()) && !w.page.with(|p| matches!(p, Some(Page::Settings | Page::LogFormat(_) | Page::Command(_) | Page::Compare(_))))
}

/// The Filter columns of View `v` and, in the panel, its first rows. A new Log Space, rows made again and a
/// change of the Filter work them out at once. Lines that only come in do so while the dock shows them, at most
/// once in [`COLUMNS_EVERY`] (the last ones by a timer), and at once when the dock comes to show.
fn start_columns(v: TabView, w: Ws) {
    let TabView { file, filter, filter_columns, columns, .. } = v;
    let owner = Owner::current();
    let pace = Rc::new(RefCell::new(ColumnsPace::default()));
    let tick = signal(0u64);
    // A memo: what else changes around the dock does not wake the effect.
    let read = computed(move || w.shown.get() == v.id && dock_shows(w));
    effect(move || {
        // An Agent Tab shows: its own are worked out, and mirrored in (over the user's, which are then made again).
        if v.mirrored(w) {
            pace.borrow_mut().made = None;
            return;
        }
        let read = read.get();
        tick.get();
        let filter = filter.get();
        let Some(sp) = file.get() else {
            pace.borrow_mut().made = None;
            columns.set(Vec::new());
            return;
        };
        let pace = pace.clone();
        untracked(|| {
            let id = sp.key();
            let now = ColumnsOf { key: id, lineage: sp.space.lineage(), rows: sp.space.len(), filter };
            let mut p = pace.borrow_mut();
            let appeared = read && !p.read;
            p.read = read;
            let only_lines = p.made.as_ref().is_some_and(|m| m.key == now.key && m.filter == now.filter && (m.lineage == now.lineage || sp.space.rows_shared_with(m.lineage).is_some()));
            if only_lines {
                if p.made.as_ref() == Some(&now) || !read {
                    return;
                }
                let wait = p.at.map_or(Duration::ZERO, |at| COLUMNS_EVERY.saturating_sub(nsh_core::time::now().duration_since(at)));
                if !appeared && !wait.is_zero() {
                    if !p.waiting {
                        p.waiting = true;
                        drop(p);
                        let pace = pace.clone();
                        owner.run(|| {
                            set_timeout(wait, move || {
                                pace.borrow_mut().waiting = false;
                                tick.update(|n| *n += 1);
                            })
                        });
                    }
                    return;
                }
            }
            // A change of the Filter alone gives the panel no first rows: the user may just have closed the last one.
            let new_rows = p.made.as_ref().is_none_or(|m| (m.key, m.lineage, m.rows) != (now.key, now.lineage, now.rows));
            p.made = Some(now);
            p.at = Some(nsh_core::time::now());
            p.started += 1;
            let run = p.started;
            drop(p);
            #[cfg(any(test, feature = "testing"))]
            crate::diagnostics::probe::ran(|c| &mut c.column_builds);
            let space = sp.space.clone();
            spawn(async move {
                let Ok(cols) = blocking(move || columns_of(&space)).await else { return };
                if v.mirrored_now(w) || file.with_untracked(|f| f.as_ref().map(|f| f.key())) != Some(id) {
                    return;
                }
                if new_rows && filter_columns.get_untracked().is_empty() {
                    let first: Vec<String> = ["source", "level", "module"].iter().filter(|k| cols.iter().any(|c| &c.key == *k)).filter(|k| **k != "source" || sp.space.is_merged()).map(|k| k.to_string()).collect();
                    filter_columns.set(first);
                }
                if pace.borrow().written > run {
                    return;
                }
                pace.borrow_mut().written = run;
                columns.set(cols);
            });
        });
    });
}

/// Works the Filter columns, the passing rows and the paints of View `v`
/// out again whenever its Log Space, its Filter or the Project's Highlight
/// Rules change: the window's View (started by the root component) and each Agent Tab's
/// (`TabView::new`), under the View's owner. A run stops only the run of the
/// same View before it.
pub(crate) fn start_view(v: TabView, w: Ws) {
    let TabView { file, filter, time_from, time_to, filter_columns, columns, passing, paints, runs, .. } = v;
    start_columns(v, w);
    // The rows that pass.
    effect(move || {
        // A Filter changed again stops the run of the one before.
        let cancel = runs.pass.start();
        crate::diagnostics::probe::mark("pass effect");
        if v.mirrored(w) {
            return;
        }
        let Some(sp) = file.get() else {
            untracked(|| runs.pass_done.update(|m| m.forget()));
            passing.set(None);
            return;
        };
        let mut f = filter.get();
        let (typed_from, typed_to) = (time_from.get(), time_to.get());
        let inputs = PassInputs { filter: f.clone(), time_from: typed_from.clone(), time_to: typed_to.clone() };
        // `set_time_range` un-pauses (an edit of the user's); here it only reads.
        let paused = f.paused;
        f.set_time_range(&typed_from, &typed_to);
        f.paused = paused;
        let seq = compute::next_work();
        runs.pass_seq.set(seq);
        let (id, space) = (sp.key(), sp.space);
        let build = Build { key: id, lineage: space.lineage() };
        // What this run may build on: rows added to the same build are tested alone and join the rows kept.
        let answer = runs.pass_done.with_untracked(|m| m.answer_over(build, space.len(), &inputs, |l| space.rows_shared_with(l)));
        let kept = passing.with_untracked(|p| p.as_ref().filter(|p| p.space == id).map(|p| Kept { rows: p.rows.clone(), anchor: p.anchor }));
        let grow = Grow::new(answer, &typed_from, &typed_to, kept);
        crate::diagnostics::probe::mark("pass spawn");
        spawn(async move {
            crate::diagnostics::probe::mark("pass task");
            let stop = cancel.clone();
            let Ok(Some((rows, covered, anchor))) = blocking(move || {
                crate::diagnostics::probe::mark("pass blocking");
                let n = space.len();
                if !f.is_applied() {
                    return Some((FilterPass::All { rows: n }, n, 0.0));
                }
                space.with_rows(|rows, idx| {
                    let covered = log_core::rows::Rows::len(rows);
                    let newest = idx.time_span().map(|(_, last)| last);
                    let range = (compute::resolve(&f.time_range.from, newest), compute::resolve(&f.time_range.to, newest));
                    f.set_time_range(&range.0, &range.1);
                    let anchor = idx.anchor_day();
                    let start = grow.as_ref().map_or(0, |g| g.start(anchor));
                    let tail = f.evaluate_since(idx, rows, start, &stop)?;
                    let passed = match &grow {
                        Some(g) => g.join(start, tail),
                        None => FilterPass::from(tail),
                    };
                    Some((passed, covered, anchor))
                })
            })
            .await
            else {
                return;
            };
            crate::diagnostics::probe::mark("pass joined");
            // A run stopped since (a newer Filter, another Log Space) never writes, nor counts as work done.
            if compute::pass_commits(&cancel, runs.pass_seq.get_untracked(), seq) {
                crate::diagnostics::probe::mark("pass committing");
                runs.pass_done.update(|m| m.done(build, covered, inputs));
                crate::diagnostics::probe::mark("pass done noted");
                passing.set(Some(Passing::new(id, seq, rows).anchored(anchor).of_lineage(build.lineage)));
                crate::diagnostics::probe::mark("pass set");
            }
        });
    });
    // The paint of each row.
    effect(move || {
        // Rules changed again stop the run of the ones before.
        let cancel = runs.paint.start();
        if v.mirrored(w) {
            return;
        }
        let Some(sp) = file.get() else {
            paints.set(None);
            return;
        };
        // The user's View paints with the window's list (the Log Space's rules in force); an Agent Tab with its own (`TabView::rules_in_force`).
        let rules: Vec<Rule> = v.rules_in_force(w).into_iter().filter(|r| r.on).collect();
        let seq = compute::next_work();
        let (id, space) = (sp.key(), sp.space);
        let build = Build { key: id, lineage: space.lineage() };
        let inputs = PaintInputs { rules: rules.clone() };
        // Grown from N: the paints of rows `..N` of last time stand, only the rows from there are painted.
        let may = runs.paint_done.with_untracked(|m| m.answer_over(build, space.len(), &inputs, |l| space.rows_shared_with(l)));
        if rules.is_empty() {
            untracked(|| runs.paint_done.update(|m| m.forget()));
            paints.set(Some(Paints { space: id, seq, base: seq, rows: Arc::new(Vec::new()), colors: Vec::new(), ids: Vec::new() }));
            return;
        }
        spawn(async move {
            let colors: Vec<u32> = rules.iter().map(|r| r.color).collect();
            let ids: Vec<u64> = rules.iter().map(|r| r.id).collect();
            let stop = cancel.clone();
            let before = match may {
                Answer::Grown { from } => paints.with_untracked(|p| grow::kept(p.as_ref(), id, from, &colors, &ids)),
                Answer::Again { .. } => None,
            };
            // Grown paints keep the `base` of the ones they grew from, also where rows from some
            // place on moved and are painted again; a paint of all rows starts a new one.
            let base = before.as_ref().and_then(|_| paints.with_untracked(|p| p.as_ref().map(|p| p.base))).unwrap_or(seq);
            let Ok(Some((rows, covered))) = blocking(move || {
                space.with_rows(|rows, idx| {
                    let covered = log_core::rows::Rows::len(rows);
                    match before {
                        Some(kept) => grow::paint_grown(&rules, rows, Some(idx), kept, &stop),
                        None => paint(&rules, rows, idx, &stop).map(Arc::new),
                    }
                    .map(|p| (p, covered))
                })
            })
            .await
            else {
                return;
            };
            // A run stopped since (rules changed, another Log Space) never writes, nor counts as work done.
            if paints.with_untracked(|p| compute::paint_commits(&cancel, p.as_ref(), seq)) {
                runs.paint_done.update(|m| m.done(build, covered, inputs));
                compute::painted(seq, build.lineage);
                paints.set(Some(Paints { space: id, seq, base, rows, colors, ids }));
            }
        });
    });
}
