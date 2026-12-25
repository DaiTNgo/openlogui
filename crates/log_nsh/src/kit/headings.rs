//! Headings of sections and dialogs, and controls with their labels.

use nsh_base::theme;
use nsh_core::prelude::*;
use crate::kit::ui;
use crate::kit::size;

/// A form's section heading.
pub(crate) fn heading(t: impl IntoReactive<SharedString>) -> Text {
    ui(t).text_sm().font_weight(FontWeight::SEMIBOLD).text_color(theme().foreground)
}

/// A dialog's title: the look of [`heading`].
pub(crate) fn dialog_title(t: impl IntoReactive<SharedString>) -> Text {
    heading(t)
}

/// The head of a dialog whose content scrolls or splits under it: the title, `what` it is for, and a line below.
/// The pair of `dialog_foot_bar`.
pub(crate) fn dialog_head(title: impl IntoReactive<SharedString>, what: Option<&'static str>) -> View {
    let v = view().flex_none().px_6().py_2p5().border_b(px(1.0)).border_color(theme().border).child(dialog_title(title));
    match what {
        Some(what) => v.child(crate::kit::note(what, crate::kit::NoteTone::Muted)),
        None => v,
    }
}

/// A [`heading`]'s line, with `action` at its end.
pub(crate) fn section_head(title: impl IntoReactive<SharedString>, action: Option<View>) -> View {
    let v = view().flex_row().items_center().justify_between().gap_2().child(heading(title));
    match action {
        Some(a) => v.child(a),
        None => v,
    }
}

/// A control with its label at the left, `label_w` wide.
pub(crate) fn labelled_row(label: impl IntoReactive<SharedString>, label_w: f32, control: impl IntoElement) -> View {
    view()
        .flex_row()
        .items_center()
        .min_h(px(size::text_h(size::SMALL_BAR_H)))
        .child(ui(label).w(px(label_w)).flex_none().text_xs().text_color(theme().muted_foreground))
        .child(view().flex_1().min_w(px(0.0)).child(control))
}

/// A control with its label over it; takes what is left of its row.
pub(crate) fn labelled(label: impl IntoReactive<SharedString>, control: impl IntoElement) -> View {
    view().flex_1().gap_1().child(ui(label).text_xs().text_color(theme().muted_foreground)).child(control)
}
