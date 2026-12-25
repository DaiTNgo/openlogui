//! The keys of the Search field and the Matches of the window's View.

use crate::spaces::SharedSpace;
use crate::ws::*;
use log_core::palette::Tone;
use log_core::row_set::RowSet;
use nsh_core::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;
use log_core::search::Matches;
use log_core::search_scan::scan_range;
use crate::focus::scan::{PAUSE, SEARCHING, ScanStep, Scanner, position_text, wrap_step};
use super::Compiled;

/// The keys of the field, and the Matches of the window's View
/// ([`start`]). Installed once, by the root component.
pub fn install(w: Ws, user: super::SearchView) {
    let focused = w.search.focused();
    // ↑↓ and ⇧Enter while the field has the focus (a native input keeps its
    // keys from the views around it, so they are bindings that let the key
    // go on elsewhere); Enter is the field's submit. While the field's
    // Search History is open, its list takes them (`history`).
    use crate::search::history::{self, Which};
    let keys = KeyOptions { when: nsh_core::keymap::When::Always, pass_through: true, ..KeyOptions::default() };
    let find_focused = w.fp.find_focused();
    // Focus Find's field takes the same keys the same way (its ↑↓ buttons
    // and Enter are the bar's own).
    for (stroke, forward) in [("down", true), ("up", false), ("shift+enter", false)] {
        // ⇧Enter is kept from the field, which would submit it too.
        let keys = KeyOptions { pass_through: stroke != "shift+enter", ..keys };
        on_key_with(stroke, keys, move |_| {
            if focused.get() {
                if !history::is_open(w, Which::Search) {
                    let _ = step(&crate::command::ctx::Ctx::shown(w), forward);
                }
            } else if find_focused.get() && !history::is_open(w, Which::Find) {
                crate::focus::tabs::find_step(w, forward);
            }
            // ⇧Enter writes the field's Search History entry (Focus Find's too).
            if stroke == "shift+enter" {
                if focused.get() {
                    history::note(w, Which::Search);
                } else if history::find_focused(w) {
                    history::note(w, Which::Find);
                }
            }
        });
    }
    start(user, w);
}

/// What [`start`] reads and writes of one View (made from a `TabView` by `view::tab_view`: Search sits
/// below the View, which owns it).
#[derive(Clone, Copy)]
pub struct SearchView {
    pub id: ViewId,
    pub owner: Owner,
    pub query: Signal<String>,
    pub regex: Signal<bool>,
    pub file: Signal<Option<SharedSpace>>,
    pub found: Signal<Matches>,
    pub error: Signal<Option<super::Bad>>,
    pub pending: Signal<bool>,
    pub progress: Signal<Option<u8>>,
    pub run: crate::filter::compute::Latest,
}

impl SearchView {
    /// The window's View (the user's) while an Agent Tab shows: its effects wait. Tracked.
    fn mirrored(&self, w: Ws) -> bool {
        self.id.is_user() && !w.shown.get().is_user()
    }
}

