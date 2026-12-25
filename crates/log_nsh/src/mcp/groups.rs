//! The tools of Agent Groups (openspec `agent-group-mcp`, tasks 7.1–7.3;
//! ADR-0025): `open_group`, `open_tab`, `list_tabs`, `close_tab`.
//!
//! `open_tab` opens an Agent Tab in the agent's group on a Log Space that
//! exists (`space`, one of its files alone with `file`), or on files of this
//! computer (`paths`), which become a new Log Space as when the user opens
//! them, marked as made by the agent. Nothing shows and the user's tabs stay
//! as they are (unless the group follows its agent). The call returns once
//! the Agent Tab has its lines (the files read), or with why not, or past
//! `timeout_s` saying it is still reading (the read goes on).
//!
//! An Agent Tab reads only while a call runs on it, unless it shows or is
//! on Watch (live-tab-watch decision 6): `open_tab` with `watch` puts it on
//! Watch (at most 3 tabs, the user's counted; refused, the tab still opens
//! and the answer says why). `list_tabs` gives each tab's Watch.

use crate::mcp::agent_groups::TABS_MAX;
use crate::ws::acting;
use crate::mcp::bridge::{BridgeError, WsHandle};
use crate::mcp::gate::{Level, gate};
use crate::mcp::target::{self, Calls, Who, enter, parse_tab, resolve, still_running, tab_id, timeout_of};
use crate::spaces::entry::{SourceSpec, SpaceKind};
use crate::ws::{GroupId, ViewId, Ws};
use nsh_core::prelude::*;
use serde_json::{Value, json};
use std::path::PathBuf;

pub const OPEN_GROUP_DESC: &str = "Open your Agent Group: your own tabs in the log_nsh window, drawn together on its tab bar under your name, where you work beside the user without changing what they look at. Gives `group`, a code: send it with open_tab, list_tabs, close_tab and run_command on your tabs (it works across reconnects until the user closes the group). At most 4 groups at once. Needs Allow control (Settings › Agents).";

pub const OPEN_TAB_DESC: &str = "Open an Agent Tab in your group: its own Search, Filter, Time Range, columns and selected line over a Log Space's lines, working while it is not shown. Give `space` (a Log Space's id from get_state; `file` for one of its files alone), or `paths` (files on this computer: a new Log Space, as when the user opens them; `kind` static or live; with `device`, files on that Device, copied for static or followed for live). One tab per Log Space and file in a group (the same call gives the tab it has); at most 8 tabs. Returns when the lines are read: `tab` (the id to use as `target`) and `rows`. Changes nothing the user looks at. Needs Allow control. \
On a live Log Space an Agent Tab reads new lines only while one of your calls runs on it (or while the user looks at that Log Space): between calls it reads nothing, and your next call on it first catches up on every line written meanwhile, then runs. To wait for something to appear (an error, a line), turn on `watch`: the tab then reads continuously, as a tab the user puts on Watch. At most 3 tabs are on Watch at once, the user's counted: past that the tab opens without Watch and the answer says so (`watch_refused`) with the tabs on Watch. A Log Space following a Remote Command (such as `kubectl logs -f`) always reads while a tab of it is open: no `watch` needed. Turn Watch off with run_command `live.watch` (`on`: false) when done.";

pub const LIST_TABS_DESC: &str = "Your group's Agent Tabs in order, each with its id (`tab`, the `target` of your calls), its Log Space, file, row count, Search and `watch` (on Watch: it reads while not shown; otherwise a live tab catches up only when called). Changes nothing.";

pub const CLOSE_TAB_DESC: &str = "Close one of your Agent Tabs (`target` its id, with `group`), or with `target` \"user\" the tab the user is looking at (only when the user asked). The Log Space stays. Needs Allow control.";

/// Arguments of `open_group`.
#[derive(serde::Deserialize, rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct OpenGroup {
    /// Your name as the user should see it on the group's chip (your client's, such as "Claude Code"). Default "Agent".
    #[serde(default)]
    pub name: Option<String>,
}

