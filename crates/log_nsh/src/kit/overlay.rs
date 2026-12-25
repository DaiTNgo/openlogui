//! Popups on `nsh_base::Popover`: ADR-0047, ticket nsh-base-components/02.
//!
//! `popover_at` is the one builder for a floating card that hangs under an element of ours (a `▾`, a field) and
//! closes on Escape or a press outside. The caller keeps its own open signal: the card is built inside a
//! `when(open, ..)` as before (its keys are registered then), and `close` is what the `Popover` asks when the
//! user leaves it. The look stays the card's own (`dialog_surface`-like views): the `Popover` has none.

use crate::kit::*;
use crate::kit::row_focus::focus_shown;
use crate::kit::tokens::AppTheme;
use nsh_core::element::{Answer, StyleRefinement};
use nsh_core::element::desktop::{MenuItem, popup_menu, popup_menu_at};
use nsh_base::theme;
use nsh_base::{OpenChangeReason, PopoverElement, PopoverEvent, popover};
use nsh_core::overlay::{Align, Placement};
use nsh_core::prelude::*;

/// Shows a native menu of `items` at `at` (the window's coordinates), or at the pointer: one closed when it closes.
/// Under `root`, the window's owner (`Ws::root`): nsh closes a menu whose owner goes, and a row or a tab is made
/// again while its menu is up (a Live file grows, an agent's call ends). So an item outlives what it was opened on:
/// it holds an id, not a place in a list, nor a signal of the view.
pub(crate) fn native_menu(root: Owner, items: Vec<MenuItem>, at: Option<Point<Points>>) -> Answer<()> {
    root.run(|| match at {
        Some(at) => popup_menu_at(items, at),
        None => popup_menu(items),
    })
}

/// A card of ours as a `Popover` placed against `anchor`, open while it is mounted.
pub(crate) fn popover_at(anchor: &ElementRef, placement: Placement, align: Align, offset: f32, close: impl Fn() + 'static, card: impl IntoElement) -> PopoverElement {
    popover_on(anchor, placement, align, offset, move |e| {
        if let PopoverEvent::OpenChange(false, _) = e {
            close();
        }
    })
    .child(card)
}

fn popover_on(anchor: &ElementRef, placement: Placement, align: Align, offset: f32, event: impl Fn(&PopoverEvent) + 'static) -> PopoverElement {
    popover().open(|| Some(true)).anchor(*anchor).placement(placement).align(align).offset(Points(offset)).on_open_change(move |e: &PopoverEvent| event(e))
}

/// How the user left a [`question_at`] without pressing one of its buttons.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Left {
    /// Escape.
    Escape,
    /// A press outside, which goes on to what is under it: do not move the keyboard focus.
    Outside,
}

/// A question at the control that asks it (ADR-0054): `card` (a [`question_card`]) hangs from `anchor`, and `keep`,
/// the button that changes nothing, takes the keyboard focus, so Enter is the safe answer. `leave` is Escape or a
/// press outside, told once. Put it in a `when`: it is open while it is mounted.
pub(crate) fn question_at(anchor: &ElementRef, placement: Placement, align: Align, keep: ElementRef, leave: impl Fn(Left) + 'static, card: impl IntoElement) -> PopoverElement {
    let left = std::cell::Cell::new(false);
    let leave: std::rc::Rc<dyn Fn(Left)> = std::rc::Rc::new(move |how| {
        if !left.replace(true) {
            leave(how);
        }
    });
    let escape = leave.clone();
    // The app's own Escape (`lib.rs`) would hear the key before the popover.
    on_key_with("escape", KeyOptions { when: nsh_core::keymap::When::Always, ..KeyOptions::default() }, move |_| escape(Left::Escape));
    focus_shown(keep);
    popover_on(anchor, placement, align, sp::XS, move |e| {
        if let PopoverEvent::OpenChange(false, why) = e {
            leave(if *why == OpenChangeReason::PressOutside { Left::Outside } else { Left::Escape });
        }
    })
    .child(card)
}

