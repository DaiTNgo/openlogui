//! The Filter's and the Highlight Rules' work on a View: its Filter columns, the rows that pass and
//! the paint of each row, worked out whenever its Log Space, Filter or Rules change. It reads the
//! Log Space ([`SharedSpace`]), which the filter folder sits below, so it is the View's (ticket 18).

use crate::filter::compute::{self, ColInfo, Paints, Passing, Rule, paint};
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
        if v.mirrored(w) {
            return;
        }
        let Some(sp) = file.get() else {
            passing.set(None);
            return;
        };
        let mut f = filter.get();
        // `set_time_range` un-pauses (an edit of the user's); here it only reads.
        let paused = f.paused;
        f.set_time_range(&time_from.get(), &time_to.get());
        f.paused = paused;
        let seq = compute::next_work();
        runs.pass_seq.set(seq);
        let (id, space) = (sp.key(), sp.space);
        spawn(async move {
            let stop = cancel.clone();
            let Ok(Some(rows)) = blocking(move || {
                let n = space.len();
                if !f.is_applied() {
                    return Some(FilterPass::All { rows: n });
                }
                space.with_rows(|rows, idx| {
                    let newest = idx.time_span().map(|(_, last)| last);
                    let range = (compute::resolve(&f.time_range.from, newest), compute::resolve(&f.time_range.to, newest));
                    f.set_time_range(&range.0, &range.1);
                    f.evaluate_cancellable(idx, rows, &stop).map(FilterPass::from)
                })
            })
            .await
            else {
                return;
            };
            // A run stopped since (a newer Filter, another Log Space) never writes.
            if compute::pass_commits(&cancel, runs.pass_seq.get_untracked(), seq) {
                passing.set(Some(Passing::new(id, seq, rows)));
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
        if rules.is_empty() {
            paints.set(Some(Paints { space: id, seq, rows: Arc::new(Vec::new()), colors: Vec::new(), ids: Vec::new() }));
            return;
        }
        spawn(async move {
            let colors: Vec<u32> = rules.iter().map(|r| r.color).collect();
            let ids: Vec<u64> = rules.iter().map(|r| r.id).collect();
            let stop = cancel.clone();
            let Ok(Some(rows)) = blocking(move || space.with_rows(|rows, idx| paint(&rules, rows, idx, &stop))).await else { return };
            // A run stopped since (rules changed, another Log Space) never writes.
            if paints.with_untracked(|p| compute::paint_commits(&cancel, p.as_ref(), seq)) {
                paints.set(Some(Paints { space: id, seq, rows: Arc::new(rows), colors, ids }));
            }
        });
    });
}