/// Arguments of `open_tab`.
#[derive(serde::Deserialize, rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct OpenTab {
    /// Your group's code (from open_group).
    pub group: String,
    /// A Log Space's id (from get_state). Give this or `paths`.
    #[serde(default)]
    pub space: Option<u64>,
    /// With `space`: one of its files alone (its name, as get_state lists it), a File View.
    #[serde(default)]
    pub file: Option<String>,
    /// Files or folders on this computer, absolute paths (or ~/…): opened as a new Log Space, as the user would. Give this or `space`.
    #[serde(default)]
    pub paths: Option<Vec<String>>,
    /// With `paths`: "static" (default; read them as they are) or "live" (follow them as they grow).
    #[serde(default)]
    pub kind: Option<String>,
    /// With `paths`: the new Log Space's name (default: after its files).
    #[serde(default)]
    pub name: Option<String>,
    /// With `paths`: a Device's name (as get_state lists it): `paths` are then files on that Device (full paths, from run_command devices.list_dir), not on this computer. `kind` "static" copies each whole once to this computer and reads the copies, "live" follows them on the Device. Needs Allow devices, the Device's box, and the Device connected.
    #[serde(default)]
    pub device: Option<String>,
    /// How many seconds to wait for the files to be read: default 120, at most 600. Past it the call says the read is still running; it goes on.
    #[serde(default)]
    pub timeout_s: Option<u64>,
    /// Put the Agent Tab on Watch (live Log Spaces only; default off): it reads new lines continuously, not only while your calls run on it. Turn it on to wait for something to appear. At most 3 tabs on Watch, the user's counted.
    #[serde(default)]
    pub watch: bool,
}

/// Arguments of `list_tabs`.
#[derive(serde::Deserialize, rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct ListTabs {
    /// Your group's code (from open_group).
    pub group: String,
}

/// Arguments of `close_tab`.
#[derive(serde::Deserialize, rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct CloseTab {
    /// The Agent Tab to close (its id from open_tab or list_tabs), or "user" for the tab the user is looking at. Required.
    #[serde(default)]
    pub target: Option<String>,
    /// Your group's code: needed when `target` is an Agent Tab.
    #[serde(default)]
    pub group: Option<String>,
}

/// One Agent Tab as `open_tab` and `list_tabs` give it.
pub(crate) fn tab_json(w: Ws, view: ViewId) -> Option<Value> {
    let t = w.tabs.with_untracked(|v| v.iter().find(|t| !t.is_user() && t.view == view).copied())?;
    let v = crate::view::actions::view(w, view)?;
    let (name, kind, made_by, names) = w.spaces.with_untracked(|s| s.iter().find(|e| e.id == t.space).map(|e| (e.name.clone(), e.kind, e.made_by.clone(), e.names.clone())))?;
    let rows = v.file.with_untracked(|f| f.as_ref().map(|f| f.space.len()));
    let query = v.query.get_untracked();
    Some(json!({
        "tab": tab_id(view),
        "space": t.space,
        "name": name,
        "kind": if kind == SpaceKind::Live { "live" } else { "static" },
        "file": t.part.and_then(|i| names.get(i).cloned()),
        "rows": rows,
        "reading": rows.is_none(),
        "search": (!query.trim().is_empty()).then_some(query),
        "filtered": v.filter.with_untracked(|f| f.is_applied()),
        "made_by": made_by,
        "watch": t.watch,
    }))
}

/// `open_group`, on the UI thread.
fn open_group_on(w: Ws, name: Option<String>) -> Result<Value, String> {
    gate(w, Level::Control, None)?;
    let (g, code) = crate::spaces::agent_groups::open_group(w, name)?;
    let name = crate::spaces::agent_groups::group(w, g).map(|g| g.name).unwrap_or_default();
    log::info!("MCP Agent Group opened: \"{name}\"");
    Ok(json!({ "group": code, "name": name, "tabs_max": TABS_MAX }))
}

