//! The Main View's tabs: showing a tab and closing tabs. A tab of an Agent Group has its own
//! View (`actions::drop_view` lets go of it); closing the last tab of a Log Space lets its
//! lines go and stops a Live one reading.

use crate::spaces::entry::TabRef;
use crate::ws::*;

/// Shows tab `i`: its Log Space or File View, read first if it is not;
/// an Agent Tab, its View.
pub fn activate_tab(w: Ws, i: usize) {
    let Some(t) = w.tabs.with_untracked(|v| v.get(i).copied()) else { return };
    crate::diagnostics::activity::record("switch-tab", format!("tab {} of {}", i + 1, w.tabs.with_untracked(|v| v.len())));
    if !t.is_user() {
        super::actions::show_view(w, t.view);
        return;
    }
    crate::live::open_entry::open_entry(w, t.space, t.part);
}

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
    crate::spaces::update_tabs(w, |v| {
        v.remove(i);
    });
    if !t.is_user() {
        // `shown` stays on it until another tab shows: `activate` then
        // does not take the window's signals for the user's view.
        super::actions::drop_view(w, t.view);
    }
    if was_shown {
        let left = w.tabs.with_untracked(|v| v.len());
        if left == 0 {
            crate::spaces::show::activate(w, None);
        } else {
            crate::view::tabs::activate_tab(w, i.min(left - 1));
        }
    }
    // Opened again, it starts with no Search and one Focus Tab (spec `focus-group`).
    if t.is_user() {
        crate::spaces::update_entries(w, |v| {
            if let Some(e) = v.iter_mut().find(|e| e.id == t.space) {
                e.forget_session(t.part);
            }
        });
    }
    let_go_unless_tabbed(w, t.space);
}

/// Moves the user's tab `from` (its Log Space and file part, as `TabRef`
/// keys) before, or after (`after`), the user's tab `to`: a drag along the
/// tab strip. Agent Tabs keep their places; a `from` equal to `to` changes nothing.
pub fn move_tab(w: Ws, from: (u64, Option<usize>), to: (u64, Option<usize>), after: bool) {
    crate::spaces::update_tabs(w, |v| {
        let is = |key: (u64, Option<usize>)| move |t: &TabRef| t.is_user() && (t.space, t.part) == key;
        let Some(a) = v.iter().position(is(from)) else { return };
        let t = v.remove(a);
        match v.iter().position(is(to)) {
            Some(b) => v.insert(if after { b + 1 } else { b }, t),
            None => v.insert(a, t),
        }
    });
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
    if crate::spaces::show::let_go_lines(w, id) {
        crate::live::stop(w, id);
    }
}
