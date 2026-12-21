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
pub mod android;
pub mod dock;
pub mod engine;
pub mod model;
pub mod run;
mod loaded;
mod store;
pub mod tab;

pub use loaded::{all, project_name, reload, reload_now, watch};
pub use run::{Run, run_in_tab};

use crate::command::args::{Arg, ArgKind};
use crate::command::ctx::Ctx;
use crate::command::Command;
use crate::ws::{Page, Ws};
use model::{CmdSet, SetKind, Source, TermCmd};
use nsh_core::prelude::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use serde_json::{Value, json};
use store::CmdText;

mod actions;
mod cmds;
mod state;

pub use actions::*;
pub use cmds::*;
pub use state::*;