pub async fn open_group(ui: &WsHandle, a: OpenGroup, who: &Who) -> Result<Value, String> {
    let out = ui.on_ui(move |w| open_group_on(w, a.name)).await.map_err(|e| e.to_string())??;
    if let Some(n) = out["name"].as_str() {
        who.set(n.to_string());
    }
    Ok(out)
}

/// `list_tabs`, on the UI thread.
fn list_on(w: Ws, code: &str) -> Result<Value, String> {
    let g = crate::spaces::agent_groups::group_by_code(w, code)?;
    let group = crate::spaces::agent_groups::group(w, g).ok_or("This Agent Group is closed.")?;
    let tabs: Vec<Value> = crate::spaces::agent_groups::group_tabs(w, g).into_iter().filter_map(|(_, t)| tab_json(w, t.view)).collect();
    Ok(json!({ "name": group.name, "follow": group.follow, "tabs": tabs, "tabs_max": TABS_MAX }))
}

pub async fn list_tabs(ui: &WsHandle, a: ListTabs, who: &Who) -> Result<Value, String> {
    let _busy = enter(ui, Some(a.group.clone()), None, who).await?;
    ui.on_ui(move |w| list_on(w, &a.group)).await.map_err(|e| e.to_string())?
}

/// What `close_tab` did at once.
enum Closing {
    Done(Value),
    /// The Device is being asked whether a command runs in its Shell: the tab closes, or asks, in
    /// a moment.
    Checking { device: String, actor: String },
}

/// `close_tab`, on the UI thread.
fn close_on(w: Ws, a: CloseTab) -> Result<Closing, String> {
    gate(w, Level::Control, None)?;
    let on = resolve(w, a.target.as_deref(), a.group.as_deref(), true)?;
    if !on.user {
        crate::view::agent_groups::close_agent_tab(w, on.view)?;
        return Ok(Closing::Done(json!({ "closed": tab_id(on.view) })));
    }
    // The tab the user is looking at: a page (Settings, a Device…), or a log tab.
    if let Some(p) = w.page.get_untracked() {
        let title = p.label();
        let checked = match &p {
            crate::ws::Page::Device(n) => Some(n.clone()),
            _ => None,
        };
        let checking = || checked.clone().filter(|n| crate::devices::checking_shell(w, n));
        acting(Some(&on.actor), || {
            // Like the tab's x: changes not saved ask first, and the tab stays; so does a command
            // running in a Device's Shell.
            if crate::devices::edit::ask_before_close_page(w, &p) {
                if checking().is_some() || command_asked(w, &p) {
                    return;
                }
                w.say(format!("{title} has changes not saved: asked before closing"));
            } else {
                crate::ws::close_page(w, &p);
                w.say(format!("Closed {title}"));
            }
        });
        if let Some(device) = checking() {
            return Ok(Closing::Checking { device, actor: on.actor.to_string() });
        }
        let closed = !w.pages.with_untracked(|v| v.contains(&p));
        return Ok(Closing::Done(if closed {
            json!({ "closed": "user", "page": title })
        } else {
            json!({ "closed": false, "page": title, "asked": if command_asked(w, &p) { COMMAND_RUNS } else { "changes not saved" } })
        }));
    }
    let Some(i) = crate::spaces::show::shown_tab(w) else { return Err("No tab is shown: there is nothing to close.".into()) };
    let name = w.tabs.with_untracked(|v| v.get(i).map(|t| t.space)).and_then(|id| crate::spaces::show::name_of(w, id)).unwrap_or_default();
    acting(Some(&on.actor), || {
        crate::view::tabs::close_tab(w, i);
        w.say(format!("Closed the tab {name}"));
    });
    Ok(Closing::Done(json!({ "closed": "user", "name": name })))
}

/// Why a Device's tab stays: `asked` of `close_tab`.
const COMMAND_RUNS: &str = "a command runs in its Shell";

