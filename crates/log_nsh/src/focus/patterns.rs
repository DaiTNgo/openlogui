//! The Patterns group of the Bottom View (change `line-patterns`, ADR-0042):
//! the kinds of message of a Log Space, how often each comes, since when and
//! until when, and in what rhythm.
//!
//! The patterns are mined by `log_core::pattern` in a background Scan that
//! starts the first time the group is in sight; this file holds the Log
//! Space's table and scan, recounts over the rows counted (the Main View's,
//! or the Focus's) after a pause, and draws the list. No line's text is kept.
//!
//! Counted rows: every Parent Line of the view (the Scope is not built yet,
//! so the Main View keeps every line), or with the Focus switch the lines the
//! Filter and Search pass.

use crate::spaces::{SharedSpace};
pub(crate) mod cmds;

use nsh_icon_lucide::Lucide;
use crate::kit::*;
use nsh_base::{collapsible, theme};
use crate::ws::*;
use log_core::filter::FilterPass;
use log_core::pattern::counts::{SPARK, Walk};
use log_core::pattern::drain::PatternId;
use log_core::pattern::list::{self, Item, Narrow, Sort};
use log_core::pattern::recount::{self, Refresher};
use log_core::pattern::scan::{LineSource, PatternLine, PatternScan, Progress};
use log_core::pattern::template::Template;
use log_core::pattern::table::{PatternRows, PatternTable};
use log_core::pattern::values::{ValueTally, Values};
use log_core::pattern::{MAX_PATTERNS, WILD};
use log_core::row_set::RowSet;
use nsh_core::element::desktop::{MenuItem, popup_menu_at};
use nsh_core::element::input;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use log_core::pattern::RwLock;
use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How often the group looks at how far the Scan is.
const POLL: Duration = Duration::from_millis(250);

/// What the header says when the Focus has nothing to count.
pub const NO_FOCUS: &str = "The Focus lists nothing: add a Filter condition or a Search.";

/// What the list counts over.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Over {
    /// Every Parent Line of the view (the Scope).
    Main,
    /// The lines the Filter and Search pass.
    Focus,
}

/// An `Rc` compared by what it points at, so a signal of one is cheap to compare.
struct ByPtr<T>(Rc<T>);

impl<T> Clone for ByPtr<T> {
    fn clone(&self) -> Self {
        ByPtr(self.0.clone())
    }
}

impl<T> PartialEq for ByPtr<T> {
    fn eq(&self, o: &Self) -> bool {
        Rc::ptr_eq(&self.0, &o.0)
    }
}

impl<T> std::ops::Deref for ByPtr<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

/// A file with no lines read (not found, or not read yet).
struct NoLines;

impl LineSource for NoLines {
    fn lines(&self) -> usize {
        0
    }

    fn read(&self, _: Range<usize>) -> Result<Vec<Option<PatternLine>>, String> {
        Ok(Vec::new())
    }
}

/// The files of a Log Space, as the Scan reads them: in the Log Space's file order.
fn sources_of(space: &crate::spaces::timeline::Space) -> Vec<Arc<dyn LineSource>> {
    (0..space.files.len())
        .map(|i| match space.file_parsed(i).and_then(|p| p.indexed.clone()) {
            Some(f) => f as Arc<dyn LineSource>,
            None => Arc::new(NoLines) as Arc<dyn LineSource>,
        })
        .collect()
}

/// One file as the table has read it: its Live key (uid and the place of its
/// first line held; `None` in a Static Log Space) and how many lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Seen {
    key: Option<(u64, i64)>,
    lines: usize,
}

/// How a later build of the same Log Space goes on from what the table has:
/// per file, the lines that left the head (the Live Window trimmed) and the
/// lines of the file the table already counts after that. `None` when the
/// files are not the same ones (another count, another file, one rewritten
/// or shorter than what is held): then the table is made again.
fn reconcile(had: &[Seen], now: &[Seen]) -> Option<Vec<(usize, usize)>> {
    if had.len() != now.len() {
        return None;
    }
    had.iter()
        .zip(now)
        .map(|(h, n)| {
            let dropped = match (h.key, n.key) {
                (None, None) => 0,
                (Some((a, from)), Some((b, to))) if a == b && to >= from => (to - from) as usize,
                _ => return None,
            };
            let kept = h.lines.checked_sub(dropped)?;
            (n.lines >= kept).then_some((dropped, kept))
        })
        .collect()
}

/// The patterns of one Log Space (one build of it: another Log Space, or
/// another lineage of a Live one, makes a new model).
struct Model {
    key: u64,
    /// The Scope the lines were kept by (`ScopeTest::key`): another Scope keeps other lines, so the table is made again.
    scope: String,
    lineage: Cell<u64>,
    table: Arc<RwLock<PatternTable>>,
    scan: RefCell<Option<PatternScan>>,
    /// What the table holds of each file: where the next Scan of a Live file goes on from.
    seen: RefCell<Vec<Seen>>,
    /// Lines came while a Scan ran: one more Scan when it ends.
    dirty: Cell<bool>,
    /// The time (seconds) of the newest line when the model started reading:
    /// "Since this tab was opened" in a Live Log Space.
    opened_at: Option<f64>,
}

impl Model {
    fn progress(&self) -> Progress {
        self.scan.borrow().as_ref().map(PatternScan::progress).unwrap_or_default()
    }

    fn scanning(&self) -> bool {
        self.scan.borrow().as_ref().is_some_and(|s| {
            let p = s.progress();
            !p.done && p.error.is_none()
        })
    }
}

/// What the list shows: the rows of a recount, with what stepping through a
/// pattern's lines needs.
struct Snapshot {
    items: Vec<Item>,
    /// Lines counted: the shares are over it.
    total: usize,
    patterns: usize,
    capped: bool,
    rows: PatternRows,
    counted: RowSet,
    notice: Option<&'static str>,
}

/// The rows that are counted, worked out on a worker.
enum Counting {
    Main,
    Focus(Option<Arc<RowSet>>),
}

fn compute(space: &crate::spaces::timeline::Space, table: &RwLock<PatternTable>, counting: Counting) -> Snapshot {
    let n = space.len();
    let t = table.read();
    let rows = t.rowsets((0..n).filter_map(|r| space.at(r)));
    // Parent Lines only: a Continuation Line takes its Parent Line's pattern and is not counted.
    let parents: RowSet = (0..n).filter(|&r| !space.row_time(r).is_some_and(|(_, cont)| cont)).collect();
    let (counted, notice) = match counting {
        Counting::Main => (parents, None),
        Counting::Focus(Some(f)) => (parents.intersect(&f), None),
        Counting::Focus(None) => (RowSet::new(), Some(NO_FOCUS)),
    };
    let time_of = |r: usize| space.row_time(r).and_then(|(own, _)| own).map(|us| us as f64 / 1e6);
    let rc = recount::recount(&t, &rows, &counted, &time_of);
    let items = list::items(&t, &rc, &time_of);
    Snapshot { items, total: counted.len(), patterns: t.len(), capped: t.is_full(), rows, counted, notice }
}

