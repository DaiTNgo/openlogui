//! Commands of Formats: the Log Format of the file shown.

use crate::command::{Command, Scope};
use crate::formats::editor;

pub fn commands() -> Vec<Command> {
    vec![
        // The editor of a Log Format, on the window (a page of its own; a menu to pick from first, sometimes).
        Command { log_only: true, asks: true, args: crate::formats::editor::EDIT_ARGS, scope: Scope::Window, ..Command::view("log_format.edit_this", "Log Format", "Edit for This File…", crate::formats::editor::edit_this) },
        // What an agent does with Log Formats (the editor's New, fields and Save, Telemetry, Preview): saved at once.
        Command { args: editor::NEW_ARGS, palette: false, ..Command::view("log_format.new", "Log Format", "New Log Format", editor::new_format_cmd) },
        Command { args: editor::EDIT_FORMAT_ARGS, palette: false, ..Command::view("log_format.edit", "Log Format", "Edit Log Format", editor::edit_format) },
        Command { args: editor::PREVIEW_ARGS, palette: false, ..Command::view("log_format.preview", "Log Format", "Preview Log Format", editor::preview_cmd) },
        Command { args: editor::SET_READER_ARGS, palette: false, ..Command::view("log_format.set_reader", "Log Format", "Set Telemetry Reader", editor::set_reader_cmd) },
    ]
}
