//! The Terminal console of the Bottom View: `/` commands and `!` lines on the Device of the Live Log Space shown.
//! It sits in `live/` because it counts the lines a command causes in the Live Log Space (`live::mark`, `live::lines_since`)
//! and runs Commands (`commands/`) on the Device's shell (`terminal/`), which are both below it.
//!
//! The Terminal of a log tab (⌃`): a console in the manner of an agent CLI,
//! not a shell attached to the machine. It sits above the Focus Pane.
//!
//! A line starting with `/` runs a Terminal Command; typing `/` lists them,
//! kept by the letters typed in order (`/chk` finds `/checkout`), ↑↓ pick one,
//! Tab completes it, Enter runs it. Built in:
//! - `/launch <screen>` opens a screen of the app on the test device, with
//!   the project's `launch` command (below);
//! - `/bookmark [note]` keeps the lines the last command caused as a Bookmark;
//! - `/clear` empties the console, `/help` lists every command and key.
//!
//! A line starting with `!` runs a shell command on a Device the Live Log
//! Space shown follows (which one: below, and [`device_name`]), in the
//! Terminal's own shell on that Device ([`crate::terminal::shell`]): one shell per
//! Log Space and Device, so `cd`, `export`, `source` and aliases stay from
//! one command to the next, and the prompt says its folder ("prod-2 ~/app ›").
//! What it prints streams into the console. Tab on a `!` line completes its
//! last word from the Device (a command's name where one goes, else a
//! file's): one name is put whole, several put what they share and open a
//! list (↑↓, Tab or Enter takes one, Esc closes it). The shell runs on a
//! terminal of its own: while a `!` line runs, Enter sends what is typed to
//! it as its input (not kept in ↑↓, not said here: the Device's terminal
//! echoes it, unless it is a password), and Stop is a ⌃C. After each command the console says how many new lines
//! it caused in the Log Space shown ("ran on prod-2 · 10:07:10 · 12 new
//! lines in api-prod"); those lines are in the view and the Focus Pane like
//! any other. ↑ / ↓ in an empty list go through the lines typed before.
//!
//! The Terminal is there only on a Live Log Space that follows a Device
//! with a Shell (SSH or ADB; [`has_terminal`]): `!` runs on that Device and
//! nowhere else (never on this computer, whose files do not count), and the
//! prompt says its name ("prod-2 ›"). A space of several Devices runs on the
//! Device of the selected row; with no row selected, or one of a file of this
//! computer, the Terminal asks "Run on which Device?" and keeps the answer
//! until a row of another Device is selected (the prompt shows "›" until
//! then). A space of files of this computer only has no Terminal. How many lines a command caused is
//! counted by the Live Log Space (`live::mark`, `live::lines_since`); a
//! press on "12 new lines in api-prod" shows the first of them still held.
//! Right-click a pinned command for Run, Edit… and Unpin; right-click the
//! console for Copy, Copy all and Clear. The lines typed (↑ ↓) are kept for
//! this run of the app only, never in a file: a shell command can hold a
//! password or a token.
//!
//! A command that asks before running ("Ask before running", `ask = true`)
//! puts "Run /restart on prod-2?" in place of the prompt, with why it asks
//! and what runs: Run runs it, Cancel runs nothing. Its Run takes the
//! keyboard focus, and Enter (or Esc) answers it only while it has it. A
//! command that does not run on the Device (another Connection Type, or a
//! Command Set for other Devices: `engine::not_on`) stays in the `/` list,
//! the pins and `/help`, greyed and last, with why in its tooltip; run, it
//! says why and nothing runs. The values shown are those left to type on
//! this Device (`engine::spec_on`).
//!
//! While a command runs, the prompt row has Stop (and ⌃C from the field):
//! its step is ended on the Device and the prompt takes a line again.
//!
//! The commands it runs are the Commands': their files are read by
//! [`crate::commands::model`], their steps run by [`crate::commands::engine`].

mod state;
mod cmds;
mod actions;
mod panel;

pub(crate) use state::{Caused, Line, Term};
use state::SETTLE;
pub(crate) use cmds::{focus, install, listed, show};
use cmds::{arrow, comp_list, complete, in_order, not_here, shell_listed, submit};
pub(crate) use actions::{BOOKMARK_COMMAND, caused_rows, device_name, has_terminal, note, run_line, server, shell_devices, show_caused, stop};
use actions::{asks, builtin, cancelled, cancelled_which, chose_device, confirmed, needs, offline, prompt_text, prompt_tip, selected_device};
pub(crate) use panel::{body, settings_page};
use panel::{SLASH_LIST_BOTTOM, SLASH_LIST_MAX_H, SLASH_LIST_W, run_pinned};
