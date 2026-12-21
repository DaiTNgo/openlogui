//! The window's own Commands: Workspace (Open Files, Settings, tabs), Dock and Panel.
//! They act on the frame (R12: the window is `shell/`), thin: each calls the window.

use crate::ws::cmd::ctx::{Ctx, NO_LOG};
use crate::ws::cmd::Command;
use crate::ws::SettingsJump;
use crate::ws::{LeftPanel, Page, Panel, Ws};
use serde_json::{Value, json};

/// Open Files, Settings, Keymap, Close Tab, Close Other Tabs, Close All Tabs.
pub fn workspace() -> Vec<Command> {
    use log_core::keymap::Command as K;
    let win = |id: &'static str, title: &'static str, keymap: Option<K>, run: fn(Ws)| Command { keymap, log_only: true, ..Command::window(id, "Workspace", title, run) };
    let all = |id: &'static str, group: &'static str, title: &'static str, keymap: Option<K>, on: Option<fn(Ws) -> bool>, run: fn(Ws)| Command { keymap, on, ..Command::shared(id, group, title, run) };
    vec![
        // Opens files as a new Log Space (`paths`); without, the Open picker.
        Command { keymap: Some(K::NewLogSpace), asks: true, args: crate::spaces::cmds::OPEN_ARGS, ..Command::view("workspace.open", "Workspace", "Open Files…", crate::spaces::cmds::open_files) },
        all("workspace.open_settings", "Workspace", "Settings", Some(K::OpenSettings), None, |w| w.show_page(Page::Settings)),
        all("workspace.open_keymap", "Workspace", "Keymap", Some(K::OpenKeymap), None, |w| {
            w.palette.jump_to(SettingsJump::Search("Keymap".into()));
            w.show_page(Page::Settings)
        }),
        Command { keymap: Some(K::CloseTab), log_only: true, ..Command::view("workspace.close_tab", "Workspace", "Close Tab", close_tab) },
        win("workspace.close_other_tabs", "Close Other Tabs", Some(K::CloseOtherTabs), |w| {
            if let Some(i) = w.shown_tab() {
                w.close_other_tabs(i)
            }
        }),
        win("workspace.close_all_tabs", "Close All Tabs", None, |w| w.close_all_tabs()),
    ]
}

/// Remove Log Space.
pub fn remove_space() -> Vec<Command> {
    vec![
        // The Log Space of the View (or whose File View it is): no question, Undo instead.
        Command { log_only: true, ..Command::view("workspace.remove_log_space", "Workspace", "Remove Log Space", remove_log_space) },
    ]
}

/// The docks and the right dock's panels that need no feature: Log Spaces, Devices, Commands, Right Sidebar, Panel Scope.
pub fn docks() -> Vec<Command> {
    use log_core::keymap::Command as K;
    let all = |id: &'static str, group: &'static str, title: &'static str, keymap: Option<K>, on: Option<fn(Ws) -> bool>, run: fn(Ws)| Command { keymap, on, ..Command::shared(id, group, title, run) };
    vec![
        all("dock.log_spaces", "Dock", "Log Spaces", None, Some(|w| w.left.get() == Some(LeftPanel::Spaces)), |w| toggle_left(w, LeftPanel::Spaces)),
        all("dock.devices", "Dock", "Devices", None, Some(|w| w.left.get() == Some(LeftPanel::Devices)), |w| toggle_left(w, LeftPanel::Devices)),
        all("dock.commands", "Dock", "Commands", None, Some(|w| w.left.get() == Some(LeftPanel::Commands)), |w| toggle_left(w, LeftPanel::Commands)),
        all("sidebar.toggle_right", "Dock", "Right Sidebar", Some(K::ToggleContextSidebar), Some(|w| w.side.get()), |w| w.side.set(!w.side.get())),
        // The window's right dock: only where it shows.
        Command { key: "mod+alt+4".into(), log_only: true, ..Command::window("panel.scope", "Panel", "Scope", |w| w.show_panel(Panel::Scope)) },
    ]
}

/// Panel Filter, Columns, Highlights (the right dock's tabs; Scope is in [`docks`], where it always was listed).
pub fn panels() -> Vec<Command> {
    vec![
        Command { key: "mod+alt+1".into(), log_only: true, ..Command::window("panel.filter", "Panel", "Filter", |w| w.show_panel(Panel::Filter)) },
        Command { key: "mod+alt+2".into(), log_only: true, ..Command::window("panel.columns", "Panel", "Columns", |w| w.show_panel(Panel::Columns)) },
        Command { key: "mod+alt+3".into(), log_only: true, ..Command::window("panel.highlights", "Panel", "Highlights", |w| w.show_panel(Panel::Highlights)) },
    ]
}

/// Close Tab: the tab of the View of `cx`, an Agent Tab's (shown or not)
/// or the user's tab shown.
fn close_tab(cx: &Ctx) -> Result<Value, String> {
    if !cx.view.is_user() {
        cx.w.close_agent_tab(cx.view)?;
        return Ok(Value::Null);
    }
    // The user's tab: only while it shows (an Agent Tab may show instead).
    cx.tab_view()?;
    if let Some(i) = cx.w.shown_tab() {
        cx.w.close_tab(i)
    }
    Ok(Value::Null)
}

/// Remove Log Space: the one the View of `cx` shows (or whose file it
/// shows alone); no question, the status bar offers Undo.
fn remove_log_space(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    let id = v.file.with_untracked(|f| f.as_ref().map(|f| f.id)).ok_or(NO_LOG)?;
    let name = cx.w.name_of(id).unwrap_or_default();
    cx.w.remove_space(id);
    Ok(json!({ "removed": id, "name": name }))
}

fn toggle_left(w: Ws, p: LeftPanel) {
    w.left.set(if w.left.get() == Some(p) { None } else { Some(p) });
}


