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
//! lists the Reader Plugins (`plugins_ui`); Terminal commands lists the
//! built-in / commands.

use log_core::prefs;
pub(crate) mod appearance;
mod copy;
pub(crate) mod font_picker;
pub(crate) use font_picker::font_overlay;
pub(crate) mod cmds;

mod actions;
mod formats_page;
mod keymap_page;
mod page;
mod row;
mod state;

pub use actions::*;
pub use formats_page::*;
pub use keymap_page::*;
pub use page::*;
pub use row::*;
pub use state::*;
