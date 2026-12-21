//! The Settings tab's memory: its signals.

use crate::formats;
use crate::ws::Ws;
use crate::kit::*;
use log_core::prefs::{Prefs, SetPage};
use log_core::keymap::{Command, Keymap};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use nsh_core::element::ElementRef;
use super::*;

/// The state of the Settings tab, one field of `Ws`.
#[derive(Clone, Copy)]
pub struct SettingsState {
    pub(in crate::settings) prefs: Signal<Prefs>,
    pub(in crate::settings) page: Signal<SetPage>,
    pub(in crate::settings) q: Signal<String>,
    /// Number fields whose typed text was not a number: (setting, what was typed).
    pub(in crate::settings) bad: Signal<Vec<(String, String)>>,
    pub(in crate::settings) keymap: Signal<Keymap>,
    pub(in crate::settings) keys_q: Signal<String>,
    pub(in crate::settings) only_changed: Signal<bool>,
    /// The Command waiting for a key press, and what the last one did.
    pub(in crate::settings) recording: Signal<Option<Command>>,
    pub(in crate::settings) key_note: Signal<String>,
    pub(in crate::settings) recorder: ElementRef,
    pub(in crate::settings) keys_field: ElementRef,
    /// The Data Font's list (`font_ui`).
    pub(in crate::settings) font: crate::settings::font_picker::FontState,
}

impl SettingsState {
    pub fn prefs(self) -> ReadSignal<Prefs> {
        self.prefs.read_only()
    }

    pub fn page(self) -> ReadSignal<SetPage> {
        self.page.read_only()
    }

    pub fn new() -> Self {
        SettingsState {
            prefs: signal(Prefs::load()),
            page: signal(SetPage::LogView),
            q: signal(String::new()),
            bad: signal(Vec::new()),
            keymap: signal(Keymap::load(&keymap_file()).unwrap_or_default()),
            keys_q: signal(String::new()),
            only_changed: signal(false),
            recording: signal(None),
            key_note: signal(String::new()),
            recorder: element_ref(),
            keys_field: element_ref(),
            font: crate::settings::font_picker::FontState::new(),
        }
    }
}

/// Shows Settings on `page`, its search cleared (the tab itself opens through `ws::show_page`).
pub fn show_page_on(w: Ws, page: SetPage) {
    w.set.page.set(page);
    w.set.q.set(String::new());
}

/// Sets the Setting `key` to `value` (the same as the user's change; not kept until saved by the caller).
pub fn set_pref(w: Ws, key: &str, value: String) {
    w.set.prefs.update(|p| p.set(key, value));
}
