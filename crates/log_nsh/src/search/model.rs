//! The signals a Search keeps (the Matches and the compiled Search themselves are `log_core::search`).

use crate::kit::*;
use crate::ws::*;
use log_core::row_set::RowSet;
use log_core::search_color::{phrase_hues, phrase_rgb};
use log_core::search_expr::{self, Matcher};
use nsh_core::element::ElementRef;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::sync::Arc;

/// Rows scanned between two looks at whether the scan is still wanted.
pub(super) const SCAN_BLOCK: usize = 65_536;

pub use log_core::search::{Bad, Compiled}; // layout shim: ticket 20
use log_core::search::Matches;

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

/// Search's signals (one field of `Ws`).
#[derive(Clone, Copy)]
pub struct Search {
    /// What the view bar's field holds (the user's View's Search), and the Regex switch.
    pub(in crate::search) query: Signal<String>,
    pub(in crate::search) regex: Signal<bool>,
    /// The Matches in use. The Focus Pane lists `found.rows`.
    pub(in crate::search) found: Signal<Matches>,
    /// Why the field's text is no valid Search (the Matches above stay).
    pub(in crate::search) error: Signal<Option<Bad>>,
    /// A scan for the typed Search is running or waiting for the pause.
    pub(in crate::search) pending: Signal<bool>,
    /// Current scan percentage (`Some(0..=100)`) for user-initiated scans.
    pub(in crate::search) progress: Signal<Option<u8>>,
    /// The field has the keyboard focus: ↑↓ and ⇧Enter move between the Matches.
    pub(in crate::search) focused: Signal<bool>,
    /// The field, for ⌘F.
    pub(in crate::search) field: ElementRef,
    /// The scan of the newest Search typed: a newer one stops it. The
    /// window's own (the user's View); each Agent Tab's View has its own.
    pub(in crate::search) run: crate::filter::compute::Latest,
}

/// The signals the View mirror ([`crate::view::actions::TabView`]) writes: an Agent Tab's View is bound to them while it shows.
#[derive(Clone, Copy)]
pub struct Mirror {
    pub query: Signal<String>,
    pub regex: Signal<bool>,
    pub found: Signal<Matches>,
    pub error: Signal<Option<Bad>>,
    pub pending: Signal<bool>,
    pub progress: Signal<Option<u8>>,
    pub run: crate::filter::compute::Latest,
}

impl Search {
    /// What the view bar's field holds.
    pub fn query(self) -> ReadSignal<String> {
        self.query.read_only()
    }
    /// The field's text, as the input binds it (typing writes it).
    pub fn query_binding(self) -> Signal<String> {
        self.query
    }
    /// The Regex switch, as the switch binds it.
    pub fn regex_binding(self) -> Signal<bool> {
        self.regex
    }
    /// The Regex switch.
    pub fn regex(self) -> ReadSignal<bool> {
        self.regex.read_only()
    }
    /// The field holds `text` and the Regex switch is `regex` (a View shows, or a Search History entry is used).
    pub fn set_text(self, text: String, regex: bool) {
        self.regex.set(regex);
        self.query.set(text);
    }
    /// The Matches in use.
    pub fn found(self) -> ReadSignal<Matches> {
        self.found.read_only()
    }
    /// Why the field's text is no valid Search.
    pub fn error(self) -> ReadSignal<Option<Bad>> {
        self.error.read_only()
    }
    /// A scan is running or waiting for the pause.
    pub fn pending(self) -> ReadSignal<bool> {
        self.pending.read_only()
    }
    /// Scan percentage of a user-initiated scan.
    pub fn progress(self) -> ReadSignal<Option<u8>> {
        self.progress.read_only()
    }
    /// The field has the keyboard focus.
    pub fn focused(self) -> ReadSignal<bool> {
        self.focused.read_only()
    }
    /// The field, for focusing and anchoring.
    pub fn field(self) -> ElementRef {
        self.field
    }
    /// The field gained or lost the keyboard focus.
    pub fn set_focused(self, on: bool) {
        self.focused.set(on);
    }
    /// What the Agent Tab's View left behind goes (no Matches, no error, nothing pending).
    pub fn clear(self) {
        self.found.set(Matches::default());
        self.error.set(None);
        self.pending.set(false);
        self.progress.set(None);
    }
    /// The handles the View mirror binds a View to.
    pub fn mirror(self) -> Mirror {
        Mirror { query: self.query, regex: self.regex, found: self.found, error: self.error, pending: self.pending, progress: self.progress, run: self.run }
    }

    pub fn new() -> Self {
        Search {
            query: signal(String::new()),
            regex: signal(false),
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
