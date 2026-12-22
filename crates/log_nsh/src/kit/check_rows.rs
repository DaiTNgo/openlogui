//! Rows with a switch or a tick: the row takes the pointer press, the component the keyboard (one Tab stop).

use nsh_base::theme;
use nsh_core::prelude::*;
use std::rc::Rc;
use nsh_icon_lucide::Lucide;
use crate::kit::Press;
use crate::kit::row_focus::Held;
use crate::kit::Tick;
use crate::kit::tick_in_row;
use crate::kit::press_of;
use crate::kit::run_of;
use crate::kit::switch_in_row;

/// A row with a switch before `content`; `label` is what screen readers say of the switch.
pub(crate) fn switch_row(on: bool, label: impl Into<SharedString>, id: &str, press: impl Fn() + 'static, content: impl IntoElement) -> View {
    let press = press_of(press);
    row(id, &press, switch_in_row(on, label, &press), content)
}

/// A row with a tick box before `content`; `label` is what screen readers say of the box.
pub(crate) fn tick_row(on: bool, label: impl Into<SharedString>, id: &str, press: impl Fn() + 'static, content: impl IntoElement) -> View {
    tick_row_live(move || (on, theme().primary, Lucide::Check), label, id, None, press, content)
}

/// [`tick_row`] of a list whose rows stay while their ticks change: `look` (ticked, color, mark) follows a signal, so
/// the box keeps the keyboard focus. `held`: the list's focus recovery (`RowFocus::hold`), where a press can remove the row.
pub(crate) fn tick_row_live(look: impl Fn() -> Tick + 'static, label: impl Into<SharedString>, id: &str, held: Option<Held>, press: impl Fn() + 'static, content: impl IntoElement) -> View {
    let press = press_of(press);
    row(id, &press, tick_in_row(Rc::new(look), label, held, &press), content)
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
