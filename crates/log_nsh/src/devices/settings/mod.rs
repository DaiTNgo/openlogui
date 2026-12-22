//! Device Settings, opened and closed by the gear of the Device tab's
//! status bar: Connect with (SSH, ADB, Serial, Telnet, Browser), Address, Sign in,
//! Route (a Jump Server), Default Logs, Variables (its Device Variables),
//! Tags (no Device Group), where it came from, Agents (may an agent use it over MCP), and Remove. The form
//! edits a draft; Save writes it. A Browser has, instead of Sign in, Route,
//! Default Logs and Variables, its port, the browser program, "Open a
//! browser" and Test (`browser`).

mod adb_server;
mod fields;
mod form;
mod connect;
mod test_row;
mod sign_in;
mod forwards;
mod route;
mod meta;
mod adb;
mod pair;
mod logcat;

pub(crate) use adb_server::{adb_fix_words, devices_title};
use adb_server::{adb_server_part, adb_server_shape};
pub(in crate::devices) use fields::segments;
pub(in crate::devices) use fields::field_hint;
use fields::{field, section_help, segments_of};
use connect::{address, beside, browser_section, connect_with, name_row};
use test_row::test_row;
pub(in crate::devices) use sign_in::number_of;
use sign_in::sign_in;
use forwards::{keepalive, port_forwards};
use route::route;
pub(in crate::devices) use meta::chip_pill;
use meta::{agents, chip_x, default_logs, refresh, remove, save, tags, variables};
#[cfg(test)]
pub(crate) use adb::tcpip_note_shown;
pub(in crate::devices) use adb::{connected_over_usb, run_switch};
use adb::{By, adb_section};
#[cfg(test)]
use adb::{adb_entered_by, adb_points_at};
pub(crate) use pair::SWITCH_ENCRYPTED;
use pair::pair_section;
pub(in crate::devices) use logcat::reveal_logcat_when_built;
use logcat::logcat_defaults;


// The helpers every sibling reaches through `use super::*`.
pub use form::{ADDING, Mode, form, sections};
pub(in crate::devices) use form::{check, draft, edit, error_line, port_of};
use form::{FORM_MAX_W, HINT_LINE_H, REVEAL_WAIT_MS, TAG_INPUT_W, TAG_X, VARS_MIN_H, check_reach, section};