/// Looks for the Matches of View `v` again whenever its field, its Regex
/// switch or its Log Space changes: the window's View (`install`) and each
/// Agent Tab's (`TabView::new`), under the View's owner. A newer Search of the
/// same View stops the scan of the one before; another View's never does.
pub fn start(v: SearchView, w: Ws) {
    let SearchView { query, regex, file, owner, found, error, pending, progress: search_progress, run, .. } = v;
    let last_done: Rc<RefCell<Option<(u64, u64, usize, (String, bool), Arc<RowSet>)>>> = Default::default();
    // The scan under way: (Log Space key, lineage, Search source). A Live batch that
    // comes while it runs does not restart it: it is followed by an append scan
    // over the rows it did not see, so a fast Live never scans from row 0 again.
    let inflight: Rc<RefCell<Option<(u64, u64, (String, bool))>>> = Default::default();
    // The last valid Search compiled, and the tone its colors are made for. The effect runs at each
    // Live batch: the same `Arc` given to `found` again is no change, so no reader of it runs.
    let last: Rc<RefCell<Option<(Tone, Arc<Compiled>)>>> = Default::default();
    // Bumped when a scan ends and its Log Space grew meanwhile: runs the effect again.
    let again = signal(0u64);
    // The lines it looks among are the Log Space's (its key).
    let scanner: Scanner<u64> = Scanner::new(run);
    effect(move || {
        // An Agent Tab shows: its own Search runs, and is mirrored in.
        again.get();
        if v.mirrored(w) {
            scanner.stop();
            *inflight.borrow_mut() = None;
            return;
        }
        let text = query.get();
        let rx = regex.get();
        // Read at every run, so another tone compiles again, in its colors.
        let tone = crate::kit::colors::tone();
        let same = last.borrow().as_ref().filter(|(t, c)| *t == tone && c.compiled_from(&text, rx)).map(|(_, c)| c.clone());
        let compiled = match same {
            Some(c) => Ok(Some(c)),
            None => {
                let _t = crate::diagnostics::probe::timed("search.compile");
                Compiled::compile(&text, rx, tone).map(|c| c.map(Arc::new))
            }
        };
        if let Ok(Some(c)) = &compiled {
            *last.borrow_mut() = Some((tone, c.clone()));
        }
        // Only a Search that scans follows each Live batch (it scans the new rows). With no
        // Search it follows the build, which stays while a batch only adds rows. A wrong one
        // follows the Log Space: it is scanned for the last valid Search when another shows.
        let sp = match &compiled {
            Ok(None) => {
                w.build.get();
                file.get_untracked()
            }
            _ => file.get(),
        };
        let key = sp.as_ref().map_or(0, |s| s.key());
        let bad = compiled.as_ref().err().cloned();
        // Wrong text leaves the last valid Search, and its scan, as they are (while the Log Space stays).
        let step = scanner.next(compiled.map_err(|_| ()), &key);
        untracked(|| {
            error.set(bad);
            let c = match step {
                // The Matches of the last valid Search stay.
                ScanStep::Keep => return,
                ScanStep::Clear => {
                    scanner.stop();
                    *inflight.borrow_mut() = None;
                    *last_done.borrow_mut() = None;
                    pending.set(false);
                    search_progress.set(None);
                    found.set(Matches { space: key, ..Matches::default() });
                    return;
                }
                ScanStep::Scan(c) => c,
            };
            let Some(sp) = sp else {
                scanner.stop();
                *inflight.borrow_mut() = None;
                *last_done.borrow_mut() = None;
                pending.set(false);
                search_progress.set(None);
                found.set(Matches { compiled: Some(c), ..Matches::default() });
                return;
            };
            let lineage = sp.space.lineage();
            let new_len = sp.space.len();
            // The same Search over the same lines is still being scanned: let it end;
            // its commit runs this again for the rows added since.
            // (A batch merged in above the end has another lineage but shares rows: that scan
            // goes on too, and what moved is scanned again after it.)
            if pending.get_untracked() && inflight.borrow().as_ref().is_some_and(|(k, lin, src)| *k == sp.key() && *src == c.source && sp.space.rows_shared_with(*lin).is_some()) {
                return;
            }
            let append_from = last_done.borrow().as_ref().and_then(|(k, lin, old_len, src, prev_rows)| {
                if *k != sp.key() || *src != c.source || pending.get_untracked() {
                    return None;
                }
                if *lin == lineage {
                    return (new_len > *old_len).then(|| (*old_len, prev_rows.clone()));
                }
                // Rows moved: the Matches above them stand, the rest is scanned again.
                let from = sp.space.rows_shared_with(*lin)?.min(*old_len);
                let mut kept = RowSet::clone(prev_rows);
                kept.truncate_from_row(from);
                Some((from, Arc::new(kept)))
            });
            // The typed Search paints at once; its rows follow the scan.
            let mut m = found.get();
            if m.space != sp.key() {
                m = Matches { space: sp.key(), ..Matches::default() };
            }
            m.compiled = Some(c.clone());
            found.set(m);
            pending.set(true);
            *inflight.borrow_mut() = Some((sp.key(), lineage, c.source.clone()));
            if append_from.is_none() {
                search_progress.set(Some(0));
            } else {
                search_progress.set(None);
            }
            let last_done_commit = last_done.clone();
            let inflight_commit = inflight.clone();
            owner.run(|| {
                let space = sp.space.clone();
                let c2 = c.clone();
                let is_append = append_from.is_some();
                scanner.scan_with(
                    if is_append { Duration::ZERO } else { PAUSE },
                    if is_append { None } else { Some(search_progress) },
                    move |stop, pct| {
                        if let Some((old_len, prev_rows)) = append_from {
                            let more = scan_range(&space, old_len..new_len, &c2, stop, &|_, _| {})?;
                            let mut merged = (*prev_rows).clone();
                            merged.union_with(&more);
                            merged.optimize();
                            Some(merged)
                        } else {
                            let rows = scan_range(
                                &space,
                                0..new_len,
                                &c2,
                                stop,
                                &|done, total| {
                                    pct.store(((done * 100) / total.max(1)).min(99) as u8, Ordering::Relaxed);
                                },
                            )?;
                            Some(rows)
                        }
                    },
                    move |rows| {
                        crate::diagnostics::activity::record("search-run", format!("{} matches in {} rows", rows.len(), sp.space.len()));
                        let rows = Arc::new(rows);
                        *last_done_commit.borrow_mut() = Some((sp.key(), lineage, new_len, c.source.clone(), rows.clone()));
                        // Rows merged in while it ran moved those below them: their Matches wait
                        // for the next scan.
                        let now = file.get_untracked().filter(|f| f.key() == key);
                        let moved = now.as_ref().filter(|f| f.space.lineage() != lineage).and_then(|f| f.space.rows_shared_with(lineage));
                        let shown = match moved {
                            Some(n) => {
                                let mut kept = RowSet::clone(&rows);
                                kept.truncate_from_row(n);
                                Arc::new(kept)
                            }
                            None => rows,
                        };
                        found.set(Matches { space: sp.key(), compiled: Some(c), rows: shown });
                        pending.set(false);
                        search_progress.set(None);
                        *inflight_commit.borrow_mut() = None;
                        // Rows came while it ran: scan only those now.
                        if moved.is_some() || now.is_some_and(|f| f.space.lineage() == lineage && f.space.len() > new_len) {
                            again.update(|n| *n += 1);
                        }
                    },
                );
            });
        });
    });
}