/// A short note at the control it is about (ADR-0054), with at most one `button`: the next step. It floats, so
/// nothing moves, takes no keyboard focus, and screen readers hear it in turn. `close` is Escape, a press outside
/// or, with no button, its time. Put it in a `when` beside the control: it goes with it. Do not say the same in the
/// status bar.
pub(crate) fn note_at(anchor: &ElementRef, placement: Placement, align: Align, id: &str, said: impl Into<SharedString>, button: Option<View>, close: impl Fn() + Clone + 'static) -> PopoverElement {
    let escape = close.clone();
    on_key_with("escape", KeyOptions { when: nsh_core::keymap::When::Always, ..KeyOptions::default() }, move |_| escape());
    if button.is_none() {
        let late = close.clone();
        set_timeout(NOTE_FOR, late);
    }
    popover_at(anchor, placement, align, sp::XS, close, note_card(id, said, button))
}
/// How long a note with nothing to press stays: as long as one in the status bar.
const NOTE_FOR: std::time::Duration = std::time::Duration::from_secs(6);

/// What a field being typed in says of itself, hung under `anchor` while the field is there. Being on top, it hears
/// Escape before the field does: `escape` is the field's own. A press outside is the field's blur.
pub(crate) fn hint_at(anchor: &ElementRef, id: &str, said: impl Into<SharedString>, escape: impl Fn() + 'static) -> PopoverElement {
    popover_on(anchor, Placement::Bottom, Align::Start, sp::XS, move |e| {
        if matches!(e, PopoverEvent::OpenChange(false, why) if *why != OpenChangeReason::PressOutside) {
            escape();
        }
    })
    .child(note_card(id, said, None))
}

/// The card of a note: its words, and its button on a line of their own.
fn note_card(id: &str, said: impl Into<SharedString>, button: Option<View>) -> View {
    popover_card(size::DIALOG_SM)
        .test_id(id)
        .on_press(|| {})
        .accessibility_live_region(|| nsh_core::LiveRegion::Polite)
        .child(view().px_2p5().py_1().gap_1p5().child(note(said.into(), NoteTone::Muted)).children(button.map(|b| view().flex_row().child(b))))
}

/// The card of a [`question_at`]: the question, what it is about, and its buttons.
pub(crate) fn question_card(id: &str, question: impl Into<SharedString>, about: Vec<View>, buttons: Vec<View>) -> View {
    let question: SharedString = question.into();
    popover_card(size::DIALOG_SM)
        .role(AccessibilityRole::Dialog)
        .label(question.clone())
        .test_id(id)
        .on_press(|| {})
        .child(view().px_2p5().py_1().gap_1p5().child(ui(question).whitespace_normal().font_weight(FontWeight::MEDIUM)).children(about).child(dialog_foot(buttons).flex_wrap()))
}

/// The bubble of every tooltip: an `nsh_base::Tooltip` (grace period, shown for keyboard focus too)
/// with the app's dark look. Give it children; `tip` and `tip_live` are one-line versions.
pub(crate) fn tip_bubble() -> nsh_base::TooltipElement {
    nsh_base::tooltip().px_2().py_1().rounded_md().bg(theme().foreground)
}

/// A dark tooltip of one line.
pub(crate) fn tip(t: impl Into<SharedString>) -> nsh_base::TooltipElement {
    tip_live(t.into())
}

/// A dark tooltip of one line whose text follows a signal.
pub(crate) fn tip_live(t: impl IntoReactive<SharedString>) -> nsh_base::TooltipElement {
    tip_bubble().child(ui(t).text_xs().text_color(theme().background))
}

/// A dark tooltip with the whole of a text that the page cuts: it wraps.
pub(crate) fn tip_wrapped(t: impl IntoReactive<SharedString>) -> nsh_base::TooltipElement {
    tip_bubble().max_w(px(TIP_WRAP_W)).child(ui(t).whitespace_normal().text_xs().text_color(theme().background))
}
const TIP_WRAP_W: f32 = 420.0; // token-ok: a reading width for a tooltip

/// A dark tooltip that is a small card of values: one width, so it does not jump as they come.
pub(crate) fn peek_bubble() -> nsh_base::TooltipElement {
    tip_bubble().w(px(PEEK_W))
}
const PEEK_W: f32 = 260.0; // token-ok: the width of a card of values

