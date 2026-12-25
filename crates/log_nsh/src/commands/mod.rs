//! Commands — Terminal Commands managed by hand (Commands dock, Commands tab).
//! Belongs here: the Commands dock panel, the Commands tab that edits and runs one command, their model and store.
//! Not here: running a command as a Live Log Space → `live/`; the Device it runs on → `devices/`.
//!
//! Terminal Commands managed by hand: the Commands dock (the third panel of
//! the left dock), the Commands tab that edits one command and shows what it
//! printed when run from here ([`run`]), and what the Terminal shows of them
//! (pins above the prompt, Save as command).
//!
//! A Command Set is one `commands.toml` (`model::CmdSet`): the Project's
//! own (`.logviewer/commands.toml`), "My commands" (the user's file, in every
//! Project), and named Sets in `command-sets/` of the config folder, each used
//! in the Projects it lists and run on the Devices it lists. Every change is
//! written to its file at once ([`store`]) and taken back with ⌘Z (the files
//! as they were, [`restore`]). The Terminal reads the files again.

mod undo;
pub use undo::Undo;
pub(crate) mod android;
pub(crate) mod dock;
pub(crate) mod engine;
pub(crate) mod model;
pub(crate) mod run;
mod loaded;
mod store;
pub(crate) mod cmd_menu;
pub(crate) mod new_dialog;
pub(crate) mod set_dialog;
pub(crate) mod set_menu;
pub(crate) mod tab;

pub use loaded::{all, project_name, reload_now, watch};
pub use run::{run_in_tab, shown_device};


mod actions;
mod agent;
pub(crate) use agent::state as terminal_commands_state;
mod cmds;
mod state;

pub(crate) use actions::{copy, copy_set, create_set, delete, delete_set, edit, export_set, find, flip_device, flip_project, import, import_file, load_pins, move_into, name_for, new_command, pinned, pins, remove_here, restore, save_line, set_name_ok, set_taken, sets, show_dock, toggle_pin, try_change, use_here, why_not};
pub(crate) use cmds::{add_set, import_dialog, install};
pub(crate) use state::{Banner, CmdView, Cmds, Draft};
