//! The `Filter` handle on `Ws`: the Filter panel's signals and what the Filter worked out (the rows that
//! pass, the paints). Fields are `filter/`'s; others read through the accessors and write through the fns
//! below (ADR 0048 R3).

use crate::filter::compute::{Latest, Passing};
use crate::filter::worked::{Memory, PaintInputs, PassInputs};
use crate::highlight::paint::Paints;
use log_core::filter::FilterState;
use log_core::highlight::MESSAGE_COLUMN;
use nsh_core::prelude::*;

/// Every signal of the Filter panel; one field of [`Ws`].
#[derive(Clone, Copy)]
pub struct Filter {
    /// The Filter's conditions on columns (the Time Range is `time_from` / `time_to`).
    pub(in crate::filter) filter: Signal<FilterState>,
    /// The Time Range typed in the panel: from and to.
    pub(in crate::filter) time_from: Signal<String>,
    pub(in crate::filter) time_to: Signal<String>,
    /// The columns with a row in the Filter panel, the ones expanded, and
    /// what is typed in each one's Find or add value field.
    pub(in crate::filter) shown: Signal<Vec<String>>,
    pub(in crate::filter) open: Signal<Vec<String>>,
    pub(in crate::filter) find: Signal<Vec<(String, String)>>,
    /// The "+ Filter by column" menu shows.
    pub(in crate::filter) adding: Signal<bool>,
    /// The rows that pass the Filter (None until worked out): what the Focus Pane lists.
    pub(in crate::filter) passing: Signal<Option<Passing>>,
    /// What each row of the shown View is painted with (worked out with the passing rows).
    pub(in crate::filter) paints: Signal<Option<Paints>>,
    /// The work of the passing rows counted last (`next_work`), so an older
    /// result never replaces a newer one. The window's View's (`crate::view::actions::user_view`).
    pub(in crate::filter) pass_seq: Signal<u64>,
    /// What the last written runs of the passing rows and the paints covered (`worked`).
    pub(in crate::filter) pass_done: Signal<Memory<PassInputs>>,
    pub(in crate::filter) paint_done: Signal<Memory<PaintInputs>>,
    /// The runs under way of the passing rows and of the paints.
    pub(in crate::filter) pass_run: Latest,
    pub(in crate::filter) paint_run: Latest,
}

/// What the View mirror ([`crate::view::actions::TabView`]) binds: the Filter and what it worked out.
#[derive(Clone, Copy)]
pub struct Mirror {
    pub filter: Signal<FilterState>,
    pub time_from: Signal<String>,
    pub time_to: Signal<String>,
    pub shown: Signal<Vec<String>>,
    pub passing: Signal<Option<Passing>>,
    pub paints: Signal<Option<Paints>>,
    pub pass_seq: Signal<u64>,
    pub pass_done: Signal<Memory<PassInputs>>,
    pub paint_done: Signal<Memory<PaintInputs>>,
    pub pass_run: Latest,
    pub paint_run: Latest,
}

impl Filter {
    pub fn new() -> Self {
        Filter {
            filter: signal(FilterState::default()),
            time_from: signal(String::new()),
            time_to: signal(String::new()),
            shown: signal(Vec::new()),
            open: signal(Vec::new()),
            find: signal(Vec::new()),
            adding: signal(false),
            passing: signal(None),
            paints: signal(None),
            pass_seq: signal(0),
            pass_done: signal(Memory::default()),
            paint_done: signal(Memory::default()),
            pass_run: Latest::new(),
            paint_run: Latest::new(),
        }
    }

    /// The signals the View mirror binds.
    pub fn mirror(self) -> Mirror {
        Mirror { filter: self.filter, time_from: self.time_from, time_to: self.time_to, shown: self.shown, passing: self.passing, paints: self.paints, pass_seq: self.pass_seq, pass_done: self.pass_done, paint_done: self.paint_done, pass_run: self.pass_run, paint_run: self.paint_run }
    }

