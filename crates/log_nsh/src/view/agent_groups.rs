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
use crate::highlight::of_view::{entry_highlights, highlights_of, no_user_log, put_entry_highlights, set_highlights_of, sync_window_rules, user_space};
use log_core::hl_template::SpaceHighlights;
use log_core::hl_template_store::{self as templates, HighlightTemplateStore};
use crate::spaces::entry::{TabRef, ViewState, schedule_save};
use crate::ws::{Undo, ViewId, Ws};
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
