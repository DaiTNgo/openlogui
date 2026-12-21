//! Line Selection: runs of rows, copy, the lines menu, keys.

use crate::files::paths::Platform;
use crate::bottom::FpTab;
use crate::ws::Ws;
use log_core::filter::ValueState;
use nsh_core::element::desktop::{MenuItem, popup_menu_at};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use super::{Bookmark, add_to_items, focus_value_label, lines_text_in};


pub(super) fn merge_rows(into: &mut Vec<usize>, more: &[usize]) {
    into.extend_from_slice(more);
    into.sort_unstable();
    into.dedup();
}


/// Selects row `n` and scrolls the Main View's list to it (Go to line, a Bookmark card, a Compare line).
pub fn show_line(w: Ws, n: usize) {
    let Ws { selected, list, .. } = w;
    selected.set(Some(n));
    list.scroll_to_index(n as u32, percentage(0.3), px(0.0), false);
}

pub fn neighbour(w: Ws, row: usize, after: bool) -> Option<usize> {
    let sp = w.file.get()?;
    let (f, _) = sp.space.place(row)?;
    const LOOK: usize = 100_000;
    if after {
        (row + 1..sp.space.len().min(row + 1 + LOOK)).find(|&r| sp.space.place(r).is_some_and(|(g, _)| g == f))
    } else {
        (row.saturating_sub(LOOK)..row).rev().find(|&r| sp.space.place(r).is_some_and(|(g, _)| g == f))
    }
}

/// The text of the selected lines (or of the line shown in the Inspector), one per line.
pub fn lines_text(w: Ws, rows: &[usize]) -> String {
    let Some(sp) = w.file.get() else { return String::new() };
    lines_text_in(&sp, rows)
}

pub fn copy_lines(w: Ws) {
    let rows = crate::marks::actions::lines_for(w, None);
    if rows.is_empty() {
        return;
    }
    let _ = set_clipboard_text(lines_text(w, &rows));
    w.say(format!("Copied {}", crate::kit::plural(rows.len(), "line")));
}

/// ⌘C: the text selected in a cell or the Inspector; else the lines
/// selected in the gutter, as "Copy lines".
pub fn copy(w: Ws) {
    match w.marks.sel_text.get_untracked() {
        Some((_, text)) => {
            let _ = set_clipboard_text(text);
        }
        None => copy_lines(w),
    }
}

/// The Line Menu, of a right click on a line that is not on selected
/// text: on the selected lines when it is one of them, else on it alone
/// (it becomes the selection).
pub fn lines_menu(w: Ws, n: usize, at: Point<Points>) {
    if !w.marks.lines.with(|v| v.contains(&n)) {
        w.marks.lines.set(vec![n]);
        w.marks.anchor.set(Some(n));
    }
    let count = w.marks.lines.with(|v| v.len());
    let mut items = vec![
        MenuItem::new(if count == 1 { "Copy line".to_string() } else { format!("Copy {count} lines") }).on_select(move || copy_lines(w)),
        MenuItem::separator(),
        MenuItem::new("Bookmark  B").on_select(move || crate::marks::actions::bookmark_lines(w, None)),
    ];
    // A cell with a value of a Filterable Column under the pointer: Hide it from the Scope.
    let cell = w.marks.cell.get_untracked().filter(|c| c.row == n && !c.value.trim().is_empty() && !c.value.starts_with('_'));
    if let (Some(cell), Some((id, _)), 1) = (cell, crate::spaces::show::view_key(w), count) {
        let column = w.fh.columns.with_untracked(|v| v.iter().find(|i| i.key == cell.key).map(|i| i.name.to_lowercase())).unwrap_or_else(|| cell.key.clone());
        items.push(MenuItem::separator());
        let hidden = crate::live::scope::scope_of(w, id).value_state(&cell.key, &cell.value) == ValueState::Hide;
        let label = crate::live::scope::short(&cell.value);
        let (hide_cell, focus_cell, focus_column) = (cell.clone(), cell.clone(), column.clone());
        if hidden {
            // Already not kept: the menu says how to keep it again.
            items.push(MenuItem::new(format!("Stop hiding {column} “{label}”")).on_select(move || {
                crate::live::scope::stop_hiding_value(w, id, &hide_cell.key, &column, &hide_cell.value);
            }));
        } else {
            items.push(MenuItem::new(format!("Hide {column} “{label}”")).on_select(move || {
                crate::live::scope::hide_value(w, id, &hide_cell.key, &column, &hide_cell.value);
            }));
        }
        // The Filter shows only this value in the Focus, and the Bottom View opens on it;
        // when it already does, the item takes the value off the Filter again.
        let focused = w.fh.filter.with_untracked(|f| f.value_state(&focus_cell.key, &focus_cell.value)) == ValueState::Show;
        items.push(MenuItem::new(focus_value_label(&focus_column, &label, focused)).on_select(move || {
            let short = crate::live::scope::short(&focus_cell.value);
            if focused {
                w.fh.edit(|f| f.set_value(&focus_cell.key, &focus_cell.value, ValueState::Off));
                w.say(format!("Focus no longer lists only {focus_column} “{short}”"));
            } else {
                w.fh.edit(|f| f.set_value(&focus_cell.key, &focus_cell.value, ValueState::Show));
                crate::bottom::open_on(w, FpTab::Focus);
                w.say(format!("Focus lists {focus_column} “{short}”"));
            }
        }));
    }
    let last = w.marks.kept.with(|k| k.last);
    let add: Vec<MenuItem> = add_to_items(&crate::marks::actions::bookmarks(w), last, Platform::current())
        .into_iter()
        .map(|(id, label)| MenuItem::new(label).on_select(move || crate::marks::actions::add_to_bookmark(w, id, crate::marks::actions::lines_for(w, None))))
        .collect();
    if !add.is_empty() {
        items.push(MenuItem::submenu("Add to Bookmark", add));
    }
    // A Live Log Space with a file waiting to reconnect: try at once.
    if let Some((id, _, info)) = crate::live::shown(w) {
        if crate::live::waits_to_reconnect(&info) {
            items.push(MenuItem::separator());
            items.push(MenuItem::new("Reconnect").on_select(move || crate::live::retry_space(w, id)));
        }
    }
    let _ = popup_menu_at(items, at);
}


/// The keys of line selection, Bookmarks and Markers (bound in the root component).
/// B, ⇧B, M, H and ⌘⇧H are commands of the palette's registry (`more_cmds`), which binds them.
pub fn keys(w: Ws) {
    on_key("mod+z", move |_| w.undo());
    on_key("mod+c", move |_| copy(w));
}