/// Whether the user is asked about a command that runs in the Shell of `p`.
fn command_asked(w: Ws, p: &crate::ws::Page) -> bool {
    matches!(p, crate::ws::Page::Device(n) if crate::devices::shell_asked(w, n))
}

/// How the close of a Device's tab went once its Shell was looked at; None: not yet.
fn closed_or_asked(w: Ws, device: &str, actor: &str) -> Option<Value> {
    if crate::devices::checking_shell(w, device) {
        return None;
    }
    let p = crate::ws::Page::Device(device.to_string());
    let title = p.label();
    if w.pages.with_untracked(|v| v.contains(&p)) {
        return Some(json!({ "closed": false, "page": title, "asked": COMMAND_RUNS }));
    }
    acting(Some(actor), || w.say(format!("Closed {title}")));
    Some(json!({ "closed": "user", "page": title }))
}

/// How often `close_tab` looks whether a Device's Shell was looked at (a second at most).
const CLOSE_POLL: std::time::Duration = std::time::Duration::from_millis(50);

pub async fn close_tab(ui: &WsHandle, a: CloseTab, who: &Who) -> Result<Value, String> {
    // No `target` here: a tab about to close is not read (caught up) first.
    let _busy = enter(ui, a.group.clone(), None, who).await?;
    let (device, actor) = match ui.on_ui(move |w| close_on(w, a)).await.map_err(|e| e.to_string())?? {
        Closing::Done(v) => return Ok(v),
        Closing::Checking { device, actor } => (device, actor),
    };
    loop {
        let (d, by) = (device.clone(), actor.clone());
        if let Some(v) = ui.on_ui(move |w| closed_or_asked(w, &d, &by)).await.map_err(|e| e.to_string())? {
            return Ok(v);
        }
        tokio::time::sleep(CLOSE_POLL).await;
    }
}

// ----- open_tab -------------------------------------------------------------

/// How `open_tab` goes, on the UI thread: the Agent Tab once it is open
/// (its lines may still be read), or why not. Written later by a read.
type Opened = Signal<Option<Result<ViewId, String>>>;

/// The paths an agent sent, checked before anything opens: absolute (or
/// `~/…`) and there. `Err`: the first that is not.
fn checked_paths(paths: &[String]) -> Result<Vec<PathBuf>, String> {
    if paths.is_empty() {
        return Err("`paths` is empty: give the files to open".into());
    }
    let home = log_core::fs_util::home_dir();
    paths
        .iter()
        .map(|p| {
            let t = p.trim();
            let path = match (t.strip_prefix("~/"), &home) {
                (Some(rest), Some(h)) => h.join(rest),
                _ => PathBuf::from(t),
            };
            if !path.is_absolute() {
                return Err(format!("\"{t}\" is not an absolute path: give the whole path (or ~/…)"));
            }
            if std::fs::metadata(&path).is_err() {
                return Err(format!("\"{t}\": there is no such file or folder on this computer"));
            }
            Ok(path)
        })
        .collect()
}

/// The Static Log Space made of exactly the files `paths` (any order), if
/// there is one: opening them again opens it, as for the user.
fn same_files(w: Ws, paths: &[PathBuf]) -> Option<u64> {
    let key = |ps: Vec<PathBuf>| {
        let mut v: Vec<PathBuf> = ps.into_iter().map(|p| p.canonicalize().unwrap_or(p)).collect();
        v.sort();
        v
    };
    let mine = key(paths.to_vec());
    w.spaces.with_untracked(|v| {
        v.iter()
            .filter(|e| e.kind == SpaceKind::Static && !e.sources.is_empty())
            .find(|e| e.sources.iter().all(|s| matches!(s, SourceSpec::Local(_))) && key(e.sources.iter().filter_map(SourceSpec::local_path).collect()) == mine)
            .map(|e| e.id)
    })
}

