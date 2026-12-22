//! The column headers above the rows.

use log_core::view_cols::{ViewCol};
use crate::kit::*;
use nsh_base::theme;
use nsh_core::element::desktop::{MenuItem, popup_menu_at};
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use crate::view::grid::COL_GUTTER;

/// The Column Header of the Main View (`id` "columns") or of the Bottom
/// View ("fp-columns"): the same columns, in the same order. A right click
/// on a column's header: "Hide column" (not on TIMESTAMP or MESSAGE),
/// "Auto-fit all columns" and "Columns…". Every column but MESSAGE has a
/// Column Resize Handle at its right edge (`col_resize`, test id
/// `<id>-resize-<key>`). "+N hidden" at its end while columns are switched off.
pub(crate) fn column_header(w: Ws, layout: &[ViewCol], hidden: usize, id: &'static str) -> View {
    let head = |name: String, tag: &'static str, w: Option<f32>| {
        let v = view()
            .h_full()
            .flex_row()
            .items_center()
            .gap_1()
            .px_2()
            .overflow_hidden()
            .border_r(px(1.0))
            .border_color(theme().cell_line())
            .child(cap(name).flex_shrink(1.0).min_w(px(0.0)).truncate())
            .child(text(tag).font_family(sans()).text_xs().text_color(theme().faint()));
        match w {
            Some(w) => v.w(px(w)).flex_none(),
            None => v.flex_1(),
        }
    };
    // The menu of a right click on the header of column `key` (`hideable`:
    // not TIMESTAMP or MESSAGE, which always show); its id `<id>-head-<key>`.
    let menu = move |v: View, key: String, hideable: bool| {
        v.test_id(&format!("{id}-head-{key}")).on_context_menu(move |e: &ContextMenuEvent| {
            let mut items = Vec::new();
            if hideable {
                let k = key.clone();
                items.push(MenuItem::new("Hide column").on_select(move || crate::view::actions::hide_column(w, &k)));
            }
            items.push(MenuItem::new("Auto-fit all columns").on_select(move || crate::view::columns::auto_fit_all(w)));
            items.push(MenuItem::new("Columns…").on_select(move || crate::spaces::show::show_panel(w, Panel::Columns)));
            let _ = popup_menu_at(items, e.page_position);
        })
    };
    let wd = w.widths.get();
    let mut h = view()
        .h(px(size::COL_HEADER_H))
        .flex_none()
        .flex_row()
        .bg(theme().sidebar)
        .border_b(px(1.0))
        .border_color(theme().border)
        .test_id(id)
        .child(view().w(px(COL_GUTTER)).flex_none());
    for c in layout {
        let tag = if matches!(c, ViewCol::Detected(_)) { "detected" } else { "" };
        let mut v = head(c.name(), tag, Some(wd.of(c)));
        if *c == ViewCol::Time {
            v = v.border_color(theme().border);
        }
        // The Column Resize Handle at the cell's right edge (MESSAGE has none).
        let v = v.relative().child(crate::view::columns::handle(w, id, c.key()));
        h = h.child(menu(v, c.key().to_string(), *c != ViewCol::Time));
    }
    // MESSAGE, and at its end "+N hidden", which opens Columns.
    let mut message = head("MESSAGE".into(), "", None);
    if hidden > 0 {
        message = message.child(spacer()).child(
            pressable()
                .h(px(size::BADGE_H))
                .px_1p5()
                .rounded_md()
                .items_center()
                .justify_center()
                .label("Columns switched off: show Columns")
                .test_id(&format!("{id}-hidden"))
                .on_press(move || crate::spaces::show::show_panel(w, Panel::Columns))
                .child(ui(format!("+{hidden} hidden")).text_xs().text_color(theme().primary)),
        );
    }
    h.child(menu(message, "message".into(), false))
}
