//! Commands of Formats: the Log Format of the file shown.

use crate::ws::cmd::{Command, Scope};

pub fn commands() -> Vec<Command> {
    vec![
        // The editor of a Log Format, on the window (a page of its own; a menu to pick from first, sometimes).
        Command { log_only: true, asks: true, args: crate::formats::editor::EDIT_ARGS, scope: Scope::Window, ..Command::view("log_format.edit_this", "Log Format", "Edit for This File…", crate::formats::editor::edit_this) },
    ]
}
