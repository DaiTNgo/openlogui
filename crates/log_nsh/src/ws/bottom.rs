//! The Bottom View as the features see it: the ids of its tabs and the few
//! calls they make (is a tab in sight, open it, toggle the view). The
//! implementation lives in `bottom/`, which registers it at `bottom::install`
//! (ADR 0048 R11: a feature never uses `crate::bottom`).

use super::Ws;
use nsh_core::element::desktop::MenuItem;
use std::rc::Rc;
use std::sync::OnceLock;

/// A part of the Bottom View, and which tab it shows: the Terminal and the
/// Inspector are tabs there too while the layout puts them in a tab.
/// The order is the order of the tab row (`bottom::layout::KINDS`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FpTab {
    Focus,
    Bookmarks,
    /// The Patterns group: the kinds of message of a Log Space (`patterns_tab`).
    Patterns,
    Terminal,
    Inspector,
    /// The OpenTelemetry group (its Traces tab, `otel_tab`).
    Otel,
}

/// What `bottom/` offers the features, set once by `bottom::install`.
pub struct Hooks {
    /// The group is in sight now, wherever it sits (tracked).
    pub in_sight: fn(Ws, FpTab) -> bool,
    /// Shows the Bottom View on the group.
    pub open_on: fn(Ws, FpTab),
    /// ⌘J: hides or shows the Bottom View.
    pub toggle: fn(Ws),
    /// The group is the open one of its column.
    pub is_open: fn(Ws, FpTab) -> bool,
    /// The group sits in a column (not in a window of its own).
    pub in_column: fn(Ws, FpTab) -> bool,
    /// The places menu of the group (Split, Move to, Open in new window).
    pub place_items: fn(Ws, FpTab, Rc<dyn Fn()>) -> Vec<MenuItem>,
}

static HOOKS: OnceLock<Hooks> = OnceLock::new();

/// Called by `bottom::install`; the first window's call stands (the hooks are plain functions).
pub fn register(h: Hooks) {
    let _ = HOOKS.set(h);
}

/// Whether group `k` is in sight now, wherever it sits.
pub fn in_sight(w: Ws, k: FpTab) -> bool {
    HOOKS.get().is_some_and(|h| (h.in_sight)(w, k))
}

/// Shows the Bottom View on group `k`.
pub fn open_on(w: Ws, k: FpTab) {
    if let Some(h) = HOOKS.get() {
        (h.open_on)(w, k);
    }
}

/// Hides or shows the Bottom View.
pub fn toggle(w: Ws) {
    if let Some(h) = HOOKS.get() {
        (h.toggle)(w);
    }
}

/// Group `k` is the open one of its column.
pub fn is_open(w: Ws, k: FpTab) -> bool {
    HOOKS.get().is_some_and(|h| (h.is_open)(w, k))
}

/// Group `k` sits in a column of the Bottom View.
pub fn in_column(w: Ws, k: FpTab) -> bool {
    HOOKS.get().is_some_and(|h| (h.in_column)(w, k))
}

/// The places menu of group `k`; `first` runs before a pick.
pub fn place_items(w: Ws, k: FpTab, first: impl Fn() + 'static) -> Vec<MenuItem> {
    match HOOKS.get() {
        Some(h) => (h.place_items)(w, k, Rc::new(first)),
        None => Vec::new(),
    }
}
