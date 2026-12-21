//! Changes to a Log Space that go one way when it is Live and another when it is Static: its Row Order, and the direction a Rotation
//! Chain's numbers count (openspec change `row-order`). The Log Space menu
//! calls [`set_row_order`] and [`set_rotation_numbering`]; both keep the
//! choice with the Log Space (`SpaceEntry::row_order`, `rotation_numbering`,
//! saved across restarts) and rebuild what is shown.
//!
//! - A Live Log Space is built again at once, from the order its lines came
//!   in (Received), by time or by file; the line at the top of the view and
//!   the selected line stay, and Follow goes to the newest row of the new
//!   order (`live::switch_row_order`).
//! - A Static Log Space is read again from its files, through the same read a
//!   change of Log Format makes, which orders the rows by the Row Order the
//!   entry now holds. A Static Log Space no tab has open only keeps the choice.

use crate::spaces::Plan;
use crate::spaces::actions::{Item, Target};
use crate::spaces::entry::{SpaceEntry, SpaceKind};
use crate::ws::Ws;
use nsh_core::element::desktop::MenuItem;
use nsh_core::prelude::*;
use log_core::row_order::{RotationNumbering, RowOrder};
use std::rc::Rc;

/// The Log Space `id` is ordered by `order` from now on. Returns `false` when
/// there is no such Log Space, or its kind cannot have `order` (Received is
/// for a Live Log Space, Auto for a Static one: [`RowOrder::allowed`]);
/// nothing changes then.
pub fn set_row_order(w: Ws, id: u64, order: RowOrder) -> bool {
    let Some((kind, shown)) = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| (e.kind, e.loaded.is_some()))) else { return false };
    let live = kind == SpaceKind::Live;
    if !order.allowed(live) {
        return false;
    }
    if live {
        keep(w, id, move |e| e.row_order = Some(order));
        // Built again now (a Live Log Space no tab reads has none to show: it builds when read).
        super::switch_row_order(w, id, order);
        return true;
    }
    reread_static(w, id, shown, Rc::new(move |e: &SpaceEntry| change(e, |e| e.row_order = Some(order))));
    true
}

/// The numbers of a Rotation Chain in Log Space `id` count the way `numbering`
/// says (`app.log.2` older than `app.log.1`, or newer). Returns `false` when
/// there is no such Log Space. A Live Log Space has no Rotation Chain: the
/// choice is only kept. A Static one is read again, which puts its chains in
/// the new order.
pub fn set_rotation_numbering(w: Ws, id: u64, numbering: RotationNumbering) -> bool {
    let Some((kind, shown)) = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| (e.kind, e.loaded.is_some()))) else { return false };
    if kind == SpaceKind::Live {
        keep(w, id, move |e| e.rotation_numbering = numbering);
        return true;
    }
    reread_static(w, id, shown, Rc::new(move |e: &SpaceEntry| change(e, |e| e.rotation_numbering = numbering)));
    true
}

/// `e` as `f` changes it.
fn change(e: &SpaceEntry, f: impl FnOnce(&mut SpaceEntry)) -> Option<SpaceEntry> {
    let mut e = e.clone();
    f(&mut e);
    Some(e)
}

/// `f` changes the entry of Log Space `id` (which is saved).
fn keep(w: Ws, id: u64, f: impl FnOnce(&mut SpaceEntry)) {
    w.spaces.update(|v| {
        if let Some(e) = v.iter_mut().find(|e| e.id == id) {
            f(e);
        }
    });
}

/// A Static Log Space takes the change `plan` makes to its entry: read again
/// from its files when a tab shows it (`Ws::load_planned` keeps the change
/// with it, and with any other change made while it reads); else the entry
/// only keeps it, and the next opening reads it so.
fn reread_static(w: Ws, id: u64, shown: bool, plan: Plan) {
    if shown {
        crate::spaces::open::load_planned(w, id, false, plan);
        return;
    }
    keep(w, id, |e| {
        if let Some(next) = plan(e) {
            *e = next;
        }
    });
}

