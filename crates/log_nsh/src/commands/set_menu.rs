//! A Command Set's menu: the ⋯ of its row in the dock and a right click on it.

use super::actions::{copy_set, delete_set, export_set, remove_here, sets, use_here};
use super::model::{CmdSet, SetKind};
use crate::ws::*;
use nsh_core::element::desktop::MenuItem;
use nsh_core::prelude::*;
use std::path::PathBuf;

pub(crate) fn items(w: Ws, s: &CmdSet) -> Vec<MenuItem> {
    let file = s.file.clone();
    let edit = s.clone();
    let mut items = vec![
        MenuItem::new("New Command in this Set…").on_select(move || super::new_dialog::open(w, Some(file.clone()))),
        MenuItem::new("Edit Set…").on_select(move || super::set_dialog::open_edit(w, &edit)),
        MenuItem::separator(),
    ];
    // A Set whose file is not made yet has nothing to open.
    if s.file.exists() {
        let file = s.file.clone();
        let name = file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        items.push(MenuItem::new(format!("Open {name}")).on_select(move || open_file(w, file.clone())));
    }
    let (export, copy) = (s.clone(), s.clone());
    items.push(MenuItem::new("Export file…").on_select(move || export_set(w, &export)));
    items.push(MenuItem::new("Copy as text").on_select(move || copy_set(w, &copy)));
    if s.kind == SetKind::Named {
        let (remove, delete) = (s.clone(), s.clone());
        items.push(MenuItem::separator());
        items.push(MenuItem::new("Remove from this Project").on_select(move || remove_here(w, &remove)));
        items.push(MenuItem::new("Delete Set").destructive(true).on_select(move || delete_set(w, &delete)));
    }
    items
}

/// "Use a Set from another Project…": one item for each named Set not used here (empty: none).
pub(crate) fn other_sets(w: Ws) -> Vec<MenuItem> {
    sets(w)
        .into_iter()
        .filter(|s| s.kind == SetKind::Named && !s.here)
        .map(|s| {
            let used: Vec<String> = s.projects.iter().map(|p| p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()).collect();
            let used = if used.is_empty() { "no Project yet".to_string() } else { format!("in {}", used.join(", ")) };
            MenuItem::new(format!("{} · {used}", s.name)).on_select(move || use_here(w, &s))
        })
        .collect()
}

/// Opens a file in the app the system gives it; says so when it could not.
pub(super) fn open_file(w: Ws, p: PathBuf) {
    w.root.run(|| {
        spawn(async move {
            if let Err(e) = nsh_core::element::open_path(p.clone()).await {
                w.say(format!("Could not open {}: {e}", p.display()));
            }
        })
    });
}
