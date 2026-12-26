//! The MCP Server's block under its row in Settings › Agents: its address, the button that copies the config.
//! It reads [`status`], so it is MCP's; the Settings page is handed it by the shell (ticket 18).

use crate::kit::*;
use crate::kit::overlay::tip_wrapped;
use crate::ws::*;
use nsh_core::prelude::*;

// Height kept whatever the server says, so nothing moves.
/// The block, the same Off, Running and Failed.
const SERVER_H: f32 = 36.0; // token-ok: a button and its room

/// Under the MCP Server row: its address while it runs, with a button that
/// copies the config an agent needs (the token goes to the clipboard only,
/// never on the page); why it could not start; or, when it is off, a hint.
pub(crate) fn server_note(w: Ws) -> View {
    view().h(px(size::text_h(SERVER_H))).justify_center().test_id("mcp-server").child(dynamic(move || server_state(w)))
}

fn server_state(w: Ws) -> View {
    use super::status::{self, Status};
    let said = |t: String, tone: NoteTone, id: &str| view().tooltip(tip_wrapped(t.clone())).child(note_line(t, tone).test_id(id));
    match status::status(w) {
        Status::Off => said("The MCP Server is off. Turn it on to see its address and copy the config for your agent.".to_string(), NoteTone::Hint, "mcp-server-off"),
        Status::Failed(why) => said(format!("The MCP Server is not running: {why}"), NoteTone::Warn, "mcp-server-failed"),
        Status::Running { port } => view()
            .flex_row()
            .items_center()
            .gap_5()
            .child(
                view()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex_row()
                    .items_center()
                    .gap_1p5()
                    .child(ui("Server:").flex_none().text_sm().font_weight(FontWeight::MEDIUM))
                    // The address gives way; the button does not.
                    // Selectable around the text, not on it: on Windows a text that is its own area selects nothing (`kit::selectable_area`).
                    .child(view().flex_shrink(1.0).min_w(px(0.0)).selectable(true).child(mono(format!("http://127.0.0.1:{port}/mcp")).truncate().test_id("mcp-server-url"))),
            )
            .child(btn("Copy connection config", "mcp-copy-config").on_press(move || {
                if let Some(config) = status::connect_config(w) {
                    let _ = set_clipboard_text(config);
                    w.say("Copied the MCP connection config (with its token)".to_string());
                }
            })),
    }
}
