//! Focus Tabs, a group of the Bottom View (`bottom`, which lays out its tabs
//! and where each part sits).
//!
//! A Focus Tab lists the lines that pass both Search (the view bar's field)
//! and Filter (the right dock), worked out off the UI thread; a stack trace
//! follows its parent line, with "_" in the other columns. The Parsed View
//! above keeps every line, and no line is counted anywhere. A click on a
//! line makes the view and the Inspector go there. Search is the Log
//! Space's (one for the whole group of Focus Tabs): every tab lists the same
//! lines, and opening another tab changes neither the view bar's field nor
//! the Matches. Each tab keeps its own Find and Find Filter.
//!
//! The Find field at the top of the tab looks among the tab's lines like
//! Search does (&& || " ", `.*` for a regex). Its finds are painted in the
//! pane only, each Phrase in its color as in Search (the find ↑↓ stands on
//! stronger), ↑↓ go from one to the next, and the funnel (Find Filter)
//! keeps only the lines with a hit (the tab's name then has a funnel). The
//! bar always says a number: the lines listed, the find ↑↓ is on, or the
//! lines the Find Filter kept. Whether Search's Matches are painted here is
//! the Setting Search Highlight (Settings › Log view), not a switch of the bar.
//! ⌘F with the keyboard in the Bottom View goes to the Find field.
//!
//! In a Live Log Space the tab keeps up with new lines while its last row
//! shows, and stays put once scrolled up.
//!
//! The lines are worked out while the Focus group is in sight or the Find
//! field holds text, and a batch of a Live Log Space costs the batch, one
//! that merged late lines in above the end too: see [`list_lines`]. What reads them otherwise works them out itself
//! ([`for_reader`], [`shown_now`]).
//!
//! The rows have the view's gutter: + on hover, a click or a drag selects,
//! B bookmarks. A Bookmark made here gets the Search, the tab's Find (while
//! its Find Filter is on) and the Filter as its note ("timeout && payment ·
//! ERROR, WARN").
//!
//! The group lives in the Log Space's view for the session only
//! (`saved::ViewState`): nothing of it is kept over a restart or a closed tab.

use crate::spaces::{SharedSpace};
use crate::command::args::{Arg, ArgKind};
use crate::command::ctx::{Ctx, NO_LOG};
use crate::kit::*;
use crate::kit::row_focus::{focus_shown, once_shown};
use crate::marks::Bookmark;
use crate::bottom::FpTab;
use super::scan::{ScanStep, Scanner, position_text, wrap_step};
use crate::filter::compute::Passing;
use crate::spaces::timeline::Space;
use log_core::filter::FilterState;
use log_core::row_set::RowSet;
use log_core::search::{Bad, Compiled, Matches};
// Find's steps are Search's (`scan::next_scan_step`).
#[cfg(test)]
use super::scan::{ScanStep as FindStep, next_scan_step as next_find_step};
use crate::ws::*;
use log_core::filter::FilterPass;
use log_core::rows::Rows;
use nsh_core::element::ElementRef;
use nsh_core::element::desktop::{MenuItem, popup_menu_at};
use nsh_core::prelude::*;
use serde_json::{Value, json};
use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// The most lines of a stack trace that follow their parent line.
const MAX_TRACE: usize = 500;

use log_core::focus_tab::FTab;

/// The lines every Focus Tab lists before Find (Filter ∩ the Log Space's
/// Search; not the tab's): rows of the shown view,
/// ascending; `cont` are those that continue the line above (a stack trace).
#[derive(Clone, Default, Debug)]
pub struct Listed {
    pub space: u64,
    seq: u64,
    /// The [`Space::lineage`](crate::spaces::timeline::Space::lineage) it was worked out from.
    lineage: u64,
    /// Lists of one chain only grow: the rows of an earlier one begin those of
    /// a later one, so Find scans only the rows added.
    chain: u64,
    /// Rows were merged in: the lines of chain `.0` of rows below `.1` begin
    /// these, so what was found among them stands.
    cut: Option<(u64, usize)>,
    pub rows: Arc<Vec<usize>>,
    pub cont: Arc<Vec<usize>>,
    /// What the tab says when it lists no line.
    pub notice: Option<String>,
}

impl PartialEq for Listed {
    fn eq(&self, o: &Self) -> bool {
        self.space == o.space && self.seq == o.seq
    }
}

/// What Find found among the listed lines: the rows with a hit, ascending.
#[derive(Clone, Default)]
pub struct Hits {
    seq: u64,
    pub compiled: Option<Arc<Compiled>>,
    pub rows: Arc<Vec<usize>>,
}

impl PartialEq for Hits {
    fn eq(&self, o: &Self) -> bool {
        self.seq == o.seq
    }
}

/// The rows the pane shows. Two are equal when they are the same list: rows are never compared, and a batch that
/// lists no other line leaves the list as it is.
#[derive(Clone, Default)]
pub struct ShownRows(pub Arc<Vec<usize>>);

impl PartialEq for ShownRows {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.0, &o.0) || (self.0.is_empty() && o.0.is_empty())
    }
}

impl std::ops::Deref for ShownRows {
    type Target = Vec<usize>;
    fn deref(&self) -> &Vec<usize> {
        &self.0
    }
}

/// The rows shown: only the hits while the Find Filter is on and there is a valid Find, else the listed ones.
fn shown_rows(listed: Signal<Listed>, hits: Signal<Hits>, find_filter: Signal<bool>) -> nsh_core::prelude::Memo<ShownRows> {
    computed(move || {
        let found = if find_filter.get() { hits.with(|h| h.compiled.is_some().then(|| h.rows.clone())) } else { None };
        ShownRows(found.unwrap_or_else(|| listed.with(|l| l.rows.clone())))
    })
}

/// The Focus Pane's signals (one field of `Ws`).
#[derive(Clone, Copy)]
pub struct Fp {
    pub(in crate::focus) tabs: Signal<Vec<FTab>>,
    /// The place in `tabs` of the open Focus Tab.
    pub(in crate::focus) active: Signal<usize>,
    pub(in crate::focus) listed: Signal<Listed>,
    /// The lines shown: the listed ones, or only Find's hits while the Find Filter is on.
    pub(in crate::focus) shown: nsh_core::prelude::Memo<ShownRows>,
    /// The open tab's Find: the field, Regex, Find Filter.
    pub(in crate::focus) find: Signal<String>,
    pub(in crate::focus) find_regex: Signal<bool>,
    pub(in crate::focus) find_filter: Signal<bool>,
    /// The keyboard is in the Bottom View (a row or the Find field was the
    /// last thing used): ⌘F goes to the Find field, not to Search.
    pub(in crate::focus) keys_here: Signal<bool>,
    /// The Find field has the keyboard: ⌘F selects what it holds.
    pub(in crate::focus) find_focused: Signal<bool>,
    /// Focus Find's field had the keyboard after Search's: ⌘G follows it ([`steps_finds`]).
    pub(in crate::focus) find_last: Signal<bool>,
    /// Why the Find field holds no valid Find (the hits of the last valid one stay).
    pub(in crate::focus) find_error: Signal<Option<Bad>>,
    pub(in crate::focus) hits: Signal<Hits>,
    /// The hit ↑↓ went to last (a row).
    pub(in crate::focus) find_at: Signal<Option<usize>>,
    /// Lines selected in this pane's gutter: B gives their Bookmark the tab's note.
    pub(in crate::focus) sel: Signal<Vec<usize>>,
    /// Where a Shift-click range starts, and a gutter drag, in the pane.
    pub(in crate::focus) anchor: Signal<Option<usize>>,
    pub(in crate::focus) drag: Signal<Option<crate::marks::GutterDrag>>,
    pub(in crate::focus) hover: Signal<Option<usize>>,
    /// A click in the pane selected the line: the pane does not scroll to it.
    pub(in crate::focus) from_pane: Signal<bool>,
    /// The work of the lines counted last (`filter_hl::next_work`; the
    /// window's View's, `view::actions::user_view`), and Find's: an older result never
    /// replaces a newer one.
    pub(in crate::focus) seq: Signal<u64>,
    find_seq: Signal<u64>,
    /// Find's scan progress (`Some(0..=100)`) while a Focus Find scan runs.
    pub(in crate::focus) find_progress: Signal<Option<u8>>,
    /// Find's scan under way: a newer Find stops it.
    find_run: crate::filter::compute::Latest,
    /// Where the pane's list is read ([`crate::kit::read_at`]).
    read_at: crate::kit::read_at::ReadAt,
    /// The first and last places of `list` in sight.
    view_rows: Signal<Option<(usize, usize)>>,
    pub(in crate::focus) list: ElementRef,
    pub(in crate::focus) find_field: ElementRef,
}

/// What the View mirror ([`crate::view::actions::TabView`]) binds: the Focus Tabs and the lines they list.
#[derive(Clone, Copy)]
pub struct Mirror {
    pub tabs: Signal<Vec<FTab>>,
    pub active: Signal<usize>,
    pub listed: Signal<Listed>,
    pub seq: Signal<u64>,
}

/// What the Focus Pane's gutter keeps while the pointer works it.
#[derive(Clone, Copy)]
pub struct GutterSignals {
    pub shown: nsh_core::prelude::Memo<ShownRows>,
    pub anchor: Signal<Option<usize>>,
    pub drag: Signal<Option<crate::marks::GutterDrag>>,
    pub hover: Signal<Option<usize>>,
}

impl Fp {
    /// The Focus Tabs, in order.
    pub fn tabs(self) -> ReadSignal<Vec<FTab>> {
        self.tabs.read_only()
    }
    /// The index of the Focus Tab shown.
    pub fn active(self) -> ReadSignal<usize> {
        self.active.read_only()
    }
    /// The lines the shown tab lists.
    pub fn listed(self) -> ReadSignal<Listed> {
        self.listed.read_only()
    }
    /// The rows shown in the pane (the tab's lines, narrowed by the Find Filter).
    pub fn shown(self) -> nsh_core::prelude::Memo<ShownRows> {
        self.shown
    }
    /// The Find field's text.
    pub fn find(self) -> ReadSignal<String> {
        self.find.read_only()
    }
    /// The Find is one regex.
    pub fn find_regex(self) -> ReadSignal<bool> {
        self.find_regex.read_only()
    }
    /// Only the lines with a find show.
    pub fn find_filter(self) -> ReadSignal<bool> {
        self.find_filter.read_only()
    }
    /// The keyboard is in the Bottom View's lines, not the Main View.
    pub fn keys_here(self) -> ReadSignal<bool> {
        self.keys_here.read_only()
    }
    /// Why the Find's text is no valid find.
    pub fn find_error(self) -> ReadSignal<Option<Bad>> {
        self.find_error.read_only()
    }
    /// The find in use and where it hits.
    pub fn hits(self) -> ReadSignal<Hits> {
        self.hits.read_only()
    }
    /// The hit the pane stands on.
    pub fn find_at(self) -> ReadSignal<Option<usize>> {
        self.find_at.read_only()
    }
    /// The lines selected in the pane.
    pub fn sel(self) -> ReadSignal<Vec<usize>> {
        self.sel.read_only()
    }
    /// Percentage of the running Find.
    pub fn find_progress(self) -> ReadSignal<Option<u8>> {
        self.find_progress.read_only()
    }
    /// Where the pane's list is read.
    pub(crate) fn read_at(self) -> crate::kit::read_at::ReadAt {
        self.read_at
    }
    /// The first and last rows of the pane's list in sight, as it said last.
    pub fn view_rows(self) -> Option<(usize, usize)> {
        self.view_rows.get_untracked()
    }
    /// The pane's list says which rows are in sight.
    pub fn set_view_rows(self, rows: Option<(usize, usize)>) {
        if self.view_rows.get_untracked() != rows {
            self.view_rows.set(rows);
        }
    }
    /// The pane's list, to scroll it.
    pub fn list(self) -> ElementRef {
        self.list
    }
    /// The Find field.
    pub fn find_field(self) -> ElementRef {
        self.find_field
    }

