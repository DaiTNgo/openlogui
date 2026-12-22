//! The MCP Server's block under its row in Settings › Agents: its address, the button that copies the config.
//! It reads [`status`], so it is MCP's; the Settings page is handed it by the shell (ticket 18).

use crate::kit::*;
use crate::kit::overlay::tip_wrapped;
use crate::settings::UNDER_NAME;
use crate::kit::tokens::AppTheme;
use crate::ws::*;
use nsh_base::theme;
use nsh_core::prelude::*;

// Heights kept whatever the server says, so nothing moves.
/// A line of small text.
const LINE_H: f32 = 16.0; // token-ok: the line of `text_xs`
/// The block, the same Off, Running and Failed.
const SERVER_H: f32 = 36.0; // token-ok: an `action_btn` and its room

/// Under the MCP Server row: its address while it runs, with a button that
/// copies the config an agent needs (the token goes to the clipboard only,
/// never on the page); why it could not start; or, when it is off, a hint.
pub(crate) fn server_note(w: Ws) -> View {
    view().h(px(SERVER_H)).justify_center().pl(px(UNDER_NAME)).test_id("mcp-server").child(dynamic(move || server_state(w)))
}

fn server_state(w: Ws) -> View {
    use super::status::{self, Status};
    let note = |t: String, color: AdaptiveColor, id: &str| view().tooltip(tip_wrapped(t.clone())).child(ui(t).truncate().text_xs().line_height(px(LINE_H)).text_color(color).test_id(id));
    match status::status(w) {
        Status::Off => note("The MCP Server is off. Turn it on to see its address and copy the config for your agent.".to_string(), theme().hint(), "mcp-server-off"),
        Status::Failed(why) => note(format!("The MCP Server is not running: {why}"), theme().warn_text(), "mcp-server-failed"),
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
                    .child(ui("Server:").text_sm().font_weight(FontWeight::MEDIUM))
                    .child(mono(format!("http://127.0.0.1:{port}/mcp")).truncate().selectable(true).text_xs().test_id("mcp-server-url")),
            )
            .child(action_btn("Copy connection config", "mcp-copy-config", false, move || {
                if let Some(config) = status::connect_config(w) {
                    let _ = set_clipboard_text(config);
                    w.say("Copied the MCP connection config (with its token)".to_string());
                }
            })),
    }
}
