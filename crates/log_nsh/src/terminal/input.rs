//! The parts the Device Terminal ([`crate::terminal`]) and the Log Terminal's
//! panel ([`crate::live::terminal_panel`]) share (openspec `terminal-log-space`,
//! task 4.2a): the one-line field with its look, and the Stop button. Each
//! keeps its own state (what is typed, the history, the chips): the Device
//! Terminal runs lines on a Device, the Log Terminal sends them to a shell on
//! this computer.

use crate::kit::*;
use nsh_core::prelude::*;

/// The prompt row's height, in both terminals.
pub const PROMPT_H: f32 = 34.0;

/// The field a line is typed in: monospace, as wide as the row leaves, Enter
/// submits. The caller adds what is its own (its placeholder, handlers,
/// `element_ref`, test id). Not `bare_field()`: the Terminal's prompt is mono.
pub(crate) fn line_field(value: Signal<String>) -> nsh_core::element::Input {
    crate::kit::text_input().flex_1().font_family(mono_family()).text_xs().value(value).submit_behavior(nsh_core::SubmitBehavior::Submit)
}

/// Stop's words, with its key as this platform writes it.
pub(crate) fn stop_tip() -> String {
    format!("Stop what runs · {}", crate::kit::key_label("ctrl+c"))
}

/// Stop, while a command runs: no taller than the prompt row. Pressed, it
/// leaves the keyboard focus where it is (⌃C still stops from the field).
pub(crate) fn stop_button(id: &str, press: impl Fn() + 'static) -> View {
    btn("Stop", id).size(BtnSize::Small).no_focus().name("Stop").tip(stop_tip()).on_press(press).ml_2()
}
