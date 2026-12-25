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
mod all_values;
pub(crate) mod cmds;
mod columns;
mod details;
mod head;
mod layout;
mod list;
mod peek;

use details::{close_details, follow, mark, open_details, pane, select, tally_top, tally_values, value_row};
use head::head;
use list::{hidden_section, resort, spark, table_view, wildcard_chip};

use crate::kit::*;
use crate::kit::Appearance;
use nsh_base::{collapsible, theme};
use crate::ws::*;
use log_core::filter::FilterPass;
use log_core::pattern::counts::{SPARK, Walk};
use log_core::pattern::drain::PatternId;
use log_core::pattern::list::{self as ordering, Item, Narrow, Sort};
use log_core::space::patterns::{own_time, read_since, sources_of};
use log_core::pattern::recount::{self, Refresher};
use log_core::pattern::scan::{LineSource, PatternScan, Progress};
use log_core::pattern::template::Template;
use log_core::pattern::table::{PatternRows, PatternTable};
use log_core::pattern::values::{ValueTally, Values};
use log_core::pattern::{MAX_PATTERNS, WILD};
use log_core::row_set::RowSet;
use nsh_core::element::desktop::MenuItem;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use log_core::pattern::RwLock;
use std::cell::{Cell, RefCell};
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
    /// The Log Format the lines were read with: another reads other messages, levels and times.
    format: String,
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
    /// The model counted, and whether its Scan had ended (ticket patterns-ux/08).
    model: usize,
    complete: bool,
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
    let items = ordering::items(&t, &rc, &time_of);
    Snapshot { items, total: counted.len(), patterns: t.len(), capped: t.is_full(), rows, counted, notice, model: 0, complete: false }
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
    /// The details of the chosen pattern are shown, beside the list.
    open: Signal<bool>,
    /// The wildcard asked for by pressing its `∅` chip (from 0), and how often one was asked for: the
    /// same chip pressed again scrolls to it again.
    marked: Signal<Option<(usize, u64)>>,
    /// The values of the shown pattern's wildcards, and how often "Read again" was pressed.
    values: Signal<Option<ByPtr<details::ValuesView>>>,
    again: Signal<u64>,
    /// The list has the keyboard.
    focused: Signal<bool>,
    list_ref: ElementRef,
    /// The keyboard is in the details.
    in_details: Signal<bool>,
    details_ref: ElementRef,
    scroller: ElementRef,
    // patterns-ux/05
    /// The pattern whose `∅` chip shows its card: its row is not drawn again meanwhile.
    peek: Signal<Option<PatternId>>,
    // patterns-ux/04
    /// The group's width as measured (a usual desktop one until the first layout), and whether it takes
    /// the details beside the list rather than under it.
    width: Signal<f32>,
    beside: Memo<bool>,
    /// The details' width the user set (`None`: the usual one), and the splitter held, with its range,
    /// and its guide.
    kept: Signal<Option<f32>>,
    split: Signal<Option<(f32, f32)>>,
    guide: Signal<f32>,
    // patterns-ux/09: all the values of one wildcard.
    /// The wildcard whose values are all listed, over the details.
    all: Signal<Option<all_values::Open>>,
    /// What was read for that list, and what is typed to narrow it.
    all_read: Signal<Option<ByPtr<all_values::Read>>>,
    all_find: Signal<String>,
    // patterns-ux/07
    /// Level: the chosen levels, empty for all (`Unknown`: no level). Not kept over a restart.
    levels: Signal<Vec<log_core::model::LogLevel>>,
    // patterns-ux/08
    /// What the patterns have had so far, and the columns drawn from it and the list's width.
    found: Signal<columns::Found>,
    cols: Memo<columns::Columns>,
}

