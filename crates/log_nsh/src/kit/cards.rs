//! Cards: a card in a page, a popover's card, a dialog's card and its foot.

use nsh_base::theme;
use nsh_core::prelude::*;
use crate::kit::dialog_surface;
use crate::size;

/// A card in a page.
pub(crate) fn card() -> View {
    view().p_3().gap_2().rounded_lg().border_1().border_color(theme().border).bg(theme().background)
}

/// The card of a popover, `width` pt wide.
pub(crate) fn popover_card(width: f32) -> View {
    view().w(px(width)).py_1().rounded_lg().border_1().border_color(theme().border).bg(theme().background)
}

/// The card of a dialog: the [`dialog_surface`], padded, never wider than most of the window.
pub(crate) fn dialog_card(width: f32) -> View {
    dialog_surface(width).p(px(size::DIALOG_PAD)).gap_2p5().max_w(relative(0.9))
}

/// A dialog's buttons, at the end.
pub(crate) fn dialog_foot(buttons: Vec<View>) -> View {
    let mut foot = view().flex_row().justify_end().gap_2();
    for b in buttons {
        foot = foot.child(b);
    }
    foot
}
