//! Compare's memory: the signals of the tab and what each side has worked out.

use crate::spaces::entry::CompareSpec;
use super::build::RunRow;
use log_core::compare::{Comparison, Side, Summary};
use nsh_core::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use crate::compare::picker;

/// Which half of a row.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pane {
    Left,
    Right,
}

impl Pane {
    pub fn other(self) -> Pane {
        match self {
            Pane::Left => Pane::Right,
            Pane::Right => Pane::Left,
        }
    }
}

/// One side as worked out.
#[derive(Clone)]
pub struct Built {
    pub side: Side,
    /// The Log Space row of each line of `side`, in step with its lines.
    pub rows: Vec<usize>,
    pub space: u64,
    /// The Log Space's name, and the Run's number in its list (from 1).
    pub name: String,
    pub run_no: usize,
    pub run: RunRow,
    /// The Log Space is Live: its lines are the ones it had when this was made.
    pub live: bool,
    pub snapshot: usize,
    /// The Run is the last one: the only one that can grow.
    pub last_run: bool,
}

/// What a Compare tab has worked out. Two are equal only when they are the same one,
/// so a view that follows it is made again only for a new result.
pub struct Outcome {
    pub left: Built,
    pub right: Built,
    pub cmp: Comparison,
    pub summary: Option<Summary>,
}

impl PartialEq for Outcome {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Outcome {
    pub fn built(&self, pane: Pane) -> &Built {
        match pane {
            Pane::Left => &self.left,
            Pane::Right => &self.right,
        }
    }
}

/// Where a tab is in working its two sides out.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub enum Phase {
    #[default]
    Reading,
    Failed(String),
    Ready,
}

/// A Compare tab at run time: its result and how it is looked at.
#[derive(Clone, Default, PartialEq)]
pub struct Tab {
    pub phase: Phase,
    /// A reading is under way.
    pub working: bool,
    pub outcome: Option<Arc<Outcome>>,
    /// "Only differences": the equal rows are left out.
    pub only_differences: bool,
    /// The folds the user opened, by the row they start at.
    pub open: BTreeSet<usize>,
    /// The difference chosen by N / ⇧N (its place in `Comparison::differences`).
    pub difference: Option<usize>,
    /// The row chosen, and which half of it (what ⏎ opens).
    pub at: Option<(usize, Pane)>,
}

/// The signals of Compare (one field of [`Ws`]).
#[derive(Clone, Copy)]
pub struct Compares {
    /// The tabs open, kept in `spaces.json`.
    pub(in crate::compare) specs: Signal<Vec<CompareSpec>>,
    /// What each has worked out, by id.
    pub(in crate::compare) tabs: Signal<BTreeMap<u64, Tab>>,
    pub(in crate::compare) picker: picker::Picker,
    /// The list of each tab and where it is scrolled to. Two can show at once, each in its window (ADR-0057).
    places: Stored<BTreeMap<u64, Place>>,
}

/// The list of a tab: its element, and its first row in view.
#[derive(Clone, Default)]
struct Place {
    list: Option<ElementRef>,
    top: usize,
}

impl Compares {
    pub fn specs(self) -> ReadSignal<Vec<CompareSpec>> {
        self.specs.read_only()
    }
}

impl Compares {
    pub fn new() -> Self {
        Compares { specs: signal(Vec::new()), tabs: signal(BTreeMap::new()), picker: picker::Picker::new(), places: stored(BTreeMap::new()) }
    }

    pub fn tab(self, id: u64) -> Tab {
        self.tabs.with(|m| m.get(&id).cloned()).unwrap_or_default()
    }

    pub fn update(self, id: u64, f: impl FnOnce(&mut Tab)) {
        self.tabs.update(|m| f(m.entry(id).or_default()));
    }

    /// The page of tab `id` is built: its new list, and the row it was at (in the strip, in its window).
    pub(in crate::compare) fn new_list(self, id: u64) -> (ElementRef, usize) {
        let list = element_ref();
        let top = self.places.with(|m| {
            let p = m.entry(id).or_default();
            p.list = Some(list.clone());
            p.top
        });
        (list, top)
    }

    pub(in crate::compare) fn list(self, id: u64) -> Option<ElementRef> {
        self.places.with(|m| m.get(&id).and_then(|p| p.list.clone()))
    }

    /// `list` shows rows from `top` on. One that another took the place of does not count.
    pub(in crate::compare) fn scrolled(self, id: u64, list: &ElementRef, top: usize) {
        self.places.with(|m| {
            if let Some(p) = m.get_mut(&id).filter(|p| p.list.as_ref() == Some(list)) {
                p.top = top;
            }
        });
    }

    pub(in crate::compare) fn forget_place(self, id: u64) {
        self.places.with(|m| m.remove(&id));
    }

    pub fn spec(self, id: u64) -> Option<CompareSpec> {
        self.specs.with(|v| v.iter().find(|s| s.id == id).cloned())
    }
}

impl Default for Compares {
    fn default() -> Self {
        Self::new()
    }
}
