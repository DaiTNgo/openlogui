//! Line Selection: runs of rows, copy, the lines menu, keys.

use crate::files::paths::Platform;
use crate::ws::{FpTab, Ws};
use log_core::filter::ValueState;
use nsh_core::element::desktop::{MenuItem, popup_menu_at};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use super::{Bookmark, add_to_items, focus_value_label, lines_text_in};

/// Splits sorted rows into runs of rows next to each other.
pub fn runs(rows: &[usize]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    for &r in rows {
        match out.last_mut() {
            Some(run) if *run.last().unwrap() + 1 == r => run.push(r),
            _ => out.push(vec![r]),
        }
    }
    out
}

pub(super) fn merge_rows(into: &mut Vec<usize>, more: &[usize]) {
    into.extend_from_slice(more);
    into.sort_unstable();
    into.dedup();
}


impl Ws {
    pub fn neighbour(self, row: usize, after: bool) -> Option<usize> {
        let sp = self.file.get()?;
        let (f, _) = sp.space.place(row)?;
        const LOOK: usize = 100_000;
        if after {
            (row + 1..sp.space.len().min(row + 1 + LOOK)).find(|&r| sp.space.place(r).is_some_and(|(g, _)| g == f))
        } else {
            (row.saturating_sub(LOOK)..row).rev().find(|&r| sp.space.place(r).is_some_and(|(g, _)| g == f))
        }
    }

    /// The text of the selected lines (or of the line shown in the Inspector), one per line.
    pub fn lines_text(self, rows: &[usize]) -> String {
        let Some(sp) = self.file.get() else { return String::new() };
        lines_text_in(&sp, rows)
    }

    pub fn copy_lines(self) {
        let rows = self.lines_for(None);
        if rows.is_empty() {
            return;
        }
        let _ = set_clipboard_text(self.lines_text(&rows));
        self.say(format!("Copied {}", crate::kit::plural(rows.len(), "line")));
    }

    /// ⌘C: the text selected in a cell or the Inspector; else the lines
    /// selected in the gutter, as "Copy lines".
    pub fn copy(self) {
        match self.marks.sel_text.get_untracked() {
            Some((_, text)) => {
                let _ = set_clipboard_text(text);
            }
            None => self.copy_lines(),
        }
    }

    /// The Line Menu, of a right click on a line that is not on selected
    /// text: on the selected lines when it is one of them, else on it alone
    /// (it becomes the selection).
    pub fn lines_menu(self, n: usize, at: Point<Points>) {
        if !self.marks.lines.with(|v| v.contains(&n)) {
            self.marks.lines.set(vec![n]);
            self.marks.anchor.set(Some(n));
        }
        let count = self.marks.lines.with(|v| v.len());
        let mut items = vec![
            MenuItem::new(if count == 1 { "Copy line".to_string() } else { format!("Copy {count} lines") }).on_select(move || self.copy_lines()),
            MenuItem::separator(),
            MenuItem::new("Bookmark  B").on_select(move || self.bookmark_lines(None)),
        ];
        // A cell with a value of a Filterable Column under the pointer: Hide it from the Scope.
        let cell = self.marks.cell.get_untracked().filter(|c| c.row == n && !c.value.trim().is_empty() && !c.value.starts_with('_'));
        if let (Some(cell), Some((id, _)), 1) = (cell, self.view_key(), count) {
            let column = self.fh.columns.with_untracked(|v| v.iter().find(|i| i.key == cell.key).map(|i| i.name.to_lowercase())).unwrap_or_else(|| cell.key.clone());
            items.push(MenuItem::separator());
            let hidden = crate::filter::scope::scope_of(self, id).value_state(&cell.key, &cell.value) == ValueState::Hide;
            let label = crate::filter::scope::short(&cell.value);
            let (hide_cell, focus_cell, focus_column) = (cell.clone(), cell.clone(), column.clone());
            if hidden {
                // Already not kept: the menu says how to keep it again.
                items.push(MenuItem::new(format!("Stop hiding {column} “{label}”")).on_select(move || {
                    crate::filter::scope::stop_hiding_value(self, id, &hide_cell.key, &column, &hide_cell.value);
                }));
            } else {
                items.push(MenuItem::new(format!("Hide {column} “{label}”")).on_select(move || {
                    crate::filter::scope::hide_value(self, id, &hide_cell.key, &column, &hide_cell.value);
                }));
            }
            // The Filter shows only this value in the Focus, and the Bottom View opens on it;
            // when it already does, the item takes the value off the Filter again.
            let focused = self.fh.filter.with_untracked(|f| f.value_state(&focus_cell.key, &focus_cell.value)) == ValueState::Show;
            items.push(MenuItem::new(focus_value_label(&focus_column, &label, focused)).on_select(move || {
                let short = crate::filter::scope::short(&focus_cell.value);
                if focused {
                    self.fh.edit(|f| f.set_value(&focus_cell.key, &focus_cell.value, ValueState::Off));
                    self.say(format!("Focus no longer lists only {focus_column} “{short}”"));
                } else {
                    self.fh.edit(|f| f.set_value(&focus_cell.key, &focus_cell.value, ValueState::Show));
                    crate::ws::bottom::open_on(self, FpTab::Focus);
                    self.say(format!("Focus lists {focus_column} “{short}”"));
                }
            }));
        }
        let last = self.marks.kept.with(|k| k.last);
        let add: Vec<MenuItem> = add_to_items(&self.bookmarks(), last, Platform::current())
            .into_iter()
            .map(|(id, label)| MenuItem::new(label).on_select(move || self.add_to_bookmark(id, self.lines_for(None))))
            .collect();
        if !add.is_empty() {
            items.push(MenuItem::submenu("Add to Bookmark", add));
        }
        // A Live Log Space with a file waiting to reconnect: try at once.
        if let Some((id, _, info)) = crate::live::shown(self) {
            if crate::live::waits_to_reconnect(&info) {
                items.push(MenuItem::separator());
                items.push(MenuItem::new("Reconnect").on_select(move || crate::live::retry_space(self, id)));
            }
        }
        let _ = popup_menu_at(items, at);
    }

}

/// The keys of line selection, Bookmarks and Markers (bound in the root component).
/// B, ⇧B, M, H and ⌘⇧H are commands of the palette's registry (`more_cmds`), which binds them.
pub fn keys(w: Ws) {
    on_key("mod+z", move |_| w.undo());
    on_key("mod+c", move |_| w.copy());
}
