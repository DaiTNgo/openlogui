//! The compact forms of a status bar's items (ADR-0050): text → dot, text → icon. A compact item keeps the
//! full form's label, tooltip and test id.

use super::*;
use nsh_base::theme;
use nsh_core::prelude::*;
use crate::kit::overlay::tip;
use crate::kit::tokens::AppTheme;

/// The width a slot keeps for an icon after its separator (a `vsep`, 1 pt and `mx_1p5`).
pub(crate) const BAR_ICON_SLOT_W: f32 = 13.0 + size::BTN_SM; // token-ok: the separator's own width

/// How much sooner than a status bar's left region its note shrinks.
pub(crate) const TOAST_SHRINK: f32 = 10_000.0; // token-ok: a flex weight
/// The note's `gap_2`, between its text and its buttons.
pub(crate) const TOAST_GAP: f32 = 8.0; // token-ok: what gap_2 is

/// A state as "dot + short text", cut with "…" when the bar has no room for all of it; while `compact`, the dot
/// alone, with the text as its label and tooltip. Make it again to change `color`.
pub(crate) fn bar_state(compact: Memo<bool>, text_: impl Fn() -> SharedString + Clone + 'static, color: AdaptiveColor, id: &'static str) -> View {
    view().flex_row().items_center().min_w(px(0.0)).flex_shrink(1.0).child(dynamic(move || {
        let text_ = text_.clone();
        if compact.get() {
            return view()
                .flex_none()
                .flex_row()
                .items_center()
                .justify_center()
                .w(px(size::BADGE_H))
                .h(px(size::BADGE_H))
                .child(dot(color, size::DOT))
                .label(text_.clone())
                .tooltip(tip(text_()))
                .test_id(id);
        }
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .min_w(px(0.0))
            .flex_shrink(1.0)
            .child(dot(color, size::DOT))
            .child(ui(text_).truncate().min_w(px(0.0)).flex_shrink(1.0).text_xs().text_color(theme().fg_2()).test_id(id))
    }))
}

/// A status that cannot be pressed, as its icon alone: `name` is its label and tooltip.
pub(crate) fn bar_mark(glyph: nsh_icon::Icon, name: &'static str, fg: impl Into<AdaptiveColor>, bg: impl Into<AdaptiveColor>, id: &'static str) -> View {
    view()
        .flex_none()
        .flex_row()
        .items_center()
        .justify_center()
        .w(px(size::BTN_SM))
        .h(px(size::BADGE_H))
        .rounded_md()
        .bg(bg.into())
        .child(icon(glyph, size::ICON_SM).text_color(fg.into()))
        .label(name)
        .tooltip(tip(name))
        .test_id(id)
}
