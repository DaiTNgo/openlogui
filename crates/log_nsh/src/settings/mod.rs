//! Settings — the Settings tab and its preferences.
//! Belongs here: the Settings page, setting a preference and applying it (`set_value`; the `Prefs` store and keys are `log_core::prefs`), the appearance (Theme list) and font pickers, Settings commands.
//! Not here: the Theme catalog and Tokens → `kit/`; Device settings → `devices/`.
//!
//! The Settings tab: a left list of pages with "Search settings" on top, and
//! on the right the page (or every setting the search finds, each with its
//! page). A row has the setting's name, where it applies, one sentence of
//! help, ↺ back to the default, and its control: a switch, a number with its
//! unit, or a row of choices. Changes apply at once and are kept in the
//! config folder (`prefs`). Keymap lists every Command with its Shortcuts
//! (`log_core::keymap`); Log Formats lists the library with Edit…; Plugins
//! lists the Reader Plugins (`plugins_ui`).

pub(crate) mod appearance;
mod copy;
pub(crate) mod font_picker;
pub(crate) use font_picker::font_overlay;
pub(crate) mod cmds;

mod actions;
mod formats_page;
mod inline;
mod jump;
mod keymap_page;
mod page;
mod row;
mod search_links;
mod state;

pub(crate) use actions::{apply_at_start, commit_number, keymap_file, record, reset, set_shortcut, set_value, show_page_on};
#[cfg(test)]
pub(crate) use actions::set_pref;
pub(crate) use formats_page::formats_page;
pub(crate) use inline::{flip, is_on, setting_control};
pub(crate) use jump::{follow_jump, keymap_command};
pub(crate) use keymap_page::{glyphs, keymap_page, start_recording};
pub(crate) use page::{CHANGED_DOT, CTRL_H, DOT_GAP, KEYS_W, NUMBER_W, ROW_PY, SOURCE_W, UNDER_NAME, UNIT_W, WHEEL_STEP, settings_page};
pub(crate) use row::row;
pub(crate) use state::SettingsState;
