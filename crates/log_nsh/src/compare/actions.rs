//! What Compare does: open, close, read the Log Spaces, work the two sides out, step between differences.

use crate::spaces::entry::{CompareSide, CompareSpec, SpaceKind, StartKeyword};
use crate::spaces::timeline::Space;
use crate::ws::*;
use log_core::filter::FilterState;
use nsh_core::prelude::*;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use crate::compare::Built;
use crate::compare::Outcome;
use crate::compare::Pane;
use crate::compare::Phase;
use crate::compare::build;
use crate::compare::view;

// ----- the tab's name ------------------------------------------------------------------

/// "#11 ↔ #12", with the Log Spaces' names when the two sides are in
/// different ones. Tracked.
pub fn label(w: Ws, id: u64) -> String {
    let Some(s) = w.cmp.spec(id) else { return "Compare".to_string() };
    let (l, r) = (s.left.run + 1, s.right.run + 1);
    if s.left.space == s.right.space {
        format!("#{l} \u{2194} #{r}")
    } else {
        let name = |id: u64| w.spaces.with(|v| v.iter().find(|e| e.id == id).map(|e| e.name.clone())).unwrap_or_default();
        format!("{} #{l} \u{2194} {} #{r}", name(s.left.space), name(s.right.space))
    }
}

// ----- opening, closing, keeping -----------------------------------------------------

/// A new tab for `spec` (its `id` not taken yet) shows and starts working.
pub fn open(w: Ws, spec: CompareSpec) {
    let id = spec.id;
    w.cmp.specs.update(|v| v.push(spec));
    crate::ws::show_page(w, Page::Compare(id));
}

/// The page of Compare tab `id` shows: a tab put back from the last run or
/// from Undo has nothing yet, and reads its two Log Spaces now.
pub fn shown(w: Ws, id: u64) {
    if w.cmp.spec(id).is_none() || w.cmp.tabs.with_untracked(|m| m.get(&id).is_some_and(|t| t.outcome.is_some() || t.working)) {
        return;
    }
    compute(w, id, false);
}

/// A new id for a Compare tab (they share the counter of the Log Spaces).
pub fn next_id(w: Ws) -> u64 {
    let id = w.next_id.get_untracked();
    crate::spaces::set_next_id(w, id + 1);
    id
}

/// The tabs kept at quit come back, each read when shown.
pub fn restore(w: Ws, specs: Vec<CompareSpec>) {
    let next = specs.iter().map(|s| s.id + 1).max().unwrap_or(0);
    crate::spaces::set_next_id(w, next.max(w.next_id.get_untracked()));
    let known: Vec<u64> = w.spaces.with_untracked(|v| v.iter().map(|e| e.id).collect());
    // A Log Space that is no longer kept leaves nothing to compare.
    let specs: Vec<CompareSpec> = specs.into_iter().filter(|s| known.contains(&s.left.space) && known.contains(&s.right.space)).collect();
    w.pages.update(|v| v.extend(specs.iter().map(|s| Page::Compare(s.id))));
    w.cmp.specs.set(specs);
}

/// Compare tab `id` is closed (× on its tab).
pub fn closed(w: Ws, id: u64) {
    w.cmp.specs.update(|v| v.retain(|s| s.id != id));
    w.cmp.tabs.update(|m| {
        m.remove(&id);
    });
}

/// The Log Space `space` is removed: the Compare tabs that use it close.
/// Returns them, to open again if the removal is undone.
pub fn close_using(w: Ws, space: u64) -> Vec<CompareSpec> {
    let gone: Vec<CompareSpec> = w.cmp.specs.with_untracked(|v| v.iter().filter(|s| s.uses(space)).cloned().collect());
    for s in &gone {
        let p = Page::Compare(s.id);
        w.pages.update(|v| v.retain(|x| *x != p));
        if w.page.with_untracked(|x| x.as_ref() == Some(&p)) {
            w.page.set(None);
        }
        closed(w, s.id);
    }
    gone
}

