//! Button builders on the nsh-base `Button`: icon, bar, text, action and note buttons, and the hover grounds.

use nsh_base::{button, theme};
use nsh_core::element::ComponentBuilder;
use nsh_core::AccessibilityState;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use nsh_icon::Icon;
use std::rc::Rc;
use crate::kit::alpha;
use crate::kit::colors;
use crate::kit::icon;
use crate::kit::soft_ground;
use crate::kit::ui;
use crate::size;

/// The design's 24×24 icon button (`.ib`): pressed paints it accent on soft accent ground.
pub(crate) fn icon_btn(path: Icon, label: &'static str, id: &'static str, on: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View {
    icon_btn_with(path, label, id, on, None, press)
}

/// [`icon_btn`] of a button that opens a popup (a menu, a popover the app shows): screen readers hear
/// "has popup" and, by `open`, expanded or collapsed.
#[allow(dead_code)] // kit API
pub(crate) fn icon_btn_popup(path: Icon, label: &'static str, id: &'static str, on: impl Fn() -> bool + 'static, open: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View {
    icon_btn_with(path, label, id, on, Some(Rc::new(open)), press)
}

fn icon_btn_with(path: Icon, label: &'static str, id: &'static str, on: impl Fn() -> bool + 'static, open: Option<Rc<dyn Fn() -> bool>>, press: impl Fn() + 'static) -> View {
    let on = Rc::new(on);
    let (on_bg, on_sel, on_fg) = (on.clone(), on.clone(), on);
    // The box keeps the look (size, ground, hover); the nsh-base `Button` fills it and owns the press,
    // the keyboard focus and the state screen readers hear (`selected` while on).
    let b = button()
        .size_full()
        .flex_row()
        .items_center()
        .justify_center()
        .rounded_md()
        .cursor_pointer()
        .focus_visible(|s| s.bg(theme().accent))
        .selected(move || on_sel())
        .accessibility_label(label)
        .test_id(id);
    let b = match open {
        Some(open) => b.has_popup(true).expanded(move || Some(open())),
        None => b,
    };
    view()
        .w(px(size::BTN))
        .h(px(size::BTN))
        .flex_row()
        .rounded_md()
        .bg(move || soft_ground(on_bg()))
        .hover_bg()
        .child(b.on_press(press).child(icon(path, size::ICON).text_color(move || if on_fg() { theme().primary } else { theme().muted_foreground })))
}

/// A toggle of the status bar and the dock footers: no ground while on, only
/// the icon turns accent (off it is muted); a ground shows on hover only.
pub(crate) fn bar_btn(path: Icon, label: impl IntoReactive<SharedString>, id: &'static str, on: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View {
    bar_btn_with(path, label, id, on, None, press)
}

/// [`bar_btn`] of a button that opens a popup: see [`icon_btn_popup`].
#[allow(dead_code)] // kit API
pub(crate) fn bar_btn_popup(path: Icon, label: impl IntoReactive<SharedString>, id: &'static str, on: impl Fn() -> bool + 'static, open: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View {
    bar_btn_with(path, label, id, on, Some(Rc::new(open)), press)
}

fn bar_btn_with(path: Icon, label: impl IntoReactive<SharedString>, id: &'static str, on: impl Fn() -> bool + 'static, open: Option<Rc<dyn Fn() -> bool>>, press: impl Fn() + 'static) -> View {
    let on = Rc::new(on);
    let (on_sel, on_fg) = (on.clone(), on);
    // `label` is a reactive text here, so it goes through `ComponentBuilder`'s setter.
    let b = ComponentBuilder::accessibility_label(
        button()
            .size_full()
            .flex_row()
            .items_center()
            .justify_center()
            .rounded_md()
            .cursor_pointer()
            .focus_visible(|s| s.bg(theme().accent))
            .selected(move || on_sel()),
        label,
    )
    .test_id(id);
    let b = match open {
        Some(open) => b.has_popup(true).expanded(move || Some(open())),
        None => b,
    };
    view()
        .w(px(size::BTN))
        .h(px(size::BTN))
        .flex_row()
        .rounded_md()
        .hover_bg()
        .child(b.on_press(press).child(icon(path, size::ICON).text_color(move || if on_fg() { theme().primary } else { theme().muted_foreground })))
}

// ----- buttons --------------------------------------------------------------

/// The HOVER ground under the pointer, on anything that can be pressed.
pub(crate) trait HoverBg: Interactive {
    fn hover_bg(self) -> Self {
        self.hover(|s| s.bg(colors::fg_over(alpha::HOVER_OVERLAY)))
    }
}

impl<T: Interactive> HoverBg for T {}

/// The softer ground under the pointer, for the rows of a dense list.
pub(crate) trait HoverSoft: Interactive {
    fn hover_soft(self) -> Self {
        self.hover(|s| s.bg(colors::fg_over(alpha::SOFT_HOVER_OVERLAY)))
    }
}

impl<T: Interactive> HoverSoft for T {}

/// A row that may be selected, under the pointer: the selected ground one step
/// darker when it is (a selection keeps its tint), else HOVER.
pub(crate) fn row_hover_ground(selected: bool, selected_ground: impl Into<AdaptiveColor>) -> AdaptiveColor {
    if selected { colors::hovered(selected_ground.into()) } else { theme().accent }
}

/// The hover ground of a row that may be `on` (selected, painted `selected_ground`):
/// use it in place of `hover_bg()` on such a row, or the pointer turns the selection gray.
pub(crate) trait HoverRow: Interactive {
    fn hover_row(self, on: bool, selected_ground: impl Into<AdaptiveColor>) -> Self {
        let selected_ground = selected_ground.into();
        self.hover(move |s| s.bg(row_hover_ground(on, selected_ground)))
    }
}

impl<T: Interactive> HoverRow for T {}

/// The stronger ground under the pointer, for a button inside a row or tab
/// that already shows HOVER (`colors::hover_in_hover`).
pub(crate) trait HoverInHoverBg: Interactive {
    fn hover_in_hover_bg(self) -> Self {
        self.hover(|s| s.bg(colors::hover_in_hover()))
    }
}

impl<T: Interactive> HoverInHoverBg for T {}

/// A `w`×`h` button inside a row or tab: the pointer cursor, and the
/// stronger hover ground, so it shows over the row's own HOVER. The caller sets the corners.
pub(crate) fn inner_box_btn(w: f32, h: f32) -> View {
    view().cursor_pointer().hover_in_hover_bg().w(px(w)).h(px(h)).items_center().justify_center()
}

/// Something to press: the pointer cursor, and the HOVER ground under it.
pub(crate) fn pressable() -> View {
    view().cursor_pointer().hover_bg()
}

/// The trigger of a disclosure (the head row that folds and unfolds a section kept in an nsh-base `Collapsible`):
/// a button that says to screen readers whether its section is expanded or collapsed.
pub(crate) fn disclosure_trigger(head: View, open: impl Fn() -> bool + 'static) -> View {
    head.role(AccessibilityRole::Button).accessibility_state(move || AccessibilityState { expanded: Some(open()), ..AccessibilityState::default() })
}

/// The open items of an nsh-base `Accordion` (several at once) as it takes them, from the app's list of keys.
pub(crate) fn accordion_value(open: Signal<Vec<String>>) -> Memo<Vec<SharedString>> {
    computed(move || open.with(|o| o.iter().map(|k| SharedString::from(k.clone())).collect()))
}

/// The app's list of keys from the open items an `Accordion` reports.
pub(crate) fn accordion_keys(next: &[SharedString]) -> Vec<String> {
    next.iter().map(|k| k.to_string()).collect()
}

/// A `w`×`h` button with its icon or glyph in the middle; the caller sets the corners (`.rounded_md()`).
pub(crate) fn box_btn(w: f32, h: f32) -> View {
    pressable().w(px(w)).h(px(h)).items_center().justify_center()
}

/// A row to press (a menu item, a list row): its children side by side, centered across.
pub(crate) fn row_btn() -> View {
    pressable().flex_row().items_center()
}

/// A small inline accent text button ("↑ More above", "+ Add lines").
pub(crate) fn text_btn(label: impl IntoReactive<SharedString>, id: impl AsRef<str>, press: impl Fn() + 'static) -> View {
    text_btn_with(label, id, None, press)
}

/// [`text_btn`] of a button that opens a popup: see [`icon_btn_popup`].
#[allow(dead_code)] // kit API
pub(crate) fn text_btn_popup(label: impl IntoReactive<SharedString>, id: impl AsRef<str>, open: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View {
    text_btn_with(label, id, Some(Rc::new(open)), press)
}

fn text_btn_with(label: impl IntoReactive<SharedString>, id: impl AsRef<str>, open: Option<Rc<dyn Fn() -> bool>>, press: impl Fn() + 'static) -> View {
    let b = button()
        .flex_row()
        .items_center()
        .px_1p5()
        .py(px(1.0))
        .rounded_md()
        .cursor_pointer()
        .focus_visible(|s| s.bg(theme().accent))
        .test_id(id.as_ref());
    let b = match open {
        Some(open) => b.has_popup(true).expanded(move || Some(open())),
        None => b,
    };
    pressable().flex_row().rounded_md().child(b.on_press(press).child(ui(label).text_xs().text_color(theme().primary)))
}

/// A button of the status-bar note (Undo, or the note's action): the box of [`text_btn`], but `content` is its own
/// (the semibold label, the shortcut). `held(true / false)` tells the note the keyboard focus came to the button or
/// left it, so the note does not hide under it (WCAG 2.2.1).
pub(crate) fn note_btn(id: impl AsRef<str>, held: impl Fn(bool) + Clone + 'static, press: impl Fn() + 'static, content: impl IntoElement) -> View {
    let (on, off) = (held.clone(), held);
    // `Button` has no focus events: the wrapper tells the note the focus came and went.
    pressable().flex_none().flex_row().rounded_md().on_focus(move || on(true)).on_blur(move || off(false)).child(
        button()
            .flex_row()
            .gap_1p5()
            .items_center()
            .px_1p5()
            .py(px(1.0))
            .rounded_md()
            .cursor_pointer()
            .focus_visible(|s| s.bg(theme().accent))
            .test_id(id.as_ref())
            .on_press(press)
            .child(content),
    )
}

/// A 24 pt primary or secondary action button with an enabled flag: both
/// variants carry `.border_1()` so primary, secondary, hover and disabled states
/// share the exact same outer box and never shift by 2 pt.
pub(crate) fn action_btn_state(
    label: impl Into<SharedString>,
    id: impl AsRef<str>,
    primary: bool,
    enabled: bool,
    press: impl Fn() + 'static,
) -> View {
    let (bg_c, border_c, fg_c, hover_bg, hover_border) = if primary {
        (
            theme().primary,
            theme().primary,
            theme().background,
            theme().primary_hover(),
            theme().primary_hover(),
        )
    } else {
        (
            theme().background,
            theme().input,
            theme().foreground,
            theme().accent,
            theme().input,
        )
    };
    // The box keeps the look (both variants carry the border); the nsh-base `Button` fills it and owns the
    // press, the focus and `disabled` (no presses, no pointer cursor, dimmed for screen readers).
    let v = view()
        .h(px(size::BTN))
        .flex_none()
        .flex_row()
        .rounded_md()
        .border_1()
        .border_color(border_c)
        .bg(bg_c)
        .child({
            let b = button()
                .flex_row()
                .items_center()
                .justify_center()
                .px_2p5()
                .rounded_md()
                .focus_visible(|s| s.bg(hover_bg))
                .disabled(!enabled)
                .test_id(id.as_ref())
                .on_press(press)
                .child(ui(label.into()).text_color(fg_c).font_weight(FontWeight::MEDIUM));
            if enabled { b.cursor_pointer() } else { b }
        });
    if enabled {
        v.hover(move |s| s.bg(hover_bg).border_color(hover_border))
    } else {
        v.opacity(alpha::DISABLED)
    }
}

/// Enabled 24 pt primary (`primary == true`) or secondary (`false`) action button.
pub(crate) fn action_btn(
    label: impl Into<SharedString>,
    id: impl AsRef<str>,
    primary: bool,
    press: impl Fn() + 'static,
) -> View {
    action_btn_state(label, id, primary, true, press)
}

// ----- small look-alike buttons (cleanup ticket 04) ----------------------------

/// A small square icon button inside a row or tab (the dock's pin / more / close, a tab's ×): `box_px` square,
/// `rounded_md`, the stronger hover ground (it shows over the row's own HOVER). The nsh-base `Button` fills it
/// and owns the press, the keyboard focus and the label screen readers hear. A tooltip is added by the caller.
pub(crate) fn small_icon_btn(path: Icon, box_px: f32, icon_px: f32, color: impl Into<AdaptiveColor>, label: &'static str, id: impl AsRef<str>, press: impl Fn() + 'static) -> View {
    view()
        .w(px(box_px))
        .h(px(box_px))
        .flex_none()
        .flex_row()
        .rounded_md()
        .hover_in_hover_bg()
        .child(
            button()
                .size_full()
                .flex_row()
                .items_center()
                .justify_center()
                .rounded_md()
                .cursor_pointer()
                .focus_visible(|s| s.bg(theme().accent))
                .accessibility_label(label)
                .test_id(id.as_ref())
                .on_press(press)
                .child(icon(path, icon_px).text_color(color.into())),
        )
}

/// [`text_btn`] with the text in `color` (Save primary, Cancel muted, Delete destructive) and `py_0p5()`, the
/// box of the Log Formats page's buttons.
pub(crate) fn text_btn_in(label: &'static str, id: impl AsRef<str>, color: impl Into<AdaptiveColor>, press: impl Fn() + 'static) -> View {
    pressable().flex_row().rounded_md().child(
        button()
            .flex_row()
            .items_center()
            .px_1p5()
            .py_0p5()
            .rounded_md()
            .cursor_pointer()
            .focus_visible(|s| s.bg(theme().accent))
            .test_id(id.as_ref())
            .on_press(press)
            .child(ui(label).text_xs().text_color(color.into())),
    )
}

/// A small text button in the accent color.
pub(crate) fn accent_link(label: impl IntoReactive<SharedString>, id: String, press: impl Fn() + 'static) -> View {
    row_btn()
        .h(px(size::BTN_SM))
        .gap_1()
        .px_1p5()
        .rounded_md()
        .test_id(&id)
        .on_press(press)
        .child(ui(label).text_xs().text_color(theme().primary))
}
