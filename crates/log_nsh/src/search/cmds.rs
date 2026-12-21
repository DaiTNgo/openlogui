//! Commands of Search: the Regex switch.
//! Those on a View run on an Agent Tab in the background too.

use crate::command::ctx::Ctx;
use crate::command::Command;
use serde_json::{Value, json};

pub fn commands() -> Vec<Command> {
    vec![Command { key: "mod+alt+r".into(), log_only: true, on: Some(|w| w.regex.get()), ..Command::view("search.regex", "Search", "Regex", toggle_regex) }]
}

/// Search's Regex switch of the View of `cx`: on or off.
fn toggle_regex(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    let on = !v.regex.get_untracked();
    v.regex.set(on);
    Ok(json!({ "on": on }))
}

/// Clear and Set Regex, on the View of the run (agent-group-mcp 5.1).
pub fn agent_commands() -> Vec<Command> {
    use crate::view::cmds as vc;
    vec![
        vc::both("search.clear", "Search", "Clear", &[], vc::clear_search),
        vc::agent("search.set_regex", "Search", "Set Regex", vc::SET_REGEX, vc::set_regex),
    ]
}

/// Search: Next / Previous Match; Focus Find: Next / Previous.
pub fn step_commands() -> Vec<Command> {
    use log_core::keymap::Command as K;
    let find = |id: &'static str, title: &'static str, run: fn(&Ctx) -> Result<Value, String>| Command { palette: false, log_only: true, scope: crate::palette::Scope::Window, ..Command::view(id, "Focus Find", title, run) };
    vec![
        Command { keymap: Some(K::NextMatch), log_only: true, ..Command::view("search.next_match", "Search", "Next Match", |cx| match_step(cx, true)) },
        Command { keymap: Some(K::PrevMatch), log_only: true, ..Command::view("search.prev_match", "Search", "Previous Match", |cx| match_step(cx, false)) },
        find("focus_find.next", "Next", |cx| find_hit(cx, true)),
        find("focus_find.prev", "Previous", |cx| find_hit(cx, false)),
    ]
}

/// Search: Next / Previous Match: the row now selected and where it is among the Matches ("2 of 5").
fn match_step(cx: &Ctx, forward: bool) -> Result<Value, String> {
    let stepped = super::step(cx, forward)?;
    let v = cx.tab_view()?;
    let rows = v.found.with_untracked(|m| m.rows.clone());
    let Some(row) = stepped.get("row").and_then(Value::as_u64).map(|r| r as usize) else {
        return Ok(json!({ "row": null, "position": super::position_text(None, rows.len(), "match", "matches") }));
    };
    Ok(json!({ "row": row, "position": super::position_text(rows.binary_search(&row).ok(), rows.len(), "match", "matches") }))
}

/// Focus Find: Next / Previous: the next Find hit of the open Focus Tab after the selected line, wrapping around.
fn find_hit(cx: &Ctx, forward: bool) -> Result<Value, String> {
    let w = cx.window()?;
    let hits = w.fp.hits.get_untracked().rows.len();
    crate::focus::tabs::find_step(w, forward);
    let row = w.fp.find_at.get_untracked();
    Ok(json!({ "row": row, "hits": hits }))
}