// ----- menus on nsh_base::Menu / ContextMenu (ADR-0047, review ticket reuse-review/02) -----------------------------
//
// nsh-base's `Menu` (a trigger opens it) and `ContextMenu` (a right click on its trigger) give the arrow keys,
// Return, Escape, a press outside, typeahead and the `menu` role; they have no look. The popup is the card the app
// always drew (width, 1px border, background); the rows are `menu_row` (label, key hint, danger red, bold default).
// An item chosen closes the menu, and the menu reports that as `OpenChange(false, _)`: callers clear their own
// "which menu is open" state there, not in the item.
// Gap: a `Menu` hangs from its trigger. A menu at the pointer is a `ContextMenu` on the thing right-clicked; a
// controlled `Menu` cannot open at an arbitrary point.

use nsh_base::{MenuItemElement, MenuSeparatorElement, menu_item, menu_separator};

/// The look of the popup of a menu (`.popup_style(menu_popup_style(w))`): its width, corners, border and ground. It clips to its
/// corners, so a row's ground runs edge to edge, the first and the last one included.
pub(crate) fn menu_popup_style(w: f32) -> impl Fn(StyleRefinement) -> StyleRefinement + Clone + 'static {
    move |s| s.w(px(w)).rounded_lg().overflow_hidden().border_1().border_color(theme().border).bg(theme().background)
}

/// The width of a left dock ▾ menu (and of Quick Connect's card): room for the
/// longest item ("Import from ~/.ssh/config…") and its hint.
pub(crate) const MENU_CARD_W: f32 = 234.0;

/// The width of a popover that asks to confirm: room for a sentence on three lines.
pub(crate) const CONFIRM_CARD_W: f32 = 260.0; // token-ok: a reading width for a popover

/// The column the items of a menu stand in: no padding (the rows meet the border), and the id tests look for.
pub(crate) fn menu_list(id: &str) -> View {
    view().test_id(id)
}

/// A line between groups of items.
pub(crate) fn menu_sep() -> MenuSeparatorElement {
    menu_separator().h(px(1.0)).mx_1p5().my_1().bg(theme().line_soft())
}

/// The row every kind of item stands on: its height and padding, the ground of the one with the keyboard focus (the pointer
/// gives the focus to the row it moves over, so one row is lit, never two) and its ring while the keyboard moves it,
/// what screen readers call it, and what choosing it runs. Each kind adds its own children.
fn menu_item_base(label: SharedString, id: &str, go: impl Fn() + 'static) -> MenuItemElement {
    let ground = |s: StyleRefinement| s.bg(crate::kit::colors::fg_over(alpha::HOVER_OVERLAY));
    menu_item()
        .flex_row()
        .items_center()
        .h(px(size::text_h(size::ROW_H)))
        .gap_2()
        .px_2p5()
        .focus(ground)
        .focus_visible(crate::kit::focus_ring_inside)
        .active(|s| s.bg(crate::kit::colors::fg_over(alpha::PRESSED_OVERLAY)))
        .disabled_style(|s| s.bg(crate::kit::no_ground()))
        .accessibility_label(label)
        .test_id(id)
        .on_select(go)
}

/// An item of a menu: its label, then a key hint at the end. `danger` paints it red (and tells screen readers it is
/// destructive); `bold` is the default one (what a double click does). `go` runs when it is chosen.
pub(crate) fn menu_row(label: impl Into<SharedString>, key: impl Into<SharedString>, danger: bool, bold: bool, id: &str, go: impl Fn() + 'static) -> MenuItemElement {
    let label: SharedString = label.into();
    let mut l = ui(label.clone()).flex_1().text_color(if danger { theme().destructive } else { theme().foreground });
    if bold {
        l = l.font_weight(FontWeight::SEMIBOLD);
    }
    menu_item_base(label, id, go)
        .destructive(danger)
        .disabled_style(|s| s.opacity(alpha::DISABLED))
        .child(l)
        .child(mono(key.into()).text_xs().text_color(theme().faint()))
}

