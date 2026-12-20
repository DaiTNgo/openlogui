//! The Highlight Rules' Commands for agents (the Project's rules: from any tab). Thin.

use crate::palette::Command;

/// Add Rule, Edit Rule, Remove Rule (agent-group-mcp 5.7).
pub fn commands() -> Vec<Command> {
    use crate::view::cmds as vc;
    vec![
        // The Project's rules: from any tab.
        Command { log_only: false, ..vc::agent("highlight.add_rule", "Highlight", "Add Rule", vc::ADD_RULE, vc::add_rule) },
        Command { log_only: false, ..vc::agent("highlight.edit_rule", "Highlight", "Edit Rule", vc::EDIT_RULE, vc::edit_rule) },
        Command { log_only: false, ..vc::agent("highlight.remove_rule", "Highlight", "Remove Rule", vc::REMOVE_RULE, vc::remove_rule) },
    ]
}