    /// The Filter's conditions on columns.
    pub fn filter(self) -> ReadSignal<FilterState> {
        self.filter.read_only()
    }

    /// The Time Range's start, as typed.
    pub fn time_from(self) -> ReadSignal<String> {
        self.time_from.read_only()
    }

    /// The Time Range's end, as typed.
    pub fn time_to(self) -> ReadSignal<String> {
        self.time_to.read_only()
    }

    /// The Time Range is `from` .. `to` (no Undo step: the caller says it).
    pub fn set_time(self, from: String, to: String) {
        self.time_from.set(from);
        self.time_to.set(to);
    }

    /// The columns with a row in the Filter panel.
    pub fn shown(self) -> ReadSignal<Vec<String>> {
        self.shown.read_only()
    }

    /// The rows that pass the Filter.
    pub fn passing(self) -> ReadSignal<Option<Passing>> {
        self.passing.read_only()
    }

    /// The paints of the rows of the View shown.
    pub fn paints(self) -> ReadSignal<Option<Paints>> {
        self.paints.read_only()
    }

    /// The Filter is `f` (no Undo step: the caller says it).
    pub fn set_filter(self, f: FilterState) {
        self.filter.set(f);
    }

    /// The columns with a row in the Filter panel are `cols`.
    pub fn set_shown(self, cols: Vec<String>) {
        self.shown.set(cols);
    }

    /// The panel folds its cards and forgets what was typed in them.
    pub fn reset_panel(self) {
        self.open.set(Vec::new());
        self.find.set(Vec::new());
        self.adding.set(false);
    }

    /// The panel shows a View's Filter: its conditions and columns, nothing expanded.
    pub fn restore(self, f: FilterState, cols: Vec<String>) {
        self.filter.set(f);
        self.shown.set(cols);
        self.reset_panel();
    }

    /// The card of column `key` folds.
    pub fn fold(self, key: &str) {
        self.open.update(|o| o.retain(|x| x != key));
    }

    /// The rows that passed are forgotten (another Log Space shows).
    pub fn clear_passing(self) {
        self.passing.set(None);
    }

    /// Changes the Filter's conditions.
    pub fn edit(self, f: impl FnOnce(&mut FilterState)) {
        let mut s = self.filter.get_untracked();
        f(&mut s);
        self.filter.set(s);
    }

    /// Whether the Filter has a Message card (a row in the Filter panel).
    pub fn has_message_card(self) -> bool {
        self.shown.with_untracked(|v| v.iter().any(|k| k == MESSAGE_COLUMN))
    }

    /// Adds the Message card to the Filter panel, open, when it is not there.
    pub fn show_message_card(self) {
        if self.has_message_card() {
            return;
        }
        let mut v = self.shown.get_untracked();
        v.push(MESSAGE_COLUMN.to_string());
        self.shown.set(v);
        let mut o = self.open.get_untracked();
        if !o.iter().any(|k| k == MESSAGE_COLUMN) {
            o.push(MESSAGE_COLUMN.to_string());
            self.open.set(o);
        }
    }

    pub fn find_of(self, key: &str) -> String {
        self.find.with(|v| v.iter().find(|(k, _)| k == key).map(|(_, q)| q.clone()).unwrap_or_default())
    }

    pub fn set_find(self, key: &str, q: String) {
        let mut v = self.find.get_untracked();
        v.retain(|(k, _)| k != key);
        v.push((key.to_string(), q));
        self.find.set(v);
    }

    /// The Filter is paused: its conditions are kept, every line goes to the Focus Pane.
    pub fn paused(self) -> bool {
        self.filter.with(|f| f.paused)
    }

    pub fn set_paused(self, on: bool) {
        let mut s = self.filter.get_untracked();
        s.paused = on;
        self.filter.set(s);
    }
}

impl Default for Filter {
    fn default() -> Self {
        Self::new()
    }
}