/// The Focus's rows: Search ∩ Filter, as the Focus Tab lists them (no Find Filter).
fn focus_rows(w: Ws, sp: &SharedSpace) -> Option<Arc<RowSet>> {
    let key = sp.key();
    let m = w.search.found().get_untracked();
    let searching = m.compiled.is_some();
    let s_rows = if m.space == key { m.rows.clone() } else { Arc::new(RowSet::new()) };
    let f_rows = match w.filter.passing().get_untracked() {
        Some(p) if p.space == key => match p.rows {
            FilterPass::Rows(r) => Some(r),
            FilterPass::All { .. } => None,
        },
        _ => None,
    };
    match (f_rows, searching) {
        (Some(f), true) => Some(Arc::new(s_rows.intersect(&f))),
        (Some(f), false) => Some(f),
        (None, true) => Some(s_rows),
        (None, false) => None,
    }
}

/// The time (seconds) of the nearest row with a time of its own at or before
/// (`back`) or after `row`: a Continuation Line has none.
fn own_time(space: &crate::spaces::timeline::Space, mut row: usize, back: bool) -> Option<f64> {
    for _ in 0..2000 {
        match space.row_time(row)? {
            (Some(us), _) => return Some(us as f64 / 1e6),
            (None, _) => {}
        }
        row = if back { row.checked_sub(1)? } else { row + 1 };
    }
    None
}

/// What the New since field reads as: a time in any form the Filter's Time
/// fields read (`10:05`, `-15m` back from the newest line, a date), on the
/// log's own clock. `None` when it cannot be read.
fn read_since(typed: &str, space: &crate::spaces::timeline::Space) -> Option<f64> {
    let n = space.len();
    if n == 0 {
        return None;
    }
    let newest = own_time(space, n - 1, true);
    let anchor = own_time(space, 0, false).map_or(0.0, |t| (t / 86400.0).floor() * 86400.0);
    let resolved = crate::filter::compute::resolve(typed, newest);
    log_core::filter::parse_time_bound(&resolved, anchor).ok().flatten()
}

/// A time (seconds) as the field takes it back.
fn full_time(secs: f64) -> String {
    chrono::DateTime::from_timestamp_millis((secs * 1000.0).round() as i64).map(|t| t.format("%Y-%m-%d %H:%M:%S%.3f").to_string()).unwrap_or_default()
}

/// The time of day a time (seconds) is, as the list writes it.
fn clock(secs: Option<f64>) -> String {
    secs.and_then(|s| chrono::DateTime::from_timestamp(s.floor() as i64, 0)).map_or_else(|| "—".to_string(), |t| t.format("%H:%M:%S").to_string())
}

/// "12%", "0.4%" or "<0.1%": the share of the counted lines.
fn share(count: usize, total: usize) -> String {
    if total == 0 || count == 0 {
        return String::new();
    }
    let p = count as f64 * 100.0 / total as f64;
    if p < 0.1 {
        "<0.1%".to_string()
    } else if p < 1.0 {
        format!("{p:.1}%")
    } else {
        format!("{}%", p.round() as i64)
    }
}

fn level_color(level: Option<log_core::model::LogLevel>) -> AdaptiveColor {
    use log_core::model::LogLevel::*;
    match level {
        Some(Error | Fatal) => theme().destructive,
        Some(Warn) => theme().warn(),
        _ => theme().muted_foreground,
    }
}

fn level_text(level: Option<log_core::model::LogLevel>) -> &'static str {
    use log_core::model::LogLevel::*;
    match level {
        Some(Fatal) => "FATAL",
        Some(Error) => "ERROR",
        Some(Warn) => "WARN",
        Some(Info) => "INFO",
        Some(Debug) => "DEBUG",
        Some(Verbose) => "VERBOSE",
        Some(Unknown) | None => "",
    }
}

// ----- state ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Tab {
    /// The Filter of the View the window shows (`view::actions::shown_view`, passed in by the shell: the View sits above this feature).
    shown: fn(Ws) -> crate::filter::compute::ViewFilter,
    model: Signal<Option<ByPtr<Model>>>,
    /// How far the Scan is, and a counter that moves when the table changed.
    progress: Signal<Progress>,
    rev: Signal<u64>,
    snap: Signal<Option<ByPtr<Snapshot>>>,
    over: Signal<Over>,
    sort: Signal<Sort>,
    find: Signal<String>,
    /// The New since field as typed, what it reads as, and Only new.
    since: Signal<String>,
    since_at: Memo<Option<f64>>,
    only_new: Signal<bool>,
    /// The pointer is over the list, and the order the list holds meanwhile
    /// (a Live list does not move under the pointer).
    pointer: Signal<bool>,
    held: Signal<Option<Vec<PatternId>>>,
    /// The pattern chosen, and the row of the list the keys move.
    chosen: Signal<Option<PatternId>>,
    /// The values of a pattern's wildcards, read on request.
    values: Signal<Option<ValuesView>>,
    /// The list has the keyboard.
    focused: Signal<bool>,
    list_ref: ElementRef,
}

#[derive(Clone, PartialEq)]
struct ValuesView {
    id: PatternId,
    text: String,
    /// The pattern's template: Focus on this value fixes one of its wildcards.
    template: Template,
    /// `None` while they are being read.
    values: Option<Rc<Values>>,
    /// The wildcard asked for by pressing its `∅` chip (its title is marked); `None`: from the row's menu.
    slot: Option<usize>,
}

