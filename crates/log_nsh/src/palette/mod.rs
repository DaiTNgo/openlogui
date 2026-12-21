//! Palette — the Command Palette (⌘K).
//! Belongs here: the ⌘K card, the palette's state, ranking and keys; the `Command` contract lives in `ws/cmd.rs` and is only re-exported here (layout shims, ticket 12); the features' commands come from `shell/registry.rs` (R4).
//! Not here: a command's logic → the feature's `cmds.rs`; MCP tools → `mcp/`.
//!
//! The Command Palette (⌘K, or the ⌘K button of the title bar), over the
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
//! ↑ ↓ pick a row, Enter or a press runs it, Esc or the backdrop closes.
//!
//! The commands are a registry ([`Command`], defined in `ws/cmd.rs`): [`builtin`] lists those of the
//! workspace, and any part of the UI adds its own with [`Palette::add`]. A
//! command's shortcut is bound by the registry too ([`palette_keys`]), so the
//! key and the row the palette shows never disagree. A command tied to a
//! `log_core::keymap::Command` takes its shortcut from the user's
//! `keymap.json`, and says "Changed" when it is not the default.
//!
//! Files: `card.rs` the ⌘K card (field, list, foot), `state.rs` the palette's state and the settings it finds, `actions.rs` open / close / run, `keys.rs` the
//! keys bound, `rank.rs` the ranking by typed words, `cmds.rs` its own Command, the
//! contract of a command's arguments and context. The commands themselves are each feature's `cmds.rs`,
//! listed by `shell/registry.rs`.

mod actions;
mod card;
pub(crate) mod cmds;
mod keys;
mod rank;
mod state;
#[cfg(test)]
mod tests;

pub use actions::{close, open, run, to_settings};
pub use card::palette_overlay;
use actions::{run_selected, toggle};
use card::{Row, pickable, rows};
use state::save_recent;
pub use keys::palette_keys;
// layout shim: ticket 12 (the contract moved to `ws::cmd`, the key words and overlay sizes to `kit`).
pub(crate) use crate::ws::cmd::{args, ctx};
pub use crate::ws::cmd::{Command, Here, Scope, asking_without_args, available};
pub use crate::ws::SettingsJump;
pub use crate::kit::key_label;
pub(crate) use crate::kit::{DIALOG_MAX_H, FIELD_BAR_H, LIST_H, OVERLAY_TOP, stroke_of};
pub use rank::{hits, words_of};
pub use state::{MAX_RECENT, Palette, SETTINGS, Setting};

use nsh_base::theme;
use nsh_icon_lucide::Lucide;
use crate::ws::cmd::ctx::Ctx;
use crate::kit::*;
use crate::files::paths::Platform;
use crate::ws::*;
use log_core::keymap;
use nsh_core::element::input;
use nsh_core::keymap::{Keystroke, When};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
