//! "Apply to my view" and Highlight Rules of the user's tab and of Agent
//! Tabs (ADR-0025): the Agent Tab's looks ([`ViewLooks`]) copied to the
//! user's tab with one Undo, and the rule Commands the `highlight.*` MCP
//! tools run. They write the view's state, so they live here (ADR 0048 R12);
//! `mcp/` keeps only the tools that call them.

use crate::view::{TabView};
use log_core::view_cols::{Cols};
use crate::command::ctx::Ctx;
use crate::ws::acting;
use crate::filter::compute::{ColInfo, Rule, RuleKind, parse_rule};
use crate::highlight::SpaceHighlightsExt as _;
use log_core::hl_template::{SpaceHighlights, Template};
use log_core::hl_template_store::{self as templates, HighlightTemplateStore};
use crate::spaces::entry::{TabRef, ViewState, schedule_save};
use crate::spaces::agent_groups::TABS_MAX;
use crate::ws::{GroupId, Undo, ViewId, Ws};
use log_core::filter::FilterState;
use log_core::palette::HighlightColor;
use nsh_core::prelude::*;

/// What "Apply to my view" copies, and its Undo puts back: Search, its
/// Regex, the Filter (with the columns of its panel), its Time Range, the
/// columns, and the whole Highlight state (the Template followed or the own
/// list, and the rules switched off).
#[derive(Clone, PartialEq)]
pub struct ViewLooks {
    pub query: String,
    pub regex: bool,
    pub filter: FilterState,
    pub filter_columns: Vec<String>,
    pub time_from: String,
    pub time_to: String,
    pub cols: Cols,
    pub det_cols: Vec<String>,
    pub highlights: SpaceHighlights,
}

impl ViewLooks {
    fn of_kept(v: &ViewState, highlights: SpaceHighlights) -> Self {
        ViewLooks {
            query: v.query.clone(),
            regex: v.regex,
            filter: v.filter.clone(),
            filter_columns: v.filter_columns.clone(),
            time_from: v.time_from.clone(),
            time_to: v.time_to.clone(),
            cols: v.cols.clone(),
            det_cols: v.det_cols.clone(),
            highlights,
        }
    }

    /// Puts the view part into `v`; the Highlight state is given back, for the Log Space's entry.
    fn into_kept(self, v: &mut ViewState) -> SpaceHighlights {
        v.query = self.query;
        v.regex = self.regex;
        v.filter = self.filter;
        v.filter_columns = self.filter_columns;
        v.time_from = self.time_from;
        v.time_to = self.time_to;
        v.cols = self.cols;
        v.det_cols = self.det_cols;
        self.highlights
    }
}

/// How far a colour used again moves toward the text colour, so it still

/// "Apply to my view" of the Agent Tab of View `view`: its Search, Regex,
/// Filter, Time Range, columns and Highlight state (the Template it
/// follows or its own list, with the rules switched off) go to the
/// user's tab of its Log Space (or File View), opened if there is none,
/// which then shows; the status bar says so, with one Undo for all of
/// it. The Agent Tab stays as it is.
pub fn apply_to_my_view(w: Ws, view: ViewId) {
    let Some(t) = w.tabs.with_untracked(|v| v.iter().find(|t| !t.is_user() && t.view == view).copied()) else { return };
    let Some(v) = crate::view::actions::view(w, view) else { return };
    let k = v.capture();
    let looks = ViewLooks::of_kept(&k, v.highlights.map(|h| h.get_untracked()).unwrap_or_default());
    let at = (t.space, t.part);
    let before = user_looks(w, at);
    put_user_looks(w, at, looks);
    // Show the user's tab: its kept view (just written) is put back.
    if !(w.shown.get_untracked().is_user() && crate::spaces::show::view_key(w) == Some(at)) {
        crate::live::open_entry::open_entry(w, t.space, t.part);
    } else {
        w.page.set(None);
    }
    let name = crate::spaces::show::name_of(w, t.space).unwrap_or_default();
    w.did(format!("Applied the Agent Tab's Filter, Search, columns and Highlights to your tab {name}"), crate::view::Undo::Applied { at, before: Box::new(before) });
}

