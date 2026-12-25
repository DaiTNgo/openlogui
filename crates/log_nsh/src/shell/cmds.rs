//! The window's own Commands: Workspace (Open Files, Settings, tabs), Dock and Panel.
//! They act on the frame (R12: the window is `shell/`), thin: each calls the window.

use crate::command::args::{Arg, ArgKind};
use crate::command::ctx::{Ctx, NO_LOG};
use crate::command::Command;
use crate::files::paths::{Recent, Verb};
use crate::kit::os_words::LOCAL_DEVICE;
use crate::kit::plural;
use crate::live::space_group::{files_of, int_arg, names_arg};
use crate::palette::{Place, Places};
use crate::spaces::entry::{SourceSpec, SpaceEntry, SpaceKind};
use crate::ws::{LeftPanel, Page, Panel, Ws};
use nsh_icon_lucide::Lucide;
use serde_json::{Value, json};
use std::path::Path;
use std::rc::Rc;

/// Edit: Undo (⌘Z) and the status bar note's other button, for an agent (no key of their own: ⌘Z is the root's).
pub fn edit() -> Vec<Command> {
    vec![
        Command { palette: false, ..Command::view("edit.undo", "Edit", "Undo", undo) },
        Command { palette: false, ..Command::view("status_bar.act", "Status Bar", "Note Button", note_button) },
    ]
}

/// Edit: Undo: takes back the newest change of the window (⌘Z, or the note's Undo); says which, as the note that told it.
fn undo(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    if w.undo_stack.with_untracked(|v| v.is_empty()) {
        return Ok(json!({ "undone": null, "message": "Nothing to undo" }));
    }
    let said = w.toast.with_untracked(|t| t.as_ref().filter(|t| matches!(t.button, Some(crate::ws::ToastButton::Undo | crate::ws::ToastButton::UndoAnd(_)))).map(|t| t.text.clone()));
    w.undo();
    let left = w.undo_stack.with_untracked(|v| v.len());
    Ok(json!({ "undone": said.unwrap_or_else(|| "the newest change".into()), "steps_left": left }))
}

/// Status Bar: Note Button: presses the button of the note on the status bar that is not Undo ("Make a new one", "Save as Saved Scope…", ...).
fn note_button(cx: &Ctx) -> Result<Value, String> {
    let w = cx.window()?;
    let (text, label) = w.toast.with_untracked(|t| {
        t.as_ref().map(|t| (t.text.clone(), match &t.button {
            Some(crate::ws::ToastButton::Act(a) | crate::ws::ToastButton::UndoAnd(a)) => Some(a.label()),
            _ => None,
        })).unwrap_or_default()
    });
    let Some(label) = label else { return Err("the status bar note has no button other than Undo (or there is no note now)".into()) };
    w.toast_act();
    Ok(json!({ "pressed": label, "note": text }))
}

/// Open Files, Settings, Keymap, Close Tab, Close Other Tabs, Close All Tabs.
pub fn workspace() -> Vec<Command> {
    use log_core::keymap::Command as K;
    let win = |id: &'static str, title: &'static str, keymap: Option<K>, run: fn(Ws)| Command { keymap, log_only: true, ..Command::window(id, "Workspace", title, run) };
    let all = |id: &'static str, group: &'static str, title: &'static str, keymap: Option<K>, on: Option<fn(Ws) -> bool>, run: fn(Ws)| Command { keymap, on, ..Command::shared(id, group, title, run) };
    vec![
        // Opens files as a new Log Space (`paths`); without, the Open picker.
        Command { keymap: Some(K::NewLogSpace), asks: true, args: OPEN_ARGS, ..Command::view("workspace.open", "Workspace", "Open Files…", open_files) },
        // One click of the picker's Recent list, by its place there (get_state `include` recent).
        Command { args: OPEN_RECENT_ARGS, palette: false, ..Command::view("workspace.open_recent", "Workspace", "Open a Recent entry", open_recent) },
        all("workspace.open_settings", "Workspace", "Settings", Some(K::OpenSettings), None, |w| crate::ws::show_page(w, Page::Settings)),
        all("workspace.open_keymap", "Workspace", "Keymap", Some(K::OpenKeymap), None, |w| {
            w.open_settings(log_core::prefs::SetPage::Keymap)
        }),
        all("workspace.next_tab", "Workspace", "Next Tab", Some(K::NextTab), None, |w| super::keys::step_tab(w, true)),
        all("workspace.prev_tab", "Workspace", "Previous Tab", Some(K::PrevTab), None, |w| super::keys::step_tab(w, false)),
        // A page's tab too (Settings, a Device).
        Command { keymap: Some(K::CloseTab), ..Command::view("workspace.close_tab", "Workspace", "Close Tab", close_tab) },
        win("workspace.close_other_tabs", "Close Other Tabs", Some(K::CloseOtherTabs), |w| {
            if let Some(i) = crate::spaces::show::shown_tab(w) {
                crate::view::tabs::close_other_tabs(w, i)
            }
        }),
        win("workspace.close_all_tabs", "Close All Tabs", None, |w| crate::view::tabs::close_all_tabs(w)),
    ]
}