    /// The Find field has the keyboard focus.
    pub fn find_focused(self) -> ReadSignal<bool> {
        self.find_focused.read_only()
    }
    /// The Find field's text, as the input binds it (typing writes it through [`Fp::type_find`]).
    pub fn find_binding(self) -> Signal<String> {
        self.find
    }
    /// The Find's regex switch, as the switch binds it.
    pub fn regex_binding(self) -> Signal<bool> {
        self.find_regex
    }
    /// The Find Filter switch.
    pub fn set_find_filter(self, on: bool) {
        self.find_filter.set(on);
    }
    /// A click in the pane's line: the keyboard is there now.
    pub fn press_in_pane(self) {
        self.from_pane.set(true);
        self.keys_here.set(true);
    }
    /// The keyboard moved to the Bottom View's lines (`true`) or back to the Main View.
    pub fn set_keys_here(self, here: bool) {
        self.keys_here.set(here);
    }
    /// The Find field gained or lost the keyboard focus.
    pub fn set_find_focused(self, on: bool) {
        self.find_focused.set(on);
        if on {
            self.find_last.set(true);
        }
    }
    /// Search's field has the keyboard: ⌘G goes through its Matches again.
    pub fn search_used(self) {
        self.find_last.set(false);
    }
    /// The Find's text was typed: the hit the pane stood on is gone.
    pub fn type_find(self, text: String) {
        self.find.set(text);
        self.find_at.set(None);
    }
    /// A Find from the Search History: its regex switch and text.
    pub fn recall_find(self, text: String, regex: bool) {
        self.find_regex.set(regex);
        self.find.set(text);
        self.find_at.set(None);
    }
    /// The Find's regex switch.
    pub fn set_find_regex(self, on: bool) {
        self.find_regex.set(on);
    }
    /// Selects these lines from a click in the pane, which is where the keyboard is now.
    pub fn select_from_pane(self, rows: Vec<usize>) {
        self.sel.set(rows);
        self.from_pane.set(true);
        self.keys_here.set(true);
    }
    /// Selects these lines (a click in the Main View's gutter that the pane follows).
    pub fn select(self, rows: Vec<usize>) {
        self.sel.set(rows);
    }
    /// Rows moved: the lines shown and selected here are numbered as the new build (`lineage`) has
    /// them, at once. The runs over it put theirs in place later; until then the pane neither goes
    /// empty nor shows other lines. After a trim those runs start again, so the lines listed and found
    /// are renumbered too; else they go on from the rows that did not move.
    pub(crate) fn rows_moved(self, moved: &log_core::space::Moved, lineage: u64) {
        let now = |rows: &Arc<Vec<usize>>| Arc::new(moved.now_of(rows));
        let (l, shown, h) = (self.listed.get_untracked(), self.shown.get_untracked(), self.hits.get_untracked());
        // The place of the range's start in the list: as many places up as shown lines left above it.
        if let Some(at) = self.anchor.get_untracked() {
            let to = shown.get(at).and_then(|&n| moved.now_at(n)).map(|_| moved.now_of(&shown[..at]).len());
            self.anchor.set(to.or(Some(0)));
        }
        if moved.trimmed() && !l.rows.is_empty() {
            let seq = crate::filter::compute::next_work();
            self.listed.set(Listed { seq, lineage, chain: seq, cut: None, rows: now(&l.rows), cont: now(&l.cont), ..l });
        }
        if moved.trimmed() && !h.rows.is_empty() {
            let seq = self.find_seq.get_untracked() + 1;
            self.find_seq.set(seq);
            self.hits.set(Hits { seq, compiled: h.compiled, rows: now(&h.rows) });
        }
<<<<<<< HEAD
        // `shown` follows both with the build, not an effect later (a memo): the list keys its rows by both.
=======
        // The place it is read at: as many places up as lines left above it.
        self.read_at.keep(self.list, |at| shown.get(at).and_then(|&n| moved.now_at(n)).map(|_| moved.now_of(&shown[..at]).len()));
        // With the build, not an effect later: the list keys its rows by both.
        if !shown.is_empty() {
            self.shown.set(now(&shown));
        }
>>>>>>> main
        if let Some(n) = self.find_at.get_untracked() {
            self.find_at.set(moved.now_at(n));
        }
        if self.sel.with_untracked(|s| !s.is_empty()) {
            self.sel.update(|s| *s = moved.now_of(s));
        }
    }
    /// The handles the View mirror binds a View to.
    pub fn mirror(self) -> Mirror {
        Mirror { tabs: self.tabs, active: self.active, listed: self.listed, seq: self.seq }
    }
    /// The handles the pane's gutter works.
    pub fn gutter(self) -> GutterSignals {
        GutterSignals { shown: self.shown, anchor: self.anchor, drag: self.drag, hover: self.hover }
    }
}

impl Fp {
    pub fn new() -> Self {
        let (listed, hits, find_filter) = (signal(Listed::default()), signal(Hits::default()), signal(false));
        Fp {
            tabs: signal(vec![FTab::new(1)]),
            active: signal(0),
            listed,
            shown: shown_rows(listed, hits, find_filter),
            find: signal(String::new()),
            find_regex: signal(false),
            find_filter,
            keys_here: signal(false),
            find_focused: signal(false),
            find_last: signal(false),
            find_error: signal(None),
            hits,
            find_at: signal(None),
            sel: signal(Vec::new()),
            anchor: signal(None),
            drag: signal(None),
            hover: signal(None),
            from_pane: signal(false),
            seq: signal(0),
            find_seq: signal(0),
            find_progress: signal(None),
            find_run: crate::filter::compute::Latest::new(),
            read_at: crate::kit::read_at::ReadAt::new(),
            view_rows: signal(None),
            list: element_ref(),
            find_field: element_ref(),
        }
    }
}

impl Default for Fp {
    fn default() -> Self {
        Self::new()
    }
}

// ----- what a Focus Tab lists ---------------------------------------------

/// How many rows of `base` [`with_traces`] works between two looks at its stop flag.
const STOP_EVERY: usize = 1024;

/// What [`with_traces`] gives: the lines, those that continue the line above,
/// and the row of `base` whose trace was worked last.
type Lines = (Vec<usize>, Vec<usize>, Option<usize>);

/// The rows of `base` (ascending) with the stack trace lines that follow
/// each, and which of them continue the line above. Blocking: reads the rows.
/// `None` once `stop` is set.
fn with_traces<R: Rows + ?Sized>(rows: &R, base: &[usize], stop: &AtomicBool) -> Option<Lines> {
    let mut out = Vec::with_capacity(base.len());
    let mut cont = Vec::new();
    let mut head = None;
    let n = rows.len();
    let (mut i, mut worked) = (0, 0usize);
    while i < base.len() {
        if worked % STOP_EVERY == 0 && stop.load(Ordering::Relaxed) {
            return None;
        }
        worked += 1;
        let r = base[i];
        i += 1;
        if out.last().is_some_and(|&l| l >= r) {
            continue;
        }
        out.push(r);
        head = Some(r);
        if rows.continues(r) {
            cont.push(r);
        }
        // The lines of its stack trace, up to the next listed line.
        let mut k = r + 1;
        while k < n && k - r <= MAX_TRACE && rows.continues(k) {
            out.push(k);
            cont.push(k);
            if base.get(i) == Some(&k) {
                i += 1;
            }
            k += 1;
        }
    }
    Some((out, cont, head))
}

/// Lines worked out from `base`, to build the next on.
#[derive(Clone, Default)]
struct Traced {
    base: Arc<RowSet>,
    rows: Arc<Vec<usize>>,
    cont: Arc<Vec<usize>>,
    head: Option<usize>,
}

struct Step {
    traced: Traced,
    /// The same rows as before.
    same: bool,
    /// The rows before (some) begin these.
    grew: bool,
}

/// The row below which `a` and `b` hold the same rows (`usize::MAX`: they are equal).
fn agree_below(a: &RowSet, b: &RowSet) -> usize {
    let both = a.intersect(b);
    if both.len() == a.len() && both.len() == b.len() {
        return usize::MAX;
    }
    let agree = |r: usize| {
        let n = both.partition_point(r);
        a.partition_point(r) == n && b.partition_point(r) == n
    };
    let end = |s: &RowSet| s.len().checked_sub(1).and_then(|i| s.get(i)).map_or(0, |r| r + 1);
    let (mut yes, mut no) = (0, end(a).max(end(b)));
    while no - yes > 1 {
        let mid = yes + (no - yes) / 2;
        if agree(mid) { yes = mid } else { no = mid }
    }
    yes
}

/// What of `p` stands when only rows below `n` do: up to the head of the last
/// trace that starts below `n`, which may go on differently and is to be
/// worked again. `None`: nothing.
fn cut_traced(p: &Traced, n: usize) -> Option<Traced> {
    let mut at = p.rows.partition_point(|&r| r < n).checked_sub(1)?;
    // Back over the lines that follow the one above them: none of them heads a trace.
    while at > 0 && p.rows[at - 1] + 1 == p.rows[at] && p.cont.binary_search(&p.rows[at]).is_ok() {
        at -= 1;
    }
    let head = p.rows[at];
    let mut base = RowSet::clone(&p.base);
    base.truncate_from_row(head + 1);
    let cont = p.cont[..p.cont.partition_point(|&r| r <= head)].to_vec();
    Some(Traced { base: Arc::new(base), rows: Arc::new(p.rows[..=at].to_vec()), cont: Arc::new(cont), head: Some(head) })
}

/// How many of the lines `old` still stand, and begin `new`, when rows below
/// `n` are the same lines in both builds. `None`: `new` differs among them.
fn stands(old: &[usize], new: &[usize], n: usize) -> Option<usize> {
    let k = old.partition_point(|&r| r < n);
    (new.get(..k)? == &old[..k] && new.get(k).is_none_or(|&r| r >= n)).then_some(k)
}

/// The lines of `base`, building on `prev`, whose rows below `stand` are the
/// same lines as now (`usize::MAX`: every row it had). What of `prev` lies
/// below `stand` and below the first row the two bases differ on is kept, but
/// its last trace (it can go on into rows added since); the rows after are
/// worked. Blocking. `None` once `stop` is set.
fn list_step<R: Rows + ?Sized>(rows: &R, base: Arc<RowSet>, prev: Option<&Traced>, stand: usize, stop: &AtomicBool) -> Option<Step> {
    let mut cut = false;
    let from = prev.and_then(|p| {
        p.head?;
        let last = p.base.get(p.base.len().checked_sub(1)?)?;
        let agree = agree_below(&p.base, &base).min(stand);
        if agree > last {
            Some(Cow::Borrowed(p))
        } else {
            cut = true;
            cut_traced(p, agree).map(Cow::Owned)
        }
    });
    let Some(p) = from else {
        let (out, cont, head) = with_traces(rows, &base.to_vec(), stop)?;
        let same = prev.is_some_and(|p| *p.rows == out && *p.cont == cont);
        let grew = prev.is_some_and(|p| !p.rows.is_empty() && out.starts_with(&p.rows));
        return Some(Step { traced: Traced { base, rows: Arc::new(out), cont: Arc::new(cont), head }, same, grew });
    };
    let head = p.head?;
    let tail: Vec<usize> = (base.partition_point(head)..base.len()).filter_map(|i| base.get(i)).collect();
    let (out, cont, head_now) = with_traces(rows, &tail, stop)?;
    let at = p.rows.partition_point(|&r| r < head);
    let cont_at = p.cont.partition_point(|&r| r < head);
    let mut same = p.rows[at..] == out[..] && p.cont[cont_at..] == cont[..];
    let mut grew = out.starts_with(&p.rows[at..]);
    let join = |old: &[usize], new: Vec<usize>| {
        let mut all = Vec::with_capacity(old.len() + new.len());
        all.extend_from_slice(old);
        all.extend(new);
        Arc::new(all)
    };
    let (all, all_cont) = if same { (p.rows.clone(), p.cont.clone()) } else { (join(&p.rows[..at], out), join(&p.cont[..cont_at], cont)) };
    // Cut: compared with all there was before.
    if cut {
        same = prev.is_some_and(|p| *p.rows == *all && *p.cont == *all_cont);
        grew = prev.is_some_and(|p| !p.rows.is_empty() && all.starts_with(&p.rows));
    }
    Some(Step { traced: Traced { base, rows: all, cont: all_cont, head: head_now }, same, grew })
}

