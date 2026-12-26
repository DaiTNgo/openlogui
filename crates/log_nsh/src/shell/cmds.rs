//! The window's own Commands: Workspace (Open Files, Settings, tabs), Dock and Panel.
//! They act on the frame (R12: the window is `shell/`), thin: each calls the window.

use crate::command::args::{Arg, ArgKind};
use crate::command::ctx::{Ctx, NO_LOG};
use crate::command::{Command, Refusal, Scope};
use crate::live::space_group::{files_of, int_arg, names_arg};
use crate::spaces::entry::SpaceKind;
use crate::ws::{LeftPanel, Page, Panel, Ws};
use nsh_core::prelude::untracked;
use serde_json::{Value, json};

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
        Command { keymap: Some(K::NextTab), ..Command::view("workspace.next_tab", "Workspace", "Next Tab", |cx: &Ctx| super::keys::step_tab(cx, true)) },
        Command { keymap: Some(K::PrevTab), ..Command::view("workspace.prev_tab", "Workspace", "Previous Tab", |cx: &Ctx| super::keys::step_tab(cx, false)) },
        // A page's tab too (Settings, a Device).
        Command { keymap: Some(K::CloseTab), ..Command::view("workspace.close_tab", "Workspace", "Close Tab", close_tab) },
        // The Preview Tab stays from now on (ADR-0056).
        Command { refuses: Some(kept_already), scope: Scope::Window, ..Command::view("workspace.keep_tab", "Workspace", "Keep Tab", keep_shown) },
        // With a page in front too: it is the tab kept.
        Command { keymap: Some(K::CloseOtherTabs), scope: Scope::Window, ..Command::view("workspace.close_other_tabs", "Workspace", "Close Other Tabs", close_other_tabs) },
        Command { scope: Scope::Window, ..Command::view("workspace.close_all_tabs", "Workspace", "Close All Tabs", close_all_tabs) },
        // A window of its own (ADR-0057). An agent names the tab, whatever its own target.
        Command { keymap: Some(K::MoveTabToWindow), refuses: Some(cannot_move), args: PAGE_ARGS, ..Command::view("workspace.tab_window", "Workspace", "Move Tab to New Window", tab_to_window) },
        Command { palette: false, args: PAGE_ARGS, ..Command::view("workspace.tab_back", "Workspace", "Back to Tab", tab_back) },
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
    if let Some(why) = crate::live::open_picker::cannot_open(w, &r) {
        return Err(if r.device.is_some() { format!("{why}: run devices.connect first") } else { why });
    }
    crate::live::open_picker::reopen(w, r.clone());
    Ok(json!({ "index": i, "name": r.name, "verb": r.verb.label().to_ascii_lowercase(), "device": r.device }))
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

/// Why Keep Tab has nothing to do: the tab in front is no preview.
fn kept_already(w: Ws) -> Option<Refusal> {
    let preview = super::close_many::front(w).filter(|t| w.preview.tab().with_untracked(|p| p.as_ref() == Some(t)));
    preview.is_none().then(|| Refusal { why: "This tab is kept already".into(), next: None })
}

/// Keep Tab: the tab in front.
fn keep_shown(cx: &Ctx) -> Result<Value, String> {
    let w = cx.window()?;
    if let Some(t) = super::close_many::front(w) {
        crate::ws::keep_tab(w, &t);
    }
    Ok(Value::Null)
}

/// The tab of a page, as get_state lists it in `pages`.
const PAGE_ARGS: &[Arg] = &[
    Arg::optional("kind", ArgKind::OneOf(&["device", "command", "compare"]), "The tab's `kind` in get_state's `pages`. Left out with `name`: the tab in front in the main window."),
    Arg::optional("name", ArgKind::Text, "The tab's `name` in get_state's `pages` (needed with `kind`)."),
];

