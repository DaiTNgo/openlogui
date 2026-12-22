//! The Settings tab's memory: its signals.

use crate::formats;
use crate::kit::*;
use crate::settings::prefs::{Prefs, SetPage};
use log_core::keymap::{Command, Keymap};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use nsh_core::element::ElementRef;
use super::*;

/// The state of the Settings tab, one field of `Ws`.
#[derive(Clone, Copy)]
pub struct SettingsState {
    pub prefs: Signal<Prefs>,
    pub page: Signal<SetPage>,
    /// The Performance Monitor shows: for this run only.
    pub perf_monitor: Signal<bool>,
    pub q: Signal<String>,
    /// Number fields whose typed text was not a number: (setting, what was typed).
    pub bad: Signal<Vec<(String, String)>>,
    pub keymap: Signal<Keymap>,
    pub keys_q: Signal<String>,
    pub only_changed: Signal<bool>,
    /// The Command waiting for a key press, and what the last one did.
    pub recording: Signal<Option<Command>>,
    pub key_note: Signal<String>,
    pub recorder: ElementRef,
    pub keys_field: ElementRef,
    /// Log Formats page: what its Highlight Templates sections keep (`format_templates_ui`).
    pub tpl: crate::highlight::format_templates::TemplatesState,
    /// The Data Font's list (`font_ui`).
    pub font: crate::settings::font_picker::FontState,
    /// Plugins page: the plugin waiting to be installed, the Log Formats offered, the last reads (`plugins_ui`).
    pub plugins: crate::formats::plugins_page::PluginsState,
}

impl SettingsState {
    pub fn new() -> Self {
        SettingsState {
            prefs: signal(Prefs::load()),
            page: signal(SetPage::LogView),
            perf_monitor: signal(false),
            q: signal(String::new()),
            bad: signal(Vec::new()),
            keymap: signal(Keymap::load(&keymap_file()).unwrap_or_default()),
            keys_q: signal(String::new()),
            only_changed: signal(false),
            recording: signal(None),
            key_note: signal(String::new()),
            recorder: element_ref(),
            keys_field: element_ref(),
            tpl: crate::highlight::format_templates::TemplatesState::new(),
            font: crate::settings::font_picker::FontState::new(),
            plugins: crate::formats::plugins_page::PluginsState::new(),
        }
    }
}
