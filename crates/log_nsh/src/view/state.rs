//! The Main View's memory: the Agent Tabs' Views, and how wide the columns are.

use crate::view::grid::{ColWidths, WidthMemo};
use crate::view::TabView;
use nsh_core::prelude::*;

/// What `view/` keeps in the window. Only `view/` writes the signals (R3); the others read through
/// the `ReadSignal`s `Ws` holds. The user's View is the window's own signals (`user_view`), not here.
#[derive(Clone, Copy)]
pub struct ViewsState {
    /// Every Agent Tab's View (the user's is not listed: it is the window's).
    pub(in crate::view) views: Signal<Vec<TabView>>,
    pub(in crate::view) next_view: Signal<u32>,
    /// How wide each column is, for the Column Headers and the rows of both
    /// views: the longest value it holds (`grid::col_widths`).
    pub(in crate::view) widths: Signal<ColWidths>,
    /// Go to time: the field's text.
    pub(in crate::view) gt_q: Signal<String>,
    /// What the width of the columns remembers while the window is open (not
    /// kept): the widest each Auto column has been, per Log Space.
    pub(in crate::view) width_memo: Stored<WidthMemo>,
}

impl ViewsState {
    pub fn new() -> Self {
        ViewsState { views: signal(Vec::new()), next_view: signal(1), widths: signal(ColWidths::default()), gt_q: signal(String::new()), width_memo: stored(WidthMemo::default()) }
    }
    pub fn views(self) -> ReadSignal<Vec<TabView>> {
        self.views.read_only()
    }
    pub fn next_view(self) -> ReadSignal<u32> {
        self.next_view.read_only()
    }
    pub fn gt_q(self) -> ReadSignal<String> {
        self.gt_q.read_only()
    }
    pub fn widths(self) -> ReadSignal<ColWidths> {
        self.widths.read_only()
    }
}
