//! The center of a tab that is not a Log Space: Settings, a Log Format's
//! editor, a Device, or a Terminal Command. Each arm is the entry point of that screen's module.

use crate::ws::*;
use nsh_core::prelude::*;

pub fn page_view(w: Ws, p: Page) -> View {
    match p {
        Page::Settings => crate::settings::settings_page(w, crate::mcp::settings_block::server_note),
        Page::LogFormat(n) => crate::formats::editor::format_page(w, n),
        Page::Device(n) => crate::devices::tab::center(w, n),
        Page::Command(n) => crate::commands::tab::page(w, n),
        Page::Compare(id) => crate::compare::view::page(w, id),
    }
}
