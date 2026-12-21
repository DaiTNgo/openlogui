//! Commands of the Inspector: the Pretty switch.

use crate::ws::FpTab;
use crate::ws::cmd::Command;

pub fn commands() -> Vec<Command> {
    // No Shortcut of its own: the Keymap can give it one. A setting: whatever the View.
    vec![Command { keymap: Some(log_core::keymap::Command::ToggleInspectorPretty), on: Some(crate::inspector::pretty_on), ..Command::shared("inspector.toggle_pretty", "Inspector", "Toggle Pretty", crate::inspector::toggle_pretty) }]
}

/// Show / Hide (the Bottom View's Inspector Tab).
pub fn show_hide() -> Vec<Command> {
    use log_core::keymap::Command as K;
    vec![
        // The Bottom View is the window's (`bottom::install` puts in the one that also hides it).
        Command { keymap: Some(K::ToggleInspector), log_only: true, on: Some(|w| crate::ws::bottom::in_sight(w, FpTab::Inspector)), ..Command::window("inspector.toggle", "Inspector", "Show / Hide", |w| crate::ws::bottom::open_on(w, FpTab::Inspector)) },
    ]
}