/// What new lines are to the ones listed before.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Since {
    /// The same lines of the same build.
    Same,
    /// Those before begin these.
    Grew,
    /// Rows were merged in: those before of rows below this begin these.
    Cut(usize),
    Anew,
}

/// [`Since`] of `new` after a merge that kept rows `..n`.
fn since_merge(old: &[usize], new: &[usize], n: usize) -> Since {
    match stands(old, new, n) {
        Some(k) if k > 0 && k == old.len() => Since::Grew,
        Some(_) => Since::Cut(n),
        None => Since::Anew,
    }
}

/// Works out the listed lines whenever Search's Matches, the rows that pass
/// the Filter or the view change; Find's hits whenever those lines or the
/// Find change; and registers the pane's commands. Called once.
pub fn install(w: Ws, user: FocusView) {
    let fp = w.fp;
    list_lines(user, w);
    find_hits(w);

<<<<<<< HEAD
=======
    // The lines shown: only the hits while the Find Filter is on.
    let space = std::cell::Cell::new(0);
    effect(move || {
        let l = fp.listed.get();
        let h = fp.hits.get();
        let rows = if fp.find_filter.get() && h.compiled.is_some() { h.rows.clone() } else { l.rows.clone() };
        // Lines came in among those shown (both are numbered as this build has them): the line read stays.
        let was = fp.shown.get_untracked();
        if space.replace(l.space) == l.space && !Arc::ptr_eq(&was, &rows) && w.live.info().with_untracked(|m| w.file.with_untracked(|f| f.as_ref().is_some_and(|f| m.contains_key(&f.id)))) {
            fp.read_at.keep(fp.list, |at| rows.binary_search(was.get(at)?).ok());
        }
        fp.shown.set(rows);
    });

>>>>>>> main
    // A line selected in the view: the pane scrolls to it, or to the nearest listed line before it.
    effect(move || {
        let sel = w.selected.get();
        if untracked(|| fp.from_pane.get()) {
            fp.from_pane.set(false);
            return;
        }
        let Some(n) = sel else { return };
        if !untracked(|| crate::bottom::in_sight(w, FpTab::Focus)) {
            return;
        }
        let at = untracked(|| fp.shown.with(|v| v.partition_point(|&r| r <= n).checked_sub(1)));
        if let Some(at) = at {
            fp.list.scroll_to_index(at as u32, percentage(0.3), px(0.0), false);
        }
    });

    commands(w);
}

/// What the Focus Tabs read and write of one View (made from a `TabView` by `view::tab_view`: the Focus
/// Tabs sit below the View, which owns them).
#[derive(Clone, Copy)]
pub struct FocusView {
    pub id: ViewId,
    pub owner: Owner,
    pub file: Signal<Option<SharedSpace>>,
    pub found: Signal<log_core::search::Matches>,
    pub passing: Signal<Option<crate::filter::compute::Passing>>,
    pub pending: Signal<bool>,
    /// The Filter and the Time Range as typed, and the last pass run started:
    /// which inputs a run of the lines is for.
    pub filter: Signal<FilterState>,
    pub time_from: Signal<String>,
    pub time_to: Signal<String>,
    pub pass_seq: Signal<u64>,
    pub listed: Signal<Listed>,
    pub list_seq: Signal<u64>,
    pub focus_tabs: Signal<Vec<FTab>>,
    pub focus_active: Signal<usize>,
}

impl FocusView {
    /// The window's View (the user's) while an Agent Tab shows: its effects wait. Tracked.
    fn mirrored(&self, w: Ws) -> bool {
        self.id.is_user() && !w.shown.get().is_user()
    }
}

/// Whether View `id`'s lines are worked out as its inputs change (tracked):
/// it is the one shown, and the Focus group is in sight or the Find field
/// holds text (its hits are stepped through with the group hidden too).
fn kept_up(w: Ws, id: ViewId) -> bool {
    w.shown.get() == id && (crate::bottom::in_sight(w, FpTab::Focus) || w.fp.find.with(|f| !f.trim().is_empty()))
}

/// The run under way, or waiting to start.
struct Running {
    ident: Ident,
    cancel: Arc<AtomicBool>,
    /// It has taken its inputs: what changes from now on is for the next run.
    started: bool,
    /// Something changed since it took them: run again once it ends.
    dirty: bool,
}

/// What makes a run under way obsolete when it changes. A batch that only
/// appends changes none of it, so a fast stream never stops every run.
#[derive(PartialEq)]
struct Ident {
    key: u64,
    lineage: u64,
    search: Option<(String, bool)>,
    filter: FilterState,
    time_from: String,
    time_to: String,
}

impl Ident {
    /// `now` differs only by rows merged in above the end of `space`, which keep
    /// those before them: the run can go on, the next one builds on it.
    fn merged_into(&self, now: &Ident, space: &Space) -> bool {
        self.key == now.key
            && self.lineage != now.lineage
            && self.search == now.search
            && self.filter == now.filter
            && self.time_from == now.time_from
            && self.time_to == now.time_to
            && space.rows_shared_with(self.lineage).is_some()
    }
}

/// What a View published last, and what it was worked out from.
struct Published {
    space: u64,
    listed: Listed,
    /// The lines the next run builds on, and the lineage they are of: those of
    /// `listed`, or of a run the rows moved under (not shown).
    traced: Traced,
    of: u64,
}

#[derive(Default)]
struct Memo {
    running: Option<Running>,
    last: Option<Published>,
}

impl Memo {
    fn stop(&mut self) {
        if let Some(r) = self.running.take() {
            r.cancel.store(true, Ordering::Relaxed);
        }
    }
}

/// The lines of View `v`'s Focus Tabs: Search ∩ Filter, with the stack
/// traces after their lines; the window's View (`install`) and each Agent
/// Tab's (`TabView::new`), under the View's owner.
///
/// Signals written one after another start one run, which reads them as they
/// are when it starts. A newer run stops an older one whose Log Space build,
/// Search or Filter are no longer these; else it waits for it. A run builds
/// on the one before while the rows that pass only grew ([`list_step`]), so
/// a Live batch costs the batch. Nothing runs unless [`kept_up`].
pub(crate) fn list_lines(v: FocusView, w: Ws) {
    let live = computed(move || kept_up(w, v.id));
    let again = signal(0u64);
    let memo: Rc<RefCell<Memo>> = Default::default();
    effect(move || {
        again.get();
        let live = live.get();
        // An Agent Tab shows: its own are worked out, and mirrored in.
        if v.mirrored(w) {
            memo.borrow_mut().stop();
            return;
        }
        let Some(sp) = v.file.get() else {
            let mut m = memo.borrow_mut();
            m.stop();
            m.last = None;
            drop(m);
            let seq = crate::filter::compute::next_work();
            v.listed.set(Listed { seq, chain: seq, ..Listed::default() });
            return;
        };
        let (key, lineage) = (sp.key(), sp.space.lineage());
        if !live {
            let mut m = memo.borrow_mut();
            m.stop();
            // Rows of another build are other lines: never left to be shown.
            if m.last.as_ref().is_some_and(|p| p.listed.space != key || p.listed.lineage != lineage) {
                m.last = None;
                drop(m);
                let seq = crate::filter::compute::next_work();
                v.listed.set(Listed { space: key, seq, lineage, chain: seq, ..Listed::default() });
            }
            return;
        }
        v.passing.with(|_| ());
        let ident = Ident {
            key,
            lineage,
            search: v.found.with(|m| m.compiled.as_ref().map(|c| c.source.clone())),
            filter: v.filter.get(),
            time_from: v.time_from.get(),
            time_to: v.time_to.get(),
        };
        let cancel = {
            let mut m = memo.borrow_mut();
            match m.running.as_mut() {
                Some(r) if !r.started => {
                    r.ident = ident;
                    return;
                }
                Some(r) if r.ident == ident || r.ident.merged_into(&ident, &sp.space) => {
                    r.dirty = true;
                    return;
                }
                _ => {}
            }
            m.stop();
            let cancel = Arc::new(AtomicBool::new(false));
            m.running = Some(Running { ident, cancel: cancel.clone(), started: false, dirty: false });
            cancel
        };
        let memo = memo.clone();
        v.owner.run(|| {
            spawn(async move { work_out(v, memo, cancel, again).await });
        });
    });
}

/// One run of [`list_lines`].
async fn work_out(v: FocusView, memo: Rc<RefCell<Memo>>, cancel: Arc<AtomicBool>, again: Signal<u64>) {
    // Stopped before it started: the newer one is in `memo`.
    if cancel.load(Ordering::Relaxed) {
        return;
    }
    let Some(sp) = v.file.get_untracked() else { return };
    let (key, lineage) = (sp.key(), sp.space.lineage());
    let pass = v.passing.get_untracked();
    // Rows built again: wait for the pass of this build (its commit starts the
    // next run). A pass of another build holds other lines' numbers.
    let stale = pass.as_ref().is_some_and(|p| p.space == key && p.stale(lineage));
    let rebuilt = memo.borrow().last.as_ref().is_some_and(|p| p.space == key && p.of != lineage);
    if stale || (rebuilt && !pass.as_ref().is_some_and(|p| p.space == key && p.seq() == v.pass_seq.get_untracked())) {
        memo.borrow_mut().running = None;
        return;
    }
    // Built again with no row in common (a trim) while Search looks: its Matches are still the rows
    // of the build before. They land with a run of their own.
    let anew = memo.borrow().last.as_ref().is_some_and(|p| p.space == key && p.of != lineage && sp.space.rows_shared_with(p.of).is_none());
    if anew && v.pending.get_untracked() && v.found.with_untracked(|m| m.compiled.is_some()) {
        memo.borrow_mut().running = None;
        return;
    }
    if let Some(r) = memo.borrow_mut().running.as_mut() {
        r.started = true;
    }
    let seq = crate::filter::compute::next_work();
    v.list_seq.set(seq);
    let next = Listed { space: key, seq, lineage, ..Listed::default() };
    let Some(sets) = v.found.with_untracked(|m| sets_of(key, m, pass.as_ref())) else {
        memo.borrow_mut().running = None;
        let same = memo.borrow().last.as_ref().is_some_and(|p| p.listed.lineage == lineage && p.listed.rows.is_empty());
        let next = Listed { notice: Some(NO_CONDITION.to_string()), ..next };
        publish(v.listed, &memo, next, Traced::default(), if same { Since::Same } else { Since::Anew });
        return;
    };
    let space = sp.space.clone();
    // What to build on, and what is shown of the same Log Space.
    let prev = memo.borrow().last.as_ref().filter(|p| p.space == key).and_then(|p| {
        let stand = if p.of == lineage { usize::MAX } else { space.rows_shared_with(p.of)? };
        Some((p.traced.clone(), stand))
    });
    let shown = memo.borrow().last.as_ref().filter(|p| p.listed.space == key).map(|p| (p.listed.rows.clone(), p.listed.cont.clone(), p.listed.lineage));
    let stop = cancel.clone();
    let done = blocking(move || {
        let base = sets.base();
        let stand = prev.as_ref().map_or(usize::MAX, |p| p.1);
        let step = space.with_rows(|rows, _| list_step(rows, base, prev.as_ref().map(|p| &p.0), stand, &stop))?;
        let since = match &shown {
            None => Since::Anew,
            Some((rows, cont, of)) if *of == lineage => {
                // Built on what is shown: the step knows.
                let on_shown = prev.as_ref().is_some_and(|p| Arc::ptr_eq(&p.0.rows, rows));
                let new = &step.traced;
                let (same, grew) = if on_shown {
                    (step.same, step.grew)
                } else {
                    (*new.rows == **rows && *new.cont == **cont, !rows.is_empty() && new.rows.starts_with(rows))
                };
                match (same, grew) {
                    (true, _) => Since::Same,
                    (_, true) => Since::Grew,
                    _ => Since::Anew,
                }
            }
            Some((rows, _, of)) => space.rows_shared_with(*of).map_or(Since::Anew, |n| since_merge(rows, &step.traced.rows, n)),
        };
        Some((step, since))
    })
    .await;
    if cancel.load(Ordering::Relaxed) {
        return;
    }
    let dirty = memo.borrow_mut().running.take().is_some_and(|r| r.dirty);
    if let Ok(Some((step, since))) = done {
        if v.file.with_untracked(|f| f.as_ref().is_some_and(|f| f.key() == key && f.space.lineage() == lineage)) {
            let notice = (step.traced.rows.is_empty() && !v.pending.get_untracked()).then(|| NONE_PASSES.to_string());
            let next = Listed { rows: step.traced.rows.clone(), cont: step.traced.cont.clone(), notice, ..next };
            publish(v.listed, &memo, next, step.traced, since);
        } else {
            // Rows were merged in while it ran: its numbers are not shown against the new build.
            let mut m = memo.borrow_mut();
            match m.last.as_mut().filter(|p| p.space == key) {
                Some(p) => (p.traced, p.of) = (step.traced, lineage),
                None => m.last = Some(Published { space: key, listed: Listed::default(), traced: step.traced, of: lineage }),
            }
        }
    }
    if dirty {
        again.update(|n| *n += 1);
    }
}

