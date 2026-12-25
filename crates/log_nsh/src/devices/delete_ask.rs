//! Devices: Delete Device… (the row's menu in the dock, Device Settings' Remove) asks in a popover
//! beside what was pressed.

use crate::kit::Appearance;
use crate::kit::overlay::popover_at;
use crate::kit::*;
use crate::ws::*;
use nsh_base::{PopoverElement, theme};
use nsh_core::element::ElementRef;
use nsh_core::overlay::{Align, Placement};
use nsh_core::prelude::*;
use std::time::Duration;

/// Until the popover is laid out: a button not on screen takes no focus.
const FOCUS_WAIT: Duration = Duration::from_millis(30);
/// The card's width: room for the sentence on three lines.
const CARD_W: f32 = 260.0; // token-ok: a reading width for a popover

/// "Delete prod-2?" under `anchor`. It floats, so no row or form moves. Cancel has the focus, so
/// Enter keeps the Device; so do Esc and a press outside. `close` takes the question away.
/// Put it in a `when`: it is open while it is mounted.
pub(crate) fn delete_popover(w: Ws, name: &str, anchor: &ElementRef, close: impl Fn() + Clone + 'static) -> PopoverElement {
    let keep = element_ref();
    set_timeout(FOCUS_WAIT, move || keep.focus());
    let (n, cancel) = (name.to_string(), close.clone());
    // The name is cut in its middle when it does not fit; "Delete " and "?" always show.
    let title = view()
        .flex_row()
        .items_center()
        .child(ui("Delete ").flex_none())
        .child(ui(name.to_string()).flex_shrink(1.0).min_w(px(0.0)).number_of_lines(1u32).text_overflow(nsh_core::EllipsizeMode::Middle).font_weight(FontWeight::MEDIUM))
        .child(ui("?").flex_none());
    let card = popover_card(CARD_W)
        .test_id(&format!("dev-ask-delete-{name}"))
        .on_press(|| {})
        .child(
            view()
                .px_2p5()
                .py_1()
                .gap_1p5()
                .child(title.text_color(theme().destructive))
                .child(note("This cannot be undone. Log Spaces keep the lines they have.", NoteTone::Muted))
                .child(dialog_foot(vec![
                    // `face()`: the focus needs a ref on the button itself.
                    btn("Cancel", "dev-delete-cancel").face().on_press(move || cancel()).focusable(true).element_ref(&keep),
                    btn("Delete", "dev-delete-go").appearance(Appearance::Primary).tone(BtnTone::Danger).on_press(move || super::remove(w, &n)),
                ])),
        );
    popover_at(anchor, Placement::Bottom, Align::Start, sp::XS, close, card)
}