/// The Patterns group's body.
pub fn body(w: Ws, shown: fn(Ws) -> crate::filter::compute::ViewFilter) -> View {
    let since = signal(String::new());
    // What the field reads as; nothing when empty or unreadable (the field is red then). Not kept over a restart.
    let rev = signal(0u64);
    let since_at = computed(move || {
        let typed = since.get();
        let _ = rev.get();
        if typed.trim().is_empty() {
            return None;
        }
        w.file.with(|f| f.as_ref().and_then(|f| read_since(&typed, &f.space)))
    });
    let tab = Tab {
        shown,
        since,
        since_at,
        only_new: signal(false),
        pointer: signal(false),
        held: signal(None),
        model: signal(None),
        progress: signal(Progress::default()),
        rev,
        snap: signal(None),
        over: signal(Over::Main),
        sort: signal(Sort::Count),
        find: signal(String::new()),
        chosen: signal(None),
        values: signal(None),
        focused: signal(false),
        list_ref: element_ref(),
    };
    let space_key = computed(move || w.file.with(|f| f.as_ref().map(|f| (f.key(), f.space.lineage(), f.space.len()))));
    // Main View | Focus is kept per Log Space for the run: the group is drawn again each time its tab opens,
    // and another Log Space has its own switch (task 4.3).
    let file_key = computed(move || w.file.with(|f| f.as_ref().map(|f| f.key())));
    effect(move || {
        let key = file_key.get();
        untracked(|| {
            let kept = key.and_then(|k| OVER.with(|o| o.borrow().get(&k).copied())).unwrap_or(Over::Main);
            if tab.over.get() != kept {
                tab.over.set(kept);
            }
        });
    });
    // Started the first time the group is in sight; kept up to date after.
    effect(move || {
        let _ = space_key.get();
        // A paused Live Log Space does not change, and nor does the list.
        let paused = crate::live::is_paused(w);
        let seen = crate::bottom::in_sight(w, crate::bottom::FpTab::Patterns);
        untracked(|| {
            if !paused && (seen || tab.model.get().is_some()) {
                ensure(w, tab);
            }
        });
    });
    let pump = Rc::new(Pump { refresher: RefCell::new(Refresher::default()) });
    // Recount after a pause when what is counted changes.
    effect({
        let pump = pump.clone();
        move || {
            let _ = (tab.rev.get(), tab.over.get(), space_key.get(), w.search.found().get(), w.filter.passing().get());
            let seen = crate::bottom::in_sight(w, crate::bottom::FpTab::Patterns);
            if seen && !crate::live::is_paused(w) && untracked(|| tab.model.get().is_some()) {
                kick(pump.clone(), move || recount_now(w, tab));
            }
        }
    });
    // The list as the sort and the narrowing say, and as it is shown: the pointer over it holds its order.
    let fresh = computed(move || {
        let Some(s) = tab.snap.get() else { return Rc::new(Vec::new()) };
        let narrow = Narrow { find: tab.find.get(), since: tab.since_at.get(), only_new: tab.only_new.get() };
        Rc::new(list::arrange(&s.items, tab.sort.get(), &narrow))
    });
    let shown = computed(move || {
        let order = fresh.get();
        let Some(held) = tab.held.get() else { return order };
        tab.snap.with(|s| match s {
            Some(s) => Rc::new(list::hold(&s.items, &order, &held)),
            None => order,
        })
    });
    // "Re-sort" shows while the held order is not the sorted one.
    let stale = computed(move || {
        let Some(held) = tab.held.get() else { return false };
        let shown_ids = tab.snap.with(|s| s.as_ref().map(|s| list::ids_of(&s.items, &fresh.get())).unwrap_or_default());
        shown_ids != held
    });
    // A sort, Find or New since the user changed applies at once, even under the pointer.
    effect(move || {
        let _ = (tab.sort.get(), tab.find.get(), tab.only_new.get(), tab.since_at.get());
        untracked(|| {
            if tab.pointer.get() {
                resort(tab, fresh);
            }
        });
    });
    let keys = when(move || tab.focused.get(), move || {
        let o = KeyOptions { for_focus: true, ..KeyOptions::default() };
        on_key_with("down", o, move |_| move_choice(tab, shown, 1));
        on_key_with("up", o, move |_| move_choice(tab, shown, -1));
        on_key_with("j", o, move |_| move_choice(tab, shown, 1));
        on_key_with("k", o, move |_| move_choice(tab, shown, -1));
        on_key_with("n", o, move |_| step(w, tab, true));
        on_key_with("shift+n", o, move |_| step(w, tab, false));
        on_key_with("enter", o, move |_| step(w, tab, true));
        on_key_with("shift+enter", o, move |_| step(w, tab, false));
        view()
    });
    view()
        .flex_1()
        .min_h(px(0.0))
        .flex_col()
        .bg(theme().background)
        .test_id("patterns")
        .child(keys)
        .child(head(w, tab))
        .child(table_view(w, tab, shown, fresh, stale))
        .child(hidden_section(w))
        .child(values_panel(w, tab))
}

// ----- the model and its Scan ------------------------------------------------------------

/// Makes the model right for the Log Space shown: a new one for another
/// Log Space or lineage, a Scan of the new lines of a Live file.
fn ensure(w: Ws, tab: Tab) {
    let Some(sp) = w.file.get_untracked() else {
        tab.model.set(None);
        tab.snap.set(None);
        return;
    };
    let lineage = sp.space.lineage();
    let sources = sources_of(&sp.space);
    let now: Vec<Seen> = sources.iter().enumerate().map(|(i, s)| Seen { key: sp.space.files.get(i).and_then(|f| f.row_key()), lines: s.lines() }).collect();
    // The group is drawn again each time its tab opens: the Scan's work is kept, not redone.
    let have = tab.model.get_untracked().or_else(|| KEPT.with(|k| k.borrow().clone()));
    let scope = crate::live::scope::scope_of(w, sp.id).compile().key().to_string();
    // The same Log Space: appended lines (the same lineage) or a later build of it (a Live trim, another Row Order).
    let go_on = have.filter(|m| m.key == sp.key() && m.scope == scope).and_then(|m| {
        let plan = reconcile(&m.seen.borrow(), &now)?;
        Some((m, plan))
    });
    match go_on {
        Some((m, plan)) => {
            if tab.model.get_untracked().is_none() {
                tab.model.set(Some(m.clone()));
                tab.progress.set(m.progress());
                tab.rev.update(|r| *r += 1);
            }
            if m.lineage.get() == lineage && *m.seen.borrow() == now {
                return;
            }
            if m.scanning() {
                m.dirty.set(true);
                return;
            }
            go_on_scan(&m, lineage, sources, now, &plan);
            tab.rev.update(|r| *r += 1);
        }
        None => {
            let m = new_model(&sp, scope, sources, now);
            tab.chosen.set(None);
            tab.values.set(None);
            let m = ByPtr(Rc::new(m));
            KEPT.with(|k| *k.borrow_mut() = Some(m.clone()));
            tab.model.set(Some(m));
        }
    }
    poll(w, tab);
}

/// A model of Log Space `sp` with its Scan started.
fn new_model(sp: &SharedSpace, scope: String, sources: Vec<Arc<dyn LineSource>>, now: Vec<Seen>) -> Model {
    let table = Arc::new(RwLock::new(PatternTable::new()));
    let scan = PatternScan::start(table.clone(), sources);
    Model { key: sp.key(), scope, lineage: Cell::new(sp.space.lineage()), table, scan: RefCell::new(Some(scan)), seen: RefCell::new(now), dirty: Cell::new(false), opened_at: own_time(&sp.space, sp.space.len().saturating_sub(1), true) }
}

/// Lines that left the head leave their patterns; the new ones are read from where the table stops.
fn go_on_scan(m: &Model, lineage: u64, sources: Vec<Arc<dyn LineSource>>, now: Vec<Seen>, plan: &[(usize, usize)]) {
    {
        let mut t = m.table.write();
        for (file, &(dropped, _)) in plan.iter().enumerate() {
            if dropped > 0 {
                t.drop_head(file, dropped);
            }
        }
    }
    m.lineage.set(lineage);
    m.seen.replace(now);
    let from: Vec<usize> = plan.iter().map(|&(_, kept)| kept).collect();
    *m.scan.borrow_mut() = Some(PatternScan::start_from(m.table.clone(), sources, from));
}

