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

/// Opens `p` in its own tab (or shows its tab, if it is open).
pub fn show_page(w: Ws, p: Page) {
    let mut v = w.pages.get();
    if !v.contains(&p) {
        v.push(p.clone());
        w.pages.set(v);
    }
    w.page.set(Some(p.clone()));
    // A Compare tab put back from the last run reads its Log Spaces now.
    if let Page::Compare(id) = p {
        crate::compare::shown(w, id);
    }
}

/// Closes the tab of `p`; if it showed, the Log Space shows again. A
/// Device's tab disconnects it.
pub fn close_page(w: Ws, p: &Page) {
    // A Log Format with changes not saved asks first.
    if crate::formats::editor::ask_before_close(w, p) {
        return;
    }
    // A Device with files edited whose changes are not uploaded asks first.
    if let Page::Device(n) = p {
        if crate::devices::edit::ask_before_close(w, n) {
            return;
        }
    }
    let mut v = w.pages.get();
    v.retain(|x| x != p);
    w.pages.set(v);
    if w.page.with(|s| s.as_ref() == Some(p)) {
        w.page.set(None);
    }
    // Closing a Device's tab is how it disconnects.
    if let Page::Device(n) = p {
        crate::devices::tab_closed(w, n);
    }
    // A Commands tab lets go of the Devices it connected to run its command.
    if let Page::Command(n) = p {
        crate::commands::run::closed(w, n);
    }
    if let Page::Compare(id) = p {
        crate::compare::closed(w, *id);
    }
}
