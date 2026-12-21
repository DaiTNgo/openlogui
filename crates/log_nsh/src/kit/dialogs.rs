//! The dialog surface, its scrim, and the dialog builders.

use nsh_base::{dialog as base_dialog, theme};
use nsh_core::element::Dialog;
use nsh_core::ModalAnimation;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::rc::Rc;

/// A modal dialog, card or floating menu surface (`rounded_lg`, 1 pt `SEP` border on `BG`).
pub(crate) fn dialog_surface(width: f32) -> View {
    view()
        .w(px(width))
        .rounded_lg()
        .border_1()
        .border_color(theme().sep())
        .bg(theme().background)
}

/// What sits behind a [`dialog`] card: which scrim, the ids tests find it by, and whether a press on it cancels.
#[derive(Clone, Copy, Default)]
pub(crate) struct Scrim {
    pub(crate) strong: bool,
    pub(crate) inert: bool,
    overlay_id: Option<&'static str>,
    backdrop_id: Option<&'static str>,
}

impl Scrim {
    /// The usual scrim (`backdrop`).
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// The stronger scrim (`backdrop_strong`) of the pickers.
    pub(crate) fn strong(mut self) -> Self {
        self.strong = true;
        self
    }

    /// A press on the scrim does nothing (the card answers only through its own buttons and Escape).
    pub(crate) fn inert(mut self) -> Self {
        self.inert = true;
        self
    }

    /// The test id of the full-window layer around the scrim and the card.
    pub(crate) fn overlay_id(mut self, id: &'static str) -> Self {
        self.overlay_id = Some(id);
        self
    }

    /// The test id of the scrim.
    pub(crate) fn backdrop_id(mut self, id: &'static str) -> Self {
        self.backdrop_id = Some(id);
        self
    }
}

/// A modal card: `nsh_base::dialog()` (its own window layer, Dialog role, focus enters it, Escape reports
/// `on_cancel`) around the kit's scrim and `card` (a [`dialog_surface`] or the pickers' own card), `top` pt
/// below the window's top and centered across. `cancel` runs on Escape and on a press on the scrim (unless
/// [`Scrim::inert`]). Present it by putting it in the view (in a `when`), dismiss it by leaving it out.
pub(crate) fn dialog(top: f32, scrim: Scrim, cancel: impl Fn() + 'static, card: impl IntoElement) -> Dialog {
    let cancel: Rc<dyn Fn()> = Rc::new(cancel);
    let press = cancel.clone();
    dialog_with(top, scrim, move || cancel(), move || press(), card)
}

/// [`dialog`] whose press on the scrim does something else than Escape (the Add Device card keeps a typed form
/// on a slip of the pointer, not of the keyboard).
pub(crate) fn dialog_with(top: f32, scrim: Scrim, escape: impl Fn() + 'static, backdrop: impl Fn() + 'static, card: impl IntoElement) -> Dialog {
    let esc = escape;
    let press = backdrop;
    let mut back = view()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .bottom(px(0.0))
        // Read on each change: the Theme list previews other Themes under its own scrim.
        .bg(move || if scrim.strong { theme().backdrop_strong() } else { theme().backdrop() });
    if let Some(id) = scrim.backdrop_id {
        back = back.test_id(id);
    }
    if !scrim.inert {
        // A press on the backdrop keeps the focus where it is: Esc still reaches the dialog after a slip.
        back = back.focusable(false).on_press(move || press());
    }
    let mut layer = view().absolute().top(px(0.0)).left(px(0.0)).right(px(0.0)).bottom(px(0.0)).items_center().pt(px(top));
    if let Some(id) = scrim.overlay_id {
        layer = layer.test_id(id);
    }
    base_dialog()
        // The card appears at once, as it did before (the default slides up).
        .animation(ModalAnimation::None)
        // Escape is the app's to answer (a menu or a panel in it takes it first), so the engine must not close the dialog itself.
        .close_on_escape(false)
        .on_cancel(move || esc())
        .child(layer.child(back).child(card))
}
