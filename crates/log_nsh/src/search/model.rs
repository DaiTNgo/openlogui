//! The Matches of a Search and the signals a Search keeps (the compiled Search itself is `log_core::search`).

use crate::kit::*;
use crate::ws::*;
use log_core::row_set::RowSet;
use log_core::search_color::{phrase_hues, phrase_rgb};
use log_core::search_expr::{self, Matcher};
use nsh_core::element::ElementRef;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::sync::Arc;

pub(super) use crate::ws::scanner::{PAUSE, PROGRESS_TICK};
/// Rows scanned between two looks at whether the scan is still wanted.
pub(super) const SCAN_BLOCK: usize = 65_536;

pub use log_core::search::{Bad, Compiled}; // layout shim: ticket 20

/// A Search that paints, compared by what it was compiled from: Search
/// compiles it again for every Live batch, the rows it paints stay the same.
#[derive(Clone, Default)]
pub struct SameSearch(pub Option<Arc<Compiled>>);

impl PartialEq for SameSearch {
    fn eq(&self, o: &Self) -> bool {
        match (&self.0, &o.0) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b) || (a.source == b.source && a.colors == b.colors),
            (None, None) => true,
            _ => false,
        }
    }
}

/// The Matches in use: the Search that found them (it also paints), the
/// matching rows ascending (the ruler counts them by stretch with `RowSet::partition_point`).
#[derive(Clone, Default)]
pub struct Matches {
    pub space: u64,
    pub compiled: Option<Arc<Compiled>>,
    pub rows: Arc<RowSet>,
}

impl PartialEq for Matches {
    fn eq(&self, o: &Self) -> bool {
        let same_c = match (&self.compiled, &o.compiled) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        self.space == o.space && same_c && Arc::ptr_eq(&self.rows, &o.rows)
    }
}

/// Search's signals (one field of `Ws`).
#[derive(Clone, Copy)]
pub struct Search {
    /// The Matches in use. The Focus Pane lists `found.rows`.
    pub found: Signal<Matches>,
    /// Why the field's text is no valid Search (the Matches above stay).
    pub error: Signal<Option<Bad>>,
    /// A scan for the typed Search is running or waiting for the pause.
    pub pending: Signal<bool>,
    /// Current scan percentage (`Some(0..=100)`) for user-initiated scans.
    pub progress: Signal<Option<u8>>,
    /// The field has the keyboard focus: ↑↓ and ⇧Enter move between the Matches.
    pub focused: Signal<bool>,
    /// The field, for ⌘F.
    pub field: ElementRef,
    /// The scan of the newest Search typed: a newer one stops it. The
    /// window's own (the user's View); each Agent Tab's View has its own.
    pub run: crate::filter::compute::Latest,
}

impl Search {
    pub fn new() -> Self {
        Search {
            found: signal(Matches::default()),
            error: signal(None),
            pending: signal(false),
            progress: signal(None),
            focused: signal(false),
            field: element_ref(),
            run: crate::filter::compute::Latest::new(),
        }
    }
}
