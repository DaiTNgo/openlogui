//! The View an Agent Tab owns (TabView): its signals, mirrored into the window while it shows.

use crate::spaces::{SharedSpace};
use log_core::view_cols::{Cols, ViewCol};
use nsh_core::prelude::*;
use crate::ws::*;
use crate::filter::compute::{ColInfo, Latest, Paints, Passing};
use crate::filter::worked::{Memory, PaintInputs, PassInputs};
use crate::focus::tabs::Listed;
use log_core::focus_tab::FTab;
use log_core::search::{Bad, Matches};
use crate::spaces::entry::ViewState;
use crate::spaces::timeline::Space;
use log_core::filter::{FilterPass, FilterState};
use log_core::row_set::RowSet;
use nsh_core::element::reactive::create_root;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

/// What one tab sees of a Log Space (design `agent-group-mcp`, decision 1):
/// its Search, Filter, Time Range, columns, selected line and Focus Tabs,
/// and what they give (Matches, passing rows, paints, the Focus Tabs'
/// lines), each a signal of its own. Effects under the View's own owner
/// work out what they give (`search::start`, `filter_run::start_view`,
/// `focus_pane::list_lines`), so an Agent Tab works while it is not on
/// screen. The lines are the Log Space's, shared (`SpaceEntry::loaded`): a
/// View reads no file again.
///
/// [`crate::view::actions::user_view`] is the window's own signals seen as a View (the user's
/// tabs, id 0). An Agent Tab's View ([`TabView::new`]) is mirrored into them,
/// both ways, while it shows ([`crate::view::actions::show_view`]): the UI draws it and what
/// the user does there is the View's; the window's effects wait meanwhile
/// ([`TabView::mirrored`]). Nothing of the window's place on screen (its list's
/// scroll, the docks, the Bottom View) is a View's.
#[derive(Clone, Copy)]
pub struct TabView {
    pub id: ViewId,
    /// What its effects and tasks run under: disposed with its tab.
    pub owner: Owner,
    /// The Log Space (or File View) it shows, as read.
    pub file: Signal<Option<SharedSpace>>,
    /// Search: the field and its Regex switch.
    pub query: Signal<String>,
    pub regex: Signal<bool>,
    /// The Filter's conditions and its Time Range (as typed).
    pub filter: Signal<FilterState>,
    pub time_from: Signal<String>,
    pub time_to: Signal<String>,
    /// Its columns, and the Detected Fields switched on.
    pub cols: Signal<Cols>,
    pub det_cols: Signal<Vec<String>>,
    /// The selected line (a row of `file`): kept between calls of an agent.
    pub selected: Signal<Option<usize>>,
    /// Its Focus Tabs (each with its Find) and the open one. The user's
    /// View holds the open tab's Find in the Focus Pane's own signals.
    pub focus_tabs: Signal<Vec<FTab>>,
    pub focus_active: Signal<usize>,
    /// Search's Matches, why the field holds no valid Search, a scan waiting.
    pub found: Signal<Matches>,
    pub search_error: Signal<Option<Bad>>,
    pub pending: Signal<bool>,
    pub search_progress: Signal<Option<u8>>,
    /// The rows that pass the Filter, the Highlight Rules' paint of each
    /// row, and the Filter columns with their values.
    pub passing: Signal<Option<Passing>>,
    pub paints: Signal<Option<Paints>>,
    pub columns: Signal<Vec<ColInfo>>,
    /// The lines its Focus Tabs list (Filter ∩ Search).
    pub listed: Signal<Listed>,
    /// An Agent Tab's own Highlight state (spec `highlight-rule`, "Highlight
    /// Rule của Agent Tab"), copied from the user's Log Space when it opened.
    /// None for the user's View: its is `SpaceEntry::highlights`.
    pub highlights: Option<Signal<log_core::hl_template::SpaceHighlights>>,
    /// Its runs under way: a newer one stops the one before, of this View
    /// only (the user's Search is never stopped by an Agent Tab's).
    pub runs: ViewRuns,
}

/// The runs under way of one View, and the last one of each counted
/// (`filter_hl::next_work` numbers them all, across Views).
#[derive(Clone, Copy)]
pub struct ViewRuns {
    pub search: Latest,
    pub pass: Latest,
    pub paint: Latest,
    pub pass_seq: Signal<u64>,
    pub list_seq: Signal<u64>,
    /// What the last finished (written) run of the passing rows and of the paints covered: ask it at the start of a run.
    pub pass_done: Signal<Memory<PassInputs>>,
    pub paint_done: Signal<Memory<PaintInputs>>,
}