/// Whether the user's view of `at` lives in the window's signals now (its
/// tab shows), not in its Log Space's kept view.
fn user_view_shows(w: Ws, at: (u64, Option<usize>)) -> bool {
    w.shown.get_untracked().is_user() && crate::spaces::show::view_key(w) == Some(at)
}

/// What the user's view of `at` (a Log Space, or a File View of it) holds now.
pub(crate) fn user_looks(w: Ws, at: (u64, Option<usize>)) -> ViewLooks {
    let highlights = entry_highlights(w, at.0).unwrap_or_default();
    if user_view_shows(w, at) {
        return ViewLooks::of_kept(&ViewState::capture(w), highlights);
    }
    let kept = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == at.0).map(|e| e.view_of(at.1))).unwrap_or_default();
    ViewLooks::of_kept(&kept, highlights)
}

/// The user's view of `at` takes `looks`: the window's signals while it
/// shows, else the view its Log Space keeps for it (put back when it shows).
pub(crate) fn put_user_looks(w: Ws, at: (u64, Option<usize>), looks: ViewLooks) {
    if user_view_shows(w, at) {
        batch(|| {
            // The Highlight state is the Log Space's (its entry); the window's list follows.
            put_entry_highlights(w, at.0, looks.highlights.clone());
            sync_window_rules(w);
            w.query.set(looks.query);
            w.regex.set(looks.regex);
            w.fh.filter.set(looks.filter);
            w.fh.shown.set(looks.filter_columns);
            w.time_from.set(looks.time_from);
            w.time_to.set(looks.time_to);
            w.cols.set(looks.cols);
            w.det_cols.set(looks.det_cols);
        });
        return;
    }
    w.spaces.update(|v| {
        if let Some(e) = v.iter_mut().find(|e| e.id == at.0) {
            let mut kept = e.view_of(at.1);
            e.highlights = looks.into_kept(&mut kept);
            e.keep_view(at.1, kept);
        }
    });
    schedule_save(w);
}

// ----- Highlight Rules of the user's tab and of Agent Tabs ---------------------
//
// Spec `highlight-rule` ("Highlight Rule của Agent Tab"), openspec
// `per-space-highlight-templates` section 7. The user's View keeps its
// Highlight state in its Log Space (`SpaceEntry::highlights`); an Agent Tab
// keeps its own in `TabView::highlights`, copied from the user's when it
// opened. The `highlight.*` tools change one or the other, never a Template.

/// What Log Space `space` keeps as its Highlight state (None: no such Log Space).
fn entry_highlights(w: Ws, space: u64) -> Option<SpaceHighlights> {
    w.spaces.with_untracked(|v| v.iter().find(|e| e.id == space).map(|e| e.highlights.clone()))
}

/// Log Space `space` keeps `h` (saved with it). Nothing when it holds `h` already.
fn put_entry_highlights(w: Ws, space: u64, h: SpaceHighlights) {
    if w.spaces.with_untracked(|v| v.iter().find(|e| e.id == space).is_none_or(|e| e.highlights == h)) {
        return;
    }
    w.spaces.update(|v| {
        if let Some(e) = v.iter_mut().find(|e| e.id == space) {
            e.highlights = h;
        }
    });
    schedule_save(w);
}

/// Keeps the window's list of rules the one in force for the tab shown (its
/// Log Space's, or an Agent Tab's own): worked out again when the tab, the
/// Log Spaces, the Highlight Templates or the Theme change (a deleted Template first lets the Agent Tabs that followed it keep its rules). Called once, by
/// the root component.
pub(crate) fn install_window_rules(w: Ws) {
    effect(move || {
        crate::kit::tokens::track();
        let _ = w.groups.templates().get();
        let _ = w.shown.get();
        let _ = crate::spaces::show::view_key_tracked(w);
        w.spaces.with(|_| ());
        untracked(|| {
            // A Template was deleted: an Agent Tab that followed it keeps its rules as its own list.
            if let Some(t) = w.groups.take_deleted() {
                for v in w.views.with_untracked(|v| v.clone()) {
                    if let Some(h) = v.highlights {
                        h.update(|h| {
                            h.on_template_deleted(&t);
                        });
                    }
                }
            }
            sync_window_rules(w);
        });
    });
}

