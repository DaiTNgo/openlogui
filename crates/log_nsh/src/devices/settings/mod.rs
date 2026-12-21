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

pub use adb_server::*;
pub(in crate::devices) use fields::segments;
pub use fields::*;
pub use connect::*;
pub use test_row::*;
pub use sign_in::*;
pub use forwards::*;
pub use route::*;
pub use meta::*;
pub use adb::*;
pub use pair::*;
pub use logcat::*;


// The helpers every sibling reaches through `use super::*`.
pub use form::{ADDING, Mode, form, sections};
pub(in crate::devices) use form::{check, draft, edit, error_line, port_of};
use form::*;
