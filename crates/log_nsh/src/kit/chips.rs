//! Chips and pills: a status chip, a choice chip, an action pill, a removable chip.

use nsh_base::{button, theme, toggle};
use nsh_core::element::ComponentBuilder;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use nsh_icon_lucide::Lucide;
use std::rc::Rc;
use crate::kit::icon;
use crate::kit::pressable;
use crate::kit::ui;
use crate::size;

/// A compact status or tag chip (`rounded_md`, `px_1p5()`, `text_xs()`) in `fg` on `bg`.
pub(crate) fn chip(text_: impl IntoReactive<SharedString>, fg: impl Into<AdaptiveColor>, bg: impl Into<AdaptiveColor>) -> View {
    view()
        .h(px(size::BADGE_H))
        .flex_none()
        .flex_row()
        .items_center()
        .justify_center()
        .px_1p5()
        .rounded_md()
        .bg(bg.into())
        .child(ui(text_).text_xs().text_color(fg.into()))
}

/// A pill that is on or off. The box keeps the look; the nsh-base `Toggle` fills it and owns the press,
/// the keyboard focus and `pressed` for screen readers.
pub(crate) fn choice_chip(label: impl Into<SharedString>, id: impl AsRef<str>, on: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View {
    let on = Rc::new(on);
    let (on_border, on_bg, on_fg, on_pressed) = (on.clone(), on.clone(), on.clone(), on);
    view()
        .h(px(size::BTN_SM))
        .flex_none()
        .flex_row()
        .rounded_full()
        .border_1()
        .border_color(move || if on_border() { theme().primary_border() } else { theme().border })
        .bg(move || if on_bg() { theme().primary_soft() } else { theme().background })
        .child(
            toggle()
                .flex_row()
                .items_center()
                .justify_center()
                .px_2()
                .rounded_full()
                .cursor_pointer()
                .focus_visible(|s| s.bg(theme().accent))
                .pressed(move || on_pressed())
                .test_id(id.as_ref())
                .on_change(move |_: &bool| press())
                .child(ui(label.into()).text_xs().text_color(move || if on_fg() { theme().primary } else { theme().muted_foreground })),
        )
}

/// An accent pill that does one thing.
pub(crate) fn action_pill(label: impl Into<SharedString>, id: impl AsRef<str>, press: impl Fn() + 'static) -> View {
    pressable()
        .h(px(size::BTN_SM))
        .flex_none()
        .flex_row()
        .rounded_full()
        .border_1()
        .border_color(theme().primary_border())
        .bg(theme().primary_soft())
        .child(
            button()
                .flex_row()
                .items_center()
                .px_2()
                .rounded_full()
                .cursor_pointer()
                .focus_visible(|s| s.bg(theme().accent))
                .test_id(id.as_ref())
                .on_press(press)
                .child(ui(label.into()).text_xs().text_color(theme().primary_text())),
        )
}

/// The muted pill alone (a tag, a chosen value).
pub(crate) fn pill(content: impl IntoElement) -> View {
    view().flex_row().items_center().gap_1().h(px(size::BTN_SM)).px_2().rounded_full().bg(theme().muted).child(content)
}

/// A [`pill`] with a × after `content`; `remove_label` is what screen readers say of the ×.
pub(crate) fn removable_chip(content: impl IntoElement, remove_label: impl Into<SharedString>, remove_id: impl AsRef<str>, remove: impl Fn() + 'static) -> View {
    let x = ComponentBuilder::accessibility_label(
        button()
            .w(px(size::ICON))
            .h(px(size::ICON))
            .flex_none()
            .flex_row()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .focus_visible(|s| s.bg(theme().accent)),
        remove_label.into(),
    )
    .test_id(remove_id.as_ref())
    .on_press(remove)
    .child(icon(Lucide::X, size::ICON_XS).text_color(theme().muted_foreground));
    pill(content).child(x)
}
