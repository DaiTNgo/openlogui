//! Mcp — the MCP Server inside the app (protocol, tools, gate, bridge).
//! Belongs here: protocol only: tools, bridge, target, the MCP tools of Agent Groups (`groups.rs`). The gate and the server's status are here (`gate.rs`, `status.rs`), the log buffer in `diagnostics/`, Agent Groups' state in `spaces/` and `view/`.
//! Not here: feature logic → the feature's `cmds.rs`; the long design notes live in `openspec/specs/mcp-server/NOTES.md`.
//!
//! The MCP Server: lets an AI agent read and drive the window (openspec
//! `add-mcp-server`).
//!
//! [`install`] follows the settings `mcpServer` and `mcpPort`: on, the
//! server listens on `127.0.0.1:<port>/mcp` (Streamable HTTP, `rmcp` served
//! by `axum`, on a small tokio runtime of its own); off, it stops; a new
//! port moves it. A port in use leaves it off with [`status::Status::Failed`]
//! and a note in the status bar. Every request needs
//! `Authorization: Bearer <token>` (401 otherwise) and has no `Origin`
//! (403: a web page cannot call it). The token is made once and kept in
//! `config_dir()/mcp-token` (0600 on Unix; on Windows the per-user config
//! folder's own permissions keep it), never logged nor shown.

// layout shim: ticket 15 (Agent Groups live in `spaces/agent_groups.rs` and `view/agent_groups.rs`)
pub(crate) mod agent_groups {
    pub use crate::spaces::agent_groups::*;
    pub use crate::view::agent_groups::*;
}

pub mod bridge;
pub(crate) mod cmds;
#[cfg(test)]
pub(crate) use cmds::testing as cmds_testing;
pub(crate) mod gate;
mod groups;
// layout shim: ticket 15
pub use crate::diagnostics::logbuf;
pub mod rows;
pub(crate) mod settings_block;
mod server;
mod space;
mod get_state;
mod state_lists;
pub mod status;
mod target;
mod token;
mod term;
pub mod tools;
mod view_read;
mod view_settings;
#[cfg(feature = "testing")]
pub mod view_testing;

pub use crate::command::Level;

pub(crate) use server::install;
pub use token::{TOKEN_FILE, ct_eq, token_in, token_path};
