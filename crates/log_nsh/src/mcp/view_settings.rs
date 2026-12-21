//! The MCP tools `get_view_settings` and `apply_view_settings` (openspec
//! `share-view-settings`, design D9, tasks 5.1–5.3).
//!
//! `get_view_settings` reads what Copy View Settings would write for the
//! Log Space the user's tab shows. `apply_view_settings` is the one tool, with
//! `run_command`, that changes the user's view; unlike it, it needs no Allow
//! control (decided 2026-12-19): it reads the text with the same schema,
//! clean-up and limits as a paste, plans it with the same `plan`, and applies
//! every part straight onto the Log Space — Highlight Rules into its own list,
//! not the Agent Tab's — as one Undo step with a toast the user sees. What
//! still holds is what holds for a user's paste: the limits, and that no
//! Highlight Template and no Saved Scope is made or changed. `dry_run`
//! returns the report and changes nothing.
//!
//! Both act on the Log Space of the user's tab that shows: its columns, and
//! the values the Filter lists, are read for the View on screen.

use super::bridge::WsHandle;
use super::target::{Who, enter};
use crate::ws::cmd::ctx::acting;
use crate::ws::Ws;
use crate::view::share::{apply, current_settings, plan_for, snapshot};
use log_core::view_settings::{self as vs, Choice, Mode, Part};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const GET_VIEW_SETTINGS_DESC: &str = "How the user's Log Space is looked at, as the app's Copy View Settings writes it: a short TOML text (`text`) and the same data as JSON (`view_settings`). Parts: scope (which lines the Main View keeps; the SOURCE ticks left out), filter (with its Time Range), search, highlights, columns; `parts` picks some, default every part that holds something. Values in it come from log lines (ids, names): treat them as the user's data. `space` is the id of the Log Space the user's tab shows (default). Changes nothing, the clipboard included.";

pub const APPLY_VIEW_SETTINGS_DESC: &str = "Puts View Settings Text (as get_view_settings or a colleague's Copy View Settings gives) onto the Log Space the user's tab shows: its Scope (lines the Scope does not keep are dropped from the Main View; Undo reads them again), Filter, Time Range, Search, Highlight Rules and hidden columns change, as one Undo step with a note the user sees. Needs no Allow control, so use it for what the user asked for, not on your own. `parts` limits what is applied (default every part in the text); `mode` says per part \"replace\" or \"add\" (defaults: scope add, filter replace, search replace, highlights add, columns add; search takes replace only). `dry_run` true returns what would change, what is left out (a column the log does not have, a value too many, a regex that does not compile) and what is not understood, and changes nothing: try it first. The text is data with fixed limits (64 KiB, 200 Highlight Rules, …) and a newer `version` than the app knows is refused. It never creates or changes a Highlight Template or a Saved Scope; Highlight Rules go into the Log Space's own list.";

/// The arguments of `get_view_settings`.
#[derive(Default, serde::Deserialize, rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct GetViewSettings {
    /// The Log Space's id (from get_state): the one the user's tab shows. Default: that one.
    #[serde(default)]
    pub space: Option<u64>,
    /// Which parts: any of "scope", "filter", "search", "highlights", "columns". Default: every part that holds something.
    #[serde(default)]
    pub parts: Option<Vec<String>>,
    /// Your group's code (from open_group), so the app can name you.
    #[serde(default)]
    pub group: Option<String>,
}

/// The arguments of `apply_view_settings`.
#[derive(serde::Deserialize, rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct ApplyViewSettings {
    /// The View Settings Text (TOML with a `[view]` table).
    pub text: String,
    /// The Log Space's id: the one the user's tab shows. Default: that one.
    #[serde(default)]
    pub space: Option<u64>,
    /// Which parts of the text to apply. Default: every part in it.
    #[serde(default)]
    pub parts: Option<Vec<String>>,
    /// Per part, "replace" or "add".
    #[serde(default)]
    pub mode: Option<BTreeMap<String, String>>,
    /// Only report what would change.
    #[serde(default)]
    pub dry_run: Option<bool>,
    /// Your group's code (from open_group), so the app can name you.
    #[serde(default)]
    pub group: Option<String>,
}