/// What narrows the list now.
fn narrow_of(tab: Tab) -> Narrow {
    Narrow { find: tab.find.get(), since: tab.since_at.get(), only_new: tab.only_new.get(), levels: tab.levels.get() }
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
    let width = signal(layout::UNMEASURED_W);
    let beside = computed(move || layout::is_beside(width.get()));
    let found = signal(columns::Found::default());
    let open = signal(false);
    let kept = signal(layout::load());
    let snap: Signal<Option<ByPtr<Snapshot>>> = signal(None);
    let cols = computed(move || {
        let list_w = (open.get() && beside.get()).then(|| width.get() - layout::details_w(width.get(), kept.get()));
        columns::decide(found.get(), list_w, if list_w.is_some() { list::pattern_w(snap, true, since_at.get().is_some()) } else { 0.0 })
    });
    let tab = Tab {
        found,
        cols,
        shown,
        since,
        since_at,
        only_new: signal(false),
        pointer: signal(false),
        held: signal(None),
        model: signal(None),
        progress: signal(Progress::default()),
        rev,
        snap,
        over: signal(Over::Main),
        sort: signal(Sort::Count),
        find: signal(String::new()),
        chosen: signal(None),
        open,
        marked: signal(None),
        values: signal(None),
        again: signal(0),
        focused: signal(false),
        list_ref: element_ref(),
        in_details: signal(false),
        details_ref: element_ref(),
        scroller: element_ref(),
        peek: signal(None),
        width,
        beside,
        kept,
        split: signal(None),
        guide: signal(0.0),
        all: signal(None),
        all_read: signal(None),
        all_find: signal(String::new()),
        levels: signal(Vec::new()),
    };
    follow(w, tab);
    columns::follow(tab);
    // New since asked for by `patterns.since`, also just before this tab was drawn.
    effect(move || {
        let Some((typed, only_new)) = w.bottom.since_asked().get() else { return };
        untracked(|| {
            w.bottom.since_asked().set(None);
            tab.since.set(typed);
            tab.only_new.set(only_new);
        });
    });
    tab.details_ref.on_focus_in(move || tab.in_details.set(true));
    tab.details_ref.on_focus_out(move || tab.in_details.set(false));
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
        Rc::new(ordering::arrange(&s.items, tab.sort.get(), &narrow_of(tab)))
    });
    let shown = computed(move || {
        let order = fresh.get();
        let Some(held) = tab.held.get() else { return order };
        tab.snap.with(|s| match s {
            Some(s) => Rc::new(ordering::hold(&s.items, &order, &held)),
            None => order,
        })
    });
    // "Re-sort" shows while the held order is not the sorted one.
    let stale = computed(move || {
        let Some(held) = tab.held.get() else { return false };
        let shown_ids = tab.snap.with(|s| s.as_ref().map(|s| ordering::ids_of(&s.items, &fresh.get())).unwrap_or_default());
        shown_ids != held
    });
    // The pointer came before the first list: its order is held from the first one shown.
    effect(move || {
        let listed = tab.snap.with(|s| s.is_some());
        untracked(|| {
            if listed && tab.pointer.get() && tab.held.with(|h| h.is_none()) {
                resort(tab, fresh);
            }
        });
    });
    // A sort, Find, level or New since the user changed applies at once, even under the pointer.
    effect(move || {
        let _ = (tab.sort.get(), tab.find.get(), tab.only_new.get(), tab.since_at.get(), tab.levels.get());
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
    // Only while the keyboard is in the details: elsewhere Esc is not theirs. While the splitter is held
    // Esc leaves the drag, not the details.
    let escape = when(move || tab.open.get() && tab.in_details.get() && tab.split.get().is_none(), move || {
        // Also while typing in "Find in values".
        let o = KeyOptions { for_focus: true, when: nsh_core::keymap::When::Always, over_focused: nsh_core::keymap::OverFocused::Always, ..KeyOptions::default() };
        // From the list of all values back to the details first.
        on_key_with("escape", o, move |_| if tab.all.with_untracked(Option::is_some) { all_values::back(tab) } else { close_details(tab) });
        view()
    });
    // Under the list, the details leave it its titles and some rows.
    let below = move || tab.open.get() && !tab.beside.get();
    let hidden = computed(move || w.file.with(|f| f.as_ref().map(|f| f.id)).is_some_and(|id| !crate::live::scope::scope_tracked(w, id).patterns.is_empty()));
    let list = view()
        .flex_1()
        .min_w(px(0.0))
        .flex_col()
        .style_with(move |s| s.min_h(px(layout::list_min_h(below(), hidden.get()))))
        .child(table_view(w, tab, shown, fresh, stale))
        .child(hidden_section(w));
    view()
        .flex_1()
        .min_h(px(0.0))
        .flex_col()
        .bg(theme().background)
        .test_id("patterns")
        .child(keys)
        .child(escape)
        .child(head(w, tab, fresh))
        .child(columns::line(w, tab))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .relative()
                .style_with(move |s| if tab.beside.get() { s.flex_row() } else { s.flex_col() })
                .on_layout(move |b: &Bounds<Points>| {
                    let v = b.size.width.0;
                    if tab.width.get_untracked() != v {
                        tab.width.set(v);
                    }
                })
                .test_id("patterns-parts")
                .child(list)
                .child(when(move || tab.open.get(), move || pane(w, tab)))
                .child(when(move || tab.open.get() && tab.beside.get(), move || layout::splitter(tab)))
                .child(layout::guide(tab)),
        )
}

// ----- the model and its Scan ------------------------------------------------------------