const OPEN_RECENT_ARGS: &[Arg] = &[Arg::required("index", ArgKind::Int, "The entry's `index` in get_state's `recent` (0 is the newest).")];

/// Open a Recent entry: the files open again the way they were opened, as
/// one click in the picker's Recent does. An entry of a Device needs Allow
/// devices and that Device's box, and the Device connected.
fn open_recent(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let i = cx.arg("index").and_then(Value::as_u64).ok_or("missing `index`")? as usize;
    let list = w.recent.get_untracked();
    let r = list.get(i).cloned().ok_or_else(|| format!("there is no Recent entry {i}: get_state with include recent lists {}", list.len()))?;
    if let (Some(device), true) = (&r.device, cx.actor.is_some()) {
        crate::mcp::gate::gate(w, crate::mcp::Level::Devices, Some(device))?;
    }
    if let Some(why) = cannot_open(w, &r) {
        return Err(if r.device.is_some() { format!("{why}: run devices.connect first") } else { why });
    }
    crate::live::open_picker::reopen(w, r.clone());
    Ok(json!({ "index": i, "name": r.name, "verb": r.verb.label().to_ascii_lowercase(), "device": r.device }))
}

/// Why the Recent entry `r` cannot be opened now: its Device is not connected, or a file
/// of this computer is gone. The Command and the palette's row both ask it.
fn cannot_open(w: Ws, r: &Recent) -> Option<String> {
    match &r.device {
        Some(device) => (w.dev.rt_of(device).conn != crate::devices::Conn::On).then(|| format!("{device} is not connected")),
        None => r.paths.iter().find(|p| !p.exists()).map(|p| format!("no file at {}", p.display())),
    }
}

/// The Log Spaces and Recent Opens the Command Palette finds by name (`Palette::set_places`).
pub fn palette_places(w: Ws) -> Places {
    let recent = w.recent.get();
    w.spaces.with(|entries| Places {
        spaces: entries.iter().map(space_place).collect(),
        recent: recent.iter().enumerate().map(|(i, r)| recent_place(i, r, entries)).collect(),
    })
}

/// The key of the palette's row of Log Space `id`.
fn space_key(id: u64) -> String {
    format!("space-{id}")
}

/// A Log Space: Enter shows its tab, as `workspace.show` does.
fn space_place(e: &SpaceEntry) -> Place {
    let id = e.id;
    let files = e.loaded.as_ref().map_or(e.sources.len(), |sp| sp.files.len());
    Place {
        key: space_key(id),
        name: e.name.clone(),
        detail: if e.kind.is_live() { "Live".to_string() } else { plural(files, "file") },
        // As its row in the Log Spaces dock.
        glyph: Some(if files > 1 { Lucide::Archive } else { Lucide::File }),
        went_into: Vec::new(),
        what: String::new(),
        go: Rc::new(move |w| {
            crate::spaces::agent_groups::follow_off(w);
            crate::live::open_entry::open_entry(w, id, None);
        }),
    }
}

/// Recent entry `i`: Enter does what one click in the picker's Recent does.
fn recent_place(i: usize, r: &Recent, entries: &[SpaceEntry]) -> Place {
    let again = r.clone();
    Place {
        key: format!("recent-{i}"),
        name: crate::live::open_picker::recent_name(r),
        detail: format!("{} · {}", r.verb.label(), r.place()),
        glyph: None,
        went_into: entries.iter().filter(|e| went_into(r, e)).map(|e| space_key(e.id)).collect(),
        what: format!("{:?} {:?} {:?}", r.device, r.paths, r.glob),
        go: Rc::new(move |w| match cannot_open(w, &again) {
            Some(why) => w.say(why),
            None => crate::live::open_picker::reopen(w, again.clone()),
        }),
    }
}

