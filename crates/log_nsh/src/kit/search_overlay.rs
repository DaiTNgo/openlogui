//! The search overlay (Command Palette, Theme list, Font list): its card, the field bar, the rows and their
//! headings, and the foot with its keys. Colors are read on each change: the Theme list previews other Themes
//! while it is open.

use nsh_base::theme;
use nsh_core::prelude::*;
use nsh_icon::Icon;
use crate::kit::rows::{RowSize, list_row};
use crate::kit::tokens::AppTheme;
use crate::kit::{DIALOG_MAX_H, FIELD_BAR_H, cap, icon, mono, spacer, sp, ui};
use crate::size;

/// The height of an [`overlay_head`], for a list that works out where to scroll.
pub(crate) const OVERLAY_HEAD_H: f32 = size::LINE_LG;

/// The widest the note beside the field gets, so the field keeps its room.
const NOTE_MAX_W: f32 = 220.0; // token-ok: the search overlay's own width
/// The widest an [`overlay_detail`] gets, so the row's name keeps its room.
const DETAIL_MAX_W: f32 = 260.0; // token-ok: the search overlay's own width

/// The overlay's card, `width` pt wide: put it in a `dialog`.
pub(crate) fn overlay_card(width: f32) -> View {
    view()
        .w(px(width))
        .max_h(px(DIALOG_MAX_H))
        .rounded_lg()
        .border_1()
        .border_color(move || theme().sep())
        .bg(move || theme().background)
        .overflow_hidden()
        // A press on the card must not reach the scrim.
        .on_press(|| {})
}

/// The bar of the field to type in: `glyph`, the `field` (a `bare_field`), and a `note` at the end,
/// cut short when it is long.
pub(crate) fn overlay_field(glyph: Option<Icon>, field: Input, note: Option<Text>) -> View {
    let mut bar = view()
        .h(px(FIELD_BAR_H))
        .flex_none()
        .flex_row()
        .items_center()
        .gap_2()
        .pl_3p5()
        .pr_3()
        .border_b(px(1.0))
        .border_color(move || theme().line_soft());
    if let Some(glyph) = glyph {
        bar = bar.child(icon(glyph, size::ICON).text_color(move || theme().faint()));
    }
    // Larger text than a form's.
    bar = bar.child(field.text_sm());
    match note {
        Some(note) => bar.child(note.max_w(px(NOTE_MAX_W)).truncate().text_xs().text_color(move || theme().faint())),
        None => bar,
    }
}

/// The heading of a group of rows.
pub(crate) fn overlay_head(label: impl IntoReactive<SharedString>) -> View {
    view().h(px(OVERLAY_HEAD_H)).flex_none().justify_end().pb_1().px_3p5().child(cap(label))
}

/// A row of the list, chosen while `selected` (the arrow keys move it, and screen readers hear it). `name`
/// takes what is left; put [`overlay_tag`]s and buttons after it. `indent` sets it under the row before it.
/// `id` is its test id.
pub(crate) fn overlay_row(id: impl AsRef<str>, name: Text, indent: bool, selected: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View {
    let mut row = list_row(id.as_ref()).size(RowSize::Large).rounded().selected(selected).on_press(press);
    if indent {
        row = row.child(view().w(px(sp::LG)).flex_none());
    }
    row.child(name.flex_1().min_w(px(0.0)).truncate().text_sm())
}

/// An [`overlay_row`] that starts with an icon: an object found by its name.
pub(crate) fn overlay_icon_row(id: impl AsRef<str>, glyph: Icon, name: Text, selected: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View {
    let row = list_row(id.as_ref()).size(RowSize::Large).rounded().selected(selected).on_press(press);
    row.child(icon(glyph, size::ICON_SM).text_color(move || theme().faint())).child(name.flex_1().min_w(px(0.0)).truncate().text_sm())
}

/// A faint word after a row's name: where it comes from, what is special about it.
pub(crate) fn overlay_tag(t: impl IntoReactive<SharedString>) -> Text {
    ui(t).text_xs().text_color(move || theme().faint())
}

/// An [`overlay_tag`] that may be long (a folder, a Device's path): cut with "…" before the name is.
pub(crate) fn overlay_detail(t: impl IntoReactive<SharedString>) -> Text {
    overlay_tag(t).max_w(px(DETAIL_MAX_W)).truncate()
}

/// A strip between the list and the foot (a sample of what is under the cursor).
pub(crate) fn overlay_strip(content: impl IntoElement) -> View {
    view().flex_none().px_3().py_1p5().border_t(px(1.0)).border_color(move || theme().line_soft()).child(content)
}

/// The foot: each of `keys` with what it does, and `end` at the right.
pub(crate) fn overlay_foot(keys: &[(&'static str, &'static str)], end: Option<Text>) -> View {
    let mut foot = view()
        .flex_none()
        .flex_row()
        .items_center()
        .gap_3p5()
        .px_3()
        .py_1p5()
        .border_t(px(1.0))
        .border_color(move || theme().line_soft());
    for &(key, does) in keys {
        foot = foot.child(view().flex_row().gap_1().child(mono(key).text_xs().text_color(move || theme().faint())).child(overlay_tag(does)));
    }
    match end {
        Some(end) => foot.child(spacer()).child(end.text_xs().text_color(move || theme().faint())),
        None => foot,
    }
}