/// [`menu_row`] with a second line that says what it does; screen readers hear it too.
/// Until ticket 11's callers are moved, only the Widget Book calls it.
#[cfg_attr(not(debug_assertions), allow(dead_code))]
pub(crate) fn menu_row_with(label: impl Into<SharedString>, description: impl Into<SharedString>, key: impl Into<SharedString>, danger: bool, bold: bool, id: &str, go: impl Fn() + 'static) -> MenuItemElement {
    let label: SharedString = label.into();
    let description: SharedString = description.into();
    let mut l = ui(label.clone()).text_color(if danger { theme().destructive } else { theme().foreground });
    if bold {
        l = l.font_weight(FontWeight::SEMIBOLD);
    }
    menu_item_base(label, id, go)
        .h(px(size::text_h(size::LINE_SM + size::LINE_XS + sp::XS)))
        .destructive(danger)
        .disabled_style(|s| s.opacity(alpha::DISABLED))
        .accessibility_description(description.clone())
        .child(view().flex_1().min_w(px(0.0)).child(l).child(ui(description).truncate().text_xs().text_color(theme().faint())))
        .child(mono(key.into()).text_xs().text_color(theme().faint()))
}

/// A checkable item (a setting the menu shows): `on` is the app's value, `go` flips it. The menu stays open, as the
/// Columns menu always did. The mark is drawn here (a box with a tick, as the kit's checkbox), not a second Checkbox
/// component: the item is the one control for the keyboard and screen readers.
pub(crate) fn menu_check_row(label: impl Into<SharedString>, on: impl Fn() -> bool + Clone + 'static, id: &str, go: impl Fn() + 'static) -> MenuItemElement {
    let label: SharedString = label.into();
    let (a, b, c) = (on.clone(), on.clone(), on.clone());
    let mark = view()
        .w(px(size::ICON))
        .h(px(size::ICON))
        .flex_none()
        .rounded_sm()
        .border_1()
        .items_center()
        .justify_center()
        .border_color(move || if a() { theme().primary } else { theme().input })
        .bg(move || if b() { theme().primary } else { theme().background })
        .child(icon(nsh_icon_lucide::Lucide::Check, size::ICON - sp::XS).text_color(theme().background).opacity(move || if c() { 1.0 } else { 0.0_f32 }));
    menu_item_base(label.clone(), id, go)
        .checked(move || Some(on()))
        .close_on_select(false)
        .child(mark)
        .child(ui(label).flex_1().text_color(theme().foreground))
}

/// About the characters a choice's label holds before it may be cut in a menu.
const MENU_LABEL_FITS: usize = 32;

/// One choice of a menu (`MenuItemRadio`): a tick when `on` (its slot is always there), the label, then the hint.
/// Off (`!enabled`) it is dimmed and cannot be chosen; the hint says why.
pub(crate) fn menu_choice_row(label: impl Into<SharedString>, hint: impl Into<SharedString>, on: bool, enabled: bool, id: &str, go: impl Fn() + 'static) -> MenuItemElement {
    let label: SharedString = label.into();
    let hint: SharedString = hint.into();
    let mut tick = view().w(px(size::ICON_SM));
    if on {
        tick = tick.child(icon(nsh_icon_lucide::Lucide::Check, size::ICON_SM).text_color(theme().primary));
    }
    let mut name = ui(label.clone()).flex_shrink(1.0).min_w(px(0.0)).truncate().text_xs().text_color(if enabled { theme().foreground } else { theme().ghost() });
    // A label long enough to be cut: the whole of it on hover (screen readers have it as the item's name).
    if label.chars().count() > MENU_LABEL_FITS {
        name = name.tooltip(tip_wrapped(label.to_string()));
    }
    menu_item_base(label, id, go)
        .role(AccessibilityRole::MenuItemRadio)
        .checked(move || Some(on))
        .disabled(!enabled)
        .accessibility_description(hint.clone())
        .child(tick)
        .child(name)
        .child(ui(hint).flex_1().min_w(px(0.0)).truncate().text_xs().text_color(theme().faint()))
}
