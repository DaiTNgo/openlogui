//! R4: the one list of all features' commands. The palette asks it
//! ([`crate::palette::builtin`]); a new feature adds one line here.

use crate::palette::Command;

/// The palette's own commands, then every feature's: what `Palette::new` takes (`palette` imports no feature).
pub fn all() -> Vec<Command> {
    let mut out = crate::palette::builtin();
    out.extend(commands());
    out
}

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

#[cfg(test)]
mod tests {
    use crate::palette::Here;

    /// The palette lists the palette's own and every feature's commands; a Device's Terminal tab loses only the palette's own toggle.
    #[test]
    fn the_palette_is_the_builtins_then_the_features() {
        let all = super::all();
        let device = Here { shown: true, in_log: true, live: true, term: true, log_terminal: false };
        assert!(all.iter().filter(|c| device.allows(c).is_err()).all(|c| c.id == "command_palette.toggle"));
        assert!(all.iter().all(|c| !c.id.contains("saved")), "no Command for Saved Scopes");
        assert_eq!(all.len(), crate::palette::builtin().len() + super::commands().len());
    }
}
