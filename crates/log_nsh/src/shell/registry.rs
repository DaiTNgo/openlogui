//! R4: the one list of all features' commands. `Ws::new` hands it to the palette
//! (`Palette::new`), which knows no feature; a new feature adds one line here.

use crate::command::Command;

/// Every Command, in the order the Command Palette lists them ("All commands" and the Keymap page keep it).
pub fn all() -> Vec<Command> {
    commands()
}

/// Every feature's Commands. The order is not by feature: it is the order the palette showed its
/// commands in before they moved to their owners' `cmds.rs`, and the list is user-visible, so a feature's
/// commands sit in several places below (Workspace, then Compare, then Docks, then Scope ...). Pinned by
/// `the_palette_lists_its_commands_in_the_same_order` (`tests/registry_order.txt`).
pub fn commands() -> Vec<Command> {
    use crate::*;
    let mut out = Vec::new();
    out.extend(shell::cmds::workspace());
    out.extend(compare::cmds::commands());
    out.extend(shell::cmds::remove_space());
    out.extend(shell::cmds::docks());
    out.extend(view::cmds::scope_commands());
    out.extend(shell::cmds::panels());
    out.extend(view::cmds::search_commands());
    out.extend(view::cmds::filter_commands());
    out.extend(view::cmds::columns());
    out.extend(view::cmds::navigate());
    out.extend(inspector::cmds::show_hide());
    out.extend(view::cmds::bookmark_marker_commands());
    out.extend(view::cmds::highlight_commands());
    out.extend(view::cmds::focus_tab_commands());
    out.extend(palette::cmds::commands());
    out.extend(settings::cmds::appearance());
    // Log Space: rename, add and remove files, Log Format, read again (task 5.8).
    out.extend(live::space_group::commands());
    // Settings: a setting by key, a Shortcut (task 5.9).
    out.extend(settings::cmds::commands());
    out.extend(search::cmds::commands());
    out.extend(marks::cmds::commands());
    out.push(diagnostics::command());
    out.extend(live::format_apply::commands());
    out.extend(inspector::cmds::commands());
    // Quick Connect and the Devices': add, edit, delete, import, connect, disconnect, Transfer.
    let (between, after) = live::cmds::device_commands();
    out.extend(devices::cmds::commands(between, after));
    out.extend(settings::cmds::text_size());
    out.extend(settings::cmds::performance_monitor());
    // MCP parity (ticket 01): what an agent needs of the Keymap's steps, Undo and the histories.
    out.extend(search::cmds::step_commands());
    out.extend(search::history::commands());
    out.extend(view::cmds::more());
    out.extend(shell::cmds::edit());
    out.extend(view::count_rows::commands());
    out
}

#[cfg(test)]
mod tests {
    use crate::command::Here;

    /// The palette lists every feature's commands; a Device's Terminal tab loses only the palette's own toggle.
    #[test]
    fn the_palette_is_every_feature_once() {
        let all = super::all();
        let device = Here { shown: true, in_log: true, live: true, term: true, log_terminal: false };
        assert!(all.iter().filter(|c| device.allows(c).is_err()).all(|c| c.id == "command_palette.toggle"));
        assert!(all.iter().all(|c| !c.id.contains("saved")), "no Command for Saved Scopes");
        let mut ids: Vec<_> = all.iter().map(|c| c.id.to_string()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), all.len(), "an id is listed twice");
    }

    /// The order of "All commands" is user-visible and kept as it was when the palette listed them itself
    /// (id, group, title, key, keymap, log_only, asks, palette, scope, number of args).
    #[test]
    fn the_palette_lists_its_commands_in_the_same_order() {
        let now: Vec<String> = super::all().iter().map(|c| format!("{}|{}|{}|{}|{:?}|{}|{}|{}|{:?}|{}", c.id, c.group, c.title, c.key, c.keymap, c.log_only, c.asks, c.palette, c.scope, c.args.len())).collect();
        let golden: Vec<&str> = include_str!("../../tests/registry_order.txt").lines().collect();
        assert_eq!(now.iter().map(String::as_str).collect::<Vec<_>>(), golden);
    }
}