/// The window's list of rules (`w.fh.rules`, what the Highlights panel lists
/// and the window's View paints with) is the one in force for the View that
/// shows: the user's Log Space's, or the Agent Tab's own. Called when an
/// Agent Tab shows and after a change to the state of the View that shows.
pub fn sync_window_rules(w: Ws) {
    let Some(h) = highlights_of(w, w.shown.get_untracked()) else { return };
    let rules = templates::with(|s| h.effective_now(s));
    if w.fh.rules.with_untracked(|r| *r != rules) {
        w.fh.rules.set(rules);
    }
}

/// Undo of a `highlight.*` call (`crate::highlight::Undo::ViewHighlights`).
pub fn put_highlights_back(w: Ws, view: ViewId, space: u64, before: SpaceHighlights) {
    w.fh.cancel_edit();
    w.fh.recolor.set(None);
    if view.is_user() {
        put_entry_highlights(w, space, before);
    } else if let Some(sig) = crate::view::actions::view(w, view).and_then(|v| v.highlights) {
        sig.set(before);
    }
    sync_window_rules(w);
}

/// A new Agent Tab's View `v` on Log Space `space` starts with the user's
/// Log Space's Highlight state: the same Template or own list, the same
/// rules switched off. (Called by `crate::view::actions::open_agent_tab`.)
pub fn start_agent_highlights(w: Ws, v: TabView, space: u64) {
    if let (Some(sig), Some(h)) = (v.highlights, entry_highlights(w, space)) {
        sig.set(h);
    }
}

impl TabView {
    /// The Highlight Rules this View paints with, as the panel lists them:
    /// the user's View the window's (`w.fh.rules`, the user's Log Space's in
    /// force), an Agent Tab its own state's. Tracked: it also follows a
    /// Template library change and the Theme.
    pub fn rules_in_force(&self, w: Ws) -> Vec<Rule> {
        match self.highlights {
            None => w.fh.rules.get(),
            Some(h) => {
                let _ = w.groups.templates().get();
                crate::kit::tokens::track();
                h.with(|h| templates::with(|s| h.effective_now(s)))
            }
        }
    }
}

/// The Log Space the user's tab is on, also while an Agent Tab covers it.
pub fn user_space(w: Ws) -> Option<u64> {
    let key = if w.shown.get_untracked().is_user() { crate::spaces::show::view_key(w) } else { crate::view::actions::user_key(w) };
    key.map(|k| k.0)
}

/// The Highlight state of View `view` now: the user's (its Log Space's)
/// or an Agent Tab's. None: no Log Space shows in the user's tab, or the
/// Agent Tab is closed. Not tracked.
pub fn highlights_of(w: Ws, view: ViewId) -> Option<SpaceHighlights> {
    if view.is_user() {
        return entry_highlights(w, user_space(w)?);
    }
    crate::view::actions::view(w, view)?.highlights.map(|h| h.get_untracked())
}