thread_local! {
    /// The model of the Log Space last shown, kept while the group is not drawn.
    static KEPT: RefCell<Option<ByPtr<Model>>> = const { RefCell::new(None) };
    /// Only the latest poll goes on.
    static EPOCH: Cell<u64> = const { Cell::new(0) };
    /// Main View | Focus of each Log Space (its key), kept for the run.
    static OVER: RefCell<std::collections::HashMap<u64, Over>> = RefCell::new(std::collections::HashMap::new());
}

/// Sets what the list counts over, and keeps it for the Log Space shown.
fn set_over(w: Ws, tab: Tab, over: Over) {
    if let Some(key) = w.file.with_untracked(|f| f.as_ref().map(|f| f.key())) {
        OVER.with(|o| o.borrow_mut().insert(key, over));
    }
    tab.over.set(over);
}

/// Looks at the Scan until it ends: the list is drawn again as it grows.
fn poll(w: Ws, tab: Tab) {
    let epoch = EPOCH.with(|e| {
        e.set(e.get() + 1);
        e.get()
    });
    fn tick(w: Ws, tab: Tab, epoch: u64) {
        if EPOCH.with(|e| e.get()) != epoch {
            return;
        }
        let Some(m) = tab.model.get_untracked() else { return };
        let p = m.progress();
        if tab.progress.get_untracked() != p {
            tab.progress.set(p);
            tab.rev.update(|r| *r += 1);
        }
        if m.scanning() {
            set_timeout(POLL, move || tick(w, tab, epoch));
        } else if m.dirty.replace(false) {
            ensure(w, tab);
        }
    }
    tick(w, tab, epoch);
}

/// A recount waits for a pause and runs at most four times a second.
struct Pump {
    refresher: RefCell<Refresher>,
}

/// Something the counts depend on changed. Each call sets its own timer: one
/// made while an effect runs goes with that run when the effect runs again,
/// so no call may count on an earlier one's.
fn kick(pump: Rc<Pump>, run: impl Fn() + 'static) {
    let now = Instant::now();
    pump.refresher.borrow_mut().changed(now);
    let wait = pump.refresher.borrow().next_check(now).map_or(recount::PAUSE, |at| at.saturating_duration_since(now));
    pump_later(pump, Rc::new(run), wait);
}

fn pump_later(pump: Rc<Pump>, run: Rc<dyn Fn()>, after: Duration) {
    set_timeout(after, move || {
        let now = Instant::now();
        if pump.refresher.borrow_mut().due(now) {
            run();
            return;
        }
        let next = pump.refresher.borrow().next_check(now);
        if let Some(at) = next {
            pump_later(pump.clone(), run.clone(), at.saturating_duration_since(now));
        }
    });
}

thread_local! {
    /// The latest recount asked for: an older one that ends later is dropped.
    static RECOUNT: Cell<u64> = const { Cell::new(0) };
}

fn recount_now(w: Ws, tab: Tab) {
    let (Some(sp), Some(m)) = (w.file.get_untracked(), tab.model.get_untracked()) else { return };
    let counting = match tab.over.get_untracked() {
        Over::Main => Counting::Main,
        Over::Focus => Counting::Focus(focus_rows(w, &sp)),
    };
    let seq = RECOUNT.with(|r| {
        r.set(r.get() + 1);
        r.get()
    });
    let (space, table) = (sp.space.clone(), m.table.clone());
    spawn(async move {
        let Ok(snap) = blocking(move || compute(&space, &table, counting)).await else { return };
        if RECOUNT.with(|r| r.get()) == seq {
            tab.snap.set(Some(ByPtr(Rc::new(snap))));
        }
    });
}

// ----- choosing and stepping ---------------------------------------------------------------

fn item_of(tab: Tab, id: PatternId) -> Option<Item> {
    tab.snap.with_untracked(|s| s.as_ref().and_then(|s| s.items.iter().find(|i| i.id == id).cloned()))
}

/// ↑ ↓ j k: the next row of the list is chosen, and the Main View goes to its first line.
fn move_choice(tab: Tab, shown: Memo<Rc<Vec<usize>>>, by: isize) {
    let Some(s) = tab.snap.get_untracked() else { return };
    let order = shown.get_untracked();
    if order.is_empty() {
        return;
    }
    let at = tab.chosen.get_untracked().and_then(|id| order.iter().position(|&i| s.items[i].id == id));
    let to = match at {
        Some(a) => (a as isize + by).clamp(0, order.len() as isize - 1) as usize,
        None => 0,
    };
    tab.chosen.set(Some(s.items[order[to]].id));
}

/// Choosing a row goes to the pattern's first counted line; nothing is narrowed.
fn choose(w: Ws, tab: Tab, id: PatternId) {
    tab.chosen.set(Some(id));
    if let Some(row) = item_of(tab, id).and_then(|i| i.counted.first) {
        crate::spaces::show::show_line(w, row);
    }
    tab.list_ref.focus();
}

fn walk_of(tab: Tab, id: PatternId) -> Option<Walk> {
    tab.snap.with_untracked(|s| s.as_ref().map(|s| Walk::new(s.rows.rows(id), &s.counted)))
}

/// N, ⏎ (⇧: back): the next line of the chosen pattern after the current one.
fn step(w: Ws, tab: Tab, forward: bool) {
    let Some(id) = tab.chosen.get_untracked() else { return };
    let Some(walk) = walk_of(tab, id) else { return };
    let to = match w.selected.get_untracked() {
        Some(cur) if forward => walk.next_after(cur),
        Some(cur) => walk.prev_before(cur),
        None if forward => walk.first(),
        None => walk.last(),
    };
    let Some(s) = to else { return };
    if s.wrapped {
        w.say(if forward { "Back at the first line of this pattern".to_string() } else { "Back at the last line of this pattern".to_string() });
    }
    crate::spaces::show::show_line(w, s.row);
}

fn go_to_end(w: Ws, tab: Tab, id: PatternId, last: bool) {
    let Some(walk) = walk_of(tab, id) else { return };
    if let Some(s) = if last { walk.last() } else { walk.first() } {
        tab.chosen.set(Some(id));
        crate::spaces::show::show_line(w, s.row);
    }
}

/// "k of n": where the current line is among the chosen pattern's lines.
fn place_text(w: Ws, tab: Tab, id: PatternId) -> Option<String> {
    let cur = w.selected.get()?;
    let _ = tab.rev.get();
    let walk = walk_of(tab, id)?;
    let k = walk.position_of(cur)?;
    Some(format!("{} of {}", grouped(k), grouped(walk.len())))
}