/// The page `kind` and `name` give, else the one in front: the user's own, or the main window's for an agent.
fn page_of(cx: &Ctx) -> Result<Option<Page>, String> {
    let w = cx.w;
    match (cx.text("kind"), cx.text("name")) {
        (None, None) if cx.actor.is_some() => Ok(w.page.get_untracked()),
        (None, None) => Ok(crate::ws::page_in_hand(w)),
        (Some(kind), Some(name)) => {
            let is_it = |p: &&Page| matches!(p.kind_and_name(), (k, Some(n)) if k == kind && n == name);
            let page = w.pages.with_untracked(|v| v.iter().find(is_it).cloned());
            page.map(Some).ok_or_else(|| format!("there is no {kind} tab \"{name}\" open: get_state lists them in `pages`"))
        }
        _ => Err("give `kind` and `name` together".into()),
    }
}

/// Why `p` cannot go to a window of its own.
fn why_not(w: Ws, p: Option<&Page>) -> Option<&'static str> {
    match p {
        Some(p) if untracked(|| w.windows.has(p)) => Some("This tab is in a window of its own already"),
        Some(p) if super::page_windows::can_move(p) => None,
        _ => Some("Only the tab of a Device, a Command or a Compare can move to a window of its own"),
    }
}

fn cannot_move(w: Ws) -> Option<Refusal> {
    why_not(w, crate::ws::page_in_hand(w).as_ref()).map(|why| Refusal { why: why.into(), next: None })
}

/// Move Tab to New Window. The Command Palette says why not in its row; a Shortcut, on the status bar.
fn tab_to_window(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let page = page_of(cx)?;
    if let Some(why) = why_not(w, page.as_ref()) {
        if cx.actor.is_none() {
            w.say(why.to_string());
        }
        return Err(why.into());
    }
    let Some(p) = page else { return Ok(Value::Null) };
    super::page_windows::open(w, &p);
    if !untracked(|| w.windows.has(&p)) {
        return Err("the window could not be opened".into());
    }
    if cx.actor.is_some() {
        w.say(format!("Moved {} to a new window", untracked(|| super::tab_bar::page_name(w, &p))));
    }
    Ok(json!({ "page": p.label(), "in_window": true }))
}

/// Back to Tab: its window closes, and the tab is in the strip again, not in front.
fn tab_back(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let Some(p) = page_of(cx)?.filter(|p| untracked(|| w.windows.has(p))) else { return Err("this tab is not in a window of its own".into()) };
    crate::ws::back_to_tab(w, &p);
    if cx.actor.is_some() {
        w.say(format!("Put {} back in the tabs", untracked(|| super::tab_bar::page_name(w, &p))));
    }
    Ok(json!({ "page": p.label(), "in_window": false }))
}

/// Close Other Tabs: but the one in front. An agent closes tabs of Log Spaces only, from one of them.
fn close_other_tabs(cx: &Ctx) -> Result<Value, String> {
    let w = cx.window()?;
    if cx.actor.is_some() {
        agent_on_log(w)?;
        if let Some(i) = crate::spaces::show::shown_tab(w) {
            crate::view::tabs::close_other_tabs(w, i);
        }
    } else if let Some(keep) = super::close_many::front(w) {
        super::close_many::close_others(w, &keep);
    } else {
        // An Agent Tab in front is the one kept.
        super::close_many::close_all(w);
    }
    Ok(Value::Null)
}

/// Close All Tabs. An agent closes tabs of Log Spaces only.
fn close_all_tabs(cx: &Ctx) -> Result<Value, String> {
    let w = cx.window()?;
    if cx.actor.is_some() {
        agent_on_log(w)?;
        crate::view::tabs::close_all_tabs(w);
    } else {
        super::close_many::close_all(w);
    }
    Ok(Value::Null)
}

fn agent_on_log(w: Ws) -> Result<(), String> {
    if w.page.with_untracked(|p| p.is_some()) { Err("only in a log tab".into()) } else { Ok(()) }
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
