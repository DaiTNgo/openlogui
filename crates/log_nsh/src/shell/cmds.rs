//! The window's own Commands: Workspace (Open Files, Settings, tabs), Dock and Panel.
//! They act on the frame (R12: the window is `shell/`), thin: each calls the window.

use crate::command::ctx::{Ctx, NO_LOG};
use crate::command::args::{Arg, ArgKind};
use crate::command::Command;
use crate::spaces::cmds::{files_of, int_arg, names_arg};
use crate::spaces::entry::SpaceKind;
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
        Command { keymap: Some(K::NewLogSpace), asks: true, args: OPEN_ARGS, ..Command::view("workspace.open", "Workspace", "Open Files…", open_files) },
        all("workspace.open_settings", "Workspace", "Settings", Some(K::OpenSettings), None, |w| crate::shell::page::show_page(w, Page::Settings)),
        all("workspace.open_keymap", "Workspace", "Keymap", Some(K::OpenKeymap), None, |w| {
            w.palette.jump_to(SettingsJump::Search("Keymap".into()));
            crate::shell::page::show_page(w, Page::Settings)
        }),
        Command { keymap: Some(K::CloseTab), log_only: true, ..Command::view("workspace.close_tab", "Workspace", "Close Tab", close_tab) },
        win("workspace.close_other_tabs", "Close Other Tabs", Some(K::CloseOtherTabs), |w| {
            if let Some(i) = crate::spaces::show::shown_tab(w) {
                crate::shell::close::close_other_tabs(w, i)
            }
        }),
        win("workspace.close_all_tabs", "Close All Tabs", None, |w| crate::shell::close::close_all_tabs(w)),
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
        Command { key: "mod+alt+4".into(), log_only: true, ..Command::window("panel.scope", "Panel", "Scope", |w| crate::spaces::show::show_panel(w, Panel::Scope)) },
    ]
}

/// Panel Filter, Columns, Highlights (the right dock's tabs; Scope is in [`docks`], where it always was listed).
pub fn panels() -> Vec<Command> {
    vec![
        Command { key: "mod+alt+1".into(), log_only: true, ..Command::window("panel.filter", "Panel", "Filter", |w| crate::spaces::show::show_panel(w, Panel::Filter)) },
        Command { key: "mod+alt+2".into(), log_only: true, ..Command::window("panel.columns", "Panel", "Columns", |w| crate::spaces::show::show_panel(w, Panel::Columns)) },
        Command { key: "mod+alt+3".into(), log_only: true, ..Command::window("panel.highlights", "Panel", "Highlights", |w| crate::spaces::show::show_panel(w, Panel::Highlights)) },
    ]
}

/// Close Tab: the tab of the View of `cx`, an Agent Tab's (shown or not)
/// or the user's tab shown.
fn close_tab(cx: &Ctx) -> Result<Value, String> {
    if !cx.view.is_user() {
        crate::spaces::agent_groups::close_agent_tab(cx.w, cx.view)?;
        return Ok(Value::Null);
    }
    // The user's tab: only while it shows (an Agent Tab may show instead).
    cx.tab_view()?;
    if let Some(i) = crate::spaces::show::shown_tab(cx.w) {
        crate::shell::close::close_tab(cx.w, i)
    }
    Ok(Value::Null)
}

/// Remove Log Space: the one the View of `cx` shows (or whose file it
/// shows alone); no question, the status bar offers Undo.
fn remove_log_space(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    let id = v.file.with_untracked(|f| f.as_ref().map(|f| f.id)).ok_or(NO_LOG)?;
    let name = crate::spaces::show::name_of(cx.w, id).unwrap_or_default();
    crate::shell::close::remove_space(cx.w, id);
    Ok(json!({ "removed": id, "name": name }))
}

fn toggle_left(w: Ws, p: LeftPanel) {
    w.left.set(if w.left.get() == Some(p) { None } else { Some(p) });
}

/// What Open Files… takes instead of the Open picker.
pub const OPEN_ARGS: &[Arg] = &[
    Arg::required("paths", ArgKind::Paths, "Files or folders on this computer (absolute, or ~/); a folder opens every file in it."),
    Arg::optional("kind", ArgKind::OneOf(&["static", "live"]), "static (default): the files as they are; live: followed as they grow (files only)."),
    Arg::optional("name", ArgKind::Text, "The new Log Space's name (left out: named after the files)."),
    Arg::optional("names", ArgKind::Texts, "Each file's name in the Log Space, in the order of `paths`."),
    Arg::optional("into", ArgKind::Int, "The id of a Log Space to add them to (a Static one for static, a Live one for live) instead of a new one."),
];

/// Open Files…: `paths` open as a new Log Space (Static, or Live with
/// `kind` live), or into the Log Space `into`, as the Open picker opens
/// them. Without `paths` (a Shortcut, the Command Palette) the Open picker
/// shows; its Open ends in the same reading (`picker_ui::open_local`,
/// `live::follow_local`). The lines are read in the background: `rows` come
/// later (`get_state`).
pub(crate) fn open_files(cx: &Ctx) -> Result<Value, String> {
    if !cx.has_args() {
        crate::files::picker::actions::open_picker(cx.window()?);
        return Ok(Value::Null);
    }
    let w = cx.w;
    let live = cx.text("kind") == Some("live");
    let files = files_of(cx, !live)?;
    let name = cx.text("name").map(str::trim).filter(|n| !n.is_empty()).map(str::to_string);
    let names = names_arg(cx);
    let into = match int_arg(cx, "into") {
        None => None,
        Some(id) => {
            let id = id as u64;
            let kind = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| e.kind)).ok_or_else(|| format!("there is no Log Space {id}"))?;
            match (kind, live) {
                (SpaceKind::Static, false) => {}
                (SpaceKind::Live, true) => {}
                (SpaceKind::Live, false) => return Err(format!("Log Space {id} is Live: it follows files, open them with kind live")),
                _ => return Err(format!("Log Space {id} cannot follow files of this computer")),
            }
            Some(id)
        }
    };
    let shown: Vec<String> = files.iter().map(|p| p.display().to_string()).collect();
    if live {
        crate::live::follow_local(w, files, into, name, names);
    } else {
        crate::live::open_picker::open_local(w, files, into, name, names);
    }
    Ok(json!({ "opening": shown, "kind": if live { "live" } else { "static" }, "into": into }))
}