fn row_menu(w: Ws, tab: Tab, item: &Item, at: Point<Points>) {
    let (id, text) = (item.id, item.text.clone());
    tab.chosen.set(Some(id));
    let first_row = item.counted.first;
    let mut items = vec![
        MenuItem::new("Go to first").on_select(move || go_to_end(w, tab, id, false)),
        MenuItem::new("Go to last").on_select(move || go_to_end(w, tab, id, true)),
        MenuItem::separator(),
    ];
    if !id.is_other() {
        items.push(MenuItem::new("Show values").on_select(move || open_values(w, tab, id)));
        items.push(MenuItem::separator());
    }
    if !id.is_other() {
        let template = tab.model.get_untracked().and_then(|m| m.table.read().template(id).cloned());
        if let Some(t) = template {
            let on = (tab.shown)(w).filter.with_untracked(|f| f.focuses_on(&t));
            let label = if on { "Stop focusing" } else { "Focus on pattern" };
            let text = item.text.clone();
            items.insert(2, MenuItem::new(label).on_select(move || focus_on(w, tab, &t, &text, !on)));
        }
    }
    // Hide pattern: a condition of the Scope, so the lines are dropped when read. A line before the first one
    // with a time has no Parent Line and is always kept.
    if !id.is_other() {
        let template = tab.model.get_untracked().and_then(|m| m.table.read().template(id).cloned());
        if let Some(t) = template {
            let text = item.text.clone();
            let label = if item.hideable { "Hide pattern" } else { "Hide pattern (lines before the first time are always kept)" };
            items.insert(3, MenuItem::new(label).disabled(!item.hideable).on_select(move || hide_pattern(w, &t, &text)));
        }
    }
    items.push(MenuItem::new("Copy pattern").on_select(move || {
        let _ = set_clipboard_text(text.clone());
    }));
    items.push(MenuItem::new("Copy first line").disabled(first_row.is_none()).on_select(move || {
        let line = first_row.and_then(|r| w.file.with_untracked(|f| f.as_ref().and_then(|f| f.space.raw(r)))).map(|(l, _)| l);
        if let Some(l) = line {
            let _ = set_clipboard_text(l);
        }
    }));
    let _ = popup_menu_at(items, at);
}

/// Hide pattern: a pattern condition of the Scope. The lines of the pattern (and their Continuation Lines)
/// are dropped at once and no longer kept as they are read; one Undo step, and a toast that names it.
fn hide_pattern(w: Ws, template: &Template, text: &str) {
    let Some(id) = w.file.with_untracked(|f| f.as_ref().map(|f| f.id)) else { return };
    let short = crate::live::scope::short(text);
    let t = template.clone();
    crate::live::scope::change(w, id, move |s| { s.hide_pattern(t); }, move |_| format!("Dropped from the Main View: {short}"));
}

/// Hidden by the Scope (n): the patterns Hide pattern put in the Scope, folded, each with Show again. They
/// show no count: their lines are not kept.
fn hidden_section(w: Ws) -> View {
    let open = signal(false);
    view().flex_none().child(dynamic(move || {
        let Some(id) = w.file.with(|f| f.as_ref().map(|f| f.id)) else { return view() };
        let patterns = crate::live::scope::scope_tracked(w, id).patterns;
        if patterns.is_empty() {
            return view();
        }
        let head = pressable()
            .flex_row()
            .items_center()
            .gap_1()
            .px_1p5()
            .py(px(1.0))
            .rounded_md()
            .test_id("patterns-hidden")
            .on_press(move || open.update(|o| *o = !*o))
            .child(dynamic(move || icon(if open.get() { Lucide::ChevronDown } else { Lucide::ChevronRight }, size::ICON_XS).text_color(theme().primary)))
            .child(ui(format!("Hidden by the Scope ({})", patterns.len())).text_xs().text_color(theme().primary));
        let head = disclosure_trigger(head, move || open.get());
        let mut list = view();
        {
            for (i, p) in patterns.into_iter().enumerate() {
                let (text, again) = (p.text(), p.clone());
                let said = crate::live::scope::short(&text);
                list = list.child(
                    view()
                        .h(px(size::ROW_H))
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .label(text.clone())
                        .test_id(&format!("patterns-hidden-{i}"))
                        .child(scroll().horizontal().scrollbar(false).flex_1().min_w(px(0.0)).child(mono(text).text_xs().text_color(theme().muted_foreground).flex_none()))
                        .child(text_btn("Show again", format!("patterns-hidden-show-{i}"), move || {
                            let (a, said) = (again.clone(), said.clone());
                            crate::live::scope::change(w, id, move |s| { s.show_pattern_again(&a); }, move |_| format!("Showing again: {said}"));
                        })),
                );
            }
        }
        // The nsh-base `Collapsible` holds the fold (its content is in the tree only while open).
        view().flex_col().border_t(px(1.0)).border_color(theme().line_soft()).px_2().py_1().child(collapsible().open(open).content(list).child(head))
    }))
}

/// Focus on pattern / Stop focusing: a pattern condition of the Filter (its
/// Focus lists only the lines that meet the template), with one Undo step.
/// Opens the Focus Tab when none is in sight, as a first condition does.
fn focus_on(w: Ws, tab: Tab, template: &Template, text: &str, on: bool) {
    let v = (tab.shown)(w);
    let before = crate::filter::compute::undo_point(w, v);
    let changed = v.filter.with_untracked(|f| f.focuses_on(template) != on);
    if !changed {
        return;
    }
    v.filter.update(|f| {
        if on {
            f.focus_pattern(template.clone());
        } else {
            f.stop_focusing(template);
        }
    });
    let short: String = text.chars().take(60).collect();
    w.did(if on { format!("Focus on pattern: {short}") } else { format!("Stopped focusing on: {short}") }, before);
    if on && !crate::bottom::in_sight(w, crate::bottom::FpTab::Focus) {
        crate::bottom::open_on(w, crate::bottom::FpTab::Focus);
    }
}

// ----- the values behind a wildcard ------------------------------------------------------

/// Reads the values of the chosen pattern's wildcards from its lines (at most
/// 100 000 of the counted ones), in the background.
fn open_values(w: Ws, tab: Tab, id: PatternId) {
    open_values_at(w, tab, id, None);
}

/// As `open_values`, from a `∅` chip: that wildcard's title is marked. The
/// values of a pattern already open are not read again.
fn open_values_at(w: Ws, tab: Tab, id: PatternId, slot: Option<usize>) {
    let same = tab.values.with_untracked(|c| c.as_ref().is_some_and(|c| c.id == id && c.values.is_some()));
    if same {
        tab.values.update(|c| {
            if let Some(c) = c {
                c.slot = slot;
            }
        });
        return;
    }
    let (Some(sp), Some(m), Some(item)) = (w.file.get_untracked(), tab.model.get_untracked(), item_of(tab, id)) else { return };
    let Some(template) = m.table.read().template(id).cloned() else { return };
    let Some(walk) = walk_of(tab, id) else { return };
    tab.values.set(Some(ValuesView { id, text: item.text.clone(), template: template.clone(), values: None, slot }));
    let space = sp.space.clone();
    let of = walk.len();
    spawn(async move {
        let done = blocking(move || tally_values(&space, template, &walk, of)).await;
        let Ok(v) = done else { return };
        // Only if it is still the one asked for.
        if tab.values.with_untracked(|c| c.as_ref().is_some_and(|c| c.id == id)) {
            tab.values.update(|c| {
                if let Some(c) = c {
                    c.values = Some(Rc::new(v));
                }
            });
        }
    });
}

