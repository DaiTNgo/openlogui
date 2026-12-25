//! The Settings tab's memory: its signals.

use log_core::prefs::{Prefs, SetPage};
use log_core::keymap::{Command, Keymap};
use nsh_core::prelude::*;
use nsh_core::element::ElementRef;
use crate::settings::keymap_file;

/// What the Keymap page does with the next key pressed.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::settings) enum Listen {
    /// The Command gets it beside those it has.
    Add(Command),
    /// The Command gets it in place of those it has.
    Replace(Command),
    /// The list shows the Commands that have it, until Esc.
    Find,
}

impl Listen {
    /// The Command whose row waits.
    pub(in crate::settings) fn command(self) -> Option<Command> {
        match self {
            Listen::Add(c) | Listen::Replace(c) => Some(c),
            Listen::Find => None,
        }
    }
}

/// The state of the Settings tab, one field of `Ws`.
#[derive(Clone, Copy)]
pub struct SettingsState {
    pub(in crate::settings) prefs: Signal<Prefs>,
    pub(in crate::settings) page: Signal<SetPage>,
    /// The system's own text size, as last seen (`actions::follow_system_text`).
    pub(in crate::settings) system_scale: Signal<f32>,
    /// The Performance Monitor shows: for this run only.
    pub(in crate::settings) perf_monitor: Signal<bool>,
    pub(in crate::settings) q: Signal<String>,
    /// Number fields whose typed text was not a number: (setting, what was typed).
    pub(in crate::settings) bad: Signal<Vec<(String, String)>>,
    pub(in crate::settings) keymap: Signal<Keymap>,
    pub(in crate::settings) keys_q: Signal<String>,
    pub(in crate::settings) only_changed: Signal<bool>,
    /// What waits for a key press (written by `listen` alone), and what the last one did.
    pub(in crate::settings) listening: Signal<Option<Listen>>,
    /// The recorder has the keyboard.
    pub(in crate::settings) recorder_on: Signal<bool>,
    pub(in crate::settings) key_note: Signal<String>,
    pub(in crate::settings) recorder: ElementRef,
    pub(in crate::settings) keys_field: ElementRef,
    /// The Settings tab's width as last laid out; infinite before that (the wide form).
    pub(in crate::settings) width: Signal<f32>,
    /// The Data Font's list (`font_ui`).
    pub(in crate::settings) font: crate::settings::font_picker::FontState,
}

impl SettingsState {
    pub fn prefs(self) -> ReadSignal<Prefs> {
        self.prefs.read_only()
    }

    /// Whether the Performance Monitor shows.
    pub fn perf_monitor(self) -> ReadSignal<bool> {
        self.perf_monitor.read_only()
    }

    pub fn keymap(self) -> ReadSignal<Keymap> {
        self.keymap.read_only()
    }

    /// The Data Font's families once listed.
    pub fn font_list(self) -> ReadSignal<Option<std::sync::Arc<Vec<crate::settings::font_picker::Family>>>> {
        self.font.list.read_only()
    }

    pub fn page(self) -> ReadSignal<SetPage> {
        self.page.read_only()
    }

    pub fn new() -> Self {
        SettingsState {
            prefs: signal(Prefs::load()),
            page: signal(SetPage::LogView),
            system_scale: signal(1.0),
            perf_monitor: signal(false),
            q: signal(String::new()),
            bad: signal(Vec::new()),
            keymap: signal(Keymap::load(&keymap_file()).unwrap_or_default()),
            keys_q: signal(String::new()),
            only_changed: signal(false),
            listening: signal(None),
            recorder_on: signal(false),
            key_note: signal(String::new()),
            recorder: element_ref(),
            keys_field: element_ref(),
            width: signal(f32::INFINITY),
            font: crate::settings::font_picker::FontState::new(),
        }
    }
}