/// Sets `listed` to `next`, unless `listed` still holds what this View
/// published before and `next` says the same ([`Since::Same`]): no row moved,
/// so Find's hits stand.
fn publish(listed: Signal<Listed>, memo: &RefCell<Memo>, mut next: Listed, mut traced: Traced, since: Since) {
    let mut m = memo.borrow_mut();
    let before = m.last.as_mut().filter(|p| p.listed.space == next.space);
    next.chain = next.seq;
    if let Some(p) = before {
        match since {
            Since::Same if p.listed.notice == next.notice && listed.with_untracked(|l| l.seq == p.listed.seq) => {
                (traced.rows, traced.cont) = (p.listed.rows.clone(), p.listed.cont.clone());
                (p.traced, p.of) = (traced, next.lineage);
                return;
            }
            Since::Same | Since::Grew => next.chain = p.listed.chain,
            Since::Cut(n) => next.cut = Some((p.listed.chain, n)),
            Since::Anew => {}
        }
    }
    m.last = Some(Published { space: next.space, listed: next.clone(), traced, of: next.lineage });
    drop(m);
    listed.set(next);
}

/// The rows Search and the Filter let through, as a View's signals hold them.
pub(crate) struct Sets {
    search: Option<Arc<RowSet>>,
    filter: Option<Arc<RowSet>>,
}

impl Sets {
    /// The rows both let through.
    fn base(self) -> Arc<RowSet> {
        match (self.search, self.filter) {
            (Some(s), Some(f)) => Arc::new(s.intersect(&f)),
            (Some(s), None) => s,
            (None, Some(f)) => f,
            (None, None) => Arc::default(),
        }
    }

    /// The lines listed from them, worked out over all rows. Blocking.
    fn lines(self, space: &Space) -> Vec<usize> {
        let base = self.base().to_vec();
        space.with_rows(|rows, _| with_traces(rows, &base, &AtomicBool::new(false))).map(|t| t.0).unwrap_or_default()
    }
}

/// `None`: neither Search nor the Filter sets a condition.
fn sets_of(key: u64, m: &Matches, pass: Option<&Passing>) -> Option<Sets> {
    let search = m.compiled.is_some().then(|| if m.space == key { m.rows.clone() } else { Arc::default() });
    let filter = match pass {
        Some(p) if p.space == key => match &p.rows {
            FilterPass::Rows(r) => Some(r.clone()),
            FilterPass::All { .. } => None,
        },
        _ => None,
    };
    (search.is_some() || filter.is_some()).then_some(Sets { search, filter })
}

/// What a reader outside the pane (MCP, a test) takes on the UI thread of a
/// View's Focus Tab: the list kept up to date, or what to work it out from.
pub(crate) enum ForReader {
    Listed(Arc<Vec<usize>>, Option<String>),
    Work { sets: Option<Sets>, pending: bool },
}

impl ForReader {
    /// The lines listed and the notice. Blocking when they are worked out here.
    pub(crate) fn read(self, space: &Space) -> (Arc<Vec<usize>>, Option<String>) {
        match self {
            ForReader::Listed(rows, notice) => (rows, notice),
            ForReader::Work { sets: None, .. } => (Arc::default(), Some(NO_CONDITION.to_string())),
            ForReader::Work { sets: Some(sets), pending } => {
                let rows = sets.lines(space);
                let notice = (rows.is_empty() && !pending).then(|| NONE_PASSES.to_string());
                (Arc::new(rows), notice)
            }
        }
    }
}

/// What View `v`'s Focus Tabs list, for a reader outside the pane. `None`:
/// the View has no lines yet, or its kept list is not worked out yet.
pub(crate) fn for_reader(w: Ws, v: FocusView) -> Option<ForReader> {
    let key = v.file.get_untracked()?.key();
    if untracked(|| kept_up(w, v.id)) {
        return v.listed.with_untracked(|l| (l.space == key).then(|| ForReader::Listed(l.rows.clone(), l.notice.clone())));
    }
    let pass = v.passing.get_untracked();
    let sets = v.found.with_untracked(|m| sets_of(key, m, pass.as_ref()));
    Some(ForReader::Work { sets, pending: v.pending.get_untracked() })
}

/// The lines the pane shows, for a command run while it may be hidden. Not
/// kept up to date ([`kept_up`]), there is no Find, and they are worked out
/// here, on the UI thread (the command reads every one of those lines too).
fn shown_now(w: Ws) -> Arc<Vec<usize>> {
    if untracked(|| kept_up(w, w.shown.get())) {
        return w.fp.shown.get_untracked().0;
    }
    let Some(sp) = w.file.get_untracked() else { return Arc::default() };
    let pass = w.filter.passing().get_untracked();
    let sets = w.search.found().with_untracked(|m| sets_of(sp.key(), m, pass.as_ref()));
    sets.map_or_else(Arc::default, |s| Arc::new(s.lines(&sp.space)))
}

/// `old` with the hits `new`, found in the rows listed since, after them; and
/// whether there are any.
fn add_hits(old: Arc<Vec<usize>>, new: Vec<usize>) -> (Arc<Vec<usize>>, bool) {
    if new.is_empty() {
        return (old, false);
    }
    let mut all = Vec::with_capacity(old.len() + new.len());
    all.extend_from_slice(&old);
    all.extend(new);
    (Arc::new(all), true)
}

/// The rows of `rows` (the listed ones) that `hit` holds for, in order;
/// `None` once `cancel` is set (a newer Find). Scanned in parts across the
/// cores, `cancel` looked at before each part.
#[cfg(test)]
pub(crate) fn find_in(rows: &[usize], cancel: &AtomicBool, hit: impl Fn(usize) -> bool + Sync) -> Option<Vec<usize>> {
    log_core::par::filter_parts(0..rows.len(), cancel, |part, out| out.extend(part.map(|i| rows[i]).filter(|&r| hit(r))))
}

/// Which scan of Find: the lines (by [`Listed::chain`]) and the Find.
#[derive(Clone, PartialEq)]
struct FindId {
    chain: u64,
    source: (String, bool),
    /// The Phrases' colors follow the Theme.
    colors: Vec<u32>,
}

/// The first of `hits` below row `n`.
fn cut_hits(hits: &Arc<Vec<usize>>, n: usize) -> Arc<Vec<usize>> {
    let k = hits.partition_point(|&r| r < n);
    if k == hits.len() { hits.clone() } else { Arc::new(hits[..k].to_vec()) }
}

/// The scan of Find under way.
struct Flying {
    id: FindId,
    /// It only adds to the hits of a finished one.
    append: bool,
    /// Rows merged in while it runs: its hits below this stand (`usize::MAX`: all).
    stands: usize,
}

/// The last finished scan of Find: it covered the first `upto` listed rows.
struct FindDone {
    id: FindId,
    upto: usize,
    hits: Arc<Vec<usize>>,
    compiled: Arc<Compiled>,
}

/// Find's hits among the listed lines: Search's scan ([`Scanner`]) over the
/// lines the tab lists. Typing waits for a pause before it scans, and a new
/// Find stops the scan of the one before: keys typed fast never queue full
/// scans behind each other. Lines listed since the last scan of the same Find
/// are scanned alone and their hits added; a scan under way is not started
/// again for them. When rows were merged in ([`Listed::cut`]) the hits above
/// them stand and only the lines from there are scanned. Text that is not a
/// valid Find starts nothing and stops nothing.
fn find_hits(w: Ws) {
    let Ws { file, fp, root, .. } = w;
    // The lines Find last ran on, and the last valid Find.
    let scanner: Scanner<Listed> = Scanner::new(fp.find_run);
    let done: Rc<RefCell<Option<FindDone>>> = Default::default();
    let inflight: Rc<RefCell<Option<Flying>>> = Default::default();
    // Bumped when a scan ends and lines were listed meanwhile.
    let again = signal(0u64);
    effect(move || {
        again.get();
        let l = fp.listed.get();
        let text = fp.find.get();
        let rx = fp.find_regex.get();
        let sp = file.get_untracked();
        if let Some((was, n)) = l.cut {
            if let Some(f) = inflight.borrow_mut().as_mut().filter(|f| f.id.chain == was) {
                (f.id.chain, f.stands) = (l.chain, f.stands.min(n));
            }
            let kept = done.borrow_mut().as_mut().filter(|d| d.id.chain == was).map(|d| {
                d.id.chain = l.chain;
                d.upto = d.upto.min(l.rows.partition_point(|&r| r < n));
                d.hits = cut_hits(&d.hits, n);
                (d.hits.clone(), d.compiled.clone())
            });
            // The hits of rows that moved are not painted on other lines. A new Find
            // under way replaces them all when it lands, and counts by `find_seq`.
            if let Some((hits, compiled)) = kept
                && inflight.borrow().as_ref().is_none_or(|f| f.append)
                && fp.hits.with_untracked(|h| h.rows.last().is_some_and(|&r| r >= n))
            {
                let seq = fp.find_seq.get_untracked() + 1;
                fp.find_seq.set(seq);
                fp.hits.set(Hits { seq, compiled: Some(compiled), rows: hits });
            }
        }
        let typed = Compiled::compile(&text, rx, crate::kit::colors::tone()).map(|c| c.map(Arc::new));
        fp.find_error.set(typed.as_ref().err().cloned());
        let typed = typed.map_err(|_| ());
        let c = match scanner.next(typed, &l) {
            // Wrong text: the last valid Find still takes in the lines listed while it scanned.
            ScanStep::Keep => match done.borrow().as_ref() {
                Some(d) if inflight.borrow().is_none() && d.id.chain == l.chain && d.upto < l.rows.len() => Some(d.compiled.clone()),
                _ => return,
            },
            ScanStep::Clear => None,
            ScanStep::Scan(c) => Some(c),
        };
        let (Some(c), Some(sp)) = (c, sp) else {
            scanner.stop();
            *done.borrow_mut() = None;
            *inflight.borrow_mut() = None;
            let seq = fp.find_seq.get_untracked() + 1;
            fp.find_seq.set(seq);
            fp.find_progress.set(None);
            fp.hits.set(Hits { seq, ..Hits::default() });
            return;
        };
        let id = FindId { chain: l.chain, source: c.source.clone(), colors: c.colors.clone() };
        if inflight.borrow().as_ref().is_some_and(|f| f.id == id) {
            return;
        }
        let len = l.rows.len();
        // With a scan of something else under way, all lines again.
        let from = if inflight.borrow().is_none() {
            done.borrow().as_ref().filter(|d| d.id == id && d.upto <= len).map(|d| (d.upto, d.hits.clone()))
        } else {
            None
        };
        if from.as_ref().is_some_and(|f| f.0 == len) {
            return;
        }
        let append = from.is_some();
        // Until the hits of a new scan land the count says Find is still looking (`find_pending`);
        // lines added to a finished one leave the count as it is meanwhile.
        let mut seq = fp.find_seq.get_untracked();
        if !append {
            seq += 1;
            fp.find_seq.set(seq);
            fp.find_progress.set(Some(0));
        }
        *inflight.borrow_mut() = Some(Flying { id: id.clone(), append, stands: usize::MAX });
        let (space, c2, rows) = (sp.space.clone(), c.clone(), l.rows.clone());
        let scanned = rows.clone();
        let (done, inflight) = (done.clone(), inflight.clone());
        root.run(|| {
            scanner.scan_with(
                if append { std::time::Duration::ZERO } else { std::time::Duration::from_millis(100) },
                if append { None } else { Some(fp.find_progress) },
                move |stop, pct| {
                    let start = from.as_ref().map_or(0, |f| f.0);
                    let new = space.scan_listed(
                        &rows[start..],
                        stop,
                        &|done, total| {
                            pct.store(((done * 100) / total.max(1)).min(99) as u8, Ordering::Relaxed);
                        },
                        &c2,
                    )?;
                    Some(match from {
                        Some((_, old)) => add_hits(old, new),
                        None => (Arc::new(new), true),
                    })
                },
                move |(hits, changed)| {
                    // Superseded since (another Find or other lines): never written.
                    if !append && fp.find_seq.get_untracked() != seq {
                        return;
                    }
                    let (mut id, mut upto, mut hits, mut changed) = (id, len, hits, changed);
                    if let Some(f) = inflight.borrow_mut().take().filter(|f| f.stands < usize::MAX) {
                        // Rows merged in while it ran: what it found of those waits for the next scan.
                        (upto, hits, changed, id) = (scanned.partition_point(|&r| r < f.stands), cut_hits(&hits, f.stands), true, f.id);
                    }
                    let chain = id.chain;
                    *done.borrow_mut() = Some(FindDone { id, upto, hits: hits.clone(), compiled: c.clone() });
                    if !append {
                        fp.hits.set(Hits { seq, compiled: Some(c), rows: hits });
                        fp.find_progress.set(None);
                    } else if changed {
                        batch(|| {
                            let seq = fp.find_seq.get_untracked() + 1;
                            fp.find_seq.set(seq);
                            fp.hits.set(Hits { seq, compiled: Some(c), rows: hits });
                        });
                    }
                    if fp.listed.with_untracked(|now| now.chain == chain && now.rows.len() > upto) {
                        again.update(|n| *n += 1);
                    }
                },
            );
        });
    });
}

