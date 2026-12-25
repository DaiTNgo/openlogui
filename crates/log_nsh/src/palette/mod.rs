//! Palette — the Command Palette (⇧⌘P).
//! Belongs here: the ⌘K card, the palette's state, ranking and keys; the `Command` contract lives in `command/`; the features' commands come from `shell/registry.rs` (R4).
//! Not here: a command's logic → the feature's `cmds.rs`; MCP tools → `mcp/`.
//!
//! The Command Palette (⇧⌘P, F1 or ⌘K, or the button of the title bar), over the
//! workspace: one field, the commands that work in the tab shown, each with
//! its shortcut on the right.
//!
//! An empty field lists the five commands run last ("Recently used", kept
//! across restarts), then the others. Typing keeps the commands whose name has
//! every typed word in it, anywhere and in any case (not letters picked one by
//! one), ranked by where the first word lands, the typed words in bold accent.
//! A setting whose name matches shows under "Settings" and opens the Settings
//! tab at it (`Palette::jump` says where: the Settings page reads it). When no
//! command matches, "Search settings for …" does the same with the words.
//! Typing also finds places (`places.rs`): Log Spaces (listed
//! before the commands) and Recent Opens (after the settings), at most
//! [`MAX_PLACES`](state::MAX_PLACES) of each.
//! ↑ ↓ pick a row, Enter or a press runs it, Esc or the backdrop closes.
//!
//! The commands are a registry ([`Command`], defined in `command/`): [`builtin`] lists those of the
//! workspace, and any part of the UI adds its own with [`Palette::add`]. A
//! command's shortcut is bound by the registry too ([`palette_keys`]), so the
//! key and the row the palette shows never disagree. A command tied to a
//! `log_core::keymap::Command` takes its shortcut from the user's
//! `keymap.json`, and says "Changed" when it is not the default.
//!
//! Files: `places.rs` the Log Space and Recent rows, `card.rs` the ⌘K card (field, list, foot), `state.rs` the palette's state and the settings it finds, `actions.rs` open / close / run, `keys.rs` the
//! keys bound, `rank.rs` the ranking by typed words, `cmds.rs` its own Command, the
//! contract of a command's arguments and context. The commands themselves are each feature's `cmds.rs`,
//! listed by `shell/registry.rs`.

mod actions;
mod card;
pub(crate) mod cmds;
mod here;
pub(crate) use here::{available, here};
mod keys;
mod places;
mod rank;
mod state;
#[cfg(test)]
mod tests;

pub use actions::{close, open};
#[cfg(test)]
pub use actions::run;
pub use card::palette_overlay;
use actions::toggle;
pub use keys::palette_keys;
pub(crate) use keys::{bindable, menu_stroke, run_on_shown};
pub use crate::command::Command;
pub(crate) use crate::ws::SettingsJump;
pub(crate) use crate::kit::stroke_of;
pub use state::Palette;

