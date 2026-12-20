//! Popups on `nsh_base::Popover`: ADR-0047, ticket nsh-base-components/02.
//!
//! `popover_at` is the one builder for a floating card that hangs under an element of ours (a `▾`, a field) and
//! closes on Escape or a press outside. The caller keeps its own open signal: the card is built inside a
//! `when(open, ..)` as before (its keys are registered then), and `close` is what the `Popover` asks when the
//! user leaves it. The look stays the card's own (`dialog_surface`-like views): the `Popover` has none.

use crate::kit::*;
use nsh_base::theme;
use nsh_base::{PopoverElement, PopoverEvent, popover};
use nsh_core::overlay::{Align, Placement};
use nsh_core::prelude::*;

/// A card of ours as a `Popover` placed against `anchor`, open while it is mounted.
pub(crate) fn popover_at(anchor: &ElementRef, placement: Placement, align: Align, offset: f32, close: impl Fn() + 'static, card: impl IntoElement) -> PopoverElement {
    popover()
        .open(|| Some(true))
        .anchor(*anchor)
        .placement(placement)
        .align(align)
        .offset(Points(offset))
        .on_open_change(move |e: &PopoverEvent| {
            if let PopoverEvent::OpenChange(false, _) = e {
                close();
            }
        })
        .child(card)
}

/// The bubble of every tooltip: an `nsh_base::Tooltip` (grace period, shown for keyboard focus too)
/// with the app's dark look. Give it children; `tip` and `tip_live` are one-line versions.
pub(crate) fn tip_bubble() -> nsh_base::TooltipElement {
    nsh_base::tooltip().px_2().py_1().rounded_md().bg(theme().foreground)
}

/// A dark tooltip of one line.
pub(crate) fn tip(t: impl Into<SharedString>) -> nsh_base::TooltipElement {
    tip_bubble().child(ui(t.into()).text_xs().text_color(theme().background))
}

/// A dark tooltip of one line whose text follows a signal.
pub(crate) fn tip_live(t: impl IntoReactive<SharedString>) -> nsh_base::TooltipElement {
    tip_bubble().child(ui(t).text_xs().text_color(theme().background))
}