/// The Device a Live Log Space follows, from its sources (None: this computer).
pub(crate) fn live_device(w: Ws, id: u64) -> Option<String> {
    w.spaces.with_untracked(|v| {
        v.iter().find(|e| e.id == id).and_then(|e| {
            e.sources.iter().find_map(|s| match s {
                SourceSpec::RemoteFile { device, .. }
                | SourceSpec::RemoteCommand { device, .. }
                | SourceSpec::LiveGlob { device, .. }
                | SourceSpec::BrowserTab { device, .. }
                | SourceSpec::UrlPattern { device, .. }
                | SourceSpec::Logcat { device, .. } => Some(device.clone()),
                _ => None,
            })
        })
    })
    .filter(|d| d != crate::kit::os_words::LOCAL_DEVICE)
}

/// Group `g`'s Agent Tab on the Log Space `id` (file `part`), opened (or
/// the one it has), its lines read first if no tab reads them. `opened`
/// gets it, or why not. The call runs on it (`calls`): it reads until the
/// call ends, a Warm or Dormant one catching up first (live-tab-watch
/// decision 6).
fn open_on_space(w: Ws, g: GroupId, actor: &str, id: u64, part: Option<usize>, opened: Opened, calls: &Calls) -> Result<(), String> {
    let Some((kind, loaded)) = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| (e.kind, e.loaded.is_some()))) else {
        return Err(format!("There is no Log Space {id}: get_state lists the Log Spaces and their ids."));
    };
    if !loaded && kind == SpaceKind::Live {
        // Following again on a Device: Allow devices and that Device's box.
        if let Some(dev) = live_device(w, id) {
            gate(w, Level::Devices, Some(&dev))?;
        }
    }
    let had = crate::view::actions::agent_tab(w, g, id, part);
    let view = crate::view::agent_groups::open_group_tab(w, g, id, part)?;
    crate::view::agent_groups::agent_touched(w, g, view);
    if loaded || had.is_some() {
        // A tab it had on a Dormant Log Space: read again by the call.
        calls.add(w, view, true)?;
        opened.set(Some(Ok(view)));
        return Ok(());
    }
    // Read below: the call keeps a Live one reading while it runs.
    calls.add(w, view, false)?;
    match kind {
        // Followed again from its sources; its lines come with the next pump.
        SpaceKind::Live => {
            acting(Some(actor), || crate::spaces::quietly(|| crate::live::reopen(w, id)));
            opened.set(Some(Ok(view)));
        }
        SpaceKind::Static => crate::spaces::open::read_quietly(w, Some(id),
            Vec::new(),
            None,
            Box::new(move |w: Ws, r: Result<u64, String>| match r {
                Ok(_) => {
                    opened.try_set(Some(Ok(view)));
                }
                Err(e) => {
                    // Nothing stays of a tab that could not read.
                    let _ = crate::view::agent_groups::close_agent_tab(w, view);
                    opened.try_set(Some(Err(e)));
                }
            }),
        ),
    }
    Ok(())
}