/// The values of `template`'s wildcards over the lines of `walk` (the pattern's counted lines), `of` of them.
fn tally_values(space: &crate::spaces::timeline::Space, template: Template, walk: &Walk, of: usize) -> Values {
    let mut t = ValueTally::new(template);
    space.with_rows(|rows, _| {
        use log_core::rows::Rows;
        let mut pos = 0;
        while !t.is_full() {
            let Some(row) = walk.row_at(pos) else { break };
            pos += 1;
            if let Some(e) = rows.get(row) {
                t.add(e.payload());
            }
        }
    });
    t.finish(of)
}

fn values_panel(w: Ws, tab: Tab) -> View {
    view().flex_none().child(dynamic(move || {
        let Some(v) = tab.values.get() else { return view() };
        let close = text_btn("Close", "patterns-values-close", move || tab.values.set(None));
        let head = view()
            .flex_row()
            .items_center()
            .gap_1p5()
            .px_2()
            .h(px(size::ROW_H))
            .child(ui("Values behind ∅").text_xs().text_color(theme().muted_foreground))
            .child(mono(v.text.clone()).flex_1().min_w(px(0.0)).text_xs().text_color(theme().faint()))
            .child(close);
        let mut body = view().flex_col().px_2().pb_1p5().gap_1();
        match &v.values {
            None => body = body.child(ui("Reading the lines…").text_color(theme().faint()).test_id("patterns-values-reading")),
            Some(vals) => {
                if vals.slots.is_empty() {
                    body = body.child(ui("This pattern has no ∅: every line says the same.").text_color(theme().faint()));
                }
                for (n, slot) in vals.slots.iter().enumerate() {
                    let asked = v.slot == Some(n);
                    let mut col = view().flex_col().gap(px(1.0)).child(
                        ui(format!("∅ {}", n + 1))
                            .text_xs()
                            .text_color(if asked { theme().primary } else { theme().muted_foreground })
                            .test_id(&format!("patterns-values-slot-{n}")),
                    );
                    for (k, val) in slot.values.iter().enumerate() {
                        let text = val.text.clone();
                        // The pattern with this wildcard made constant: only for a whole-token wildcard.
                        let fixed = val.fix.clone().and_then(|f| v.template.fixed(n, f));
                        let menu_text = val.text.clone();
                        let shown_as = format!("{} = {}", v.text, val.text);
                        let pct = if slot.total == 0 { 0 } else { (val.count * 100 / slot.total) as i64 };
                        col = col.child(
                            pressable()
                                .flex_row()
                                .gap_1p5()
                                .label("Copy this value")
                                .test_id(&format!("patterns-value-{n}-{k}"))
                                .on_press(move || {
                                    let _ = set_clipboard_text(text.clone());
                                })
                                .on_context_menu(move |e: &ContextMenuEvent| {
                                    let (fixed, copy, label) = (fixed.clone(), menu_text.clone(), shown_as.clone());
                                    let mut items = Vec::new();
                                    if let Some(t) = fixed {
                                        let on = (tab.shown)(w).filter.with_untracked(|f| f.focuses_on(&t));
                                        let name = if on { "Stop focusing on this value" } else { "Focus on this value" };
                                        items.push(MenuItem::new(name).on_select(move || focus_on(w, tab, &t, &label, !on)));
                                    }
                                    items.push(MenuItem::new("Copy value").on_select(move || {
                                        let _ = set_clipboard_text(copy.clone());
                                    }));
                                    let _ = popup_menu_at(items, e.page_position);
                                })
                                .child(mono(val.text.clone()).text_xs())
                                .child(mono(format!("· {} · {}%", grouped(val.count), pct)).text_xs().text_color(theme().faint())),
                        );
                    }
                    if slot.more > 0 {
                        col = col.child(ui(format!("+{} more values", grouped(slot.more))).text_xs().text_color(theme().faint()));
                    }
                    body = body.child(col);
                }
                if vals.read < vals.of {
                    body = body.child(
                        ui(format!("from the first {} of {} lines", grouped(vals.read), grouped(vals.of))).text_xs().text_color(theme().faint()),
                    );
                }
            }
        }
        view().flex_none().h(px(200.0)).flex_col().border_t(px(1.0)).border_color(theme().line_soft()).test_id("patterns-values").child(head).child(scroll().flex_1().min_h(px(0.0)).child(body))  // token-ok: the height of the values list
    }))
}

// ----- the head --------------------------------------------------------------------------

/// The "Since…" menu: one-press choices that fill the New since field.
fn since_popup(w: Ws, tab: Tab, at: Point<Points>) {
    let Some(sp) = w.file.get_untracked() else { return };
    let live = crate::live::is_live(w, sp.id);
    let opened = tab.model.get_untracked().and_then(|m| m.opened_at);
    let last_break = (live && sp.part.is_none())
        .then(|| w.live.info().with_untracked(|m| m.get(&sp.id).and_then(|i| i.breaks.keys().next_back().copied())))
        .flatten()
        .and_then(|row| own_time(&sp.space, row, false));
    let current = w.selected.get_untracked().and_then(|row| own_time(&sp.space, row, true));
    let mut items = Vec::new();
    // Only a Live Log Space has a moment its tab started reading.
    if live {
        items.push(MenuItem::new("Since this tab was opened").disabled(opened.is_none()).on_select(move || tab.since.set(opened.map(full_time).unwrap_or_default())));
        items.push(MenuItem::new("Since the last Break").disabled(last_break.is_none()).on_select(move || tab.since.set(last_break.map(full_time).unwrap_or_default())));
    }
    items.push(MenuItem::new("Since the current line").disabled(current.is_none()).on_select(move || tab.since.set(current.map(full_time).unwrap_or_default())));
    items.push(MenuItem::separator());
    items.push(MenuItem::new("Clear").disabled(tab.since.get_untracked().is_empty()).on_select(move || tab.since.set(String::new())));
    let _ = popup_menu_at(items, at);
}