impl ViewRuns {
    fn new() -> Self {
        ViewRuns { search: Latest::new(), pass: Latest::new(), paint: Latest::new(), pass_seq: signal(0), list_seq: signal(0), pass_done: signal(Memory::default()), paint_done: signal(Memory::default()) }
    }

    /// Stops every run under way.
    pub fn stop(self) {
        self.search.stop();
        self.pass.stop();
        self.paint.stop();
    }
}

/// Views compare by which they are (`Ws::views` is a signal).
impl PartialEq for TabView {
    fn eq(&self, o: &Self) -> bool {
        self.id == o.id && self.owner == o.owner
    }
}

impl TabView {
    /// A new View `id`, as `init` was, for the Agent Tab whose `TabRef::view`
    /// is `id` (its Log Space and File View are that tab's: the View follows
    /// them, `follow`). Its effects start at once, under an owner of its own.
    pub fn new(w: Ws, id: ViewId, init: &ViewState) -> TabView {
        let (_, v) = w.root.run(|| {
            create_root(|| {
                let mut tabs = init.focus_tabs.clone();
                if tabs.is_empty() {
                    tabs.push(FTab::new(1));
                }
                let active = init.focus_active.min(tabs.len() - 1);
                TabView {
                    id,
                    owner: Owner::current(),
                    file: signal(None),
                    query: signal(init.query.clone()),
                    regex: signal(init.regex),
                    filter: signal(init.filter.clone()),
                    time_from: signal(init.time_from.clone()),
                    time_to: signal(init.time_to.clone()),
                    cols: signal(init.cols.clone()),
                    det_cols: signal(init.det_cols.clone()),
                    selected: signal(None),
                    focus_tabs: signal(tabs),
                    focus_active: signal(active),
                    found: signal(Matches::default()),
                    search_error: signal(None),
                    pending: signal(false),
                    search_progress: signal(None),
                    passing: signal(None),
                    paints: signal(None),
                    columns: signal(Vec::new()),
                    listed: signal(Listed::default()),
                    highlights: Some(signal(log_core::hl_template::SpaceHighlights::default())),
                    runs: ViewRuns::new(),
                }
            })
        });
        v.owner.run(|| {
            v.follow(w);
            crate::search::start(v.into(), w);
            crate::view::filter_run::start_view(v, w);
            crate::focus::tabs::list_lines(v.into(), w);
        });
        v
    }

    /// The window's View (the user's) while an Agent Tab shows: its effects
    /// wait, and the Agent Tab's results are mirrored in. Tracked.
    pub fn mirrored(&self, w: Ws) -> bool {
        self.id.is_user() && !w.shown.get().is_user()
    }

    /// [`TabView::mirrored`], not tracked (in a task, before it writes).
    pub fn mirrored_now(&self, w: Ws) -> bool {
        self.id.is_user() && !w.shown.get_untracked().is_user()
    }

    /// Whether the window shows it now (its list, docks and fields are then
    /// this View's; a change made there gets the status bar's note and Undo).
    pub fn on_screen(&self, w: Ws) -> bool {
        w.shown.get_untracked() == self.id
    }

    /// The fields of the Log Format its Log Space reads with, in its order
    /// (Auto-detect's when it shows none). Not tracked.
    pub fn fmt_fields(&self) -> Vec<String> {
        self.file.with_untracked(|f| f.as_ref().map(|f| f.space.reading.fields.clone())).unwrap_or_else(|| crate::formats::fields_of(None))
    }

    /// Whether it shows a Log Space of several files merged. Not tracked.
    pub fn merged(&self) -> bool {
        self.file.with_untracked(|f| f.as_ref().is_some_and(|f| f.space.is_merged()))
    }

    /// The columns it draws, in order (MESSAGE after them). Not tracked.
    pub fn layout(&self) -> Vec<ViewCol> {
        let (fields, merged) = (self.fmt_fields(), self.merged());
        self.det_cols.with_untracked(|det| self.cols.with_untracked(|c| c.layout(&fields, merged, det)))
    }

    /// The view it holds now, as a Log Space keeps one ("Apply to my view").
    pub fn capture(&self) -> ViewState {
        ViewState {
            query: self.query.get_untracked(),
            regex: self.regex.get_untracked(),
            filter: self.filter.get_untracked(),
            time_from: self.time_from.get_untracked(),
            time_to: self.time_to.get_untracked(),
            focus_tabs: self.focus_tabs.get_untracked(),
            focus_active: self.focus_active.get_untracked(),
            cols: self.cols.get_untracked(),
            det_cols: self.det_cols.get_untracked(),
            ..ViewState::default()
        }
    }

