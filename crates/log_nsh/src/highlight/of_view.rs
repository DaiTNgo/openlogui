//! The Highlight state of a View: the user's is its Log Space's (`SpaceEntry::highlights`), an Agent Tab's
//! is its own (`TabView::highlights`, held in `Ws::views`). Reading and writing it, keeping the window's list of
//! rules (`w.hl.rules`) the one in force for the tab shown, and the Template library's changes reaching it
//! (ADR 0048 R12: it is Highlight state, so it is `highlight/`'s; `view/agent_groups.rs` and `filter/` call it).

use crate::highlight::SpaceHighlightsExt as _;
use crate::ws::{ViewId, Ws};
use log_core::hl_template::{Source, SpaceHighlights, Template, same_list};
use log_core::hl_template_store::{self as templates, DeletedTemplate};
use nsh_core::prelude::*;

/// How the Highlight state the Log Spaces keep is written: the list is `spaces/`'s and `spaces/` sits above
/// `highlight/`, so whoever calls from a folder above passes this in (`spaces::highlights::put`). It calls
/// the closure with the id and the Highlight state of every Log Space, to change it in place.
pub type Put = fn(Ws, &mut dyn FnMut(u64, &mut SpaceHighlights));

/// What Log Space `space` keeps as its Highlight state (None: no such Log Space).
pub(crate) fn entry_highlights(w: Ws, space: u64) -> Option<SpaceHighlights> {
    w.spaces.with_untracked(|v| v.iter().find(|e| e.id == space).map(|e| e.highlights.clone()))
}

/// Log Space `space` keeps `h` (saved with it). Nothing when it holds `h` already.
pub(crate) fn put_entry_highlights(w: Ws, put: Put, space: u64, h: SpaceHighlights) {
    if w.spaces.with_untracked(|v| v.iter().find(|e| e.id == space).is_none_or(|e| e.highlights == h)) {
        return;
    }
    let mut h = Some(h);
    put(w, &mut |id, held| {
        if id == space {
            if let Some(h) = h.take() {
                *held = h;
            }
        }
    });
}

/// Keeps the window's list of rules the one in force for the tab shown (its
/// Log Space's, or an Agent Tab's own): worked out again when the tab, the
/// Log Spaces, the Highlight Templates or the Theme change. Called once, by
/// the root component.
pub(crate) fn install_window_rules(w: Ws) {
    effect(move || {
        let _t = crate::diagnostics::probe::timed("spaces.window_rules");
        crate::kit::tokens::track();
        let _ = w.groups.templates().get();
        let _ = w.shown.get();
        let _ = w.shown_key.get();
        w.spaces.with(|_| ());
        untracked(|| sync_window_rules(w));
    });
}

/// The window's list of rules (`w.hl.rules`, what the Highlights panel lists
/// and the window's View paints with) is the one in force for the View that
/// shows: the user's Log Space's, or the Agent Tab's own. Called when an
/// Agent Tab shows and after a change to the state of the View that shows.
pub fn sync_window_rules(w: Ws) {
    let Some(h) = highlights_of(w, w.shown.get_untracked()) else { return };
    let rules = templates::with(|s| h.effective_now(s));
    if w.hl.rules.with_untracked(|r| *r != rules) {
        w.hl.rules.set(rules);
    }
}

/// Undo of a `highlight.*` call (`Undo::ViewHighlights`).
pub fn put_highlights_back(w: Ws, put: Put, view: ViewId, space: u64, before: SpaceHighlights) {
    w.hl.cancel_edit();
    w.hl.recolor.set(None);
    if view.is_user() {
        put_entry_highlights(w, put, space, before);
    } else if let Some(sig) = agent_highlights(w, view) {
        sig.set(before);
    }
    sync_window_rules(w);
}

/// A new Agent Tab's View `v` on Log Space `space` starts with the user's
/// Log Space's Highlight state: the same Template or own list, the same
/// rules switched off. (Called by `view::actions::open_agent_tab`.)
pub fn start_agent_highlights(w: Ws, highlights: Option<Signal<SpaceHighlights>>, space: u64) {
    if let (Some(sig), Some(h)) = (highlights, entry_highlights(w, space)) {
        sig.set(h);
    }
}

