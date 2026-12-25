//! Chips and pills: a status chip, a removable chip, a count over a button.

use nsh_base::{button, theme};
use nsh_core::element::ComponentBuilder;
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;
use crate::kit::alpha;
use crate::kit::colors;
use crate::kit::focus_ring;
use crate::kit::icon;
use crate::kit::ui;
use crate::size;

/// A compact status or tag chip (`rounded_md`, `px_1p5()`, `text_xs()`) in `fg` on `bg`.
pub(crate) fn chip(text_: impl IntoReactive<SharedString>, fg: impl Into<AdaptiveColor>, bg: impl Into<AdaptiveColor>) -> View {
    view()
        .h(px(size::text_h(size::BADGE_H)))
        .flex_none()
        .flex_row()
        .items_center()
        .justify_center()
        .px_1p5()
        .rounded_md()
        .bg(bg.into())
        .child(ui(text_).text_xs().text_color(fg.into()))
}

/// A count over the top right corner of a button: it takes no room and no press, and shows nothing
/// at 0. The button's own name says the count to screen readers.
pub(crate) fn count_badge(count: impl Fn() -> usize + 'static, id: &'static str) -> View {
    let n = computed(count);
    view().absolute().top(px(0.0)).right(px(0.0)).pointer_events(PointerEvents::None).child(when(
        move || n.get() > 0,
        move || {
            view()
                .h(px(size::text_h(size::COUNT_BADGE_H)))
                .min_w(px(size::text_h(size::COUNT_BADGE_H)))
                .flex_row()
                .items_center()
                .justify_center()
                .px_0p5()
                .rounded_full()
                .bg(theme().primary)
                .test_id(id)
                .child(ui(move || SharedString::from(n.get().to_string())).text_xs().text_color(theme().background))
        },
    ))
}

/// The muted pill alone (a tag, a chosen value).
fn pill(content: impl IntoElement) -> View {
    view().flex_row().items_center().gap_1().h(px(size::text_h(size::BTN_SM))).px_2().rounded_full().bg(theme().muted).child(content)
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
            .active(|s| s.bg(colors::fg_over(alpha::PRESSED_OVERLAY)))
            .focus_visible(focus_ring),
        remove_label.into(),
    )
    .test_id(remove_id.as_ref())
    .on_press(remove)
    .child(icon(Lucide::X, size::ICON_XS).text_color(theme().muted_foreground));
    pill(content).child(x)
}
