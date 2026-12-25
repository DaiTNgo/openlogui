//! Terminal — the Device Terminal's shell (Bottom View Terminal, Log Terminal).
//! Belongs here: the Terminal's own shell on a Device (`shell`), the one-off shell step a command runs (`exec`), its app-owned input, how its prompt and lines read, how many lines a console keeps (`lines`), `!` lines as a step of a command (`step`).
//! Not here: the console and its `/` and `!` lines → `live/`; a Device's connection → `devices/`; Commands tabs and the files they are read from → `commands/`.
//!
//! The Terminal of a log tab (⌃`) is a console in the manner of an agent CLI
//! (`live::console`). What it needs of a Device lives here: one shell per Log
//! Space and Device, so `cd`, `export`, `source` and aliases stay from one
//! command to the next ([`shell`]); the shell step a command runs on a
//! terminal of its own, its output said into a [`exec::Sink`]; the field and
//! Stop button its input is made of ([`input`]); and the words of its prompt.
//! The commands it runs are the Commands': their files are read by
//! `commands::model`, their steps run by `commands::engine`.

pub(crate) mod shell;
pub(crate) mod exec;
pub(crate) mod input;
mod ansi;
mod lines;
mod state;
mod step;

pub(crate) use ansi::ansi_text;
pub(crate) use lines::{Said, keep};
pub(crate) use state::{Kind, NO_DEVICE, PREFIX, as_input, is_terminal_command, prompt_dir, prompt_name, shell_device};
pub(crate) use step::{Ran, joinable, step_of};