/// Starts `open_tab` on the UI thread: `Ok(opened)` to wait on, or why not.
/// The call runs on the Agent Tab once it is open (`calls`).
fn start_open(w: Ws, a: OpenTab, paths: Option<Vec<PathBuf>>, live: bool, calls: Calls) -> Result<Opened, String> {
    gate(w, Level::Control, None)?;
    let g = crate::spaces::agent_groups::group_by_code(w, &a.group)?;
    let actor = target::actor_of(w, Some(g));
    let opened: Opened = signal(None);
    if let Some(device) = a.device.as_deref().map(str::trim).filter(|d| !d.is_empty()).map(str::to_string) {
        return start_open_remote(w, g, &actor, a, device, live, calls, opened);
    }
    let Some(paths) = paths else {
        let id = a.space.ok_or("give `space` or `paths`")?;
        let part = match a.file.as_deref().map(str::trim).filter(|f| !f.is_empty()) {
            None => None,
            Some(f) => {
                let names = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| e.names.clone())).unwrap_or_default();
                match names.iter().position(|n| n == f) {
                    Some(i) => Some(i),
                    None => return Err(format!("Log Space {id} has no file \"{f}\": its files are {}", names.join(", "))),
                }
            }
        };
        if a.watch && w.spaces.with_untracked(|v| v.iter().any(|e| e.id == id && e.kind == SpaceKind::Static)) {
            return Err(WATCH_STATIC.into());
        }
        open_on_space(w, g, &actor, id, part, opened, &calls)?;
        return Ok(opened);
    };
    if crate::spaces::agent_groups::group_tabs(w, g).len() >= TABS_MAX {
        // Refused before anything is read or made.
        return Err(format!("The Agent Group \"{actor}\" already has {TABS_MAX} Agent Tabs, the most a group can have: close one (close_tab) before opening another."));
    }
    if live {
        // Followed on this computer as they grow; nothing shows.
        let before = w.next_id.get_untracked();
        let name = a.name.clone();
        let toast = w.toast.with_untracked(|t| t.as_ref().map(|t| t.seq));
        acting(Some(&actor), || crate::spaces::quietly(|| crate::live::follow_local(w, paths, None, name, Vec::new())));
        if !untracked(|| crate::live::is_live(w, before)) {
            let why = w.toast.with_untracked(|t| t.as_ref().filter(|t| Some(t.seq) != toast).map(|t| t.text.clone()));
            return Err(why.unwrap_or_else(|| "Could not follow those files".into()));
        }
        crate::spaces::actions::set_made_by(w, before, Some(actor.clone()));
        let view = crate::view::agent_groups::open_group_tab(w, g, before, None)?;
        crate::view::agent_groups::agent_touched(w, g, view);
        calls.add(w, view, false)?;
        opened.set(Some(Ok(view)));
        return Ok(opened);
    }
    if let Some(id) = same_files(w, &paths) {
        open_on_space(w, g, &actor, id, None, opened, &calls)?;
        return Ok(opened);
    }
    crate::spaces::open::read_quietly(w, None, paths, a.name.clone(), after_read(g, actor.clone(), calls, opened));
    Ok(opened)
}

/// What a new Log Space read for an agent does once read: it is the agent's
/// (`made_by`), the user is told who made it, and the group's Agent Tab opens on it.
fn after_read(g: GroupId, actor: String, calls: Calls, opened: Opened) -> Box<dyn FnOnce(Ws, Result<u64, String>)> {
    Box::new(move |w: Ws, r: Result<u64, String>| {
        let r = r.and_then(|id| {
            crate::spaces::actions::set_made_by(w, id, Some(actor.clone()));
            let name = crate::spaces::show::name_of(w, id).unwrap_or_default();
            // A new Log Space in the sidebar: the user is told who made it.
            acting(Some(&actor), || w.say(format!("Opened {name}")));
            let view = crate::view::agent_groups::open_group_tab(w, g, id, None)?;
            crate::view::agent_groups::agent_touched(w, g, view);
            calls.add(w, view, false)?;
            Ok(view)
        });
        opened.try_set(Some(r));
    })
}

/// `paths` of `open_tab` with a `device`: files on that Device, full paths
/// (no folder, no glob), as the Device is asked for them.
fn remote_paths(paths: &[String]) -> Result<Vec<String>, String> {
    if paths.is_empty() {
        return Err("`paths` is empty: give the files to open".into());
    }
    paths
        .iter()
        .map(|p| {
            let t = p.trim();
            if t.is_empty() || t.ends_with('/') || log_core::device::is_glob(t) {
                return Err(format!("\"{t}\" is a folder or a glob: give files on the Device (run_command devices.list_dir lists a folder)"));
            }
            if !t.starts_with('/') {
                return Err(format!("\"{t}\" is not a full path on the Device: it starts with /"));
            }
            Ok(t.to_string())
        })
        .collect()
}

