//! Closing a tab (the user's or an Agent Tab): the tab goes, its Agent Tab's View with it, and the
//! Log Space lets its lines go when no tab has it (ADR 0048 R12: it drops the View, so it is `view/`'s).

use crate::spaces::entry::SpaceKind;
use crate::ws::*;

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
pub(crate) fn let_go_lines(w: Ws, id: u64) -> bool {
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