/// Selects the next (or previous) Match after the selected row of the View
/// of `cx`, wrapping around; on screen, the list scrolls to it. The row, or
/// `Null` with no Match.
pub fn step(cx: &crate::command::ctx::Ctx, forward: bool) -> Result<serde_json::Value, String> {
    let v = cx.tab_view()?;
    let m = v.found.get_untracked();
    let Some(i) = wrap_step(m.rows.len(), |r| m.rows.partition_point(r), v.selected.get_untracked(), forward) else { return Ok(serde_json::Value::Null) };
    let Some(row) = m.rows.get(i) else { return Ok(serde_json::Value::Null) };
    cx.show_line(row);
    Ok(serde_json::json!({ "row": row }))
}

/// Pure formatter behind [`position`], separating pending `"Searching…"`
/// feedback from stale counts even when prior matches are still present.
pub(super) fn position_label(pending: bool, progress: Option<u8>, rows: &RowSet, selected: Option<usize>) -> String {
    if pending {
        if let Some(pct) = progress {
            return if pct > 0 && pct < 100 {
                format!("{SEARCHING} {pct}%")
            } else {
                SEARCHING.to_string()
            };
        }
        if rows.is_empty() {
            return SEARCHING.to_string();
        }
    }
    let at = selected.and_then(|s| rows.binary_search(&s).ok());
    position_text(at, rows.len(), "match", "matches")
}

/// Where the selection is among the Matches: "2 of 5", "5 matches" while the
/// selected row is none of them, "No matches"; `None` with no Search.
pub fn position(w: Ws) -> Option<String> {
    let Ws { search, selected, .. } = w;
    if search.query().with(|q| q.trim().is_empty()) {
        return None;
    }
    search.found().with(|m| {
        m.compiled.as_ref()?;
        Some(position_label(search.pending().get(), search.progress().get(), &m.rows, selected.get()))
    })
}
