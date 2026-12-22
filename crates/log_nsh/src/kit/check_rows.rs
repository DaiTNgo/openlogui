//! Rows with a switch or a tick: the row takes the pointer press, the component the keyboard (one Tab stop).

use nsh_base::theme;
use nsh_core::prelude::*;
use nsh_icon::Icon;
use nsh_icon_lucide::Lucide;
use crate::kit::Press;
use crate::kit::checkbox_in_row;
use crate::kit::press_of;
use crate::kit::run_of;
use crate::kit::switch_in_row;
use crate::size;

/// A row with a switch before `content`; `label` is what screen readers say of the switch.
pub(crate) fn switch_row(on: bool, label: impl Into<SharedString>, id: &str, press: impl Fn() + 'static, content: impl IntoElement) -> View {
    let press = press_of(press);
    row(id, &press, switch_in_row(on, label, &press), content)
}

/// A row with a tick box before `content`; `label` is what screen readers say of the box.
pub(crate) fn tick_row(on: bool, label: impl Into<SharedString>, id: &str, press: impl Fn() + 'static, content: impl IntoElement) -> View {
    tick_row_in(on, theme().primary, Lucide::Check, label, id, press, content)
}

/// [`tick_row`] with its own color and mark (the Filter's Hide).
pub(crate) fn tick_row_in(on: bool, color: impl Into<AdaptiveColor>, mark: Icon, label: impl Into<SharedString>, id: &str, press: impl Fn() + 'static, content: impl IntoElement) -> View {
    let press = press_of(press);
    row(id, &press, checkbox_in_row(on, size::ICON, color, mark, label, &press), content)
}

/// The row is not a Tab stop and has no role of its own: the component inside is both.
fn row(id: &str, press: &Press, control: View, content: impl IntoElement) -> View {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .cursor_pointer()
        .focusable(false)
        .test_id(id)
        .on_press(run_of(press))
        .child(control)
        .child(content)
}
