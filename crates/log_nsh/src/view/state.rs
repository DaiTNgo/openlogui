//! The Main View's memory: the Agent Tabs' Views, and how wide the columns are.

use crate::view::grid::{ColWidths, WidthMemo};
use crate::view::TabView;
use log_core::view_cols::Cols;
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
    /// The user's View's Columns (which are off, how wide), the detected columns switched on
    /// (by key), and how wide the Main View's sideways scroll view is (its viewport).
    pub(in crate::view) cols: Signal<Cols>,
    pub(in crate::view) det_cols: Signal<Vec<String>>,
    pub(in crate::view) hscroll_w: Signal<f32>,
}

impl ViewsState {
    pub fn new() -> Self {
        ViewsState { views: signal(Vec::new()), next_view: signal(1), widths: signal(ColWidths::default()), gt_q: signal(String::new()), width_memo: stored(WidthMemo::default()), cols: signal(Cols::starting(true)), det_cols: signal(Vec::new()), hscroll_w: signal(0.0) }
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
    /// The user's View's Columns.
    pub fn cols(self) -> ReadSignal<Cols> {
        self.cols.read_only()
    }
    /// The detected columns switched on, by key.
    pub fn det_cols(self) -> ReadSignal<Vec<String>> {
        self.det_cols.read_only()
    }
    /// The detected column `key` is switched on, or off.
    pub fn toggle_det_col(self, key: &str) {
        let mut v = self.det_cols.get_untracked();
        match v.iter().position(|x| x == key) {
            Some(i) => {
                v.remove(i);
            }
            None => v.push(key.to_string()),
        }
        self.det_cols.set(v);
    }
    /// Column `key` (SOURCE: `source`) switches on or off.
    pub fn flip_col(self, key: &str) {
        self.cols.update(|c| c.flip(key));
    }
    /// A Column the Log Format no longer has forgets its switch.
    pub fn keep_cols_only(self, fields: &[String]) {
        self.cols.update(|c| c.keep_only(fields));
    }
    /// The Main View's sideways scroll view's width, as its layout callback writes it.
    pub fn hscroll_w_binding(self) -> Signal<f32> {
        self.hscroll_w
    }
    pub(crate) fn widths(self) -> ReadSignal<ColWidths> {
        self.widths.read_only()
    }
}