/// Makes the model right for the Log Space shown: a new one for another
/// Log Space or lineage, a Scan of the new lines of a Live file.
fn ensure(w: Ws, tab: Tab) {
    let Some(sp) = w.file.get_untracked() else {
        tab.model.set(None);
        tab.snap.set(None);
        tab.open.set(false);
        return;
    };
    let lineage = sp.space.lineage();
    let sources = sources_of(&sp.space);
    let now: Vec<Seen> = sources.iter().enumerate().map(|(i, s)| Seen { key: sp.space.files.get(i).and_then(|f| f.row_key()), lines: s.lines() }).collect();
    // The group is drawn again each time its tab opens: the Scan's work is kept, not redone.
    let have = tab.model.get_untracked().or_else(|| KEPT.with(|k| k.borrow().clone()));
    let scope = crate::live::scope::scope_of(w, sp.id).compile().key().to_string();
    let format = format_key(&sp);
    // The same Log Space: appended lines (the same lineage) or a later build of it (a Live trim, another Row Order).
    let go_on = have.filter(|m| m.key == sp.key() && m.scope == scope && m.format == format).and_then(|m| {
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
            let m = new_model(&sp, scope, format, sources, now);
            tab.open.set(false);
            tab.marked.set(None);
            tab.chosen.set(None);
            let m = ByPtr(Rc::new(m));
            KEPT.with(|k| *k.borrow_mut() = Some(m.clone()));
            tab.model.set(Some(m));
        }
    }
    poll(w, tab);
}

/// The Log Format the lines of `sp` were read with, to compare.
fn format_key(sp: &SharedSpace) -> String {
    format!("{:?}", sp.space.reading.format)
}

/// A model of Log Space `sp` with its Scan started.
fn new_model(sp: &SharedSpace, scope: String, format: String, sources: Vec<Arc<dyn LineSource>>, now: Vec<Seen>) -> Model {
    let table = Arc::new(RwLock::new(PatternTable::new()));
    let scan = PatternScan::start(table.clone(), sources);
    Model { key: sp.key(), scope, format, lineage: Cell::new(sp.space.lineage()), table, scan: RefCell::new(Some(scan)), seen: RefCell::new(now), dirty: Cell::new(false), opened_at: own_time(&sp.space, sp.space.len().saturating_sub(1), true) }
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
    // Asked before the count: a Scan that ends during it is not all in it.
    let (model, complete) = (Rc::as_ptr(&m.0) as usize, !m.scanning());
    spawn(async move {
        let Ok(mut snap) = blocking(move || compute(&space, &table, counting)).await else { return };
        (snap.model, snap.complete) = (model, complete);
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
    select(tab, s.items[order[to]].id);
}

/// Pressing a row or one of its chips shows the pattern's details and goes to its first counted line;
/// nothing is narrowed.
fn choose(w: Ws, tab: Tab, id: PatternId) {
    select(tab, id);
    if let Some(row) = item_of(tab, id).and_then(|i| i.counted.first) {
        crate::spaces::show::show_line(w, row);
    }
    open_details(tab, id);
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
        select(tab, id);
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
    select(tab, id);
    let first_row = item.counted.first;
    let mut items = vec![
        MenuItem::new("Go to first").on_select(move || go_to_end(w, tab, id, false)),
        MenuItem::new("Go to last").on_select(move || go_to_end(w, tab, id, true)),
        MenuItem::separator(),
    ];
    if !id.is_other() {
        items.push(MenuItem::new("Show values").on_select(move || open_details(tab, id)));
        items.push(MenuItem::separator());
    }
    if !id.is_other() {
        let template = tab.model.get_untracked().and_then(|m| m.table.read().template(id).cloned());
        if let Some(t) = template {
            let on = (tab.shown)(w).filter.with_untracked(|f| f.focuses_on(&t));
            let label = if on { "Stop focusing" } else { "Focus on pattern" };
            let text = item.text.clone();
            items.insert(2, MenuItem::new(label).on_select(move || {
                let short: String = text.chars().take(60).collect();
                let said = if on { format!("Stopped focusing on: {short}") } else { format!("Focus on pattern: {short}") };
                focus_on(w, tab, &t, !on, said, false);
            }));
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
    let _ = crate::kit::overlay::native_menu(w.root, items, Some(at));
}

/// Hide pattern: a pattern condition of the Scope. The lines of the pattern (and their Continuation Lines)
/// are dropped at once and no longer kept as they are read; one Undo step, and a toast that names it.
fn hide_pattern(w: Ws, template: &Template, text: &str) {
    let Some(id) = w.file.with_untracked(|f| f.as_ref().map(|f| f.id)) else { return };
    let short = crate::live::scope::short(text);
    let t = template.clone();
    crate::live::scope::change(w, id, move |s| { s.hide_pattern(t); }, move |_| format!("Dropped from the Main View: {short}"));
}

/// Focus on pattern, or on one of its values, and Stop focusing: a pattern condition of the Filter (its
/// Focus lists only the lines that meet the template), with one Undo step that `said` names. Opens the
/// Focus Tab when none is in sight, as a first condition does; but from the details (`stay`) not where it
/// would cover them, in the column Patterns is in.
fn focus_on(w: Ws, tab: Tab, template: &Template, on: bool, said: String, stay: bool) {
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
    w.did(said, before);
    use crate::bottom::FpTab;
    let covers = stay && untracked(|| crate::bottom::slot(w, FpTab::Focus) == crate::bottom::slot(w, FpTab::Patterns));
    if on && !covers && !crate::bottom::in_sight(w, FpTab::Focus) {
        crate::bottom::open_on(w, FpTab::Focus);
    }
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
