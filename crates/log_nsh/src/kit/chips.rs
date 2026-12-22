//! Chips and pills: a status chip, a removable chip.

use nsh_base::{button, theme};
use nsh_core::element::ComponentBuilder;
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;
use crate::kit::icon;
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

/// The muted pill alone (a tag, a chosen value).
fn pill(content: impl IntoElement) -> View {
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
