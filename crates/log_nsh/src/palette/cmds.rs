//! The Command Palette's own Command: its toggle (⇧⌘P).

use super::Command;

/// Command Palette: Workspace › Command Palette (never listed in the palette itself, see `Here::allows`).
pub fn commands() -> Vec<Command> {
    use log_core::keymap::Command as K;
    vec![
        Command { keymap: Some(K::CommandPalette), ..Command::window("command_palette.toggle", "Workspace", "Command Palette", super::toggle) },
    ]
}