/// A change of this area that ⌘Z takes back. `ws::Undo::Compare` holds it.
#[derive(Clone, PartialEq)]
pub enum Undo {
    /// The removal of a Log Space is undone: the Compare tabs it closed are back.
    Reopen(Vec<CompareSpec>),
}

impl Undo {
    /// Puts the change back.
    pub fn put_back(self, w: Ws) {
        match self {
            Undo::Reopen(specs) => reopen(w, specs),
        }
    }
}

impl From<Undo> for crate::ws::Undo {
    fn from(u: Undo) -> Self {
        crate::ws::Undo::Compare(u)
    }
}

/// The removal of a Log Space is undone: the Compare tabs it closed are
/// back (not shown; each reads when it is).
fn reopen(w: Ws, specs: Vec<CompareSpec>) {
    for s in specs {
        if w.cmp.spec(s.id).is_some() {
            continue;
        }
        w.pages.update(|v| v.push(Page::Compare(s.id)));
        w.cmp.specs.update(|v| v.push(s));
    }
}

// ----- reading the Log Spaces ------------------------------------------------------------

/// How long a Live Log Space is waited for while it follows its sources again.
const LIVE_WAIT: std::time::Duration = std::time::Duration::from_secs(30);
const LIVE_POLL: std::time::Duration = std::time::Duration::from_millis(100);

/// The Log Space `id` as read: at once when it is, else read quietly first
/// (no tab shows it). `then` runs on the UI thread.
pub fn with_space(w: Ws, id: u64, then: impl FnOnce(Ws, Result<Arc<Space>, String>) + 'static) {
    if let Some(sp) = crate::spaces::show::loaded_space_untracked(w, id) {
        return then(w, Ok(sp.space));
    }
    let Some(kind) = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| e.kind)) else {
        return then(w, Err("That Log Space is not there any more".to_string()));
    };
    let read = move |w: Ws| crate::spaces::show::loaded_space_untracked(w, id).map(|s| s.space).ok_or_else(|| "The Log Space could not be read".to_string());
    match kind {
        SpaceKind::Static => crate::spaces::open::read_quietly(w, Some(id),
            Vec::new(),
            None,
            Box::new(move |w: Ws, r: Result<u64, String>| match r {
                Ok(_) => then(w, read(w)),
                Err(e) => then(w, Err(e)),
            }),
        ),
        SpaceKind::Live => {
            crate::spaces::quietly(|| crate::live::reopen(w, id));
            w.root.run(|| {
                spawn(async move {
                    let mut waited = std::time::Duration::ZERO;
                    while crate::spaces::show::loaded_space_untracked(w, id).is_none() && waited < LIVE_WAIT {
                        timer(LIVE_POLL).await;
                        waited += LIVE_POLL;
                    }
                    then(w, read(w));
                });
            });
        }
    }
}

/// What a side reads with: its Log Space as read, its Filter and Time Range
/// (the window's own while that Log Space is the one shown), and its Run.
struct Input {
    space: Arc<Space>,
    kind: SpaceKind,
    name: String,
    filter: FilterState,
    from: String,
    to: String,
    /// The Scope of its Log Space: a Live one holds lines a narrowing left outside it, which Compare does not read.
    scope: log_core::scope::Scope,
    keyword: StartKeyword,
    run: usize,
    id: u64,
}

/// The Filter and Time Range of Log Space `id` as they are now.
pub fn filter_of(w: Ws, id: u64) -> (FilterState, String, String) {
    let shown = w.shown.get_untracked().is_user() && crate::spaces::show::view_key(w) == Some((id, None));
    if shown {
        return (w.filter.filter().get_untracked(), w.filter.time_from().get_untracked(), w.filter.time_to().get_untracked());
    }
    let v = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| e.view_of(None))).unwrap_or_default();
    (v.filter, v.time_from, v.time_to)
}

fn input(w: Ws, side: &CompareSide, space: Arc<Space>) -> Input {
    let (filter, from, to) = filter_of(w, side.space);
    let (kind, name) = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == side.space).map(|e| (e.kind, e.name.clone()))).unwrap_or((SpaceKind::Static, String::new()));
    let scope = crate::live::scope::scope_of(w, side.space);
    Input { space, kind, name, filter, from, to, scope, keyword: side.keyword.clone(), run: side.run, id: side.space }
}

