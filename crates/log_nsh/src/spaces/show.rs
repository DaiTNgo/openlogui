//! Which Log Space shows: activate, tabs, the loaded Log Spaces, pages.

use crate::spaces::{SharedSpace};
use nsh_icon_lucide::Lucide;
use crate::files::reading::{GoTo, Stats, parse_go_to};
use crate::files::paths::{self as picker, Entry, Recent};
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

/// Back from an Agent Tab to the user's view: the mirror stops, and the
/// window's effects work for the user's view again once it is put back
/// (`activate`); what the Agent Tab had found goes meanwhile.
fn leave_view(w: Ws) {
    if let Some(o) = w.mirror.replace(None) {
        o.dispose();
    }
    w.shown.set(ViewId::USER);
    w.user_key.replace(None);
    w.search.found.set(log_core::search::Matches::default());
    w.search.error.set(None);
    w.search.pending.set(false);
    w.search.progress.set(None);
    w.fh.passing.set(None);
}

/// Shows `sp` (None: nothing) in the log tab, in the user's tab of it.
/// The view of what showed is kept in its Log Space (or File View), and
/// the view `sp` kept is put back. `sp` gets a tab of the user's if its
/// Log Space has none (an Agent Tab on it does not count): the user's tab
/// of its Log Space now shows it. From an Agent Tab, the user's view was
/// kept when that tab showed (`show_view`): it is only put back.
pub fn activate(w: Ws, sp: Option<SharedSpace>) {
    note_tab_shown(w);
    let Ws { file, selected, list, .. } = w;
    let scroll_to_top = batch(|| {
        let from_agent = !w.shown.get_untracked().is_user();
        if from_agent {
            leave_view(w);
        }
        let leaving = if from_agent { None } else { view_key(w) };
        let arriving = sp.as_ref().map(|s| (s.id, s.part));
        if from_agent || leaving != arriving {
            if let Some((id, part)) = leaving {
                let kept = ViewState::capture(w);
                crate::spaces::update_entries(w, |v| {
                    if let Some(e) = v.iter_mut().find(|e| e.id == id) {
                        e.keep_view(part, kept);
                    }
                });
            }
            let next = match arriving {
                Some((id, part)) => w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| e.view_of(part))),
                None => None,
            };
            next.unwrap_or_else(|| ViewState::fresh(w)).apply(w);
        }
        // A Log Space and each of its File Views have tabs of their own; a
        // new File View's tab goes after the tabs of its Log Space, a new
        // Log Space's after the user's tabs (the Agent Groups' come last).
        if let Some((id, part)) = arriving {
            let mut tabs = w.tabs.get_untracked();
            if !tabs.iter().any(|t| t.is_user() && t.space == id && t.part == part) {
                let at = match tabs.iter().rposition(|t| t.is_user() && t.space == id) {
                    Some(i) => i + 1,
                    None => tabs.iter().position(|t| !t.is_user()).unwrap_or(tabs.len()),
                };
                tabs.insert(at, TabRef::user(id, part));
                crate::spaces::set_tabs(w, tabs);
            }
        }
        crate::spaces::set_stats(w, sp.as_ref().map(|s| s.space.stats.clone()));
        crate::spaces::set_shown_name(w, sp.as_ref().map(|s| s.space.name.clone()).unwrap_or_default());
        file.set(sp);
        w.page.set(None);
        selected.set(None);
        w.marks.lines.set(Vec::new());
        w.marks.text_sel.set(None);
        true
    });
    if scroll_to_top {
        list.scroll_to_index(0, percentage(0.0), px(0.0), false);
        schedule_save(w);
    }
}

/// The Log Spaces read now, merged, in sidebar order.
pub fn loaded(w: Ws) -> Vec<SharedSpace> {
    w.spaces.with(|v| v.iter().filter_map(|e| Some(SharedSpace { id: e.id, space: e.loaded.clone()?, part: None })).collect())
}

/// The Log Space `id`, merged, if it is read now.
pub fn loaded_space(w: Ws, id: u64) -> Option<SharedSpace> {
    w.spaces.with(|v| v.iter().find(|e| e.id == id).and_then(|e| Some(SharedSpace { id, space: e.loaded.clone()?, part: None })))
}

pub fn loaded_space_untracked(w: Ws, id: u64) -> Option<SharedSpace> {
    untracked(|| loaded_space(w, id))
}

/// The name of the Log Space `id`.
pub fn name_of(w: Ws, id: u64) -> Option<String> {
    w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| e.name.clone()))
}

/// The names of every Log Space (a new one is numbered past them).
pub fn names_taken(w: Ws) -> Vec<String> {
    w.spaces.with_untracked(|v| v.iter().map(|e| e.name.clone()).collect())
}

/// A Scope a Log Space was given when it was first read.
pub struct Started {
    pub live: bool,
    pub scope: log_core::scope::Scope,
}

