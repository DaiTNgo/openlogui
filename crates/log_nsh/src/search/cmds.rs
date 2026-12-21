//! Commands of Search: the Regex switch.
//! Those on a View run on an Agent Tab in the background too.

use crate::command::ctx::Ctx;
use crate::command::Command;
use serde_json::{Value, json};

pub fn commands() -> Vec<Command> {
    vec![Command { key: "mod+alt+r".into(), log_only: true, on: Some(|w| w.search.regex().get()), ..Command::view("search.regex", "Search", "Regex", toggle_regex) }]
}

/// Search's Regex switch of the View of `cx`: on or off.
fn toggle_regex(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    let on = !v.regex.get_untracked();
    v.regex.set(on);
    Ok(json!({ "on": on }))
}