/// The Order ▸ and Sort files by ▸ items of the menu of a Log Space of
/// `files` files (none for fewer than two: a Rotation Chain is several).
/// Order: the Row Orders its kind can have, the one in force checked, and for
/// a Static Log Space which way the numbers of a Rotated file count. Sort
/// files by: Added, Name, and Custom while a dragged order is in force.
pub(crate) fn order_items(w: Ws, id: u64, files: usize) -> Vec<Item> {
    if files < 2 {
        return Vec::new();
    }
    let Some((now, numbering, sort, live)) = w.spaces.with(|v| v.iter().find(|e| e.id == id).map(|e| (e.row_order(), e.rotation_numbering, e.file_sort(), e.kind == crate::spaces::entry::SpaceKind::Live))) else { return Vec::new() };
    let mut order: Vec<MenuItem> = Vec::new();
    for (o, label) in [(RowOrder::Received, "As received"), (RowOrder::Time, "By time"), (RowOrder::File, "By file"), (RowOrder::Auto, "Auto")] {
        if o.allowed(live) {
            order.push(MenuItem::new(label).checked(o == now).on_select(move || pick_row_order(w, id, o)));
        }
    }
    if !live {
        order.push(MenuItem::separator());
        for (n, label) in [(RotationNumbering::HigherIsOlder, "Rotated files: Higher number is older"), (RotationNumbering::HigherIsNewer, "Rotated files: Higher number is newer")] {
            order.push(MenuItem::new(label).checked(n == numbering).on_select(move || pick_numbering(w, id, n)));
        }
    }
    let mut sort_items = vec![
        MenuItem::new("Added").checked(sort == crate::spaces::entry::FileSort::Added).on_select(move || w.sort_files(id, crate::spaces::entry::FileSort::Added)),
        MenuItem::new("Name").checked(sort == crate::spaces::entry::FileSort::Name).on_select(move || w.sort_files(id, crate::spaces::entry::FileSort::Name)),
    ];
    // Custom is made by dragging a file in the sidebar; it is listed while it is in force.
    if sort == crate::spaces::entry::FileSort::Custom {
        sort_items.push(MenuItem::new("Custom").checked(true));
    }
    vec![
        Item { sub: Some(order), label: "Order", sep: false, run: Box::new(|| {}) },
        Item { sub: Some(sort_items), label: "Sort files by", sep: false, run: Box::new(|| {}) },
    ]
}

/// A pick in Order ▸: the Log Space `id` is built again in that Row Order.
fn pick_row_order(w: Ws, id: u64, order: RowOrder) {
    if !set_row_order(w, id, order) {
        w.say("The rows could not be put in that order".to_string());
    }
}

/// A pick of "Rotated files: …" in Order ▸.
fn pick_numbering(w: Ws, id: u64, n: RotationNumbering) {
    if !set_rotation_numbering(w, id, n) {
        w.say("The rotated files could not be numbered that way".to_string());
    }
}