/// What Find in Log takes instead of its field: the Search Expression.
const SEARCH_ARGS: &[Arg] = &[
    Arg::required("text", ArgKind::Text, "The Search Expression (&& and || combine, ( ) group, \"quotes\" keep a phrase; \"\" clears the Search)."),
    Arg::optional("regex", ArgKind::Bool, "true: the text is one regex over the whole line; left out: the Regex switch as it is."),
];

/// What Focus the Find Field takes instead of its field: the open Focus Tab's Find.
const FIND_ARGS: &[Arg] = &[
    Arg::required("text", ArgKind::Text, "The Find of the open Focus Tab (\"\" clears it)."),
    Arg::optional("regex", ArgKind::Bool, "true: the Find is a regex; left out: as it is."),
];

/// What Export Lines takes instead of the save dialog.
const EXPORT_ARGS: &[Arg] = &[Arg::required("path", ArgKind::Path, "The file the lines are written to (made, or replaced).")];

/// The pane's commands in the Command Palette's registry (which binds their keys).
fn commands(w: Ws) {
    use crate::command::{Command, Scope};
    use log_core::keymap::Command as K;
    // The Bottom View is the window's: these run where it shows.
    let c = |id: &'static str, title: &'static str, keymap: Option<K>, on: Option<fn(Ws) -> bool>, run: fn(Ws)| Command { keymap, log_only: true, on, ..Command::window(id, "Bottom View", title, run) };
    // On the View of the run, shown or not.
    let v = |id: &'static str, group: &'static str, title: &'static str, keymap: Option<K>, run: fn(&Ctx) -> Result<Value, String>| Command { keymap, log_only: true, ..Command::view(id, group, title, run) };
    for cmd in [
        c("focus_pane.new_tab", "New Focus Tab", Some(K::NewFocusTab), None, new_tab),
        c("focus_pane.toggle", "Show / Hide", Some(K::ToggleFocusPane), Some(|w| w.focus_open.get()), crate::bottom::toggle),
        c("focus_pane.bookmarks", "Bookmarks", Some(K::ShowBookmarks), None, |w| crate::bottom::open_on(w, FpTab::Bookmarks)),
        Command { on: Some(|w| w.fp.find_filter.get()), args: FIND_FILTER_ARGS, ..v("focus_pane.toggle_find_filter", "Bottom View", "Find Filter", Some(K::ToggleFindFilter), toggle_find_filter) },
        Command { asks: true, args: FIND_ARGS, ..v("focus_pane.find", "Focus Find", "Focus the Find Field", Some(K::FocusFind), set_find) },
        // ⌘F: the Find field while the keyboard is in the Bottom View, else Search.
        Command { asks: true, args: SEARCH_ARGS, ..v("search.find", "Search", "Find in Log", Some(K::ToggleSearch), set_search) },
        // A setting: whatever the View.
        Command { keymap: Some(K::ToggleSearchHighlight), log_only: true, on: Some(search_highlight), ..Command::shared("focus_pane.toggle_search_highlight", "Bottom View", search_highlight_def().label, |w| {
            crate::settings::flip(w, search_highlight_def())
        }) },
        c("focus_pane.copy_lines", "Copy All Lines", Some(K::CopyFocusLines), None, copy_lines),
        // The lines the pane shows (worked out for the View shown only): on the window.
        Command { keymap: Some(K::SaveFocusLines), log_only: true, asks: true, args: EXPORT_ARGS, scope: Scope::Window, ..Command::view("focus_pane.save_lines", "Bottom View", "Export Lines…", export_lines) },
        c("focus_pane.bookmark_all", "Bookmark All Lines", None, None, bookmark_all),
    ] {
        w.palette.add(cmd);
    }
}

/// Find in Log with `text`: the Search of the View of `cx` (and its Regex
/// switch, when `regex` is given). Without (⌘F): [`find_here`].
fn set_search(cx: &Ctx) -> Result<Value, String> {
    let Some(text) = cx.text("text") else {
        find_here(cx.window()?);
        return Ok(Value::Null);
    };
    let v = cx.tab_view()?;
    if let Some(regex) = cx.flag("regex") {
        v.regex.set(regex);
    }
    v.query.set(text.to_string());
    Ok(Value::Null)
}

/// The open Focus Tab of a View in the background: `f` changes it.
pub(crate) fn change_open_tab(v: FocusView, f: impl FnOnce(&mut FTab)) {
    let at = v.focus_active.get_untracked();
    v.focus_tabs.update(|tabs| {
        if let Some(t) = tabs.get_mut(at) {
            f(t);
        }
    });
}

/// Focus the Find Field with `text`: the Find of the open Focus Tab of the
/// View of `cx` (and its Regex, when `regex` is given). Without:
/// [`focus_find`]. On screen the pane's Find holds the open tab's (the
/// View follows it); in the background, the View's tab.
fn set_find(cx: &Ctx) -> Result<Value, String> {
    let Some(text) = cx.text("text") else {
        focus_find(cx.window()?);
        return Ok(Value::Null);
    };
    let regex = cx.flag("regex");
    if cx.on_screen() {
        let fp = cx.w.fp;
        if let Some(r) = regex {
            fp.find_regex.set(r);
        }
        fp.find.set(text.to_string());
        return Ok(Value::Null);
    }
    change_open_tab(cx.tab_view()?.into(), |t| {
        t.find = text.to_string();
        if let Some(r) = regex {
            t.find_regex = r;
        }
    });
    Ok(Value::Null)
}

/// What Find Filter takes: on or off at once instead of switching.
const FIND_FILTER_ARGS: &[Arg] = &[Arg::optional("on", ArgKind::Bool, "true: on, false: off; left out: switched.")];

/// Find Filter of the open Focus Tab of the View of `cx`: switched, or as
/// `on` says.
fn toggle_find_filter(cx: &Ctx) -> Result<Value, String> {
    let to = cx.flag("on");
    if cx.on_screen() {
        let fp = cx.w.fp;
        fp.find_filter.set(to.unwrap_or(!fp.find_filter.get_untracked()));
        return Ok(json!({ "on": fp.find_filter.get_untracked() }));
    }
    let mut on = false;
    change_open_tab(cx.tab_view()?.into(), |t| {
        t.find_filter = to.unwrap_or(!t.find_filter);
        on = t.find_filter;
    });
    Ok(json!({ "on": on }))
}

/// The Setting Search Highlight: Search's Matches are painted in the Bottom View.
pub fn search_highlight(w: Ws) -> bool {
    crate::settings::is_on(w, search_highlight_def())
}

pub(crate) fn search_highlight_def() -> &'static log_core::prefs::Def {
    log_core::prefs::def_of(log_core::prefs::SEARCH_HIGHLIGHT).expect("Search Highlight is a setting")
}

/// Selects the whole text `text` of input `f` (an input's own selection:
/// `select_all` is for selectable views).
fn select_text(f: ElementRef, text: &str) {
    f.set_selection(0, text.encode_utf16().count() as u32);
}

/// Focus Find: Focus the Find Field. The keyboard goes to the open Focus
/// Tab's Find field (the Bottom View shows on it first), which takes the text
/// selected in a line; already there, what it holds is selected.
pub fn focus_find(w: Ws) {
    let fp = w.fp;
    fp.keys_here.set(true);
    let f = fp.find_field;
    if fp.find_focused.get_untracked() && crate::bottom::in_sight(w, FpTab::Focus) {
        return select_text(f, &fp.find.get_untracked());
    }
    if !crate::bottom::in_sight(w, FpTab::Focus) {
        crate::bottom::open_on(w, FpTab::Focus);
    }
    if let Some((text, regex)) = picked_text(w, fp.find_regex.get_untracked()) {
        fp.recall_find(text, regex);
    }
    once_shown(move || {
        f.focus();
        select_text(f, &fp.find.get_untracked());
    });
}

/// The text selected in a line or the Inspector, as what finds it (VS Code's ⌘F does so).
fn picked_text(w: Ws, regex: bool) -> Option<(String, bool)> {
    let (_, text) = w.marks.sel_text().get_untracked()?;
    log_core::search_expr::literal(&text, regex)
}

/// ⌘F where the keyboard is: in the Bottom View, the Focus Tab's Find field;
/// elsewhere the Search field, which takes the text selected in a line (what it holds is selected).
pub fn find_here(w: Ws) {
    if w.fp.keys_here.get_untracked() && w.focus_open.get_untracked() && !w.search.focused().get_untracked() {
        return focus_find(w);
    }
    let (f, q) = (w.search.field(), w.search.query());
    if w.search.focused().get_untracked() {
        return select_text(f, &q.get_untracked());
    }
    if let Some((text, regex)) = picked_text(w, w.search.regex().get_untracked()) {
        w.search.regex_binding().set(regex);
        w.search.query_binding().set(text);
    }
    once_shown(move || {
        f.focus();
        select_text(f, &q.get_untracked());
    });
}

