//! R4: the one list of all features' commands. The palette asks it
//! ([`crate::palette::builtin`]); a new feature adds one line here.

use crate::palette::Command;

/// Every Command the features bring, in the order the palette lists them.
pub fn commands() -> Vec<Command> {
    let mut out = Vec::new();
    // Log Space: rename, add and remove files, Log Format, read again (task 5.8).
    out.extend(crate::spaces::cmds::commands());
    // Settings: a setting by key, a Shortcut (task 5.9).
    out.extend(crate::settings::cmds::commands());
    out.extend(crate::search::cmds::commands());
    out.extend(crate::marks::cmds::commands());
    out.push(crate::diagnostics::command());
    out.extend(crate::formats::cmds::commands());
    out.extend(crate::inspector::cmds::commands());
    // Quick Connect and the Devices': add, edit, delete, import, connect, disconnect, Transfer.
    out.extend(crate::devices::cmds::commands());
    out.extend(crate::diagnostics::perf_monitor::commands());
    out
}