fn head(w: Ws, tab: Tab) -> View {
    let find = input()
        .font_family(crate::kit::mono_family())
        .text_xs()
        .placeholder("Find in patterns")
        .label("Find in patterns: narrows this list only")
        .value(move || tab.find.get())
        .on_change(move |s: &str| tab.find.set(s.to_string()))
        .test_id("patterns-find")
        .flex_1()
        .min_w(px(0.0));
    let summary = mono(move || {
        let p = tab.progress.get();
        let s = tab.snap.get();
        let Some(s) = s else { return SharedString::from(if tab.model.get().is_some() { "counting…" } else { "" }) };
        let mut t = format!("{} in {}", plural(s.patterns, "pattern"), plural(s.total, "line"));
        if !p.done && p.error.is_none() && p.total > 0 {
            t += &format!(" · counting… {}%", (p.fraction() * 100.0) as u32);
        }
        if let Some(e) = &p.error {
            t += &format!(" · stopped: {e}");
        }
        if crate::live::is_paused(w) {
            t += " · paused";
        }
        SharedString::from(t)
    })
    .text_xs()
    .text_color(theme().muted_foreground)
    .test_id("patterns-summary");
    let main = soft_toggle("Main View", "patterns-over-main", move || tab.over.get() == Over::Main, move || set_over(w, tab, Over::Main));
    let focus = soft_toggle("Focus", "patterns-over-focus", move || tab.over.get() == Over::Focus, move || set_over(w, tab, Over::Focus));
    let notice = dynamic(move || {
        let s = tab.snap.get();
        let Some(s) = s else { return view() };
        let msg = if s.capped { Some(format!("Stopped at {} patterns: this log has too many distinct messages", grouped(MAX_PATTERNS))) } else { s.notice.map(str::to_string) };
        match msg {
            Some(m) => view().px_2().pb_1().child(ui(m).text_xs().text_color(theme().faint()).test_id("patterns-notice")),
            None => view(),
        }
    });
    let since = input()
        .font_family(crate::kit::mono_family())
        .text_xs()
        .placeholder("New since — 10:05, -15m or a date")
        .label("New since: patterns first seen at or after this time are New")
        .value(move || tab.since.get())
        .on_change(move |s: &str| tab.since.set(s.to_string()))
        .border_1()
        .rounded_md()
        .border_color(move || if crate::filter::compute::time_ok(&tab.since.get()) { theme().border } else { theme().destructive })
        .test_id("patterns-since")
        .flex_1()
        .min_w(px(0.0));
    let since_menu = pressable()
        .label("Choose a time to count New from")
        .test_id("patterns-since-menu")
        .on_press(move |e: &PressEvent| since_popup(w, tab, e.page_position))
        .child(ui("Since…").text_xs().text_color(theme().primary));
    let only_new = soft_toggle("Only new", "patterns-only-new", move || tab.only_new.get(), move || tab.only_new.update(|o| *o = !*o));
    view()
        .flex_none()
        .flex_col()
        .child(view().flex_none().h(px(size::ROW_H + 2.0)).flex_row().items_center().gap_1p5().px_2().child(since).child(since_menu).child(only_new))
        .child(
            view()
                .flex_none()
                .h(px(size::ROW_H + 6.0))
                .flex_row()
                .items_center()
                .gap_1p5()
                .px_2()
                .child(find)
                .child(main)
                .child(focus),
        )
        .child(view().flex_none().flex_row().items_center().px_2().pb_1().child(summary))
        .child(notice)
}

// ----- the list --------------------------------------------------------------------------

const COUNT_W: f32 = 104.0;
const LEVEL_W: f32 = 64.0;
const TIME_W: f32 = 72.0;
const WHEN_W: f32 = SPARK as f32 * 3.0 + 4.0;
/// A `∅` chip: its two paddings.
const CHIP_PAD: f32 = 3.0;

/// The width a pattern's text takes in one line, chips included.
fn text_w(text: &str) -> f32 {
    let cells = log_core::text_metrics::text_cells(text) as f32;
    cells * crate::kit::data_font::char_w() + text.matches(WILD).count() as f32 * 2.0 * CHIP_PAD + 8.0
}

/// Takes the list's order as the sort says it now (and holds it, if the pointer is over the list).
fn resort(tab: Tab, fresh: Memo<Rc<Vec<usize>>>) {
    let ids = tab.snap.with_untracked(|s| s.as_ref().map(|s| list::ids_of(&s.items, &fresh.get_untracked())).unwrap_or_default());
    tab.held.set(tab.pointer.get_untracked().then_some(ids));
}

fn table_view(w: Ws, tab: Tab, shown: Memo<Rc<Vec<usize>>>, fresh: Memo<Rc<Vec<usize>>>, stale: Memo<bool>) -> View {
    // As wide as the widest pattern: the text is never cut, the list scrolls sideways.
    let content_w = computed(move || {
        let widest = tab.snap.with(|s| s.as_ref().map_or(0.0, |s| s.items.iter().map(|i| text_w(&i.text)).fold(0.0, f32::max)));
        COUNT_W + LEVEL_W + widest.max(160.0) + 2.0 * TIME_W + WHEN_W + 5.0 * sp::SM + 2.0 * sp::MD
    });
    let titles = titles_row()
        .child(sort_title(tab.sort, "Count", Some(Sort::Count), Some(COUNT_W), "patterns-sort-count"))
        .child(sort_title(tab.sort, "Level", Some(Sort::Level), Some(LEVEL_W), "patterns-sort-level"))
        .child(view().flex_1().min_w(px(160.0)).child(ui("Pattern").text_xs().text_color(theme().muted_foreground)))  // token-ok: the least width of the Pattern column
        .child(sort_title(tab.sort, "First", Some(Sort::First), Some(TIME_W), "patterns-sort-first"))
        .child(sort_title(tab.sort, "Last", Some(Sort::Last), Some(TIME_W), "patterns-sort-last"))
        .child(sort_title(tab.sort, "When", None, Some(WHEN_W), "patterns-col-when"));
    let list = nsh_core::element::list(move || shown.with(|v| v.len()), move |at| {
        let i = at.index();
        let item = computed(move || {
            let order = shown.get();
            let pos = *order.get(i)?;
            tab.snap.with(|s| s.as_ref().and_then(|s| s.items.get(pos).cloned()))
        });
        view().child(dynamic(move || match item.get() {
            Some(it) => {
                let new = list::is_new(&it, tab.since_at.get());
                untracked(|| pattern_row(w, tab, i, it, new))
            }
            None => view(),
        }))
    })
    .estimated_item_size(px(size::ROW_H))
    .empty(dynamic(move || {
        let text = if tab.model.get().is_none() {
            "Nothing to count yet."
        } else if tab.snap.get().is_none() {
            "Counting…"
        } else if !tab.find.get().trim().is_empty() {
            "No pattern matches what you typed."
        } else {
            "No pattern in the counted lines."
        };
        view().p_2p5().child(ui(text).text_color(theme().faint()).test_id("patterns-empty"))
    }))
    .flex_1()
    .min_h(px(0.0));
    // The chip is inside what the pointer is over, so it can be reached without the order moving.
    let chip = when(move || stale.get(), move || {
        view().absolute().top(px(size::ROW_H + 4.0)).right_2p5().child(
            pressable()
                .label("The list has changed under the pointer: sort it again")
                .test_id("patterns-resort")
                .px_2()
                .h(px(size::BADGE_H))
                .rounded_md()
                .bg(theme().primary_soft())
                .on_press(move || resort(tab, fresh))
                .child(ui("Re-sort").text_xs().text_color(theme().primary)),
        )
    });
    view().flex_1().min_h(px(0.0)).min_w(px(0.0)).relative()
        .on_mouse_enter(move |_: &MouseEvent| {
            tab.pointer.set(true);
            resort(tab, fresh);
        })
        .on_mouse_leave(move |_: &MouseEvent| {
            tab.pointer.set(false);
            tab.held.set(None);
        })
        .child(chip)
        .child(
        scroll().horizontal().flex_1().min_h(px(0.0)).child(
            view()
                .w(move || Length::from(px(content_w.get())))
                .min_w(relative(1.0))
                .h_full()
                .flex_col()
                .focusable(true)
                .element_ref(&tab.list_ref)
                .on_focus(move || tab.focused.set(true))
                .on_blur(move || tab.focused.set(false))
                .test_id("patterns-list")
                .child(titles)
                .child(list),
        ),
    )
}

