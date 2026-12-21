//! What the log tab shows: the Log Space read (SharedSpace), and what its rows are built from.

use nsh_icon_lucide::Lucide;
use crate::files::reading::{GoTo, Stats, parse_go_to};
use crate::files::paths::{self as picker, Entry, Recent};
use crate::spaces::entry::{CompareSpec, SourceSpec, SpaceEntry, SpaceKind, TabRef, ViewState, schedule_save};
use crate::spaces::timeline::{Space, numbered};
use nsh_core::prelude::*;
use crate::kit::*;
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
    /// What the log tab shows (a tab's Log Space or File View): the user's View's Log Space.
    pub(in crate::spaces) file: Signal<Option<SharedSpace>>,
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
            file: signal(None),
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
    /// What the log tab shows.
    pub fn file(self) -> ReadSignal<Option<SharedSpace>> {
        self.file.read_only()
    }
    /// What the log tab shows, as the View mirror binds the user's View to it.
    pub fn file_binding(self) -> Signal<Option<SharedSpace>> {
        self.file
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