// ----- tabs ----------------------------------------------------------------

/// The open tab as it is now (its Find is the pane's signals).
fn current(w: Ws) -> FTab {
    let fp = w.fp;
    let number = fp.tabs.with_untracked(|v| v.get(fp.active.get_untracked()).map_or(1, |t| t.number));
    FTab {
        number,
        find: fp.find.get_untracked(),
        find_regex: fp.find_regex.get_untracked(),
        find_filter: fp.find_filter.get_untracked(),
    }
}

/// Every Focus Tab as it is now (the open one with the pane's Find),
/// and the place of the open one: what a Log Space keeps when its tab is left.
pub fn kept_tabs(w: Ws) -> (Vec<FTab>, usize) {
    let fp = w.fp;
    let at = fp.active.get_untracked();
    let mut v = fp.tabs.get_untracked();
    if let Some(t) = v.get_mut(at) {
        *t = current(w);
    }
    (v, at)
}

/// Puts back the Focus Tabs a Log Space kept: the open one's Find goes into
/// the pane (none kept: one tab, empty).
pub fn put_tabs(w: Ws, mut tabs: Vec<FTab>, at: usize) {
    let fp = w.fp;
    if tabs.is_empty() {
        tabs.push(FTab::new(1));
    }
    let at = at.min(tabs.len() - 1);
    let t = tabs[at].clone();
    fp.tabs.set(tabs);
    fp.active.set(at);
    show_find(w, &t);
    fp.sel.set(Vec::new());
}

/// The pane shows tab `t`'s Find (Search stays: it is the Log Space's).
fn show_find(w: Ws, t: &FTab) {
    let fp = w.fp;
    fp.find.set(t.find.clone());
    fp.find_regex.set(t.find_regex);
    fp.find_filter.set(t.find_filter);
    fp.find_at.set(None);
}

/// Keeps the open tab, then opens tab `i` and shows the Bottom View on it.
pub fn open_tab(w: Ws, i: usize) {
    switch_tab(w, i);
    crate::bottom::open_on(w, FpTab::Focus);
    crate::bottom::set_open(w, true);
}

/// Keeps the open tab, then makes tab `i` the open one: its Find goes into
/// the pane; Search and its Matches stay, so the listed lines are not worked
/// out again (only the shown ones, by the tab's Find Filter). Where the group sits does not change (a tab pressed
/// in the part on a side or its window).
pub fn switch_tab(w: Ws, i: usize) {
    let fp = w.fp;
    let now = current(w);
    let mut v = fp.tabs.get_untracked();
    let at = fp.active.get_untracked();
    if let Some(t) = v.get_mut(at) {
        *t = now;
    }
    let Some(t) = v.get(i).cloned() else { return };
    fp.tabs.set(v);
    fp.active.set(i);
    show_find(w, &t);
}

/// New Focus Tab (+): numbered one more than the largest, with an
/// empty Find and the Find Filter off (it lists what the others list); the
/// keyboard goes to its Find field.
pub fn new_tab(w: Ws) {
    add_tab(w, FTab::new);
    focus_shown(w.fp.find_field);
}

/// Duplicate tab: a new tab with the open one's Find, its Regex and Find Filter.
pub fn duplicate_tab(w: Ws) {
    let now = current(w);
    add_tab(w, move |n| FTab { number: n, ..now.clone() });
}

/// The number a new tab gets after `numbers` (the tabs there): one more
/// than the largest; after a lone tab (shown without number), 2.
pub fn next_number(numbers: &[u32]) -> u32 {
    numbers.iter().copied().max().unwrap_or(0) + 1
}

pub(crate) fn add_tab(w: Ws, make: impl FnOnce(u32) -> FTab) {
    let fp = w.fp;
    let number = fp.tabs.with_untracked(|v| next_number(&v.iter().map(|t| t.number).collect::<Vec<_>>()));
    fp.tabs.update(|v| v.push(make(number)));
    let i = fp.tabs.with_untracked(|v| v.len() - 1);
    if crate::bottom::in_column(w, FpTab::Focus) {
        open_tab(w, i);
    } else {
        // In a window of its own, it shows there.
        switch_tab(w, i);
    }
}

/// Focus Tab `i`'s Find Filter narrows it now (the open one's Find is the
/// pane's signals; tracked): its name has a funnel.
pub fn narrows(w: Ws, i: usize) -> bool {
    let fp = w.fp;
    if fp.active.get() == i {
        fp.find_filter.get() && fp.find.with(|f| !f.trim().is_empty())
    } else {
        fp.tabs.with(|v| v.get(i).is_some_and(FTab::narrows))
    }
}

/// The name of a Focus Tab: always numbered ("Focus Tab 1" alone too), so a
/// second tab made or closed never changes the first tab's width.
pub fn tab_name(number: u32) -> String {
    format!("Focus Tab {number}")
}

/// The longest Focus Find the menu of all Focus Tabs shows.
const MENU_FIND_MAX: usize = 40;

/// A Focus Tab as the menu of all Focus Tabs says it.
pub struct TabRow {
    pub name: String,
    /// Its Focus Find, cut short.
    pub find: String,
    pub open: bool,
}

/// Every Focus Tab, in their order. The open one's Find is the pane's: it is kept in the tab only once another opens.
pub fn tab_rows(w: Ws) -> Vec<TabRow> {
    let active = w.fp.active.get();
    let row = |(i, t): (usize, &FTab)| {
        let find = if i == active { w.fp.find.get() } else { t.find.clone() };
        let mut find = find.trim().to_string();
        if let Some((end, _)) = find.char_indices().nth(MENU_FIND_MAX) {
            find.truncate(end);
            find.push('…');
        }
        TabRow { name: tab_name(t.number), find, open: i == active }
    };
    w.fp.tabs.get().iter().enumerate().map(row).collect()
}

/// The title of the window a Focus Tab has of its own: the Search, with
/// " · " and the tab's Find while its Find Filter is on; the Log Space's
/// name in place of the Search when there is none.
pub fn window_title(search: &str, find: &str, find_filter: bool, space: &str) -> String {
    let (search, find) = (search.trim(), find.trim());
    let head = if search.is_empty() { space } else { search };
    if find_filter && !find.is_empty() { format!("{head} · {find}") } else { head.to_string() }
}

/// [`window_title`] of the open Focus Tab now (tracked: the title follows).
pub fn open_window_title(w: Ws) -> String {
    window_title(&w.search.query().get(), &w.fp.find.get(), w.fp.find_filter.get(), &crate::spaces::show::space_name(w))
}

/// Close tab: the last Focus Tab stays. The tab after it (or before) opens.
/// The one left alone shows no number and is number 1 again.
pub fn close_tab(w: Ws, i: usize) {
    let fp = w.fp;
    let at = fp.active.get_untracked();
    let mut v = fp.tabs.get_untracked();
    let Some(next) = close_among(&mut v, at, i) else { return };
    fp.tabs.set(v);
    fp.active.set(next);
    if i == at {
        // The tab closed is not kept: open the next one as it was kept.
        let t = fp.tabs.with_untracked(|v| v[next].clone());
        show_find(w, &t);
    }
}

/// Focus Tab `i` closed among `tabs`, whose open one is `at`: the open one
/// after it (the tab after the one closed, or before). None, and nothing
/// closed: the last tab stays, or there is no tab `i`.
pub fn close_among(tabs: &mut Vec<FTab>, at: usize, i: usize) -> Option<usize> {
    if tabs.len() <= 1 || i >= tabs.len() {
        return None;
    }
    tabs.remove(i);
    renumber_lone(tabs);
    Some(match i {
        i if i == at => i.min(tabs.len() - 1),
        i if i < at => at - 1,
        _ => at,
    })
}

/// A Focus Tab made by `make` (with its number) added to View `v` not on
/// screen, and opened there (on screen: [`add_tab`]). Its number.
pub fn add_view_tab(v: FocusView, make: impl FnOnce(u32) -> FTab) -> u32 {
    let number = v.focus_tabs.with_untracked(|t| next_number(&t.iter().map(|t| t.number).collect::<Vec<_>>()));
    v.focus_tabs.update(|t| t.push(make(number)));
    v.focus_active.set(v.focus_tabs.with_untracked(|t| t.len() - 1));
    number
}

/// Focus Tab `i` of View `v` not on screen closed (on screen:
/// [`close_tab`]). False: the last tab stays, or there is no tab `i`.
pub fn close_view_tab(v: FocusView, i: usize) -> bool {
    let mut tabs = v.focus_tabs.get_untracked();
    let Some(next) = close_among(&mut tabs, v.focus_active.get_untracked(), i) else { return false };
    v.focus_tabs.set(tabs);
    v.focus_active.set(next);
    true
}

/// A lone Focus Tab is number 1, so the next one made is 2.
pub fn renumber_lone(tabs: &mut [FTab]) {
    if let [t] = tabs {
        t.number = 1;
    }
}

/// The menu of a right click on Focus Tab `i`: what it picks acts on that tab.
/// (Opening the tab first would draw the tabs anew and drop the menu.)
pub(crate) fn tab_menu(w: Ws, i: usize, at: Point<Points>) {
    let one = w.fp.tabs.with_untracked(|v| v.len() <= 1);
    let open = move || {
        if w.fp.active.get_untracked() != i || !w.focus_open.get_untracked() || !untracked(|| crate::bottom::is_open(w, FpTab::Focus)) {
            open_tab(w, i);
        }
    };
    let items = vec![
        MenuItem::new("Bookmark all lines").on_select(move || {
            // Hidden until now: its lines are not worked out yet.
            let hidden = !untracked(|| kept_up(w, w.shown.get()));
            open();
            // The lines of a tab just opened are worked out first.
            if hidden || w.fp.listed.with_untracked(|l| l.notice.is_none() && l.rows.is_empty()) {
                set_timeout(std::time::Duration::from_millis(300), move || bookmark_all(w));
            } else {
                bookmark_all(w);
            }
        }),
        MenuItem::new("Export lines…").on_select(move || {
            let hidden = !untracked(|| kept_up(w, w.shown.get()));
            open();
            if hidden {
                set_timeout(std::time::Duration::from_millis(300), move || {
                    let _ = export_lines(&Ctx::shown(w));
                });
                return;
            }
            let _ = export_lines(&Ctx::shown(w));
        }),
        MenuItem::separator(),
    ];
    // Split, Move to, Open in new window: the Focus group goes there, this tab open.
    let mut items = items;
    items.extend(crate::bottom::place_items(w, FpTab::Focus, move || {
        if w.fp.active.get_untracked() != i {
            open_tab(w, i);
        }
    }));
    items.extend([
        MenuItem::separator(),
        MenuItem::new("Duplicate tab").on_select(move || {
            open();
            duplicate_tab(w);
        }),
        MenuItem::new("Close tab").disabled(one).on_select(move || close_tab(w, i)),
    ]);
    let _ = popup_menu_at(items, at);
}

// ----- the lines' actions ------------------------------------------------------


/// Bookmark all lines: every line the tab shows, in one Bookmark with the tab's note.
pub fn bookmark_all(w: Ws) {
    let rows = shown_now(w).to_vec();
    let Some(space) = w.file.with_untracked(|f| f.as_ref().map(|f| f.key())) else { return };
    if rows.is_empty() {
        return w.say("This Focus Tab lists no line".into());
    }
    let note = crate::spaces::tab_note::note(w);
    let list = w.marks.list().get_untracked();
    crate::marks::actions::change_kept(w, "Bookmarked all lines", |k| {
        let id = k.next_id;
        k.next_id += 1;
        k.bookmarks.push(Bookmark { id, space, rows: rows.into(), note, list, gone: Default::default(), by: None });
        k.last = Some(id);
    });
}

/// The text of the lines the tab shows, one per line.
fn lines_text(w: Ws) -> String {
    let rows = shown_now(w);
    crate::marks::selection::lines_text(w, &rows)
}

