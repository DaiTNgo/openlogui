//! Mcp — the MCP Server inside the app (protocol, tools, gate, bridge).
//! Belongs here: protocol only: tools, bridge, gate, target, log buffer, status; Agent Groups (`agent_groups.rs`, moved here from `agent_group.rs`; `groups.rs` beside it holds the MCP tools of Agent Groups).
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

mod undo;
pub use undo::Undo;
pub(crate) mod agent_groups;

pub mod bridge;
mod cmds;
#[cfg(test)]
pub(crate) use cmds::testing as cmds_testing;
pub mod gate;
mod groups;
pub mod logbuf;
mod logfile;
pub mod rows;
mod server;
mod space;
mod get_state;
mod state_lists;
pub mod status;
mod target;
mod token;
mod term;
pub mod tools;
mod view_settings;

pub use gate::{Level, gate};

pub(crate) use server::install;
pub use token::{TOKEN_FILE, ct_eq, token_in, token_path};