/// `open_tab` with `paths` on the Device `device`: followed there (`live`),
/// or copied whole once to this computer and read (static); the Agent Tab
/// opens on the new Log Space, as for files of this computer. Nothing shows.
#[allow(clippy::too_many_arguments)]
fn start_open_remote(w: Ws, g: GroupId, actor: &str, a: OpenTab, device: String, live: bool, calls: Calls, opened: Opened) -> Result<Opened, String> {
    // Allow devices and this Device's box, as every call that reaches a Device.
    gate(w, Level::Devices, Some(&device))?;
    let d = w.dev.get(&device).ok_or_else(|| format!("there is no Device \"{device}\": get_state lists the Devices"))?;
    if !d.kind.has_files() {
        return Err(format!("{device} connects with {}: it has no files to open", d.kind.label()));
    }
    if w.dev.rt_of(&device).conn != crate::devices::Conn::On {
        return Err(format!("{device} is not connected: run_command devices.connect first"));
    }
    if crate::spaces::agent_groups::group_tabs(w, g).len() >= TABS_MAX {
        return Err(format!("The Agent Group \"{actor}\" already has {TABS_MAX} Agent Tabs, the most a group can have: close one (close_tab) before opening another."));
    }
    let files = remote_paths(a.paths.as_deref().unwrap_or_default())?;
    if live {
        let what = files.iter().map(|f| (log_core::device::Follow::File(f.clone()), None)).collect();
        let name = a.name.clone();
        let toast = w.toast.with_untracked(|t| t.as_ref().map(|t| t.seq));
        // Followed there as they grow; nothing shows.
        let id = acting(Some(actor), || crate::spaces::quietly(|| crate::live::follow_with(w, &device, what, None, name, true)));
        let Some(id) = id.filter(|id| untracked(|| crate::live::is_live(w, *id))) else {
            let why = w.toast.with_untracked(|t| t.as_ref().filter(|t| Some(t.seq) != toast).map(|t| t.text.clone()));
            return Err(why.unwrap_or_else(|| format!("Could not follow those files on {device}")));
        };
        crate::spaces::actions::set_made_by(w, id, Some(actor.to_string()));
        let view = crate::view::agent_groups::open_group_tab(w, g, id, None)?;
        crate::view::agent_groups::agent_touched(w, g, view);
        calls.add(w, view, false)?;
        opened.set(Some(Ok(view)));
        return Ok(opened);
    }
    // Copied first (a Transfer on the Device, in its list), then read as files of this computer.
    let (name, then) = (a.name.clone(), after_read(g, actor.to_string(), calls, opened));
    acting(Some(actor), || {
        let held = crate::spaces::remote_copies::copies_held(w, &crate::devices::copy_targets(&device, &files).0).1;
        crate::devices::copy_then(w, &device, files, held, move |r| match r {
            Ok(paths) => crate::spaces::open::read_quietly(w, None, paths, name, then),
            Err(e) => then(w, Err(e)),
        })
    });
    Ok(opened)
}

/// Whether `open_tab` is done: the Agent Tab with its lines, or why not.
fn open_done(w: Ws, s: &Result<Opened, String>) -> Option<Result<Value, String>> {
    let opened = match s {
        Err(e) => return Some(Err(e.clone())),
        Ok(o) => *o,
    };
    match opened.get()? {
        Err(e) => Some(Err(e)),
        Ok(view) => {
            let Some(v) = crate::view::actions::view(w, view) else { return Some(Err("The Agent Tab was closed while its lines were read.".into())) };
            // Its lines: once its Log Space is read (and a File View's file made).
            v.file.with(|f| f.is_some()).then(|| untracked(|| tab_json(w, view)).ok_or_else(|| "The Agent Tab was closed.".to_string()))
        }
    }
}