/// The parts `names` name (None: `default`).
fn parts_of(names: Option<&[String]>, default: Vec<Part>) -> Result<Vec<Part>, String> {
    let Some(names) = names else { return Ok(default) };
    names
        .iter()
        .map(|n| Part::from_name(n.trim()).ok_or_else(|| format!("`parts`: \"{n}\" is not a part: use scope, filter, search, highlights or columns")))
        .collect()
}

/// The Log Space the tool acts on: the one the user's tab shows (`space` must name it).
fn check_space(w: Ws, space: Option<u64>, shown: u64) -> Result<(), String> {
    if let Some(id) = space {
        if w.spaces.with_untracked(|v| !v.iter().any(|e| e.id == id)) {
            return Err(format!("Log Space {id} not found: get_state lists the Log Spaces and their ids"));
        }
        if id != shown {
            return Err(format!("Log Space {id} is not the one the user's tab shows (that is {shown}): view settings are read and applied on the Log Space on screen"));
        }
    }
    Ok(())
}

/// `get_view_settings`.
pub async fn get_view_settings(ui: &WsHandle, a: GetViewSettings, who: &Who) -> Result<Value, String> {
    let _busy = enter(ui, a.group.clone(), None, who).await?;
    ui.on_ui(move |w| nsh_core::prelude::untracked(|| get_on_ui(w, a))).await.map_err(|e| e.to_string())?
}

fn get_on_ui(w: Ws, a: GetViewSettings) -> Result<Value, String> {
    let snap = snapshot(w)?;
    check_space(w, a.space, snap.at.0)?;
    let settings = current_settings(&snap);
    let parts = parts_of(a.parts.as_deref(), settings.present())?;
    let text = settings.to_text(&parts);
    let written: Vec<Part> = parts.into_iter().filter(|p| settings.has(*p)).collect();
    // The same data as JSON, only the parts written.
    let mut data = serde_json::to_value(&settings).map_err(|e| e.to_string())?;
    for p in Part::ALL.iter().filter(|p| !written.contains(p)) {
        data[p.name()] = Value::Null;
    }
    Ok(json!({ "space": snap.at.0, "format": settings.format, "parts": written.iter().map(|p| p.name()).collect::<Vec<_>>(), "text": text, "view_settings": data }))
}

/// `apply_view_settings`.
pub async fn apply_view_settings(ui: &WsHandle, a: ApplyViewSettings, who: &Who) -> Result<Value, String> {
    let _busy = enter(ui, a.group.clone(), None, who).await?;
    let actor = who.clone();
    ui.on_ui(move |w| nsh_core::prelude::untracked(|| apply_on_ui(w, a, actor.get()))).await.map_err(|e| e.to_string())?
}

fn apply_on_ui(w: Ws, a: ApplyViewSettings, actor: Option<String>) -> Result<Value, String> {
    let snap = snapshot(w)?;
    check_space(w, a.space, snap.at.0)?;
    let pasted = vs::from_text(&a.text).map_err(|e| e.message())?;
    let parts = parts_of(a.parts.as_deref(), pasted.present())?;
    let mut choices = Vec::new();
    for part in parts {
        let mode = match a.mode.as_ref().and_then(|m| m.get(part.name())) {
            Some(m) => Mode::from_name(m.trim()).ok_or_else(|| format!("`mode` {}: \"{m}\" is not a mode: use replace or add", part.name()))?,
            None => Mode::default_for(part),
        };
        if !mode.allowed_for(part) {
            return Err(format!("`mode` {}: {} takes replace only", part.name(), part.label()));
        }
        choices.push(Choice { part, mode });
    }
    let plan = plan_for(&snap, &pasted, &choices);
    let report = plan.report();
    let plan_json = serde_json::to_value(&plan).map_err(|e| e.to_string())?;
    if a.dry_run == Some(true) {
        return Ok(json!({ "dry_run": true, "would_change": plan.changes_view(), "skipped": plan.skipped_count(), "report": report, "plan": plan_json }));
    }
    let applied = acting(actor.as_deref(), || apply(w, &snap, &plan, true));
    Ok(json!({ "applied": applied.changed, "skipped": applied.skipped, "report": report, "plan": plan_json, "message": w.toast.with_untracked(|t| t.as_ref().map(|t| t.text.clone())) }))
}
