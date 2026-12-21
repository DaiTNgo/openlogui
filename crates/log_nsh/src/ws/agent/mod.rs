//! Agent — what an agent may do, as window state: the permission gate and the MCP Server's status.
//! Belongs here: [`Level`] (who may change what), [`gate`] and its Agents-page rules (`gate.rs`, written by Settings › Agents, read by every feature whose Commands an agent runs); the MCP Server's [`status::Status`] per window (`status.rs`, written by `mcp/`, read by Settings).
//! Not here: the protocol (tools, bridge, target) → `mcp/`; the Agents page → `settings/`.
//!
//! The permission rule is state (ADR 0048 R11): `mcp/` writes the server's status,
//! features ask `w.agent` questions through [`gate`] and never call into `mcp/`.

pub mod gate;
pub mod status;

pub use gate::{Level, gate};
