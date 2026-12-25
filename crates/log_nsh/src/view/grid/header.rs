//! The column headers above the rows.

use log_core::view_cols::{ViewCol};
use crate::kit::*;
use nsh_base::theme;
use nsh_core::element::desktop::MenuItem;
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;

/// The Column Header of the Main View (`id` "columns") or of the Bottom
/// View ("fp-columns"): the same columns, in the same order. A right click
/// on a column's header: "Hide column" (not on TIMESTAMP or MESSAGE),
/// "Auto-fit all columns" and "Columns…". Every column but MESSAGE has a
/// Column Resize Handle over its right edge (`view::columns`, test id
/// `<id>-resize-<key>`). "+N hidden" at its end while columns are switched off.
pub(crate) fn column_header(w: Ws, layout: &[ViewCol], hidden: usize, id: &'static str) -> View {
    let head = |name: String, tag: &'static str, col: Option<ViewCol>| {
        let v = view()
            .h_full()
            .flex_row()
            .items_center()
            .gap_1()
            .px_2()
            .overflow_hidden()
            .child(cap(name).flex_shrink(1.0).min_w(px(0.0)).truncate())
            .child(text(tag).font_family(sans()).text_xs().text_color(theme().faint()));
        match col {
            // Bound: a wider column (a longer value in Live) builds no header again, so a handle held stays held.
            Some(c) => v.w(move || px(w.widths.with(|all| all.of(&c)))).flex_none().border_r(px(1.0)).border_color(theme().cell_line()),
            // MESSAGE is the last one: the edge beside it is the overview ruler's own (two lines side by side otherwise).
            None => v.flex_1(),
        }
    };
    // The menu of a right click on the header of column `key` (`hideable`:
    // not TIMESTAMP or MESSAGE, which always show).
    let menu = move |v: View, key: String, hideable: bool| {
        v.on_context_menu(move |e: &ContextMenuEvent| {
            let mut items = Vec::new();
            if hideable {
                let k = key.clone();
                items.push(MenuItem::new("Hide column").on_select(move || crate::view::actions::hide_column(w, &k)));
            }
            items.push(MenuItem::new("Auto-fit all columns").on_select(move || crate::view::columns::auto_fit_all(w)));
            items.push(MenuItem::new(w.palette.named("Columns…", log_core::keymap::Command::ShowColumns)).on_select(move || crate::spaces::show::show_panel(w, Panel::Columns)));
            let _ = crate::kit::overlay::native_menu(w.root, items, Some(e.page_position));
        })
    };
    let mut h = view()
        .h(px(size::text_h(size::COL_HEADER_H)))
        .flex_none()
        .flex_row()
        .relative()
        .bg(theme().sidebar)
        .border_b(px(1.0))
        .border_color(theme().border)
        .test_id(id)
        .child(view().w(move || px(w.widths.with(|wd| wd.gutter))).flex_none());
    let head_id = |key: &str| format!("{id}-head-{key}");
    for c in layout {
        let tag = if matches!(c, ViewCol::Detected(_)) { "detected" } else { "" };
        let mut v = head(c.name(), tag, Some(c.clone()));
        if *c == ViewCol::Time {
            v = v.border_color(theme().border);
        }
        h = h.child(menu(v.test_id(&head_id(c.key())), c.key().to_string(), *c != ViewCol::Time));
    }
    // MESSAGE, and at its end "+N hidden", which opens Columns.
    let mut message = head("MESSAGE".into(), "", None);
    if hidden > 0 {
        message = message.child(spacer()).child(
            link_btn(format!("+{hidden} hidden"), format!("{id}-hidden"))
                .size(BtnSize::Xs)
                .name("Columns switched off: show Columns")
                .command(w.palette.keymap(), log_core::keymap::Command::ShowColumns)
                .on_press(move || crate::spaces::show::show_panel(w, Panel::Columns)),
        );
    }
    h = h.child(menu(message.test_id(&head_id("message")), "message".into(), false));
    // The Column Resize Handles (MESSAGE has none), after the cells: over them, on
    // both sides of each divider. A right click on one is on its column's header.
    for (i, c) in layout.iter().enumerate() {
        let upto = layout[..=i].to_vec();
        let edge = move || w.widths.with(|all| all.gutter + upto.iter().map(|c| all.of(c)).sum::<f32>());
        h = h.child(menu(crate::view::columns::handle(w, id, c.key(), edge), c.key().to_string(), *c != ViewCol::Time));
    }
    h
}
