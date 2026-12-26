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
//! written to its file at once, what is typed a moment after the last key or before
//! anything needs the file ([`write_waiting`]), by [`store`], and taken back with ⌘Z (the files
//! as they were, [`Undo`]). The Terminal reads the files again.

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
pub(crate) mod variables;

pub use loaded::{all, project_name, reload_now, watch};
pub use run::{run_in_tab, shown_device};


mod actions;
mod agent;
pub(crate) use agent::state as terminal_commands_state;
mod cmds;
mod state;
mod tab_work;

pub(crate) use actions::{copy, delete, edit, import, import_file, load_pins, move_into, name_line, saved_last, edit_at, unsave, new_command, pinned, pins, save_line, sets, show_dock, toggle_pin, why_not, write_waiting};
pub(crate) use cmds::{import_dialog, install};
pub(crate) use state::{CmdView, Cmds, Draft};
pub(crate) use tab_work::TabWork;
