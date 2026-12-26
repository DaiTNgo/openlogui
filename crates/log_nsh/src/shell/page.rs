//! The center of a tab that is not a Log Space: Settings, a Log Format's
//! editor, a Device, or a Terminal Command. Each arm is the entry point of that screen's module.

use crate::ws::*;
use nsh_core::prelude::*;

pub fn page_view(w: Ws, p: Page) -> View {
    match p {
        Page::Settings => crate::settings::settings_page(w, crate::mcp::settings_block::server_note),
        Page::LogFormat(n) => crate::formats::editor::format_page(w, n, crate::live::format_apply::apply()),
        Page::Device(n) => crate::devices::tab::center(w, n),
        Page::Command(n) => crate::commands::tab::page(w, n),
        Page::Compare(id) => crate::compare::view::page(w, id),
    }
}

/// The user closes the tab of `p` (its x, the close Command): a Log Format with changes not
/// saved asks first, and so does a Device with files edited whose changes are not uploaded.
/// What a Page lets go of when it closes is its feature's Effect (`ws::close_page`).
pub fn close_page(w: Ws, p: &Page) {
    if crate::devices::edit::ask_before_close_page(w, p) {
        return;
    }
    let showed = w.page.with_untracked(|s| s.as_ref() == Some(p));
    crate::ws::close_page(w, p);
    left_front(w, showed);
}

/// The page in front went (`showed`: it was in front).
pub(super) fn left_front(w: Ws, showed: bool) {
    // No log was under it (a page took its place in the Preview Tab): the last one shows, read if it is not.
    if showed && w.shown.get_untracked().is_user() && w.file.with_untracked(Option::is_none) {
        if let Some(i) = w.tabs.with_untracked(|v| v.iter().rposition(|t| t.is_user())) {
            crate::view::tabs::activate_tab(w, i);
        }
    }
}
