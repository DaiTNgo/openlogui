//! Drag-to-resize parts: the strip of a resize handle and the guide line of a drag (the Column Header's, the Otel Tab's splitters).

use nsh_base::theme;
use nsh_core::prelude::*;
use crate::kit::ui;
use crate::size;

/// A handle's strip, wide enough to take, and the line in its middle that
/// shows under the pointer and while held (like a splitter's, `bottom::dnd`).
pub(crate) const HANDLE_W: f32 = 6.0;
const HANDLE_LINE: f32 = 2.0;
/// The guide line that follows the pointer while a handle is held.
const GUIDE_W: f32 = 2.0;

/// The strip of a resize handle, shared by every guide-line resize (the Column
/// Header's, the Otel Tab's splitters): `HANDLE_W` wide over the full height of
/// its parent, the col-resize pointer, and a thin line in its middle that shows
/// under the pointer and while `held`. The caller places it (`left`/`right`)
/// and adds label, test id and the touch handler.
pub(crate) fn strip(held: impl Fn() -> bool + 'static) -> View {
    let hover = signal(false);
    let inset = (HANDLE_W - HANDLE_LINE) / 2.0;
    let line = view()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .left(px(inset))
        .w(px(HANDLE_LINE))
        .bg(move || if hover.get() || held() { theme().primary } else { rgba(0).into() });
    view()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .w(px(HANDLE_W))
        .cursor(Cursor::ColResize)
        .on_mouse_enter(move |_: &MouseEvent| hover.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hover.set(false))
        .child(line)
}

/// The guide line of a drag: `GUIDE_W` wide, centered at `x` (in the content
/// of the view it covers, which must be `relative`), never taking the pointer,
/// with a label under the header (`label_top` from the top) that says the
/// width it stands for, "N px". The caller shows it only while a drag is held.
pub(crate) fn guide_line(id: &str, x: impl Fn() -> f32 + 'static, label_top: f32, value: impl Fn() -> f32 + 'static) -> View {
    let label = view()
        .absolute()
        .left_1p5()
        .top(px(label_top))
        .h(px(size::BADGE_H))
        .px_1p5()
        .flex_row()
        .items_center()
        .rounded_md()
        .bg(theme().background)
        .test_id(&format!("{id}-label"))
        .child(ui(move || SharedString::from(format!("{} px", value().round() as i64))).text_xs().text_color(theme().primary));
    view()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .left(move || Length::from(px(x() - GUIDE_W / 2.0)))
        .w(px(GUIDE_W))
        .bg(theme().primary)
        .pointer_events(PointerEvents::None)
        .test_id(id)
        .child(label)
}
