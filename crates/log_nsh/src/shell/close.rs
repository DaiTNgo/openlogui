//! Closing tabs and removing Log Spaces (with their Undo).

use nsh_icon_lucide::Lucide;
use crate::files::reading::{GoTo, Stats, parse_go_to};
use crate::files::paths::{self as picker, Entry, Recent};
use crate::spaces::Removed;
use crate::spaces::entry::{CompareSpec, SourceSpec, SpaceEntry, SpaceKind, TabRef, ViewState, schedule_save};
use crate::spaces::timeline::{Space, numbered};
use nsh_core::prelude::*;
use crate::ws::*;
use crate::kit::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

/// Close Other Tabs: every tab of the user's but `keep` and the pinned
/// ones (the Agent Groups' tabs close with their group).
pub fn close_other_tabs(w: Ws, keep: usize) {
    let Some(k) = w.tabs.with_untracked(|v| v.get(keep).copied()) else { return };
    close_tabs_where(w, move |t| t.is_user() && *t != k && !t.pinned);
}

/// Close All Tabs: every tab of the user's but the pinned ones.
pub fn close_all_tabs(w: Ws) {
    close_tabs_where(w, |t| t.is_user() && !t.pinned);
}

fn close_tabs_where(w: Ws, gone: impl Fn(&TabRef) -> bool) {
    while let Some(i) = w.tabs.with_untracked(|v| v.iter().rposition(&gone)) {
        crate::view::close_tab::close_tab(w, i);
    }
}

/// The Log Space `id`, left and past the Warm Tab Budget (`warm`),
/// becomes a Dormant Tab: its lines go and it reads nothing, its tabs
/// stay with their view; a Live one keeps the connection to its Device
/// (`live::let_go`). Chosen again, it is read again (`open_entry`).
pub fn go_dormant(w: Ws, id: u64) {
    if crate::spaces::show::view_key(w).is_some_and(|(s, _)| s == id) {
        return;
    }
    if crate::view::close_tab::let_go_lines(w, id) {
        crate::live::let_go(w, id);
    }
}

/// Remove Log Space: out of the sidebar, its tabs and File Views closed,
/// its Bookmarks gone; no question, a note with Undo instead (⌘Z puts it
/// all back). Its files stay where they are; the copies the app made for
/// it are cleared once its Undo is gone (`space_cleanup`).
pub fn remove_space(w: Ws, id: u64) {
    // Its Agent Tabs close first (Undo does not bring them back).
    while let Some(i) = w.tabs.with_untracked(|v| v.iter().position(|t| !t.is_user() && t.space == id)) {
        crate::view::close_tab::close_tab(w, i);
    }
    let Some(index) = w.spaces.with_untracked(|v| v.iter().position(|e| e.id == id)) else { return };
    // Its view as it is now is what Undo shows again.
    let shown = if w.shown.get_untracked().is_user() { w.file.with_untracked(|f| f.as_ref().filter(|f| f.id == id).map(|f| f.part)) } else { None };
    if let Some(part) = shown {
        let kept = ViewState::capture(w);
        w.spaces.update(|v| v[index].keep_view(part, kept));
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
    let collapsed = w.sb.collapsed().with_untracked(|c| c.contains(&id));
    let mut kept = w.marks.kept.get_untracked();
    let of_it = |key: u64| key >> 16 == id;
    let (bookmarks, others): (Vec<_>, Vec<_>) = std::mem::take(&mut kept.bookmarks).into_iter().partition(|b| of_it(b.space));
    kept.bookmarks = others;
    let (markers, others): (Vec<_>, Vec<_>) = std::mem::take(&mut *kept.markers).into_iter().partition(|m| of_it(m.space));
    kept.markers = others.into();
    if !bookmarks.is_empty() || !markers.is_empty() {
        kept.target = kept.target.filter(|t| kept.bookmarks.iter().any(|b| b.id == *t));
        kept.last = kept.last.filter(|t| kept.bookmarks.iter().any(|b| b.id == *t));
        w.marks.kept.set(kept);
    }
    let first = tabs.first().map(|(i, _)| *i);
    // Watch goes with its tab (Undo puts the tabs back without it).
    let tabs: Vec<(usize, TabRef)> = tabs.into_iter().map(|(i, t)| (i, TabRef { watch: false, ..t })).collect();
    w.tabs.update(|v| v.retain(|t| t.space != id));
    // A Live one stops reading now, and lets go of its Device unless
    // something else uses it (one gone Dormant read nothing to stop).
    if entry.kind == SpaceKind::Live {
        crate::live::stop(w, id);
    }
    w.spaces.update(|v| v.retain(|e| e.id != id));
    w.sb.collapsed.update(|c| c.retain(|x| *x != id));
    if shown.is_some() {
        let left = w.tabs.with_untracked(|v| v.len());
        if left == 0 {
            crate::spaces::show::activate(w, None);
        } else {
            crate::spaces::show::activate_tab(w, first.unwrap_or(0).min(left - 1));
        }
    }
    let name = entry.name.clone();
    // The Compare tabs that use it close with it.
    let compares = crate::compare::close_using(w, id);
    let removed = Removed { entry, index, tabs, shown, collapsed, bookmarks, markers, compares };
    w.did(format!("Removed the Log Space {name} — the files stay where they are"), crate::spaces::Undo::RemoveSpace(Box::new(removed.clone())));
    crate::spaces::cleanup::removed(w, removed.entry);
}

/// Undo of Remove Log Space: the Log Space at its place, its tabs at
/// theirs, its Bookmarks; the tab of it that showed shows again.
pub(crate) fn put_back(w: Ws, r: Removed) {
    let id = r.entry.id;
    crate::spaces::cleanup::undone(id);
    if w.spaces.with_untracked(|v| v.iter().any(|e| e.id == id)) {
        return;
    }
    // The Bookmarks first: once the entry is back, `kept_bookmarks::sync` puts a Static
    // Log Space's own (from its entry) in place of any of its that are there.
    if !r.bookmarks.is_empty() || !r.markers.is_empty() {
        w.marks.kept.update(|k| {
            k.bookmarks.extend(r.bookmarks);
            k.markers.extend(r.markers);
        });
    }
    w.spaces.update(|v| {
        let at = r.index.min(v.len());
        v.insert(at, r.entry);
    });
    w.tabs.update(|v| {
        for (i, t) in r.tabs {
            let at = i.min(v.len());
            v.insert(at, t);
        }
    });
    if r.collapsed {
        w.sb.collapsed.update(|c| c.push(id));
    }
    crate::compare::reopen(w, r.compares);
    if let Some(part) = r.shown {
        crate::live::open_entry::open_entry(w, id, part);
    }
}

/// File `i` of the Log Space `id` was taken out: its File View's tab
/// closes, and the tabs of the files after it follow them up.
pub fn file_removed(w: Ws, id: u64, i: usize) {
    // An Agent Tab of that file closes with its View.
    while let Some(k) = w.tabs.with_untracked(|v| v.iter().position(|t| !t.is_user() && t.space == id && t.part == Some(i))) {
        crate::view::close_tab::close_tab(w, k);
    }
    w.tabs.update(|v| {
        v.retain(|t| !(t.space == id && t.part == Some(i)));
        for t in v.iter_mut().filter(|t| t.space == id) {
            if let Some(p) = t.part.as_mut().filter(|p| **p > i) {
                *p -= 1;
            }
        }
    });
}