    /// Keeps `file` on its tab's Log Space (or File View) as read: a Live
    /// batch, a read again, a file taken out before its own (the tab's
    /// `part` follows, `crate::spaces::actions::file_removed`). Nothing while no tab has it.
    fn follow(self, w: Ws) {
        let v = self;
        // What `file` was made from: the tab's Log Space and part, as read.
        let from: Rc<RefCell<Option<(u64, Option<usize>, Arc<Space>)>>> = Default::default();
        effect(move || {
            let Some(t) = w.tabs.with(|ts| ts.iter().find(|t| !t.is_user() && t.view == v.id).copied()) else { return };
            let Some(space) = w.spaces.with(|s| s.iter().find(|e| e.id == t.space).and_then(|e| e.loaded.clone())) else {
                *from.borrow_mut() = None;
                v.file.set(None);
                return;
            };
            if from.borrow().as_ref().is_some_and(|(id, part, s)| *id == t.space && *part == t.part && Arc::ptr_eq(s, &space)) {
                return;
            }
            *from.borrow_mut() = Some((t.space, t.part, space.clone()));
            let Some(i) = t.part else {
                v.file.set(Some(SharedSpace { id: t.space, space, part: None }));
                return;
            };
            // A File View: its file alone, made off the UI thread.
            let from = from.clone();
            spawn(async move {
                let whole = space.clone();
                let Ok(Some(alone)) = blocking(move || whole.alone(i)).await else { return };
                // Only if the Log Space is still as it was.
                if from.borrow().as_ref().is_some_and(|(_, part, s)| *part == Some(i) && Arc::ptr_eq(s, &space)) {
                    v.file.set(Some(SharedSpace { id: t.space, space: alone, part: Some(i) }));
                }
            });
        });
    }
}

/// `to` takes what `from` holds.
pub(super) fn copy<T: Clone + PartialEq + 'static>(from: Signal<T>, to: Signal<T>) {
    to.set(from.get_untracked());
}

/// `a` and `b` hold the same from now on: a change of either goes to the
/// other (an equal write notifies no one, so it stops there).
pub(super) fn both_ways<T: Clone + PartialEq + 'static>(a: Signal<T>, b: Signal<T>) {
    effect(move || {
        let x = a.get();
        untracked(|| b.set(x));
    });
    effect(move || {
        let x = b.get();
        untracked(|| a.set(x));
    });
}

/// `to` follows `from` from now on.
pub(super) fn one_way<T: Clone + PartialEq + 'static>(from: Signal<T>, to: Signal<T>) {
    effect(move || {
        let x = from.get();
        untracked(|| to.set(x));
    });
}

impl TabView {
    /// The rows passing its Filter and Time Range, as worked out for the Log
    /// Space `key` (`SharedSpace::key`). `None`: every row passes.
    pub fn passing_rows(&self, key: u64) -> Result<Option<Arc<RowSet>>, String> {
        match self.passing.with_untracked(|p| p.as_ref().filter(|p| p.space == key).map(|p| p.rows.clone())) {
            Some(FilterPass::All { .. }) => Ok(None),
            Some(FilterPass::Rows(r)) => Ok(Some(r)),
            None => Err("The rows passing this View's Filter are still being worked out: call again in a moment".into()),
        }
    }
}

impl crate::command::ctx::Ctx {
    /// Its View now. `Err` when it is the user's while an Agent Tab shows,
    /// or an Agent Tab closed since.
    pub fn tab_view(&self) -> Result<TabView, String> {
        if self.view.is_user() && !self.on_screen() {
            return Err(crate::command::ctx::USER_HIDDEN.into());
        }
        crate::view::actions::view(self.w, self.view).ok_or_else(|| format!("there is no Agent Tab with view {} now (it was closed)", self.view.0))
    }
}

impl From<TabView> for crate::search::SearchView {
    fn from(v: TabView) -> Self {
        Self { id: v.id, owner: v.owner, query: v.query, regex: v.regex, file: v.file, found: v.found, error: v.search_error, pending: v.pending, progress: v.search_progress, run: v.runs.search }
    }
}

impl From<TabView> for crate::filter::compute::ViewFilter {
    fn from(v: TabView) -> Self {
        Self { id: v.id, filter: v.filter, time_from: v.time_from, time_to: v.time_to }
    }
}

impl From<TabView> for crate::focus::tabs::FocusView {
    fn from(v: TabView) -> Self {
        Self { id: v.id, owner: v.owner, file: v.file, found: v.found, passing: v.passing, pending: v.pending, filter: v.filter, time_from: v.time_from, time_to: v.time_to, pass_seq: v.runs.pass_seq, listed: v.listed, list_seq: v.runs.list_seq, focus_tabs: v.focus_tabs, focus_active: v.focus_active }
    }
}
