//! Device Settings, opened by a click on the Device in the dock or from the menu of the status bar's
//! state, left by Back at its head: Connect with (SSH, ADB, Serial, Telnet, Browser), then three groups: Connection
//! (Address, Sign in), Network (Route through a Jump Server or proxy, Keepalive, Port forwards) and
//! Device (Tags (no Device Group), Agents (may an agent use it over MCP)); then where it came from and
//! Remove. Add Device's form has no Device group: its name dialog asks Tags and Agents. The form edits
//! a draft; Save writes it. A Browser has, instead of Sign in and Network, its address with "Open a
//! browser" under it and the browser program (`browser`). Default Logs and Device
//! Variables are kept on the Device but are not on the form.

mod adb_server;
mod fields;
mod form;
mod connect;
mod test_foot;
mod sign_in;
mod forwards;
mod route;
mod meta;
mod adb;
mod pair;
mod logcat;

pub(crate) use adb_server::devices_title;
use adb_server::{adb_server_part, adb_server_shape};
pub(in crate::devices) use fields::field_hint;
pub(in crate::devices) use fields::focus_host_once;
pub(in crate::devices) use fields::slot;
use fields::{problems_of, target};
use fields::{draft_field, draft_field_about, outlined};
use connect::{address, beside, browser_section, connect_with};
pub(crate) use test_foot::questions;
pub(in crate::devices) use test_foot::{answer_question, keep_secret, reset as reset_test, test_and_status};
pub(in crate::devices) use sign_in::number_of;
use sign_in::sign_in;
use forwards::{keepalive, port_forwards};
use route::route;
use meta::{agents, refresh, remove, save, tags};
pub(in crate::devices) use meta::{add_tag, tags_and_agents};
#[cfg(test)]
pub(crate) use adb::tcpip_note_shown;
pub(in crate::devices) use adb::{connected_over_usb, run_switch};
use adb::{By, adb_section};
#[cfg(test)]
use adb::{adb_entered_by, adb_points_at};
use pair::pair_section;
pub(in crate::devices) use logcat::reveal_logcat_when_built;
use logcat::logcat_defaults;


// The helpers every sibling reaches through `use super::*`.
pub use form::{ADDING, Mode, form, sections};
pub(in crate::devices) use form::{check, check_reach, draft, edit, port_of, split_host};
use form::{REVEAL_WAIT_MS, TAG_INPUT_W, error_line, section, section_with};