/// Selects line `n` of the Main View and scrolls its list to it.
pub fn show_line(w: Ws, n: usize) {
    let Ws { selected, list, .. } = w;
    selected.set(Some(n));
    list.scroll_to_index(n as u32, percentage(0.3), px(0.0), false);
}

/// Lets the lines of the Log Space `id` go (its Bookmarks stay in its
/// entry once nothing reads it). Whether it is a Live one.
pub(crate) fn let_go_lines(w: Ws, id: u64) -> bool {
    let mut live = false;
    crate::spaces::update_entries(w, |v| {
        if let Some(e) = v.iter_mut().find(|e| e.id == id) {
            crate::spaces::bookmark_mirror::fold_entry(e, true);
            e.loaded = None;
            live = e.kind == SpaceKind::Live;
        }
    });
    live
}

/// Puts `space` as the lines of the Log Space `id` (made, of `kind`, if
/// there is none): it was read, read again, or a Live one grew. A Live one
/// that starts on a Scope gives it back, for `live::scope::started` to apply (a Static one is read again here).
pub fn put_loaded(w: Ws, id: u64, kind: SpaceKind, space: Arc<Space>) -> Option<Started> {
    let mut v = w.spaces.get_untracked();
    // The Scope a Log Space starts on, when this reading gives it one (the ★ Saved Scope of its format).
    let mut started: Option<Started> = None;
    match v.iter_mut().find(|e| e.id == id) {
        Some(e) => {
            let before = e.scope.clone();
            e.read_from(&space);
            // Highlights: a Log Space read for the first time starts on the ★ of its format; one read again whose format changed follows the ★ of the new one.
            crate::spaces::highlights::reading_changed(e, &space);
            if e.scope != before {
                started = Some(Started { live: e.kind == SpaceKind::Live, scope: e.scope.clone() });
            }
        }
        None => {
            let mut e = SpaceEntry::new(id, space.name.clone(), kind, ViewState::for_new(w));
            e.read_from(&space);
            // A copy made by Copy as one file keeps the order it was copied in (row-order).
            if kind == SpaceKind::Static && space.files.iter().any(|f| f.has_row_sources()) {
                e.row_order = Some(log_core::row_order::RowOrder::File);
            }
            crate::spaces::highlights::start_highlights(&mut e, &space);
            e.scope = log_core::scope::starting(&crate::spaces::highlights::key_of_space(&space));
            if e.scope.is_applied() {
                started = Some(Started { live: kind == SpaceKind::Live, scope: e.scope.clone() });
            }
            v.push(e);
        }
    }
    crate::spaces::set_entries(w, v);
    let s = started?;
    if s.live {
        return Some(s);
    }
    // A Static one is read again under it.
    schedule_save(w);
    if w.spaces.with_untracked(|v| v.iter().any(|e| e.id == id && e.loaded.is_some())) {
        crate::spaces::open::load_planned(w, id, false, std::rc::Rc::new(|e: &SpaceEntry| Some(e.clone())));
    }
    None
}

/// The key of the view the log tab shows: its Log Space's id and the
/// file of a File View (None: nothing shows). Not tracked.
pub fn view_key(w: Ws) -> Option<(u64, Option<usize>)> {
    w.file.with_untracked(|f| f.as_ref().map(|f| (f.id, f.part)))
}

/// `view_key`, tracked: an effect or a view using it runs again when it changes
/// (not for a Live batch: the memo `Ws::shown_key` stays equal).
pub fn view_key_tracked(w: Ws) -> Option<(u64, Option<usize>)> {
    w.shown_key.get()
}

/// The tab the log tab shows (whether or not a page covers it): the
/// user's tab of the view shown, or the Agent Tab whose View shows.
pub fn shown_tab(w: Ws) -> Option<usize> {
    untracked(|| shown_tab_tracked(w))
}

/// [`crate::spaces::show::shown_tab`], tracked: a view using it is drawn again when it
/// changes. An Agent Tab shows by its View (its Log Space read or not yet).
pub fn shown_tab_tracked(w: Ws) -> Option<usize> {
    let view = w.shown.get();
    if !view.is_user() {
        return w.tabs.with(|v| v.iter().position(|t| !t.is_user() && t.view == view));
    }
    let (id, part) = view_key_tracked(w)?;
    w.tabs.with(|v| v.iter().position(|t| t.is_user() && t.space == id && t.part == part))
}

/// The user showed a tab: the tab strip brings the shown tab into sight.
pub fn note_tab_shown(w: Ws) {
    crate::spaces::reveal_tab(w);
}

/// Shows the right dock at panel `p` (a Log Space's tab, where the panels are).
pub fn show_panel(w: Ws, p: Panel) {
    w.page.set(None);
    w.panel.set(p);
    w.side.set(true);
}

pub fn space_name(w: Ws) -> String {
    let Ws { shown_name, .. } = w;
    let n = shown_name.get();
    if n.is_empty() { "No Log Space".to_string() } else { n }
}
