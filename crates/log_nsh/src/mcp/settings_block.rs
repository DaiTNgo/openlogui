//! The MCP Server's note under Settings › Agents: its address, the button that copies the config.
//! It reads [`status`], so it is MCP's; the Settings page is handed it by the shell (ticket 18).

use crate::kit::*;
use crate::kit::tokens::AppTheme;
use crate::ws::*;
use nsh_base::theme;
use nsh_core::prelude::*;

/// Under the Agents settings: the MCP Server's address while it runs, with
/// a button that copies the config an agent needs (the token goes to the
/// clipboard only, never on the page); why it could not start; or, when it
/// is off, a hint.
pub(crate) fn server_note(w: Ws) -> View {
    use super::status::{self, Status};
    let note = |t: String, color: AdaptiveColor, id: &str| ui(t).whitespace_normal().text_xs().text_color(color).test_id(id);
    let v = view().pt_2().border_t(px(1.0)).border_color(theme().line_soft()).test_id("mcp-server");
    match status::status(w) {
        Status::Off => v.child(note("The MCP Server is off. Turn it on to see its address and copy the config for your agent.".to_string(), theme().hint(), "mcp-server-off")),
        Status::Failed(why) => v.child(note(format!("The MCP Server is not running: {why}"), theme().warn_text(), "mcp-server-failed")),
        Status::Running { port } => v.child(
            view()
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
                        .child(mono(format!("http://127.0.0.1:{port}/mcp")).selectable(true).text_xs().test_id("mcp-server-url")),
                )
                .child(action_btn("Copy connection config", "mcp-copy-config", false, move || {
                    if let Some(config) = status::connect_config(w) {
                        let _ = set_clipboard_text(config);
                        w.say("Copied the MCP connection config (with its token)".to_string());
                    }
                })),
        ),
    }
}
