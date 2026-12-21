//! Commands of Search: the Regex switch.
//! Those on a View run on an Agent Tab in the background too.

use crate::ws::cmd::ctx::Ctx;
use crate::ws::cmd::Command;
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
