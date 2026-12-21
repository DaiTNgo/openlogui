//! The Focus Tabs' Commands for agents. Thin.

use crate::command::Command;

/// Open, Close, Duplicate, Switch (agent-group-mcp 5.7).
pub fn commands() -> Vec<Command> {
    use crate::view::cmds as vc;
    let mut out = vec![
        vc::agent("focus_tab.open", "Focus Tab", "Open", vc::OPEN_TAB, vc::open_focus_tab),
        vc::agent("focus_tab.close", "Focus Tab", "Close", vc::CLOSE_TAB, vc::close_focus_tab),
        vc::agent("focus_tab.duplicate", "Focus Tab", "Duplicate", vc::DUPLICATE_TAB, vc::duplicate_focus_tab),
        vc::agent("focus_tab.switch", "Focus Tab", "Switch", vc::SWITCH_TAB, vc::switch_focus_tab),
    ];
    // The Patterns tab's (parity 09).
    out.extend(super::patterns::cmds::commands());
    out
}