/// Works a side out: its Runs, the one chosen, its lines that pass the Filter.
fn work(i: &Input, stop: &AtomicBool) -> Result<Option<Built>, String> {
    let compiled = match build::compile(&i.keyword) {
        Ok(Some(c)) => c,
        Ok(None) => return Err("The Start Keyword is empty".to_string()),
        Err(bad) => return Err(bad.message),
    };
    let Some(runs) = build::list_runs(&i.space, &compiled, stop) else { return Ok(None) };
    let Some(run) = runs.get(i.run).cloned() else {
        return Err(format!("{} has no Run #{} for \"{}\": it has {}", i.name, i.run + 1, i.keyword.text, crate::kit::plural(runs.len(), "Run")));
    };
    let Some(pass) = build::passing(&i.space, &i.filter, &i.from, &i.to, stop) else { return Ok(None) };
    // Only kept lines that also pass the Filter: the lines held outside the Scope are left out.
    let pass = match (pass, crate::live::copy_one_file::kept_rows(&i.space, &i.scope)) {
        (Some(a), Some(b)) => Some(a.intersect(&b)),
        (a, None) => a,
        (None, b) => b,
    };
    let (side, rows) = build::side_of(&i.space, &run.info, pass.as_ref());
    Ok(Some(Built {
        side,
        rows,
        space: i.id,
        name: i.name.clone(),
        run_no: i.run + 1,
        run,
        live: i.kind == SpaceKind::Live,
        snapshot: i.space.len(),
        last_run: i.run + 1 == runs.len(),
    }))
}

/// Reads the two Log Spaces of Compare tab `id` (the Dormant one first, as
/// choosing its tab would) and works the comparison out. `keep`: it is a
/// new reading of a tab already shown ("Update"): the difference chosen
/// stays if it is still there.
pub fn compute(w: Ws, id: u64, keep: bool) {
    let Some(spec) = w.cmp.spec(id) else { return };
    w.cmp.update(id, |t| {
        t.working = true;
        if !keep {
            t.phase = Phase::Reading;
        }
    });
    let fail = move |why: String| {
        w.cmp.update(id, |t| {
            t.working = false;
            t.phase = Phase::Failed(why);
        });
    };
    with_space(w, spec.left.space, move |w, left| {
        let left = match left {
            Ok(s) => s,
            Err(e) => return fail(e),
        };
        with_space(w, spec.right.space, move |w, right| {
            let right = match right {
                Ok(s) => s,
                Err(e) => return fail(e),
            };
            // The window's own signals are read here, on the UI thread.
            let (l, r) = (input(w, &spec.left, left), input(w, &spec.right, right));
            w.root.run(|| {
                spawn(async move {
                    let stop = Arc::new(AtomicBool::new(false));
                    let s = stop.clone();
                    let done = blocking(move || -> Result<Option<(Built, Built)>, String> {
                        let Some(a) = work(&l, &s)? else { return Ok(None) };
                        let Some(b) = work(&r, &s)? else { return Ok(None) };
                        Ok(Some((a, b)))
                    })
                    .await;
                    // The tab may have been closed meanwhile.
                    if w.cmp.spec(id).is_none() {
                        return;
                    }
                    match done {
                        Ok(Ok(Some((left, right)))) => {
                            let cmp = log_core::compare::compare(&left.side, &right.side);
                            let summary = cmp.summary(&left.side, &right.side);
                            let outcome = Arc::new(Outcome { left, right, cmp, summary });
                            w.cmp.update(id, |t| {
                                t.working = false;
                                t.phase = Phase::Ready;
                                // The difference chosen stays when it is still there.
                                let kept = keep.then(|| t.outcome.as_ref().and_then(|old| same_difference(old, t.difference, &outcome))).flatten();
                                t.difference = kept;
                                t.at = kept.and_then(|d| outcome.cmp.differences.get(d)).map(|d| (d.start, pane_of(&outcome, d.start)));
                                t.open.clear();
                                t.outcome = Some(outcome);
                            });
                        }
                        Ok(Ok(None)) => w.cmp.update(id, |t| t.working = false),
                        Ok(Err(why)) => fail(why),
                        Err(_) => fail("Compare could not read the Log Spaces".to_string()),
                    }
                });
            });
        });
    });
}