pub fn copy_lines(w: Ws) {
    let _ = set_clipboard_text(lines_text(w));
    w.say("Copied the lines of this Focus Tab".into());
}

/// Export lines…: the lines the tab shows, saved to `path`; without it, to
/// a file the user picks (the dialog, once a file is picked, calls this
/// again with it). Read and written off the UI thread (`log_core::files::disk::write_off_ui`).
pub fn export_lines(cx: &Ctx) -> Result<Value, String> {
    let w = cx.window()?;
    let Some(path) = cx.text("path") else {
        let name = format!("{}-focus.log", crate::spaces::show::space_name(w));
        let cx = cx.clone();
        w.root.run(|| {
            spawn(async move {
                let dialog = file_dialog().file_name(name).title("Export the lines of this Focus Tab");
                if let Ok(Some(path)) = dialog.save_file().await {
                    let _ = export_lines(&cx.with_args(json!({ "path": path.to_string_lossy().into_owned() })));
                }
            })
        });
        return Ok(Value::Null);
    };
    let path = crate::files::paths::expand(path);
    let sp = w.file.get_untracked().ok_or(NO_LOG)?;
    let rows = shown_now(w);
    let out = json!({ "path": path.to_string_lossy().into_owned(), "lines": rows.len() });
    w.root.run(|| {
        spawn(async move {
            let to = path.clone();
            let r = log_core::files::disk::write_off_ui(move || std::fs::write(&to, crate::marks::lines_text_in(&sp, &rows) + "\n")).await;
            match r {
                Ok(()) => w.say_with(format!("Saved the lines to {}", path.display()), ToastAction::Reveal { folder: path }),
                Err(e) => {
                    log::warn!("export lines failed: Focus Tab ({}): {}", path.display(), log_core::fail::describe(&e));
                    w.say(format!("Could not save: {e}"));
                }
            }
        })
    });
    Ok(out)
}

/// What the Find bar says, always a number: with no Find the lines listed
/// ("1 204 lines", "1 line"); with a Find and the Find Filter off, the find
/// ↑↓ is on among all of them ("3 of 41", or "41 finds" before ↑↓, as
/// Search's count says it: `scan::position_text`); with the Find Filter
/// on, the lines it kept among those listed ("41 of 1 204 lines").
pub fn count_text(finding: bool, find_filter: bool, at: Option<usize>, hits: usize, shown: usize, listed: usize) -> String {
    let lines = |n: usize| if n == 1 { "1 line".to_string() } else { format!("{} lines", grouped(n)) };
    match (finding, find_filter) {
        (false, _) => lines(shown),
        (true, true) => format!("{} of {}", grouped(shown), lines(listed)),
        (true, false) => position_text(at, hits, "find", "finds"),
    }
}

/// Find's scan is under way: the Find was typed (or the lines changed) and
/// its hits are not in yet (tracked).
fn find_pending(fp: Fp) -> bool {
    fp.find_seq.get() != fp.hits.with(|h| h.seq)
}

/// Pure formatter behind [`count_now`]: shows `"Searching…"` / `"Searching… N%"`
/// whenever a Find scan is pending, even if `hits` still holds prior results.
#[allow(clippy::too_many_arguments)]
fn count_now_text(
    pending: bool,
    progress: Option<u8>,
    finding: bool,
    find_filter: bool,
    at: Option<usize>,
    hits: usize,
    shown: usize,
    listed: usize,
) -> String {
    if pending {
        return match progress {
            Some(pct) if pct > 0 && pct < 100 => format!("{} {pct}%", super::scan::SEARCHING),
            _ => super::scan::SEARCHING.to_string(),
        };
    }
    count_text(finding, find_filter, at, hits, shown, listed)
}

/// [`count_text`] of the open tab now (tracked). While Find's scan runs it
/// says so even when previous finds are still present.
pub(crate) fn count_now(w: Ws) -> String {
    let fp = w.fp;
    let (finding, hits) = fp.hits.with(|h| (h.compiled.is_some(), h.rows.clone()));
    let at = fp.find_at.get().or(w.selected.get()).and_then(|r| hits.binary_search(&r).ok());
    count_now_text(
        find_pending(fp),
        fp.find_progress.get(),
        finding,
        fp.find_filter.get(),
        at,
        hits.len(),
        fp.shown.with(|v| v.len()),
        fp.listed.with(|l| l.rows.len()),
    )
}

/// The tab lists no line: Search and Filter set nothing.
pub const NO_CONDITION: &str = "Search above or add a Filter to list lines here";
/// The tab lists no line: no line passes Search and Filter.
pub const NONE_PASSES: &str = "No line passes the Filter and Search";

/// What an empty tab says: the listed lines' notice, or that the Find
/// Filter kept none of them (`None` while it lists lines).
pub(crate) fn empty_text(w: Ws) -> Option<String> {
    let fp = w.fp;
    if let Some(n) = fp.listed.with(|l| l.notice.clone()) {
        return Some(n);
    }
    let listed = fp.listed.with(|l| l.rows.len());
    (listed > 0 && fp.shown.with(|v| v.is_empty())).then(|| format!("Find matches none of the {} lines", grouped(listed)))
}

/// Whether ⌘G and F3 go through Focus Find's hits: its field was used after Search's, holds a
/// Find, and shows.
pub fn steps_finds(w: Ws) -> bool {
    w.fp.find_last.get_untracked() && !w.fp.find.with_untracked(|t| t.trim().is_empty()) && crate::bottom::in_sight(w, FpTab::Focus)
}

/// ↑↓: the next (or previous) Find hit after the line selected, wrapping
/// around; the pane, the view and the Inspector go there.
pub fn find_step(w: Ws, forward: bool) {
    let fp = w.fp;
    let hits = fp.hits.get_untracked().rows;
    let from = fp.find_at.get_untracked().or(w.selected.get_untracked());
    let Some(i) = wrap_step(hits.len(), |r| hits.partition_point(|&h| h < r), from, forward) else { return };
    let row = hits[i];
    fp.find_at.set(Some(row));
    go(w, row);
}

/// The pane, the view and the Inspector go to row `n`.
fn go(w: Ws, n: usize) {
    let fp = w.fp;
    if let Some(at) = fp.shown.with_untracked(|v| v.binary_search(&n).ok()) {
        fp.list.scroll_to_index(at as u32, percentage(0.3), px(0.0), false);
    }
    fp.from_pane.set(true);
    crate::spaces::show::show_line(w, n);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shown_rows_wake_their_readers_only_when_the_list_is_another() {
        let rt = nsh_core::element::Runtime::default();
        let _in = rt.enter();
        let (_owner, (listed, hits, find_filter, rows_shown, reads)) = nsh_core::element::reactive::create_root(|| {
            let (listed, hits, find_filter) = (signal(Listed::default()), signal(Hits::default()), signal(false));
            let rows_shown = shown_rows(listed, hits, find_filter);
            let runs = std::cell::Cell::new(0);
            let reads = computed(move || {
                rows_shown.with(|_| ());
                runs.set(runs.get() + 1);
                runs.get()
            });
            (listed, hits, find_filter, rows_shown, reads)
        });
        let shown = || rows_shown.get_untracked().to_vec();
        assert_eq!(reads.get_untracked(), 1);
        let rows = Arc::new(vec![1, 4, 9]);
        listed.set(Listed { seq: 1, rows: rows.clone(), ..Listed::default() });
        assert_eq!((shown(), reads.get_untracked()), (vec![1, 4, 9], 2));
        // A batch that lists no other line, and hits while the Find Filter is off: no reader runs.
        listed.set(Listed { seq: 2, rows, ..Listed::default() });
        let compiled = Compiled::compile("x", false, log_core::palette::Tone::Light).ok().flatten().map(Arc::new);
        assert!(compiled.is_some());
        hits.set(Hits { seq: 1, compiled, rows: Arc::new(vec![4]) });
        assert_eq!(reads.get_untracked(), 2);
        // The Find Filter keeps the hits, and gives the listed lines back.
        find_filter.set(true);
        assert_eq!((shown(), reads.get_untracked()), (vec![4], 3));
        // No valid Find yet: the listed lines.
        hits.set(Hits { seq: 2, ..Hits::default() });
        assert_eq!((shown(), reads.get_untracked()), (vec![1, 4, 9], 4));
    }

    #[test]
    fn a_lone_tab_is_numbered_and_is_1_again() {
        let names = |v: &[FTab]| v.iter().map(|t| tab_name(t.number)).collect::<Vec<_>>();
        let mut v = vec![FTab::new(1)];
        assert_eq!(names(&v), ["Focus Tab 1"]);
        // A second tab: both numbered.
        v.push(FTab::new(next_number(&[1])));
        assert_eq!(names(&v), ["Focus Tab 1", "Focus Tab 2"]);
        // 1, 2, 3; 2 closed; a new one is 4 (no number is used again).
        v.push(FTab::new(3));
        v.remove(1);
        renumber_lone(&mut v);
        let n: Vec<u32> = v.iter().map(|t| t.number).collect();
        v.push(FTab::new(next_number(&n)));
        assert_eq!(names(&v), ["Focus Tab 1", "Focus Tab 3", "Focus Tab 4"]);
        // 1 and 3; 1 closed: the one left is 1 again.
        let mut v = vec![FTab::new(1), FTab::new(3)];
        v.remove(0);
        renumber_lone(&mut v);
        assert_eq!(names(&v), ["Focus Tab 1"]);
        v.push(FTab::new(next_number(&[v[0].number])));
        assert_eq!(names(&v), ["Focus Tab 1", "Focus Tab 2"]);
    }

    #[test]
    fn the_own_window_is_titled_by_search_and_find() {
        // Only Search (the Find Filter off: its Find is left out).
        assert_eq!(window_title("timeout && payment", "user=42", false, "Payment"), "timeout && payment");
        // The Find Filter on.
        assert_eq!(window_title("timeout", "user=42", true, "Payment"), "timeout · user=42");
        // No Search: the Log Space's name; the Find Filter on with no Find changes nothing.
        assert_eq!(window_title("", "", true, "Payment"), "Payment");
        assert_eq!(window_title("  ", "", false, "Payment"), "Payment");
        // No Search but a Find Filter: the name stands for the Search.
        assert_eq!(window_title("", "user=42", true, "Payment"), "Payment · user=42");
        // Search changed: the title follows.
        assert_eq!(window_title("refused", "", false, "Payment"), "refused");
    }

    #[test]
    fn the_find_bar_always_says_a_number() {
        // No Find: the lines listed.
        // The number is grouped as the user's locale writes it, so the test says it the same way.
        let n = crate::kit::grouped(1204);
        assert_eq!(count_text(false, false, None, 0, 1204, 1204), format!("{n} lines"));
        assert_eq!(count_text(false, true, None, 0, 1, 1), "1 line");
        assert_eq!(count_text(false, false, None, 0, 0, 0), "0 lines");
        // Find, the Find Filter off: the find ↑↓ is on among all of them.
        assert_eq!(count_text(true, false, Some(2), 41, 1204, 1204), "3 of 41");
        assert_eq!(count_text(true, false, None, 41, 1204, 1204), "41 finds");
        assert_eq!(count_text(true, false, None, 1, 1204, 1204), "1 find");
        // Find, the Find Filter on: the lines kept among those listed.
        assert_eq!(count_text(true, true, Some(2), 41, 41, 1204), format!("41 of {n} lines"));
        assert_eq!(count_text(true, true, None, 1, 1, 1), "1 of 1 line");
    }

    #[test]
    fn the_funnel_marks_a_tab_its_find_filter_narrows() {
        let mut t = FTab::new(1);
        assert!(!t.narrows());
        t.find_filter = true;
        assert!(!t.narrows(), "the Find Filter on with no Find narrows nothing");
        t.find = "  ".into();
        assert!(!t.narrows());
        t.find = "user=42".into();
        assert!(t.narrows());
        t.find_filter = false;
        assert!(!t.narrows());
    }
}