pub async fn open_tab(ui: &WsHandle, a: OpenTab, who: &Who) -> Result<Value, String> {
    let device_given = a.device.as_deref().is_some_and(|d| !d.trim().is_empty());
    let paths = match (&a.space, &a.paths) {
        (Some(_), Some(_)) => return Err("give `space` or `paths`, not both".into()),
        (None, None) => return Err("give `space` (a Log Space's id from get_state) or `paths` (files on this computer)".into()),
        // Files on a Device: checked in `start_open` (the Device may not be known yet).
        (None, Some(p)) if device_given => {
            remote_paths(p)?;
            Some(Vec::new())
        }
        (None, Some(p)) => Some(checked_paths(p)?),
        (Some(_), None) => None,
    };
    if device_given && a.space.is_some() {
        return Err("`device` goes with `paths`: files on that Device".into());
    }
    if a.file.is_some() && a.space.is_none() {
        return Err("`file` goes with `space`: one file of a Log Space that exists".into());
    }
    let live = match a.kind.as_deref().map(str::trim).map(str::to_ascii_lowercase).as_deref() {
        None | Some("") | Some("static") => false,
        Some("live") if paths.is_some() => true,
        Some("live") => return Err("`kind` goes with `paths`: a Log Space that exists keeps its kind".into()),
        Some(other) => return Err(format!("`kind` \"{other}\": use static or live")),
    };
    if a.watch && paths.is_some() && !live {
        return Err(WATCH_STATIC.into());
    }
    let watch = a.watch;
    let timeout = timeout_of(a.timeout_s);
    let busy = enter(ui, Some(a.group.clone()), None, who).await?;
    let calls = busy.calls.clone();
    let out = match ui.on_ui_until(move |w| start_open(w, a, paths, live, calls), open_done, timeout).await {
        Ok(r) => r?,
        Err(BridgeError::StillRunning) => return Err(still_running("Reading the files")),
        Err(e) => return Err(e.to_string()),
    };
    let Some(view) = out["tab"].as_str().and_then(parse_tab) else { return Ok(out) };
    // Watch first: on it, the tab reads anyway while it catches up.
    let refused = if watch { ui.on_ui(move |w| watch_on(w, view)).await.map_err(|e| e.to_string())? } else { None };
    // A Warm or Dormant Log Space: what was written meanwhile, before the answer.
    busy.caught_up().await;
    let mut out = ui.on_ui(move |w| untracked(|| tab_json(w, view))).await.map_err(|e| e.to_string())?.unwrap_or(out);
    if let Some(why) = refused {
        out["watch_refused"] = Value::String(why);
    }
    Ok(out)
}

/// Why `watch` is refused on a Static Log Space.
const WATCH_STATIC: &str = "`watch` needs a live Log Space: a static one does not grow (open it without `watch`)";

/// `open_tab`'s `watch`, on the UI thread: Agent Tab `view` goes on Watch.
/// Some(why) when it could not (3 tabs on Watch already, named; a Remote
/// Command's Log Space, which reads anyway): it stays open without.
fn watch_on(w: Ws, view: ViewId) -> Option<String> {
    let i = w.tabs.with_untracked(|v| v.iter().position(|t| !t.is_user() && t.view == view))?;
    match crate::live::set_watch(w, i, true) {
        Ok(()) => None,
        Err(e) if e == crate::live::WATCH_FULL => Some(format!("Opened without Watch: {}", crate::live::watch_full(w))),
        Err(e) => Some(format!("Opened without Watch: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::remote_paths;

    #[test]
    fn files_on_a_device_are_full_paths_not_folders_or_globs() {
        assert_eq!(remote_paths(&[" /var/log/api/app.log ".into()]).unwrap(), ["/var/log/api/app.log"]);
        assert!(remote_paths(&[]).is_err());
        assert!(remote_paths(&["/var/log/".into()]).unwrap_err().contains("folder or a glob"));
        assert!(remote_paths(&["/var/log/*.log".into()]).unwrap_err().contains("folder or a glob"));
        assert!(remote_paths(&["app.log".into()]).unwrap_err().contains("full path"));
    }
}
