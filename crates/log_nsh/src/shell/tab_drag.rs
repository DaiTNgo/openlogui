//! Dragging the user's tabs along the tab bar: what a tab carries, where a drop puts it (the line on
//! a tab's edge) and the closed hand. The order itself is `tab_order`'s.

use super::tab_order::{self, DropAt};
use crate::kit::*;
use crate::ws::*;
use nsh_base::theme;
use nsh_core::prelude::*;
use std::rc::Rc;

/// What a dragged user's tab carries.
#[derive(Clone, Debug)]
struct TabDrag(StripTab);

/// A user's tab dragged over the bar.
#[derive(Clone, PartialEq)]
pub(super) struct Held {
    from: StripTab,
    /// Where a drop puts it; None: it would change nothing.
    at: Option<DropAt>,
}

/// The tab being dragged over the bar, if any.
pub(super) type Hand = Signal<Option<Held>>;

pub(super) fn hand() -> Hand {
    signal(None)
}

/// The tab dragged is gone, or let go.
pub(super) fn let_go(hand: Hand) {
    if hand.with_untracked(|h| h.is_some()) {
        hand.set(None);
    }
}

/// The closed hand, over the bar while a tab is held: a drop is found by the places' frames, so it
/// takes nothing from the drag.
pub(super) fn grabbing(hand: Hand) -> impl IntoElement {
    when(
        move || hand.with(|h| h.is_some()),
        || view().absolute().left(px(0.0)).right(px(0.0)).top(px(0.0)).bottom(px(0.0)).cursor(Cursor::Grabbing).test_id("tab-grabbing"),
    )
}

/// The user's tab `me`, dragged along the strip onto another of the user's: it goes before or after
/// that one, by which half the pointer is over. Dimmed while it is dragged over the bar.
pub(super) fn draggable(w: Ws, hand: Hand, tab: View, me: StripTab, name: String, key: &str) -> View {
    let drop_id = format!("tab-drop-{key}");
    let (to, from, line) = (me.clone(), me.clone(), me.clone());
    // The side a drop here takes.
    let side = computed(move || hand.with(|h| h.as_ref()?.at.as_ref().filter(|at| at.to == line).map(|at| at.after)));
    let tab = tab
        .drag_value(DragValue::new(TabDrag(me)))
        .drag_preview(drag_card(ui(name).text_color(theme().foreground)))
        .opacity(move || if hand.with(|h| h.as_ref().is_some_and(|h| h.from == from)) { alpha::DISABLED } else { 1.0 });
    drop_place(w, hand, tab, move |ev| Some(DropAt { to: to.clone(), after: after_half(ev) })).child(dynamic(move || match side.get() {
        Some(after) => drop_edge(after).test_id(&drop_id),
        // Out of the row, which has a gap between its children.
        None => view().absolute(),
    }))
}

/// Makes `v` take a user's tab dragged over it: `at` says where a drop there puts it.
/// The line shows only where a drop would move the tab.
pub(super) fn drop_place(w: Ws, hand: Hand, v: View, at: impl Fn(&DragEvent) -> Option<DropAt> + 'static) -> View {
    let at = Rc::new(at);
    let over = at.clone();
    v.can_drop(|v: &DragValue| v.downcast_ref::<TabDrag>().is_some())
        .on_drag_over(move |ev: &DragEvent| {
            let Some(TabDrag(from)) = ev.value.downcast_ref::<TabDrag>() else { return };
            let held = Some(Held { from: from.clone(), at: over(ev).filter(|at| tab_order::moves(w, from, at)) });
            // Set only when it changes: this runs at every move.
            if hand.with_untracked(|h| *h != held) {
                hand.set(held);
            }
        })
        .on_drag_leave(move |_: &DragEvent| let_go(hand))
        .on_drop(move |ev: &DragEvent| {
            let_go(hand);
            let Some(TabDrag(from)) = ev.value.downcast_ref::<TabDrag>() else { return };
            if let Some(at) = at(ev) {
                tab_order::move_tab(w, from, &at);
            }
        })
}

/// Whether the pointer of a drag over a tab is on its right half: the drop
/// goes after the tab, else before it.
fn after_half(ev: &DragEvent) -> bool {
    ev.position.x.0 > ev.size.width.0 / 2.0
}