#[cfg(test)]
mod find_tests {
    use super::{FindStep, count_now_text, find_in, next_find_step as find_step};
    use crate::filter::compute::run_commits;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn wrong_text_keeps_the_pending_find() {
        // Lines unchanged: nothing starts or stops, so the valid Find typed
        // before still scans after its pause.
        assert_eq!(find_step::<&str>(Err(()), true, Some(&Some("timeout"))), FindStep::Keep);
        assert_eq!(find_step::<&str>(Err(()), true, None), FindStep::Keep);
        // New lines (another Log Space): the last valid Find scans them.
        assert_eq!(find_step(Err(()), false, Some(&Some("timeout"))), FindStep::Scan("timeout"));
        assert_eq!(find_step::<&str>(Err(()), false, Some(&None)), FindStep::Clear);
        assert_eq!(find_step::<&str>(Err(()), false, None), FindStep::Keep);
        assert_eq!(find_step(Ok(Some("x")), true, None), FindStep::Scan("x"));
        assert_eq!(find_step::<&str>(Ok(None), true, Some(&Some("x"))), FindStep::Clear);
    }

    #[test]
    fn a_stopped_or_superseded_find_never_writes_its_hits() {
        let run = AtomicBool::new(false);
        assert!(run_commits(&run, 4, 4));
        // A newer Find (or other lines) counted since.
        assert!(!run_commits(&run, 5, 4));
        // Stopped (another Log Space, a newer scan), even as the last counted.
        run.store(true, Ordering::Relaxed);
        assert!(!run_commits(&run, 4, 4));
    }

    #[test]
    fn finds_the_listed_rows_in_order_across_parts() {
        let rows: Vec<usize> = (0..50_000).map(|i| i * 3).collect();
        let go = AtomicBool::new(false);
        let hits = find_in(&rows, &go, |r| r % 7 == 0).unwrap();
        let want: Vec<usize> = rows.iter().copied().filter(|r| r % 7 == 0).collect();
        assert_eq!(hits, want);
    }

    #[test]
    fn a_stopped_find_gives_nothing() {
        let rows: Vec<usize> = (0..50_000).collect();
        let stop = AtomicBool::new(true);
        assert!(find_in(&rows, &stop, |_| true).is_none());
        assert!(find_in(&rows[..10], &stop, |_| true).is_none());
    }

    #[test]
    fn find_searching_label_overrides_prior_hits() {
        assert_eq!(count_now_text(true, Some(0), true, false, None, 12, 50, 50), "Searching…");
        assert_eq!(count_now_text(true, Some(63), true, false, None, 12, 50, 50), "Searching… 63%");
        assert_eq!(count_now_text(false, None, true, false, None, 12, 50, 50), "12 finds");
    }
}

#[cfg(test)]
mod list_tests {
    use super::*;
    use log_core::marker::TextMarker;
    use log_core::rows::RowRef;
    use std::sync::atomic::AtomicUsize;

    /// Rows that only say which of them continue the line above, and count how often they are asked.
    struct Fake<'a> {
        cont: &'a [bool],
        asked: AtomicUsize,
    }

    impl<'a> Fake<'a> {
        fn new(cont: &'a [bool]) -> Self {
            Fake { cont, asked: AtomicUsize::new(0) }
        }
    }

    impl Rows for Fake<'_> {
        fn len(&self) -> usize {
            self.cont.len()
        }
        fn get(&self, _: usize) -> Option<RowRef<'_>> {
            None
        }
        fn file_id(&self, _: usize) -> Option<&str> {
            None
        }
        fn source(&self, _: usize) -> Option<&str> {
            None
        }
        fn markers(&self, _: usize) -> &[TextMarker] {
            &[]
        }
        fn continues(&self, row: usize) -> bool {
            self.asked.fetch_add(1, Ordering::Relaxed);
            self.cont.get(row).copied().unwrap_or(false)
        }
    }

    /// Stack traces of 3 to 4 lines, one every 10 rows.
    fn traces(n: usize) -> Vec<bool> {
        (0..n).map(|i| matches!(i % 10, 3..=6)).collect()
    }

    /// Rows below `n` that pass: some with a trace after them, some inside one.
    fn passing(n: usize) -> Arc<RowSet> {
        Arc::new((0..n).filter(|i| i % 10 == 2 || i % 17 == 5).collect::<Vec<_>>().into())
    }

    fn full(cont: &[bool], base: &RowSet) -> (Vec<usize>, Vec<usize>) {
        let (rows, cont, _) = with_traces(&Fake::new(cont), &base.to_vec(), &AtomicBool::new(false)).unwrap();
        (rows, cont)
    }

    #[test]
    fn batches_list_what_one_run_over_all_rows_lists() {
        let all = traces(400);
        let go = AtomicBool::new(false);
        let mut prev: Option<Traced> = None;
        // 24 and 25 cut the trace of row 22; (rows, rows Search has seen): Search lands later.
        for (n, seen) in [(5, 5), (24, 24), (25, 25), (60, 25), (60, 60), (63, 63), (64, 64), (200, 150), (400, 400), (400, 400)] {
            let base = passing(seen);
            let step = list_step(&Fake::new(&all[..n]), base.clone(), prev.as_ref(), usize::MAX, &go).unwrap();
            let (rows, cont) = full(&all[..n], &base);
            assert_eq!(*step.traced.rows, rows, "{n} rows, {seen} seen");
            assert_eq!(*step.traced.cont, cont, "{n} rows, {seen} seen");
            if let Some(p) = &prev {
                assert!(step.grew, "{n} rows: the lines before begin these");
                assert_eq!(step.same, *p.rows == rows);
            }
            prev = Some(step.traced);
        }
    }

    #[test]
    fn a_batch_is_worked_alone() {
        let all = vec![false; 100_200];
        let go = AtomicBool::new(false);
        let every = |n: usize| Arc::new(RowSet::from((0..n).collect::<Vec<_>>()));
        let first = list_step(&Fake::new(&all[..100_000]), every(100_000), None, usize::MAX, &go).unwrap();
        for n in [100_100, 100_200] {
            let rows = Fake::new(&all[..n]);
            let prev = if n == 100_100 { first.traced.clone() } else { list_step(&Fake::new(&all[..100_100]), every(100_100), Some(&first.traced), usize::MAX, &go).unwrap().traced };
            let step = list_step(&rows, every(n), Some(&prev), usize::MAX, &go).unwrap();
            assert_eq!(step.traced.rows.len(), n);
            // The batch and the head before it, each asked about itself and the line after.
            let asked = rows.asked.load(Ordering::Relaxed);
            assert!(asked <= 2 * 101, "{asked} rows worked for a batch of 100");
        }
    }

    #[test]
    fn a_line_gone_or_found_among_the_old_ones_is_worked_from_all() {
        let all = traces(100);
        let go = AtomicBool::new(false);
        let first = list_step(&Fake::new(&all), passing(100), None, usize::MAX, &go).unwrap().traced;
        for base in [vec![2, 22, 32], vec![0, 2, 5, 12, 22]] {
            let base = Arc::new(RowSet::from(base));
            let step = list_step(&Fake::new(&all), base.clone(), Some(&first), usize::MAX, &go).unwrap();
            assert_eq!((step.traced.rows.to_vec(), step.traced.cont.to_vec()), full(&all, &base));
            assert!(!step.same && !step.grew);
        }
    }

    #[test]
    fn a_stopped_run_gives_nothing() {
        let all = traces(100);
        assert!(list_step(&Fake::new(&all), passing(100), None, usize::MAX, &AtomicBool::new(true)).is_none());
    }

    #[test]
    fn hits_of_batches_are_the_hits_of_one_run() {
        let rows: Vec<usize> = (0..5_000).map(|i| i * 2).collect();
        let go = AtomicBool::new(false);
        let hit = |r: usize| r % 7 == 0;
        let (mut hits, mut upto) = (Arc::new(Vec::new()), 0);
        for n in [1, 2, 3, 1_000, 1_000, 4_999, 5_000] {
            let new = find_in(&rows[upto..n], &go, hit).unwrap();
            let had = hits.len();
            let (all, changed) = add_hits(hits, new);
            assert_eq!(changed, all.len() > had);
            hits = all;
            upto = n;
        }
        assert_eq!(*hits, find_in(&rows, &go, hit).unwrap());
    }

    /// A small generator of numbers, the same on every run.
    fn rng(mut state: u64) -> impl FnMut(usize) -> usize {
        move |n| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state % n.max(1) as u64) as usize
        }
    }

    /// A line: whether it continues the one above, and whether it passes and holds a find.
    #[derive(Clone, Copy)]
    struct Line {
        cont: bool,
        pass: bool,
        hit: bool,
    }

    #[test]
    fn late_batches_give_the_lines_and_finds_of_one_run() {
        let go = AtomicBool::new(false);
        for seed in 1..30u64 {
            let mut next = rng(seed.wrapping_mul(0x2545_f491_4f6c_dd1d));
            let mut lines: Vec<Line> = Vec::new();
            let mut prev: Option<Traced> = None;
            // Find, as `find_hits` keeps it: the hits among the first `upto` listed rows.
            let (mut hits, mut upto) = (Arc::new(Vec::new()), 0usize);
            for batch in 0..40 {
                // Late lines go in up to 8 rows above the end: rows `..n` stay.
                let n = lines.len() - next(9).min(lines.len());
                let tail = lines.split_off(n);
                let mut tail = tail.into_iter();
                for _ in 0..next(6) + tail.len() {
                    let new = next(3) == 0;
                    let line = (!new).then(|| tail.next()).flatten().unwrap_or(Line { cont: next(3) == 0, pass: next(3) == 0, hit: next(2) == 0 });
                    lines.push(line);
                }
                lines.extend(tail);
                let cont: Vec<bool> = lines.iter().map(|l| l.cont).collect();
                let base: Arc<RowSet> = Arc::new(lines.iter().enumerate().filter(|l| l.1.pass).map(|l| l.0).collect::<Vec<_>>().into());
                let step = list_step(&Fake::new(&cont), base.clone(), prev.as_ref(), n, &go).unwrap();
                let (rows, conts) = full(&cont, &base);
                assert_eq!(*step.traced.rows, rows, "seed {seed} batch {batch}");
                assert_eq!(*step.traced.cont, conts, "seed {seed} batch {batch}");

                let old = prev.as_ref().map(|p| p.rows.clone()).unwrap_or_default();
                match since_merge(&old, &rows, n) {
                    Since::Grew => {}
                    Since::Cut(n) => {
                        upto = upto.min(rows.partition_point(|&r| r < n));
                        hits = cut_hits(&hits, n);
                    }
                    _ => (hits, upto) = (Arc::default(), 0),
                }
                let hit = |r: usize| lines[r].hit;
                hits = add_hits(hits, find_in(&rows[upto..], &go, hit).unwrap()).0;
                upto = rows.len();
                assert_eq!(*hits, find_in(&rows, &go, hit).unwrap(), "seed {seed} batch {batch}");
                prev = Some(step.traced);
            }
        }
    }

    #[test]
    fn a_late_batch_costs_the_rows_from_where_it_merged() {
        let go = AtomicBool::new(false);
        let every = |n: usize| Arc::new(RowSet::from((0..n).collect::<Vec<_>>()));
        for held in [10_000usize, 100_000] {
            let all = traces(held + 100);
            let first = list_step(&Fake::new(&all[..held]), every(held), None, usize::MAX, &go).unwrap();
            // 200 rows above the end moved, 100 came.
            let rows = Fake::new(&all);
            let step = list_step(&rows, every(held + 100), Some(&first.traced), held - 200, &go).unwrap();
            assert_eq!(*step.traced.rows, full(&all, &every(held + 100)).0);
            let asked = rows.asked.load(Ordering::Relaxed);
            assert!(asked <= 2 * 320, "{asked} rows worked of {held} held");
        }
    }
}