impl Ws {
    /// The names of the files of the Log Space `id`, by place: as read now,
    /// else as kept.
    fn file_names_of(self, id: u64) -> Vec<String> {
        match crate::spaces::show::loaded_space_untracked(self, id) {
            Some(sp) => sp.space.files.iter().map(|f| f.name.clone()).collect(),
            None => self.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| e.names.clone())).unwrap_or_default(),
        }
    }

    /// Dragging file `file` onto file `over` in the sidebar: the file, or
    /// its whole Rotation Chain, takes the place of `over` (or its chain)
    /// in the order of the Log Space's files, which is kept with it
    /// (`SpaceEntry::file_order`), and the Log Space is built again.
    pub fn move_file(self, id: u64, file: usize, over: usize) {
        let names = self.file_names_of(id);
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut moved = false;
        self.spaces.update(|v| {
            let Some(e) = v.iter_mut().find(|e| e.id == id) else { return };
            let mut blocks = e.file_blocks(&refs);
            if crate::spaces::entry::move_block(&mut blocks, file, over) {
                e.file_order = blocks.concat();
                moved = true;
            }
        });
        if moved {
            self.files_reordered(id);
        }
    }

    /// "Sort files by": the files of the Log Space `id` in the order added
    /// (`FileSort::Added`) or by name. A Custom order is made by dragging.
    pub fn sort_files(self, id: u64, by: crate::spaces::entry::FileSort) {
        let names = self.file_names_of(id);
        let mut changed = false;
        self.spaces.update(|v| {
            let Some(e) = v.iter_mut().find(|e| e.id == id) else { return };
            let order = match by {
                crate::spaces::entry::FileSort::Added => Vec::new(),
                crate::spaces::entry::FileSort::Name => crate::spaces::entry::name_order(&names),
                crate::spaces::entry::FileSort::Custom => return,
            };
            // Kept as nothing when it is the order added in (that is "Added").
            let order = if order.iter().copied().eq(0..order.len()) { Vec::new() } else { order };
            if e.file_order != order {
                e.file_order = order;
                changed = true;
            }
        });
        if changed {
            self.files_reordered(id);
        }
    }

    /// The order of the files of the Log Space `id` changed: it is built
    /// again with it. A Live one builds again from what it holds; a Static one is read again, as Locate… does.
    fn files_reordered(self, id: u64) {
        let Some(e) = self.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).cloned()) else { return };
        if e.kind == crate::spaces::entry::SpaceKind::Live {
            super::rebuild_now(self, id);
            return;
        }
        if crate::spaces::show::loaded_space(self, id).is_none() {
            return;
        }
        let recent = e.sources.iter().filter_map(|s| s.local_path()).collect();
        let format = e.format.clone();
        let file_formats = e.file_formats.clone();
        let name = e.name.clone();
        crate::spaces::open::load_with_formats(self, Some(id), name, recent, None, None, format, file_formats, move || e.open_files());
    }

    /// Renames a Log Space, or a file in it (its name in the sidebar and the
    /// SOURCE column; the file on disk keeps its name).
    pub fn rename(self, t: Target, new: String) {
        let id = match t {
            Target::Space(id) | Target::File(id, _) => id,
        };
        // A Terminal Log Space named by hand keeps its name (no more "claude · 3 runs").
        if matches!(t, Target::Space(_)) {
            super::terminal::named_by_hand(self, id);
        }
        let Some(sp) = crate::spaces::show::loaded_space(self, id) else {
            // Not read now: only its name changes.
            if let (Target::Space(_), Some(old)) = (t, crate::spaces::show::name_of(self, id)) {
                self.spaces.update(|v| {
                    if let Some(e) = v.iter_mut().find(|e| e.id == id) {
                        e.name = new.clone();
                    }
                });
                self.say(format!("Renamed {old} to {new}"));
            }
            return;
        };
        let old_name = match t {
            Target::Space(_) => sp.space.name.clone(),
            Target::File(_, i) => sp.space.files.get(i).map(|f| f.name.clone()).unwrap_or_default(),
        };
        // A Live Log Space keeps its lines in memory: it is built again from them.
        if super::rename(self, t, new.clone()) {
            self.say(format!("Renamed {old_name} to {new}"));
            return;
        }
        let old = match t {
            Target::Space(_) => sp.space.name.clone(),
            Target::File(_, i) => match sp.space.files.get(i) {
                Some(f) => f.name.clone(),
                None => return,
            },
        };
        // From the space as it is when the read starts (another open may have added files).
        let to = new.clone();
        crate::spaces::open::load_planned(self, id,
            false,
            std::rc::Rc::new(move |e: &crate::spaces::entry::SpaceEntry| {
                let mut e = e.clone();
                match t {
                    Target::Space(_) => e.name = to.clone(),
                    Target::File(_, i) => *e.names.get_mut(i)? = to.clone(),
                }
                Some(e)
            }),
        );
        self.say(format!("Renamed {old} to {new}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
}
