//! Device Files: the quick Filter field.

use crate::devices::files::FILTER_W;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use nsh_base::theme;
use nsh_core::element::input;
use nsh_icon_lucide::Lucide;

/// The quick Filter, open in the path row where its button was: narrows
/// the list to names holding what is typed; × or Esc closes it.
pub(super) fn filter_field(w: Ws, name: &str) -> View {
    let devs = w.dev;
    let n = name.to_string();
    let text_sig = signal(devs.rt_with(&n, |rt| rt.filter.clone().unwrap_or_default()));
    let (n1, n2, n3, n4) = (n.clone(), n.clone(), n.clone(), n.clone());
    view()
        .w(px(FILTER_W))
        .max_w(percentage(0.45))
        .flex_none()
        .h(px(size::ROW_H))
        .flex_row()
        .items_center()
        .gap_1()
        .pl_1p5()
        .rounded_md()
        .border_1()
        .border_color(theme().primary_border())
        .bg(theme().background)
        .child(icon(Lucide::Search, size::ICON_SM).text_color(theme().muted_foreground))
        .child(
            input()
                .flex_1()
                .min_w(px(0.0))
                .h(px(size::ROW_H - 2.0))
                .font_family(crate::kit::mono_family())
                .text_xs()
                .placeholder("Filter names")
                .label("Shows only the names holding this, any case. Esc closes it.")
                .value(text_sig)
                .auto_focus(true)
                .on_focus(move || crate::devices::set_list_focus(devs, &n3, false))
                .on_change(move |s: &str| {
                    text_sig.set(s.to_string());
                    devs.update(&n1, |rt| rt.filter = Some(s.to_string()));
                })
                .on_key_press(move |k: &str| {
                    if k.eq_ignore_ascii_case("escape") {
                        devs.update(&n2, |rt| rt.filter = None);
                    }
                })
                .test_id("dev-files-filter"),
        )
        .child(
            box_btn(size::BTN_SM, size::BTN_SM).rounded_md()
                .label("Close the Filter")
                .test_id("dev-files-filter-close")
                .on_press(move || devs.update(&n4, |rt| rt.filter = None))
                .child(icon(Lucide::X, size::ICON_SM).text_color(theme().muted_foreground)),
        )
}
