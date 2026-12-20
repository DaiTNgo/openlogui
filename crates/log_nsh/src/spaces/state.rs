//! What the log tab shows: the Log Space read (SharedSpace), and what its rows are built from.

use nsh_icon_lucide::Lucide;
use crate::files::reading::{GoTo, Stats, parse_go_to};
use crate::files::paths::{self as picker, Entry, Recent};
use crate::spaces::entry::{CompareSpec, SourceSpec, SpaceEntry, SpaceKind, TabRef, ViewState, schedule_save};
use crate::spaces::timeline::{Space, numbered};
use nsh_core::prelude::*;
use crate::ws::*;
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
