//! What the log tab shows: the Log Space read (SharedSpace), and what its rows are built from.

use nsh_icon_lucide::Lucide;
use crate::files::reading::{GoTo, Stats, parse_go_to};
use crate::files::paths::{self as picker, Entry, Recent};
use crate::spaces::entry::{CompareSpec, SourceSpec, SpaceEntry, SpaceKind, TabRef, ViewState, schedule_save};
use crate::spaces::timeline::{Space, numbered};
use nsh_core::prelude::*;
use crate::kit::*;
use crate::ws::Ws;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

/// Stretches of the file `Stats::buckets` counts, and clock labels of the Contents dock. (The overview
/// ruler counts its own stretches, one per 2 px of its height: `ruler::stretches_for_height`.)
pub const RULER_BUCKETS: usize = 72;

pub const CONTENTS_LABELS: usize = 6;

/// What the log tab shows: a Log Space as read (`SpaceEntry::loaded`),
/// shared with the row closures; signals compare by its id.
/// `part` is the file shown alone (a click on it in the sidebar): `space` is
/// then that file's own view, and `id` still the Log Space's.
#[derive(Clone)]
pub struct SharedSpace {
    pub id: u64,
    pub space: Arc<Space>,
    pub part: Option<usize>,
}

impl PartialEq for SharedSpace {
    fn eq(&self, o: &Self) -> bool {
        self.id == o.id && self.part == o.part && Arc::ptr_eq(&self.space, &o.space)
    }
}

impl SharedSpace {
    /// Tells the merged view of a space from each of its files shown alone.
    pub fn key(&self) -> u64 {
        self.id << 16 | self.part.map_or(0, |p| p as u64 + 1)
    }

    /// What it shows, as rows: see [`Build`].
    pub fn build(&self) -> Build {
        Build { key: self.key(), lineage: self.space.lineage() }
    }
}

/// What a view shows, as rows: its [`SharedSpace::key`] and
/// [`Space::lineage`](crate::spaces::timeline::Space::lineage). The same while a Live
/// batch only adds rows at the end: the rows read stay as they were.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Build {
    pub key: u64,
    pub lineage: u64,
}

/// The Log Spaces of the window: the list in sidebar order, the tabs, the counts and name of what the
/// log tab shows, the status line of an open under way. Only `spaces/` writes the signals (R3); the
/// other folders read through `Ws`'s `ReadSignal` fields and write through the fns below, which are
/// the owner's actions.
#[derive(Clone, Copy)]
pub struct SpacesState {
    pub(in crate::spaces) entries: Signal<Vec<SpaceEntry>>,
    pub(in crate::spaces) tabs: Signal<Vec<TabRef>>,
    pub(in crate::spaces) next_id: Signal<u64>,
    pub(in crate::spaces) stats: Signal<Option<Stats>>,
    pub(in crate::spaces) shown_name: Signal<String>,
    pub(in crate::spaces) status: Signal<String>,
    pub(in crate::spaces) load_pct: Signal<Option<u8>>,
    pub(in crate::spaces) tab_reveal: Signal<u64>,
    /// The Log Spaces whose files are hidden in the sidebar.
    pub(in crate::spaces) collapsed: Signal<Vec<u64>>,
}

impl SpacesState {
    pub fn new() -> Self {
        SpacesState {
            entries: signal(Vec::new()),
            tabs: signal(Vec::new()),
            next_id: signal(1),
            stats: signal(None),
            shown_name: signal(String::new()),
            status: signal(String::from("No Log Space")),
            load_pct: signal(None),
            tab_reveal: signal(0),
            collapsed: signal(Vec::new()),
        }
    }
    pub fn entries(self) -> ReadSignal<Vec<SpaceEntry>> {
        self.entries.read_only()
    }
    pub fn tabs(self) -> ReadSignal<Vec<TabRef>> {
        self.tabs.read_only()
    }
    pub fn next_id(self) -> ReadSignal<u64> {
        self.next_id.read_only()
    }
    pub fn stats(self) -> ReadSignal<Option<Stats>> {
        self.stats.read_only()
    }
    pub fn shown_name(self) -> ReadSignal<String> {
        self.shown_name.read_only()
    }
    pub fn status(self) -> ReadSignal<String> {
        self.status.read_only()
    }
    pub fn load_pct(self) -> ReadSignal<Option<u8>> {
        self.load_pct.read_only()
    }
    pub fn collapsed(self) -> ReadSignal<Vec<u64>> {
        self.collapsed.read_only()
    }
    pub fn tab_reveal(self) -> ReadSignal<u64> {
        self.tab_reveal.read_only()
    }
}

/// Changes the Log Spaces list (the one writer of `Ws::spaces`).
pub fn update_entries(w: Ws, f: impl FnOnce(&mut Vec<SpaceEntry>)) {
    w.sp.entries.update(f);
}

/// Puts a whole list in place of the Log Spaces list.
pub fn set_entries(w: Ws, v: Vec<SpaceEntry>) {
    w.sp.entries.set(v);
}

/// Changes the tabs of the Log Spaces.
pub fn update_tabs(w: Ws, f: impl FnOnce(&mut Vec<TabRef>)) {
    w.sp.tabs.update(f);
}

/// Puts a whole list in place of the tabs.
pub fn set_tabs(w: Ws, v: Vec<TabRef>) {
    w.sp.tabs.set(v);
}

/// The next Log Space id is `n` (ids only grow: see the callers).
pub fn set_next_id(w: Ws, n: u64) {
    w.sp.next_id.set(n);
}

/// The counts of what the log tab shows.
pub fn set_stats(w: Ws, s: Option<Stats>) {
    w.sp.stats.set(s);
}

/// The name of what the log tab shows.
pub fn set_shown_name(w: Ws, name: String) {
    w.sp.shown_name.set(name);
}

/// The status bar's line while an open or a copy is under way (empty: none).
pub fn set_status(w: Ws, line: String) {
    w.sp.status.set(line);
}

/// The loading bar's percent (None: no bar).
pub fn set_load_pct(w: Ws, pct: Option<u8>) {
    w.sp.load_pct.set(pct);
}

/// The sidebar shows the files of Log Space `id` (`open`) or hides them.
pub fn set_collapsed(w: Ws, id: u64, collapsed: bool) {
    w.sp.collapsed.update(|c| {
        c.retain(|x| *x != id);
        if collapsed {
            c.push(id);
        }
    });
}

/// The tab strip brings the shown tab into sight.
pub fn reveal_tab(w: Ws) {
    w.sp.tab_reveal.update(|n| *n += 1);
}
