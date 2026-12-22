//! Text fields, the box of a field and the trigger of a dropdown.

use nsh_base::theme;
use nsh_core::element::input;
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;
use std::rc::Rc;
use crate::kit::tokens::AppTheme;
use crate::kit::icon;
use crate::kit::mono_family;
use crate::kit::sans;
use crate::kit::size;

/// A text field of a form, in mono.
pub(crate) fn field() -> Input {
    boxed(size::SMALL_BAR_H)
}

/// [`field`] as high as a row (Settings).
pub(crate) fn field_sm() -> Input {
    boxed(size::ROW_H)
}

fn boxed(height: f32) -> Input {
    input()
        .h(px(height))
        .px_2()
        .rounded_md()
        .border_1()
        .border_color(theme().border)
        .bg(theme().background)
        .font_family(mono_family())
        .text_xs()
        .focus(|s| s.border_color(theme().ring))
}

/// A field inside a box that draws the edge.
pub(crate) fn bare_field() -> Input {
    input().flex_1().min_w(px(0.0)).font_family(sans()).text_xs()
}

/// What a form says about a [`field`].
pub(crate) trait FieldLook {
    /// The edge in the error color while `bad`, focused or not.
    fn error_when(self, bad: impl Fn() -> bool + 'static) -> Self;
    /// For words, not code: the sans font.
    fn words(self) -> Self;
}

impl FieldLook for Input {
    fn error_when(self, bad: impl Fn() -> bool + 'static) -> Self {
        let bad = Rc::new(bad);
        let focused = bad.clone();
        self.border_color(move || if bad() { theme().error_edge() } else { theme().border })
            .focus(move |s| s.border_color(move || if focused() { theme().error_edge() } else { theme().ring }))
    }

    fn words(self) -> Self {
        self.font_family(sans())
    }
}

/// A field's box around what is in it, ringed while `focused`; the child inputs are not rebuilt.
pub(crate) fn field_box_on(focused: impl Fn() -> bool + 'static) -> View {
    view()
        .h(px(size::FIELD_H))
        .flex_row()
        .items_center()
        .gap_1()
        .px_2()
        .rounded_lg()
        .border_1()
        .border_color(move || if focused() { theme().ring } else { theme().border })
        .bg(theme().background)
}

/// The box of a dropdown: `value` and a chevron. It takes no press of its own: it is the trigger
/// given to nsh-base `Select` or `Menu`.
pub(crate) fn select_trigger(value: impl IntoElement, id: impl AsRef<str>, width: Option<f32>, bad: impl Fn() -> bool + 'static) -> View {
    let bad = Rc::new(bad);
    let focused = bad.clone();
    let v = view()
        .flex_row()
        .items_center()
        .h(px(size::SMALL_BAR_H))
        .px_2()
        .gap_1p5()
        .rounded_md()
        .border_1()
        .border_color(move || if bad() { theme().error_edge() } else { theme().border })
        .focus_visible(move |s| s.border_color(move || if focused() { theme().error_edge() } else { theme().ring }))
        .bg(theme().background)
        .cursor_pointer()
        .test_id(id.as_ref())
        .child(view().flex_grow(1.0).min_w(px(0.0)).flex_row().items_center().gap_1p5().child(value))
        .child(icon(Lucide::ChevronDown, size::ICON_SM).text_color(theme().faint()));
    match width {
        Some(w) => v.w(px(w)),
        None => v,
    }
}
