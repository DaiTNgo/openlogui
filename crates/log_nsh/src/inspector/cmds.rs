//! Commands of the Inspector: the Pretty switch.

use crate::palette::Command;

pub fn commands() -> Vec<Command> {
    // No Shortcut of its own: the Keymap can give it one. A setting: whatever the View.
    vec![Command { keymap: Some(log_core::keymap::Command::ToggleInspectorPretty), on: Some(crate::inspector::pretty_on), ..Command::shared("inspector.toggle_pretty", "Inspector", "Toggle Pretty", crate::inspector::toggle_pretty) }]
}