/// The half a row is chosen on: the left when it has a line there.
pub fn pane_of(o: &Outcome, row: usize) -> Pane {
    if o.cmp.rows[row].left.is_some() { Pane::Left } else { Pane::Right }
}

/// The place in `new` of the difference `old_at` of `old`, found by what
/// its first line says; `None` when there is no such difference now.
fn same_difference(old: &Outcome, old_at: Option<usize>, new: &Outcome) -> Option<usize> {
    let first = |o: &Outcome, d: usize| -> Option<(String, log_core::compare::RowKind)> {
        let row = o.cmp.rows[o.cmp.differences.get(d)?.start];
        let line = match (row.left, row.right) {
            (Some(l), _) => &o.left.side.lines[l],
            (None, Some(r)) => &o.right.side.lines[r],
            (None, None) => return None,
        };
        Some((line.message.clone(), row.kind))
    };
    let key = first(old, old_at?)?;
    (0..new.cmp.differences.len()).find(|&d| first(new, d).as_ref() == Some(&key))
}

/// Whether the Log Space of `pane` has lines the snapshot does not: the
/// Run of a Live side has grown (only the last Run can).
pub fn has_new_lines(w: Ws, o: &Outcome, pane: Pane) -> bool {
    let b = o.built(pane);
    b.live && b.last_run && w.spaces.with(|v| v.iter().find(|e| e.id == b.space).and_then(|e| e.loaded.as_ref().map(|s| s.len()))).is_some_and(|now| now > b.snapshot)
}

// ----- moving between differences --------------------------------------------------------

/// N / ⇧N: the next or previous difference is chosen and scrolled to.
pub fn step(w: Ws, id: u64, forward: bool) {
    let tab = w.cmp.tab(id);
    let Some(o) = tab.outcome.clone() else { return };
    let n = o.cmp.differences.len();
    if n == 0 {
        return;
    }
    let to = match (tab.difference, forward) {
        (None, true) => 0,
        (None, false) => n - 1,
        (Some(d), true) => (d + 1) % n,
        (Some(d), false) => (d + n - 1) % n,
    };
    choose_difference(w, id, to);
}

/// Chooses difference `d` and brings it into view.
pub fn choose_difference(w: Ws, id: u64, d: usize) {
    let Some(o) = w.cmp.tab(id).outcome else { return };
    let Some(range) = o.cmp.differences.get(d).cloned() else { return };
    let pane = pane_of(&o, range.start);
    w.cmp.update(id, |t| {
        t.difference = Some(d);
        t.at = Some((range.start, pane));
    });
    view::scroll_to_row(w, id, range.start);
}

/// ⏎: opens the line chosen in its Log Space's tab (the one it has, or a
/// new one), selected, and leaves the Compare tab open.
pub fn open_line(w: Ws, id: u64) {
    let tab = w.cmp.tab(id);
    let (Some(o), Some((row, pane))) = (tab.outcome, tab.at) else { return };
    let Some(line) = (match pane {
        Pane::Left => o.cmp.rows[row].left,
        Pane::Right => o.cmp.rows[row].right,
    }) else {
        w.say("That side has no line here".to_string());
        return;
    };
    let b = o.built(pane);
    let Some(&space_row) = b.rows.get(line) else { return };
    let space = b.space;
    crate::live::open_entry::open_entry(w, space, None);
    // The Log Space's tab shows once it is read: the line is chosen then.
    w.root.run(|| {
        spawn(async move {
            let mut waited = std::time::Duration::ZERO;
            while crate::spaces::show::view_key(w) != Some((space, None)) && waited < LIVE_WAIT {
                timer(LIVE_POLL).await;
                waited += LIVE_POLL;
            }
            if crate::spaces::show::view_key(w) == Some((space, None)) {
                crate::spaces::show::show_line(w, space_row);
            }
        });
    });
}
