//! The Filter's and the Scope's Commands, for the Palette and MCP (the functions behind them are the View's: `view/cmds.rs`).
//! Thin: each is a View command on the View of the run.

use crate::palette::Command;

/// Scope: Set Values, Set Text, Show All Lines, Clear All, Drop Held Lines Now (an agent changes it as the user does; Saved Scopes have no Command at all).
pub fn scope() -> Vec<Command> {
    use crate::view::cmds as vc;
    vec![
        // The Scope with `args` (main-view-scope 5.5): an agent changes it as the user does; Saved Scopes have no Command at all.
        vc::agent("scope.set", "Scope", "Set Values", vc::SCOPE_SET, vc::set_scope),
        vc::agent("scope.set_text", "Scope", "Set Text", vc::SCOPE_TEXT, vc::set_scope_text),
        vc::both("scope.show_all", "Scope", "Show All Lines", &[], vc::scope_show_all),
        vc::both("scope.clear_all", "Scope", "Clear All", &[], vc::scope_clear),
        vc::both("scope.drop_held", "Scope", "Drop Held Lines Now", &[], vc::scope_drop),
    ]
}

/// Filter: Set Values, Set Custom Value, Clear Column, Set Time Range, Clear Time Range, Pause / Resume, Clear All.
pub fn filter() -> Vec<Command> {
    use crate::view::cmds as vc;
    vec![
        vc::agent("filter.set", "Filter", "Set Values", vc::FILTER_SET, vc::set_filter),
        vc::agent("filter.set_custom", "Filter", "Set Custom Value", vc::FILTER_CUSTOM, vc::set_custom),
        vc::agent("filter.clear_column", "Filter", "Clear Column", vc::FILTER_COLUMN, vc::clear_column),
        vc::agent("filter.set_time_range", "Filter", "Set Time Range", vc::TIME_RANGE, vc::set_time_range),
        vc::both("filter.clear_time_range", "Filter", "Clear Time Range", &[], vc::clear_time_range),
        Command { on: Some(vc::filter_paused), ..vc::both("filter.pause", "Filter", "Pause / Resume", vc::PAUSE, vc::pause_filter) },
        vc::both("filter.clear_all", "Filter", "Clear All", &[], vc::clear_filter),
    ]
}
