//! The Filter's and the Highlight Rules' work on a View: its Filter columns, the rows that pass and
//! the paint of each row, worked out whenever its Log Space, Filter or Rules change. It reads the
//! Log Space ([`SharedSpace`]), which the filter folder sits below, so it is the View's (ticket 18).

use crate::filter::compute::{self, ColInfo, Paints, Passing, Rule, paint};
use crate::filter::grow::{Grow, Kept};
use crate::filter::worked::{Answer, Build, PaintInputs, PassInputs};
use crate::highlight::grow;
use crate::view::TabView;
use crate::ws::Ws;
use log_core::filter::FilterPass;
use nsh_core::prelude::*;
use std::sync::Arc;

/// Works the Filter columns, the passing rows and the paints of View `v`
/// out again whenever its Log Space, its Filter or the Project's Highlight
/// Rules change: the window's View (started by the root component) and each Agent Tab's
/// (`TabView::new`), under the View's owner. A run stops only the run of the
/// same View before it.
pub(crate) fn start_view(v: TabView, w: Ws) {
    let TabView { file, filter, time_from, time_to, filter_columns, columns, passing, paints, runs, .. } = v;
    // The columns of the space shown; its first rows in the panel.
    effect(move || {
        // An Agent Tab shows: its own are worked out, and mirrored in.
        if v.mirrored(w) {
            return;
        }
        let Some(sp) = file.get() else {
            columns.set(Vec::new());
            return;
        };
        let id = sp.key();
        spawn(async move {
            let space = sp.space.clone();
            let Ok(cols) = blocking(move || space.with_rows(|_, idx| idx.columns_in_use().filter(|c| c.key != "stream").map(ColInfo::of).collect::<Vec<_>>())).await else { return };
            if v.mirrored_now(w) || file.with_untracked(|f| f.as_ref().map(|f| f.key())) != Some(id) {
                return;
            }
            if filter_columns.get_untracked().is_empty() {
                let first: Vec<String> = ["source", "level", "module"].iter().filter(|k| cols.iter().any(|c| &c.key == *k)).filter(|k| **k != "source" || sp.space.is_merged()).map(|k| k.to_string()).collect();
                filter_columns.set(first);
            }
            columns.set(cols);
        });
    });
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
            // Grown paints keep the `base` of the ones they grew from; a paint of all rows, or one
            // that painted some rows of last time again (they moved), starts a new one.
            let base = match (&before, may) {
                (Some(_), Answer::Grown { from }) => paints.with_untracked(|p| p.as_ref().filter(|p| p.rows.len() == from).map(|p| p.base)).unwrap_or(seq),
                _ => seq,
            };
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
                paints.set(Some(Paints { space: id, seq, base, rows, colors, ids }));
            }
        });
    });
}
