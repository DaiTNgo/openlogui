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

/// Closes tab `i`: its Log Space stays in the sidebar. When it was the
/// last tab of its Log Space, the Log Space's lines are let go (it is
/// read again when a tab shows it). If it showed, the tab now at its place
/// shows (or the one before).
///
/// An Agent Tab's View goes with its tab; its Log Space keeps its lines
/// while another tab (the user's or an Agent Tab) has it, within the
/// Warm Tab Budget as any tab left (rule 44).
pub fn close_tab(w: Ws, i: usize) {
    let Some(t) = w.tabs.with_untracked(|v| v.get(i).copied()) else { return };
    crate::diagnostics::activity::record("close-tab", format!("tab {} of {}", i + 1, w.tabs.with_untracked(|v| v.len())));
    let was_shown = crate::spaces::show::shown_tab(w) == Some(i);
    w.tabs.update(|v| {
        v.remove(i);
    });
    if !t.is_user() {
        // `shown` stays on it until another tab shows: `activate` then
        // does not take the window's signals for the user's view.
        crate::view::actions::drop_view(w, t.view);
    }
    if was_shown {
        let left = w.tabs.with_untracked(|v| v.len());
        if left == 0 {
            crate::spaces::show::activate(w, None);
        } else {
            crate::spaces::show::activate_tab(w, i.min(left - 1));
        }
    }
    // Opened again, it starts with no Search and one Focus Tab (spec `focus-group`).
    if t.is_user() {
        w.spaces.update(|v| {
            if let Some(e) = v.iter_mut().find(|e| e.id == t.space) {
                e.forget_session(t.part);
            }
        });
    }
    let_go_unless_tabbed(w, t.space);
}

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
        close_tab(w, i);
    }
}

/// The Log Space `id` lets its lines go when no tab has it, the user's
/// or an Agent Tab; a Live one also stops reading and lets its Devices
/// go (`live::stop`). With a tab left it stays: a Warm Tab, or Dormant
/// past the Warm Tab Budget (`warm`). An Agent Tab keeps it as the
/// user's tab left does, but reads only while shown, on Watch or called
/// (`live::call`), and keeps no connection to a Device once Dormant
/// (`live::uses_device`).
fn let_go_unless_tabbed(w: Ws, id: u64) {
    if w.tabs.with_untracked(|v| v.iter().any(|t| t.space == id)) {
        return;
    }
    if let_go_lines(w, id) {
        crate::live::stop(w, id);
    }
}

/// Lets the lines of the Log Space `id` go (its Bookmarks stay in its
/// entry once nothing reads it). Whether it is a Live one.
fn let_go_lines(w: Ws, id: u64) -> bool {
    let mut live = false;
    w.spaces.update(|v| {
        if let Some(e) = v.iter_mut().find(|e| e.id == id) {
            crate::spaces::bookmark_mirror::fold_entry(e, true);
            e.loaded = None;
            live = e.kind == SpaceKind::Live;
        }
    });
    live
}

/// The Log Space `id`, left and past the Warm Tab Budget (`warm`),
/// becomes a Dormant Tab: its lines go and it reads nothing, its tabs
/// stay with their view; a Live one keeps the connection to its Device
/// (`live::let_go`). Chosen again, it is read again (`open_entry`).
pub fn go_dormant(w: Ws, id: u64) {
    if crate::spaces::show::view_key(w).is_some_and(|(s, _)| s == id) {
        return;
    }
    if let_go_lines(w, id) {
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
        close_tab(w, i);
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
        crate::shell::open_entry::open_entry(w, id, part);
    }
}

/// File `i` of the Log Space `id` was taken out: its File View's tab
/// closes, and the tabs of the files after it follow them up.
pub fn file_removed(w: Ws, id: u64, i: usize) {
    // An Agent Tab of that file closes with its View.
    while let Some(k) = w.tabs.with_untracked(|v| v.iter().position(|t| !t.is_user() && t.space == id && t.part == Some(i))) {
        close_tab(w, k);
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
