//! Remove Log Space (with its Undo). Closing tabs is `view::tabs`.

use crate::spaces::Removed;
use crate::spaces::entry::{SpaceKind, TabRef, ViewState};
use crate::ws::*;

/// Remove Log Space: out of the sidebar, its tabs and File Views closed,
/// its Bookmarks gone; no question, a note with Undo instead (⌘Z puts it
/// all back). Its files stay where they are; the copies the app made for
/// it are cleared once its Undo is gone (`space_cleanup`).
pub fn remove_space(w: Ws, id: u64) {
    // Its Agent Tabs close first (Undo does not bring them back).
    while let Some(i) = w.tabs.with_untracked(|v| v.iter().position(|t| !t.is_user() && t.space == id)) {
        crate::view::tabs::close_tab(w, i);
    }
    let Some(index) = w.spaces.with_untracked(|v| v.iter().position(|e| e.id == id)) else { return };
    // Its view as it is now is what Undo shows again.
    let shown = if w.shown.get_untracked().is_user() { w.file.with_untracked(|f| f.as_ref().filter(|f| f.id == id).map(|f| f.part)) } else { None };
    if let Some(part) = shown {
        let kept = ViewState::capture(w);
        crate::spaces::update_entries(w, |v| v[index].keep_view(part, kept));
    }
    let mut entry = w.spaces.with_untracked(|v| v[index].clone());
    // Undo puts it back with the Bookmarks it had.
    crate::spaces::bookmark_mirror::fold_entry(&mut entry, false);
    log::info!("removed Log Space {id} \"{}\"", entry.name);
    // A Live one stops reading with its last tab: Undo follows it again.
    if entry.kind == SpaceKind::Live {
        entry.loaded = None;
    }
    let tabs: Vec<(usize, TabRef)> = w.tabs.with_untracked(|v| v.iter().copied().enumerate().filter(|(_, t)| t.space == id).collect());
    let collapsed = w.sp.collapsed().with_untracked(|c| c.contains(&id));
    let mut kept = w.marks.kept().get_untracked();
    let of_it = |key: u64| key >> 16 == id;
    let (bookmarks, others): (Vec<_>, Vec<_>) = std::mem::take(&mut kept.bookmarks).into_iter().partition(|b| of_it(b.space));
    kept.bookmarks = others;
    let (markers, others): (Vec<_>, Vec<_>) = std::mem::take(&mut *kept.markers).into_iter().partition(|m| of_it(m.space));
    kept.markers = others.into();
    if !bookmarks.is_empty() || !markers.is_empty() {
        kept.target = kept.target.filter(|t| kept.bookmarks.iter().any(|b| b.id == *t));
        kept.last = kept.last.filter(|t| kept.bookmarks.iter().any(|b| b.id == *t));
        w.marks.replace_kept(kept);
    }
    let first = tabs.first().map(|(i, _)| *i);
    // Watch goes with its tab (Undo puts the tabs back without it).
    let tabs: Vec<(usize, TabRef)> = tabs.into_iter().map(|(i, t)| (i, TabRef { watch: false, ..t })).collect();
    crate::spaces::update_tabs(w, |v| v.retain(|t| t.space != id));
    // A Live one stops reading now, and lets go of its Device unless
    // something else uses it (one gone Dormant read nothing to stop).
    if entry.kind == SpaceKind::Live {
        crate::live::stop(w, id);
    }
    crate::spaces::update_entries(w, |v| v.retain(|e| e.id != id));
    crate::spaces::reads::space_removed(w, id);
    crate::spaces::set_collapsed(w, id, false);
    if shown.is_some() {
        let left = w.tabs.with_untracked(|v| v.len());
        if left == 0 {
            crate::spaces::show::activate(w, None);
        } else {
            crate::view::tabs::activate_tab(w, first.unwrap_or(0).min(left - 1));
        }
    }
    let name = entry.name.clone();
    // The Compare tabs that use it close with it.
    let compares = crate::compare::close_using(w, id);
    let removed = Removed { entry, index, tabs, collapsed, bookmarks, markers };
    // ⌘Z puts back, in this order: the Log Space, its Compare tabs, the tab that showed (steps are put back last first).
    let mut steps: Vec<Undo> = Vec::new();
    if let Some(part) = shown {
        steps.push(crate::live::Undo::OpenSpace { id, part }.into());
    }
    if !compares.is_empty() {
        steps.push(crate::compare::Undo::Reopen(compares).into());
    }
    steps.push(crate::spaces::Undo::RemoveSpace(Box::new(removed.clone())).into());
    w.did(format!("Removed the Log Space {name} — the files stay where they are"), Undo::Group(steps));
    crate::spaces::cleanup::removed(w, removed.entry);
}