/// Whether `e` holds what `r` opened: the same kind, and its files (or its glob) among `e`'s sources.
fn went_into(r: &Recent, e: &SpaceEntry) -> bool {
    if e.kind.is_live() != (r.verb == Verb::Follow) || r.paths.is_empty() {
        return false;
    }
    let device = r.device.as_deref();
    if let (Some(device), Some(glob)) = (device, &r.glob) {
        if e.sources.iter().any(|s| matches!(s, SourceSpec::LiveGlob { device: d, dir, pattern, .. } if d == device && format!("{dir}{pattern}") == *glob)) {
            return true;
        }
    }
    // An Archive is read as its Unpacked Files: its Log Space is named after it.
    if device.is_none() && e.name == r.name && r.paths.iter().all(|p| crate::live::open_picker::is_archive_name(&p.to_string_lossy())) {
        return true;
    }
    r.paths.iter().all(|p| {
        e.sources.iter().any(|s| match s {
            SourceSpec::Local(q) => device.is_none() && q == p,
            // A local file followed is a Remote File of this computer.
            SourceSpec::RemoteFile { device: d, path, .. } => d == device.unwrap_or(LOCAL_DEVICE) && Path::new(path) == p,
            SourceSpec::RemoteCopy { device: d, path, .. } => Some(d.as_str()) == device && Path::new(path) == p,
            _ => false,
        })
    })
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
        all("dock.log_spaces", "Dock", "Log Spaces", Some(K::ShowLogSpaces), Some(|w| left_shows(w, LeftPanel::Spaces)), |w| toggle_left(w, LeftPanel::Spaces)),
        all("dock.devices", "Dock", "Devices", Some(K::ShowDevices), Some(|w| left_shows(w, LeftPanel::Devices)), |w| toggle_left(w, LeftPanel::Devices)),
        all("dock.commands", "Dock", "Commands", Some(K::ShowCommands), Some(|w| left_shows(w, LeftPanel::Commands)), |w| toggle_left(w, LeftPanel::Commands)),
        all("sidebar.toggle_left", "Dock", "Left Sidebar", Some(K::ToggleSidebar), Some(|w| w.left.get().is_some() && !w.dock_hidden.get().0), super::keys::toggle_left_sidebar),
        all("sidebar.toggle_right", "Dock", "Right Sidebar", Some(K::ToggleContextSidebar), Some(|w| w.side.get() && !w.dock_hidden.get().1), |w| w.side.set(w.dock_hidden.get().1 || !w.side.get())),
        // The window's right dock: only where it shows.
        Command { keymap: Some(K::ShowScope), log_only: true, ..Command::window("panel.scope", "Panel", "Scope", |w| crate::spaces::show::show_panel(w, Panel::Scope)) },
    ]
}

/// Panel Filter, Columns, Highlights (the right dock's tabs; Scope is in [`docks`], where it always was listed).
pub fn panels() -> Vec<Command> {
    use log_core::keymap::Command as K;
    vec![
        Command { keymap: Some(K::ShowFilter), log_only: true, ..Command::window("panel.filter", "Panel", "Filter", |w| crate::spaces::show::show_panel(w, Panel::Filter)) },
        Command { keymap: Some(K::ShowColumns), log_only: true, ..Command::window("panel.columns", "Panel", "Columns", |w| crate::spaces::show::show_panel(w, Panel::Columns)) },
        Command { keymap: Some(K::ShowHighlights), log_only: true, ..Command::window("panel.highlights", "Panel", "Highlights", |w| crate::spaces::show::show_panel(w, Panel::Highlights)) },
    ]
}

/// Close Tab: the tab of the View of `cx`, an Agent Tab's (shown or not)
/// or the user's tab shown: a page's when one covers the log.
fn close_tab(cx: &Ctx) -> Result<Value, String> {
    if let Some(p) = cx.w.page.get_untracked().filter(|_| cx.view.is_user()) {
        if cx.actor.is_some() {
            return Err("only in a log tab".into());
        }
        crate::shell::page::close_page(cx.w, &p);
        return Ok(Value::Null);
    }
    if !cx.view.is_user() {
        crate::view::agent_groups::close_agent_tab(cx.w, cx.view)?;
        return Ok(Value::Null);
    }
    // The user's tab: only while it shows (an Agent Tab may show instead).
    cx.tab_view()?;
    if let Some(i) = crate::spaces::show::shown_tab(cx.w) {
        crate::view::tabs::close_tab(cx.w, i)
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

/// The left dock is on screen and shows `p`.
fn left_shows(w: Ws, p: LeftPanel) -> bool {
    w.left.get() == Some(p) && !w.dock_hidden.get().0
}

fn toggle_left(w: Ws, p: LeftPanel) {
    w.left.set(if left_shows(w, p) { None } else { Some(p) });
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