/// View `view`'s Highlight state becomes `h` (no Undo step, no status
/// note: the caller says them), and the window's list follows when `view`
/// shows. Why not, when there is no such state ([`crate::view::agent_groups::highlights_of`]).
pub fn set_highlights_of(w: Ws, view: ViewId, h: SpaceHighlights) -> Result<(), String> {
    if view.is_user() {
        let space = user_space(w).ok_or_else(no_user_log)?;
        put_entry_highlights(w, space, h);
    } else {
        let sig = crate::view::actions::view(w, view).and_then(|v| v.highlights).ok_or_else(|| format!("there is no Agent Tab with view {} now (it was closed)", view.0))?;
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
    w.groups.templates_changed(deleted.cloned());
    sync_window_rules(w);
}

fn no_user_log() -> String {
    "no Log Space shows in the user's tab, so it has no Highlight Rules".to_string()
}

/// What an agent's `highlight.*` call changes: the Highlight state of its
/// View (`cx.view`: an Agent Tab's, or the user's Log Space's), never a
/// Template. `f` changes a copy; when that differs the View takes it, in the
/// user's tab with a status note and one Undo, in an Agent Tab with neither
/// (spec `agent-group`: a change inside an Agent Tab says nothing).
fn change_highlights<R>(cx: &Ctx, toast: &str, f: impl FnOnce(&HighlightTemplateStore, &mut SpaceHighlights) -> Result<R, String>) -> Result<R, String> {
    let w = cx.w;
    let mut h = highlights_of(w, cx.view).ok_or_else(no_user_log)?;
    let before = h.clone();
    let out = templates::with(|s| f(s, &mut h))?;
    if h != before {
        let space = user_space(w);
        set_highlights_of(w, cx.view, h)?;
        if cx.view.is_user() {
            if let Some(space) = space {
                acting(cx.actor.as_deref(), || w.did(toast.to_string(), crate::highlight::Undo::ViewHighlights { view: cx.view, space, before: Box::new(before) }));
            }
        }
    }
    Ok(out)
}

/// Whether the View of `cx` has Highlight Rule `id`.
pub fn has_rule(cx: &Ctx, id: u64) -> bool {
    highlights_of(cx.w, cx.view).is_some_and(|h| templates::with(|s| h.rules(s).iter().any(|r| r.id == id)))
}

/// Highlight Rule `id` of the View of `cx`, as in force (with its switch).
pub fn rule_of(cx: &Ctx, id: u64) -> Option<Rule> {
    let h = highlights_of(cx.w, cx.view)?;
    templates::with(|s| h.effective_now(s)).into_iter().find(|r| r.id == id)
}

/// `highlight.add_rule`: the condition `typed` (read against `cols`) in
/// `color` (None: New rule's, which then moves to the next) at the end of the
/// list of the View of `cx`. A View following a Template leaves it (it is
/// then its own list, ●). The rule's id (unique app-wide).
pub fn add_rule(cx: &Ctx, typed: &str, color: Option<u32>, cols: &[ColInfo]) -> Result<u64, String> {
    let w = cx.w;
    let chosen = color.unwrap_or_else(|| w.fh.new_color.get_untracked());
    // Outside the library's lock (`with` below): the counter is the library's.
    // Read first, so a condition that does not read uses up no id.
    parse_rule(1, typed, chosen, cols)?;
    let id = templates::next_rule_id();
    let rule = parse_rule(id, typed, chosen, cols)?;
    change_highlights(cx, "Added a Highlight Rule", |s, h| {
        h.edit(s, crate::kit::colors::tone(), |v| v.push(rule));
        Ok(())
    })?;
    if color.is_none() {
        // The next rule gets the next color.
        let colors = crate::filter::compute::rule_colors();
        let at = colors.iter().position(|c| *c == chosen).unwrap_or(0);
        w.fh.new_color.set(colors[(at + 1) % colors.len()]);
    }
    Ok(id)
}

/// `highlight.edit_rule`: rule `id` takes the condition `typed`, the color
/// `color` and the switch `on` (each if given); it keeps its place. One
/// Undo step. The switch is the View's and never leaves a Template.
pub fn edit_rule(cx: &Ctx, id: u64, typed: Option<&str>, color: Option<u32>, on: Option<bool>, cols: &[ColInfo]) -> Result<(), String> {
    change_highlights(cx, "Edited the Highlight Rule", |s, h| {
        let tone = crate::kit::colors::tone();
        let old = h.effective(s, tone).into_iter().find(|r| r.id == id).ok_or_else(|| format!("there is no Highlight Rule {id}"))?;
        let parsed = typed.map(|t| parse_rule(id, t, color.unwrap_or(old.color), cols)).transpose()?;
        if parsed.is_some() || color.is_some() {
            h.edit(s, tone, |v| {
                let Some(r) = v.iter_mut().find(|r| r.id == id) else { return };
                if let Some(mut p) = parsed {
                    p.on = r.on;
                    *r = p;
                } else if let Some(c) = color {
                    r.color = c;
                    if let RuleKind::Column(hc) = &mut r.kind {
                        hc.color = HighlightColor::Custom(log_core::palette::format_hex(c));
                    }
                }
            });
        }
        if let Some(on) = on {
            h.set_on(id, on);
        }
        Ok(())
    })
}

/// `highlight.remove_rule`: rule `id` leaves the list of the View of `cx` (one Undo step).
pub fn remove_rule(cx: &Ctx, id: u64) -> Result<(), String> {
    change_highlights(cx, "Removed the Highlight Rule", |s, h| {
        if !h.rules(s).iter().any(|r| r.id == id) {
            return Err(format!("there is no Highlight Rule {id}"));
        }
        h.edit_hl(s, |v| v.retain(|r| r.id != id));
        Ok(())
    })
}

// ----- Agent Tabs opened and closed ------------------------------------------

/// An Agent Tab leaves `Ws::tabs` (its tab closed, or the file it showed was taken out of its
/// Log Space: `spaces::actions::file_removed`): its View is let go. Called once at the window's start.
pub fn watch_tabs(w: Ws) {
    effect(move || {
        let tabs = w.tabs.get();
        untracked(|| {
            let gone: Vec<ViewId> = w.views.with_untracked(|vs| vs.iter().map(|v| v.id).filter(|id| !tabs.iter().any(|t| !t.is_user() && t.view == *id)).collect());
            for id in gone {
                crate::view::actions::drop_view(w, id);
            }
        });
    });
}

/// Opens an Agent Tab of group `id` on the Log Space `space` (or its file
/// `part` alone), or gives the one the group has there: its View. Nothing
/// shows ([`crate::view::actions::open_agent_tab`]). Refused when the group is closed, has
/// [`TABS_MAX`](crate::spaces::agent_groups::TABS_MAX) tabs already, or there is no such Log Space.
pub fn open_group_tab(w: Ws, id: GroupId, space: u64, part: Option<usize>) -> Result<ViewId, String> {
    let Some(g) = crate::spaces::agent_groups::group(w, id) else { return Err("This Agent Group is closed.".to_string()) };
    if let Some(v) = crate::view::actions::agent_tab(w, id, space, part) {
        return Ok(v);
    }
    if crate::spaces::agent_groups::group_tabs(w, id).len() >= TABS_MAX {
        return Err(format!("The Agent Group \"{}\" already has {} Agent Tabs, the most a group can have: close one (close_tab) before opening another.", g.name, TABS_MAX));
    }
    crate::view::actions::open_agent_tab(w, id, space, part).ok_or_else(|| format!("There is no Log Space {space}."))
}

/// Closes the Agent Tab of View `view` (its group stays, even with no tab).
pub fn close_agent_tab(w: Ws, view: ViewId) -> Result<(), String> {
    match w.tabs.with_untracked(|v| v.iter().position(|t| !t.is_user() && t.view == view)) {
        Some(i) => {
            crate::view::tabs::close_tab(w, i);
            Ok(())
        }
        None => Err("There is no such Agent Tab: it was closed.".to_string()),
    }
}

/// Close group: every Agent Tab of group `id` closes, and the group goes
/// (its code names nothing from now on). Log Spaces its agent made stay.
/// If one of its tabs showed, the user's tab that showed before shows again.
pub fn close_group(w: Ws, id: GroupId) {
    let shown_in_group = crate::spaces::show::shown_tab(w).and_then(|i| w.tabs.with_untracked(|v| v.get(i).map(|t| t.group == Some(id)))).unwrap_or(false);
    if shown_in_group {
        // Back to the user's tab it covered (else the user's last tab), not to a sibling.
        let back = crate::view::actions::user_key(w);
        let to = w.tabs.with_untracked(|v| v.iter().position(|t| t.is_user() && back == Some((t.space, t.part))).or_else(|| v.iter().rposition(|t| t.is_user())));
        match to {
            Some(i) => crate::view::tabs::activate_tab(w, i),
            None => crate::spaces::show::activate(w, None),
        }
    }
    while let Some(i) = w.tabs.with_untracked(|v| v.iter().rposition(|t| t.group == Some(id))) {
        crate::view::tabs::close_tab(w, i);
    }
    w.groups.remove(id);
}

/// For the MCP layer, after a call of group `id`'s agent changed its
/// Agent Tab of View `view`: while the group follows, that tab shows
/// (its group unfolded). Nothing else changes what the user sees.
pub fn agent_touched(w: Ws, id: GroupId, view: ViewId) {
    let Some(g) = crate::spaces::agent_groups::group(w, id) else { return };
    if !g.follow || view.is_user() || !w.tabs.with_untracked(|v| v.iter().any(|t| t.group == Some(id) && t.view == view)) {
        return;
    }
    if !g.open {
        crate::spaces::agent_groups::change_group(w, id, |g| g.open = true);
    }
    if w.shown.get_untracked() != view || w.page.with_untracked(|p| p.is_some()) {
        crate::view::actions::show_view(w, view);
    }
}