/// The pattern's text with its `∅` as chips. Pressing the `k`-th chip (0-based,
/// as the wildcards of the template are numbered) calls `open(k)`; the chip is
/// `patterns-chip-{row}-{k}`.
fn chip_text(text: &str, row: usize, open: impl Fn(usize) + Clone + 'static) -> View {
    let mut v = view().flex_row().items_center().flex_none().w(px(text_w(text)));
    for (n, part) in text.split(WILD).enumerate() {
        if n > 0 {
            let (k, open) = (n - 1, open.clone());
            v = v.child(
                pressable()
                    .px(px(CHIP_PAD))
                    .rounded_md()
                    .bg(theme().accent)
                    .label("Show the values behind this ∅")
                    .test_id(&format!("patterns-chip-{row}-{k}"))
                    .on_press(move || open(k))
                    .child(mono(WILD.to_string()).text_xs().text_color(theme().muted_foreground)),
            );
        }
        if !part.is_empty() {
            v = v.child(mono(part.to_string()).text_xs());
        }
    }
    v
}

fn spark(bars: [f32; SPARK]) -> View {
    let mut v = view().flex_row().items_end().flex_none().w(px(WHEN_W)).h(px(size::ROW_H - 8.0)).gap(px(1.0));
    let full = size::ROW_H - 10.0;
    for b in bars {
        let h = if b <= 0.0 { 0.0 } else { (b * full).max(2.0) };
        v = v.child(view().w(px(2.0)).h(px(h)).bg(theme().primary));  // token-ok: the width of one bar of the strip
    }
    v
}

fn pattern_row(w: Ws, tab: Tab, i: usize, it: Item, new: bool) -> View {
    let id = it.id;
    let total = tab.snap.with_untracked(|s| s.as_ref().map_or(0, |s| s.total));
    let chosen = move || tab.chosen.get() == Some(id);
    let tip = it.text.clone();
    let menu_item = it.clone();
    // Its first line as stored, read when the pointer first comes over the row (not for every row of the
    // list) and shown whole in the tooltip: the row keeps its height, nothing in it is cut.
    let first_row = it.counted.first;
    let first_line: Signal<Option<String>> = signal(None);
    let fallback = it.text.clone();
    let tooltip = crate::kit::overlay::tip_bubble().max_w(px(720.0)).child(view().test_id("patterns-first-line").child(dynamic(move || {  // token-ok: the widest the tooltip grows
        let text = first_line.get().unwrap_or_else(|| fallback.clone());
        mono(text).text_xs().text_color(theme().background)
    })));
    let count = view()
        .w(px(COUNT_W))
        .flex_none()
        .flex_row()
        .gap_1()
        .items_center()
        .child(mono(grouped(it.counted.count)).text_xs())
        .child(mono(share(it.counted.count, total)).text_xs().text_color(theme().faint()));
    let place = dynamic(move || match chosen().then(|| place_text(w, tab, id)).flatten() {
        Some(t) => view().flex_none().child(mono(t).text_xs().text_color(theme().primary)),
        None => view(),
    });
    list_row_on(chosen)
        .w_full()
        .label(tip)
        .test_id(&format!("patterns-row-{i}"))
        .on_press(move || choose(w, tab, id))
        .on_context_menu(move |e: &ContextMenuEvent| row_menu(w, tab, &menu_item, e.page_position))
        .on_mouse_enter(move |_: &MouseEvent| {
            if first_line.with_untracked(|l| l.is_some()) {
                return;
            }
            let line = first_row.and_then(|r| w.file.with_untracked(|f| f.as_ref().and_then(|f| f.space.raw(r))));
            first_line.set(line.map(|(l, _)| l.trim_end().to_string()));
        })
        .tooltip(tooltip)
        .child(count)
        .child(mono(level_text(it.level)).w(px(LEVEL_W)).flex_none().text_xs().text_color(level_color(it.level)))
        .child(
            view()
                .flex_1()
                .min_w(px(160.0))  // token-ok: the least width of the column
                .flex_row()
                .items_center()
                .gap_1p5()
                .child(chip_text(&it.text, i, move |k| open_values_at(w, tab, id, Some(k))))
                .child(when(move || new, move || {
                    ui("New").flex_none().px_1p5().rounded_md().bg(theme().primary_soft()).text_xs().text_color(theme().primary).test_id(&format!("patterns-new-{i}"))
                }))
                .child(place),
        )
        .child(mono(clock(it.first_time)).w(px(TIME_W)).flex_none().text_xs())
        .child(mono(clock(it.last_time)).w(px(TIME_W)).flex_none().text_xs())
        .child(spark(it.counted.bars()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live(uid: u64, first: i64, lines: usize) -> Seen {
        Seen { key: Some((uid, first)), lines }
    }

    fn stat(lines: usize) -> Seen {
        Seen { key: None, lines }
    }

    #[test]
    fn lines_added_at_the_end_are_read_from_where_the_table_stops() {
        assert_eq!(reconcile(&[live(1, 0, 100)], &[live(1, 0, 130)]), Some(vec![(0, 100)]));
        assert_eq!(reconcile(&[stat(5), stat(0)], &[stat(5), stat(3)]), Some(vec![(0, 5), (0, 0)]));
    }

    #[test]
    fn a_trimmed_head_leaves_its_patterns_and_the_rest_is_read_on() {
        // The window kept 100 lines; 30 left the head and 12 came: the table drops 30 and reads from line 70.
        assert_eq!(reconcile(&[live(1, 500, 100)], &[live(1, 530, 82)]), Some(vec![(30, 70)]));
    }

    #[test]
    fn a_static_space_in_another_row_order_keeps_its_table() {
        assert_eq!(reconcile(&[stat(8)], &[stat(8)]), Some(vec![(0, 8)]));
    }

    #[test]
    fn other_files_or_a_file_rewritten_make_the_table_again() {
        assert_eq!(reconcile(&[live(1, 0, 10)], &[live(2, 0, 10)]), None, "another file");
        assert_eq!(reconcile(&[live(1, 0, 10)], &[live(1, 0, 4)]), None, "shorter than it was");
        assert_eq!(reconcile(&[live(1, 50, 10)], &[live(1, 20, 10)]), None, "its first line moved back");
        assert_eq!(reconcile(&[live(1, 0, 10)], &[live(1, 40, 10)]), None, "more left than it held");
        assert_eq!(reconcile(&[stat(1)], &[stat(1), stat(2)]), None, "another number of files");
        assert_eq!(reconcile(&[stat(1)], &[live(1, 0, 1)]), None, "Static then Live");
    }
}