/// The Log Space the user's tab is on, also while an Agent Tab covers it.
pub fn user_space(w: Ws) -> Option<u64> {
    let key = if w.shown.get_untracked().is_user() { view_key(w) } else { w.user_key.get() };
    key.map(|k| k.0)
}

/// The Highlight state of View `view` now: the user's (its Log Space's)
/// or an Agent Tab's. None: no Log Space shows in the user's tab, or the
/// Agent Tab is closed. Not tracked.
pub fn highlights_of(w: Ws, view: ViewId) -> Option<SpaceHighlights> {
    if view.is_user() {
        return entry_highlights(w, user_space(w)?);
    }
    Some(agent_highlights(w, view)?.get_untracked())
}

/// View `view`'s Highlight state becomes `h` (no Undo step, no status
/// note: the caller says them), and the window's list follows when `view`
/// shows. Why not, when there is no such state ([`highlights_of`]).
pub fn set_highlights_of(w: Ws, put: Put, view: ViewId, h: SpaceHighlights) -> Result<(), String> {
    if view.is_user() {
        let space = user_space(w).ok_or_else(no_user_log)?;
        put_entry_highlights(w, put, space, h);
    } else {
        let sig = agent_highlights(w, view).ok_or_else(|| format!("there is no Agent Tab with view {} now (it was closed)", view.0))?;
        sig.set(h);
    }
    sync_window_rules(w);
    Ok(())
}

/// The Template library changed (an event of `hl_template_store`):
/// Agent Tabs following a Template work their rules out again. `deleted`
/// is the Template just deleted (`ChangeKind::Deleted`): an Agent Tab
/// that followed it keeps its rules as its own list.
pub fn agent_templates_changed(w: Ws, deleted: Option<&Template>) {
    if let Some(t) = deleted {
        for v in w.views.with_untracked(|v| v.clone()) {
            if let Some(h) = v.highlights {
                h.update(|h| {
                    h.on_template_deleted(t);
                });
            }
        }
    }
    w.groups.templates_changed();
    sync_window_rules(w);
}

pub(crate) fn no_user_log() -> String {
    "no Log Space shows in the user's tab, so it has no Highlight Rules".to_string()
}


/// The Highlight state of the Agent Tab of View `view` (None: no such tab, or the user's View).
fn agent_highlights(w: Ws, view: ViewId) -> Option<Signal<SpaceHighlights>> {
    w.views.with_untracked(|v| v.iter().find(|v| v.id == view).and_then(|v| v.highlights))
}

/// Template `t` is gone from the library: every Log Space that followed it keeps its rules as its own list (its title says the Template was deleted), and so do the Agent Tabs. The ids of the Log Spaces that followed it.
pub fn forget_template(w: Ws, put: Put, t: &Template) -> Vec<u64> {
    let mut followers = Vec::new();
    if w.spaces.with_untracked(|v| v.iter().any(|e| e.highlights.following_id() == Some(t.id))) {
        put(w, &mut |id, held| {
            if held.on_template_deleted(t) {
                followers.push(id);
            }
        });
    }
    agent_templates_changed(w, Some(t));
    followers
}

/// The Undo of [`super::panel::delete_template`].
pub fn put_deleted_template_back(w: Ws, put: Put, d: DeletedTemplate, followers: Vec<u64>) {
    let t = d.template.clone();
    templates::update(|s| s.restore(d));
    if !followers.is_empty() {
        put(w, &mut |id, held| {
            if followers.contains(&id) {
                let back = matches!(&held.source, Source::Own { rules, from: Some((tid, _)) } if *tid == t.id && same_list(rules, &t.rules));
                if back {
                    held.source = Source::Following { template: t.id };
                }
            }
        });
    }
    agent_templates_changed(w, None);
}

/// The key of the view the log tab shows: its Log Space's id and the file of a File View (None: nothing shows). Not tracked.
pub(crate) fn view_key(w: Ws) -> Option<(u64, Option<usize>)> {
    w.file.with_untracked(|f| f.as_ref().map(|f| (f.id, f.part)))
}
