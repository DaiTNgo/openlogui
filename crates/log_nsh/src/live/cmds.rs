//! Commands of Live: register, and what they do.

use crate::command::ctx::Ctx;
use crate::kit::os_words::LOCAL_DEVICE;
use crate::live::held;
use crate::live::watch;
use log_core::device::Follow;
use serde_json::Value;
use serde_json::json;
use super::controls::control;
use super::controls::is_paused;
use super::controls::toggle_pause;
use super::files::clear;
use super::files::load_more;
use super::follow::follow;
use super::install::follow_end;
use super::pump::tick_space;
use super::state::devices_of;
use super::state::limits;
use super::state::with_space;
use super::watch::WATCH_FULL;
use super::watch::set_watch;
use super::watch::tab_name;
use super::watch::watch_full;
use crate::files::picker::{Pick};
use crate::ws::*;
use super::files::{back_to_window_space, download, retry_space, save_output_to};
use super::state::{FileInfo, can_reconnect};
use super::{android, edit, logcat_edit, sources};
use crate::devices::cmds::{DEVICE, allowed, connected, device_of, text_of};
use log_core::device::Device;

use crate::command::args::{Arg, ArgKind};

/// The Live commands of the Command Palette (Pause/Resume, Clear, Load more,
/// Follow, Watch). Pause, Clear and Load more act on the Live Log Space of
/// the View of the run (shown or not: a Live Log Space is one for every tab
/// on it); Watch on the tab of that View (an agent's on its Agent Tab); Follow
/// moves the window's list, Follow other files… opens the picker: only
/// where they show.
pub fn register(w: Ws) {
    use crate::command::Command;
    use log_core::keymap::Command as K;
    w.palette.add(Command { keymap: Some(K::TogglePause), log_only: true, on: Some(is_paused), ..Command::view("live.pause", "Live", "Pause / Resume", pause_cmd) });
    w.palette.add(Command { keymap: Some(K::ClearLive), log_only: true, ..Command::view("live.clear", "Live", "Clear", clear_cmd) });
    w.palette.add(Command { log_only: true, args: LOAD_MORE_ARGS, ..Command::view("live.load_more", "Live", "Load more", load_more_cmd) });
    w.palette.add(Command { keymap: Some(K::ToggleFollow), log_only: true, ..Command::window("live.follow", "Live", "Follow newest lines", follow_end) });
    w.palette.add(Command { log_only: true, asks: true, args: FOLLOW_OTHER_ARGS, ..Command::view("live.follow_other", "Live", "Follow other files…", follow_other_cmd) });
    w.palette.add(Command { keymap: Some(K::ToggleWatch), log_only: true, on: Some(watch::shown_watched), args: WATCH_ARGS, ..Command::view("live.watch", "Live", "Watch", watch_cmd) });
    // What the Live Log Space menu, its Breaks and Sources do: for agents (no
    // row in the Command Palette); each acts on the Live Log Space of the View.
    let agent = |c: Command| Command { log_only: true, palette: false, ..c };
    w.palette.add(agent(Command::view("live.retry", "Live", "Retry now", retry_cmd)));
    w.palette.add(agent(Command::view("live.cancel_load", "Live", "Cancel Load more", cancel_load_cmd)));
    w.palette.add(agent(Command::view("live.back_to_window", "Live", "Back to Live Window", back_to_window_cmd)));
    w.palette.add(agent(Command { args: FILE_ARGS, ..Command::view("live.open_in_full", "Live", "Open in full", open_in_full_cmd) }));
    w.palette.add(agent(Command { args: SAVE_OUTPUT_ARGS, ..Command::view("live.save_output", "Live", "Save output as .log", save_output_cmd) }));
    w.palette.add(agent(Command { args: EDIT_FILE_ARGS, ..Command::view("live.edit_file", "Live", "Edit a Remote File", edit_file_cmd) }));
    w.palette.add(agent(Command { args: EDIT_GLOB_ARGS, ..Command::view("live.edit_glob", "Live", "Edit a Live Glob", edit_glob_cmd) }));
    w.palette.add(agent(Command { args: WATCH_GLOB_ARGS, ..Command::view("live.watch_glob", "Live", "Stop / Resume watching a Live Glob", watch_glob_cmd) }));
    w.palette.add(agent(Command { args: EDIT_LOGCAT_ARGS, ..Command::view("live.edit_logcat", "Live", "Edit a Logcat", edit_logcat_cmd) }));
    w.palette.add(agent(Command { args: OPEN_LAST_BOOT_ARGS, needs: crate::command::Level::Devices, device_arg: Some("device"), ..Command::view("live.open_last_boot", "Live", "Open last boot's log", open_last_boot_cmd) }));
    w.palette.add(agent(Command::view("live.sources", "Live", "Sources", sources_cmd)));
    w.palette.add(agent(Command { args: SET_SOURCE_ARGS, ..Command::view("live.set_source", "Live", "Keep or not keep a source", set_source_cmd) }));
    w.palette.add(Command { log_only: true, args: RECONNECT_ARGS, ..Command::view("live.reconnect", "Live", "Reconnect", reconnect_cmd) });
}

/// What Reconnect takes.
pub(super) const RECONNECT_ARGS: &[crate::command::args::Arg] =
    &[crate::command::args::Arg::optional("space", crate::command::args::ArgKind::Int, "The Live Log Space's id (left out: the one the target's tab shows).")];

/// Reconnect (the tab's and the sidebar row's menu): every file of the Live
/// Log Space waiting to reconnect tries at once, shown or not. An agent's
/// run on a file of a Device needs Allow devices and that Device's box.
pub(super) fn reconnect_cmd(cx: &Ctx) -> Result<Value, String> {
    let id = match cx.arg("space").and_then(Value::as_i64) {
        Some(id) => id as u64,
        None => space_of(cx)?,
    };
    if !cx.w.live.info.with_untracked(|m| m.contains_key(&id)) {
        return Err(format!("Log Space {id} is not a Live Log Space that is read now"));
    }
    if !can_reconnect(cx.w, id) {
        return Err("no file of this Live Log Space waits to reconnect".into());
    }
    if cx.actor.is_some() {
        for d in devices_of(cx.w, id).iter().filter(|d| d.as_str() != LOCAL_DEVICE) {
            crate::devices::cmds::agent_gate(cx.w, Some(d.as_str()))?;
        }
    }
    retry_space(cx.w, id);
    Ok(cx.shared_note("Reconnecting".to_string()))
}


/// The Devices' Commands that act on following, which `devices::cmds::commands` lists after Open a
/// browser (`shell::registry` passes them in): Follow browser tabs, and Take bug report (the Device
/// of the Live Log Space shown).
pub fn device_commands() -> (Vec<crate::command::Command>, Vec<crate::command::Command>) {
    use crate::command::{Command, Level};
    let d = |id: &'static str, title: &'static str, run: fn(&Ctx) -> Result<Value, String>| Command::view(id, "Devices", title, run);
    let between = vec![
        Command { args: FOLLOW_BROWSER_ARGS, palette: false, needs: Level::Devices, device_arg: Some("device"), ..d("devices.follow_browser", "Follow browser tabs", follow_browser) },
        // The Device of the tab shown, or of the Live Log Space shown (ADB), or `device`. It only reads the Device and saves a file.
        Command { args: BUG_REPORT_ARGS, needs: Level::Devices, ..d("devices.take_bug_report", "Take bug report", take_bug_report) },
        // With `device`: follows its Logcat; without, the Open picker, whose "Android devices" lists what adb sees.
        Command { asks: true, args: LOGCAT_ARGS, needs: Level::Devices, device_arg: Some("device"), ..d("devices.follow_logcat", "Follow Android logcat…", follow_logcat) },
    ];
    let after = vec![
        Command { args: OPEN_REMOTE_ARGS, palette: false, needs: Level::Devices, device_arg: Some("device"), ..d("workspace.open_remote", "Open files of a Device", open_remote) },
        // "Follow a browser…" of This Computer: its own Device Browser is used (the user adds it once).
        Command { asks: true, args: FOLLOW_HERE_ARGS, needs: Level::Devices, ..d("workspace.follow_browser", "Follow a browser…", follow_browser_here) },
    ];
    (between, after)
}

pub(super) const FOLLOW_BROWSER_ARGS: &[Arg] = &[
    crate::devices::cmds::DEVICE,
    Arg::optional("urls", ArgKind::Texts, "Open tabs to read, by URL as get_state lists them under the Device's `tabs` (the scheme, query and #fragment are not compared). A service worker is read by its URL too."),
    Arg::optional("pattern", ArgKind::Text, "A URL Pattern on host/path, such as localhost:3000/*: every tab that matches, those opened later too."),
    Arg::optional("space", ArgKind::Int, "The id of one of the Device's Live Log Spaces to read into (left out: a new one named after the Device)."),
];

/// Follow browser tabs: the console of the open tabs at `urls`, and of the
/// tabs a URL Pattern matches, is read in a Live Log Space, as Follow in the
/// Device's tab does. The Device must be connected. Reading lines afterwards
/// needs only the read level.
pub(super) fn follow_browser(cx: &Ctx) -> Result<Value, String> {
    use super::browser::{FollowRequest, follow, follow_picks};
    use crate::devices::cmds::{allowed, device_of, text_of};
    use crate::devices::Conn;
    use log_core::device::browser_url::host_path;
    let w = cx.w;
    let d = device_of(cx)?;
    allowed(cx, &d)?;
    if !d.kind.has_tabs() {
        return Err(format!("{} connects with {}: only a Device Browser has tabs", d.name, d.kind.label()));
    }
    let rt = w.dev.rt_of(&d.name);
    let tabs = match rt.browser.state {
        Some(s) if rt.conn == Conn::On => s.tabs,
        _ => return Err(format!("{} is not connected: run devices.connect first", d.name)),
    };
    let mut ticks: Vec<String> = Vec::new();
    for u in cx.arg("urls").and_then(Value::as_array).map(|a| a.iter().filter_map(|u| u.as_str().map(str::trim)).filter(|u| !u.is_empty()).collect::<Vec<_>>()).unwrap_or_default() {
        let wanted = host_path(u);
        // The first tab at that URL that is not picked yet: two tabs at one URL are asked for twice.
        let tab = tabs.iter().find(|t| host_path(&t.url) == wanted && !ticks.contains(&t.target_id)).ok_or_else(|| format!("{} has no open tab at {u}", d.name))?;
        ticks.push(tab.target_id.clone());
    }
    let pattern = text_of(cx, "pattern").unwrap_or_default();
    let picks = follow_picks(&d.name, &tabs, &ticks, &pattern)?;
    let into = match cx.arg("space").and_then(Value::as_u64) {
        None => None,
        Some(id) if super::spaces(w).iter().any(|(i, _)| *i == id) => Some(id),
        Some(id) => return Err(format!("Log Space {id} is not a Live Log Space")),
    };
    let said = follow(w, FollowRequest { device: d.name.clone(), picks, into, name: None })?;
    Ok(cx.note(said))
}

/// Take bug report: on the ADB Device of the Device tab shown, else of the Live Log Space shown.
pub(super) fn take_bug_report(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let page = w.page.get_untracked();
    let name = match page {
        Some(Page::Device(n)) => Some(n),
        Some(_) => None,
        None => super::shown(w).and_then(|(id, _, _)| super::devices_of(w, id).into_iter().find(|n| crate::devices::bugreport::offered(w, n))),
    };
    // `device` names it; an agent's call is gated on it (Allow devices, its box).
    let name = cx.text("device").map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).or(name);
    if let Some(n) = &name {
        let d = cx.w.dev.get(n).ok_or_else(|| format!("there is no Device \"{n}\""))?;
        crate::devices::cmds::allowed(cx, &d)?;
    }
    let name = name.filter(|n| crate::devices::bugreport::offered(w, n)).ok_or("Take bug report needs a connected Android Device: open its tab, or a Log Space that follows it")?;
    crate::devices::bugreport::take(w, &name);
    if cx.actor.is_some() {
        cx.shared_note(format!("Taking a bug report of {name}"));
    }
    Ok(json!({ "device": name }))
}

/// What Watch takes (an agent turning it on or off on one of its tabs).
pub(super) const WATCH_ARGS: &[crate::command::args::Arg] = &[crate::command::args::Arg::optional(
    "on",
    crate::command::args::ArgKind::Bool,
    "true puts the tab on Watch (it reads on while not shown; at most 3 tabs at once, the user's counted), false takes it off; without, it switches.",
)];

/// Watch: the tab of the View of `cx` (the tab shown, or an Agent Tab)
/// goes on Watch or off it, as from its menu (live-tab-watch decision 6):
/// `on` says which, else it switches. Refused on a tab of a Static Log
/// Space, of one with a Remote Command (it reads anyway), and past 3 tabs
/// on Watch, naming them.
pub(super) fn watch_cmd(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    // The user's View only while it shows (an error otherwise).
    cx.tab_view()?;
    let i = if cx.view.is_user() { crate::spaces::show::shown_tab(w) } else { w.tabs.with_untracked(|v| v.iter().position(|t| !t.is_user() && t.view == cx.view)) };
    let Some(i) = i else { return Err(crate::command::ctx::NO_LOG.into()) };
    let Some(t) = w.tabs.with_untracked(|v| v.get(i).copied()) else { return Err(crate::command::ctx::NO_LOG.into()) };
    let on = cx.flag("on").unwrap_or(!t.watch);
    match set_watch(w, i, on) {
        Ok(()) => {}
        Err(e) if e == WATCH_FULL => return Err(watch_full(w)),
        Err(e) => return Err(e),
    }
    let mut out = cx.note(watch::watch_said(&tab_name(w, &t), on));
    out["watch"] = Value::Bool(on);
    Ok(out)
}

/// What Follow other files… takes instead of the Open picker.
pub(super) const FOLLOW_OTHER_ARGS: &[crate::command::args::Arg] = &[
    crate::command::args::Arg::required("paths", crate::command::args::ArgKind::Paths, "Files to follow too, on the Device the Live Log Space follows (on this computer for one of this computer's files)."),
    crate::command::args::Arg::optional("device", crate::command::args::ArgKind::Text, "The Device the files are on: needed when the Live Log Space follows files on several Devices; a saved Device's name, or this computer's."),
];

/// Follow other files…: `paths` join the Live Log Space of the View of
/// `cx` (shown or not), followed on its Device as the Open picker's Follow
/// does. Without, the Open picker on that Device (only on the View shown);
/// its Follow ends in the same [`follow`]. Run by an agent on a Device: the
/// MCP layer checks Allow devices and that Device's box first (`mcp::cmds`).
pub(super) fn follow_other_cmd(cx: &Ctx) -> Result<Value, String> {
    let id = space_of(cx)?;
    let paths: Vec<String> = match cx.arg("paths").and_then(Value::as_array) {
        Some(a) => a.iter().filter_map(|p| p.as_str().map(|s| s.trim().to_string())).collect(),
        None => {
            follow_other_in(cx.window()?, id);
            return Ok(Value::Null);
        }
    };
    // A Log Space follows files on several Devices: the one the files are on is named.
    let device = match cx.text("device").map(str::trim).filter(|d| !d.is_empty()) {
        Some(d) => d.to_string(),
        None => match devices_of(cx.w, id).as_slice() {
            [one] => one.clone(),
            [] => return Err("this Live Log Space follows no file".into()),
            _ => return Err("this Live Log Space follows files on several Devices: say which one the files are on with device".into()),
        },
    };
    gate_device(cx, &device)?;
    let local = device == LOCAL_DEVICE;
    let mut what = Vec::new();
    for p in &paths {
        if local {
            let full = crate::files::paths::expand(p);
            if !full.is_file() {
                return Err(format!("no file at {p}"));
            }
            what.push(Follow::File(full.display().to_string()));
        } else {
            what.push(Follow::File(p.clone()));
        }
    }
    follow(cx.w, &device, what, Some(id), None);
    Ok(json!({ "space": id, "device": device, "following": paths }))
}

/// The Live Log Space of the View of `cx` (merged, or a file of it alone).
pub(super) fn space_of(cx: &Ctx) -> Result<u64, String> {
    let v = cx.tab_view()?;
    let id = v.file.with_untracked(|f| f.as_ref().map(|f| f.id)).ok_or(crate::command::ctx::NO_LOG)?;
    if !cx.w.live.info.with_untracked(|m| m.contains_key(&id)) {
        return Err("not a Live Log Space".into());
    }
    Ok(id)
}

/// Pause / Resume: on screen as the user does it ([`toggle_pause`]); in
/// the background, the same on the View's Live Log Space, the list left
/// where it is.
pub(super) fn pause_cmd(cx: &Ctx) -> Result<Value, String> {
    let id = space_of(cx)?;
    let w = cx.w;
    let paused = w.live.info.with_untracked(|m| m.get(&id).is_some_and(|i| i.paused.is_some()));
    if cx.on_screen() {
        toggle_pause(w);
        return Ok(json!({ "paused": !paused }));
    }
    let name = crate::spaces::show::name_of(w, id).unwrap_or_default();
    if paused {
        crate::diagnostics::activity::record("live-pause", "resumed".to_string());
        control(w, id, false, |ls| ls.resume());
        tick_space(w, id, false);
    } else {
        crate::diagnostics::activity::record("live-pause", "paused".to_string());
        control(w, id, true, |ls| ls.pause());
    }
    let mut out = cx.shared_note(if paused { format!("Resumed {name}") } else { format!("Paused {name} — new lines wait, up to the Live Window") });
    out["paused"] = Value::Bool(!paused);
    Ok(out)
}

/// Clear: on screen as the user does it ([`clear`]); in the background,
/// the View's Live Log Space, its selected line gone.
pub(super) fn clear_cmd(cx: &Ctx) -> Result<Value, String> {
    let id = space_of(cx)?;
    if cx.on_screen() {
        clear(cx.w);
        return Ok(Value::Null);
    }
    let w = cx.w;
    let name = crate::spaces::show::name_of(w, id).unwrap_or_default();
    let mut freed = 0;
    if with_space(id, |ls| freed = ls.clear()).is_none() {
        return Err("not a Live Log Space".into());
    }
    tick_space(w, id, true);
    cx.tab_view()?.selected.set(None);
    Ok(cx.shared_note(format!("Cleared {name} — {} lines freed; the files are unchanged", held::grouped(freed))))
}

/// Load more: on screen as the user does it ([`load_more`]); in the
/// background, the View's Live Log Space, `LOAD_MORE_STEP` lines.
pub(super) fn load_more_cmd(cx: &Ctx) -> Result<Value, String> {
    let id = space_of(cx)?;
    gate_space(cx, id)?;
    let w = cx.w;
    // `all`: up to the Full Read Limit; `lines`: that many; else the Load More Step.
    let n = if cx.flag("all") == Some(true) { Some(limits(w).full) } else { cx.arg("lines").and_then(Value::as_u64).map(|n| n as usize) };
    if n == Some(0) {
        return Err("lines must be at least 1".into());
    }
    if cx.on_screen() {
        load_more(w, n);
        return Ok(Value::Null);
    }
    let name = crate::spaces::show::name_of(w, id).unwrap_or_default();
    let mut r = (0, 0);
    control(w, id, false, |ls| r = ls.load_more(n));
    Ok(cx.shared_note(match r {
        (0, 0) => format!("{name}: nothing older to read"),
        (0, _) => format!("{name} holds the Full Read Limit — Open in full reads the whole file"),
        _ => format!("Loading {} older lines of {name}", held::grouped(n.unwrap_or(limits(w).step))),
    }))
}

/// Follow other files…: the Open picker on the Device of the Live Log Space
/// `id`, to type paths or globs; they join that space.
pub fn follow_other_in(w: Ws, id: u64) {
    let devices = devices_of(w, id);
    if devices.is_empty() {
        return;
    }
    crate::files::picker::actions::open_picker(w);
    // One Device: the picker is on it. Several (or this computer's files
    // with a Device): the picker starts empty, for any Device to be typed.
    w.pk.apply(Pick::Q(match devices.as_slice() {
        [one] => format!("{one}:"),
        _ => String::new(),
    }));
    w.live.pk.into.set(Some(id));
}

/// What Load more takes (the ▾ menu's counts).
pub(super) const LOAD_MORE_ARGS: &[crate::command::args::Arg] = &[
    crate::command::args::Arg::optional("lines", crate::command::args::ArgKind::Int, "How many older lines to read of each Remote File; without, the Load More Step."),
    crate::command::args::Arg::optional("all", crate::command::args::ArgKind::Bool, "true reads up to the Full Read Limit (\"Everything up to …\"); over `lines`."),
];

/// The source an agent names with `file` (its name, as `live.sources` lists
/// it), or the only one the Live Log Space has: its place and what it is.
fn file_of(cx: &Ctx, id: u64) -> Result<(usize, FileInfo), String> {
    let files: Vec<FileInfo> = cx.w.live.info.with_untracked(|m| m.get(&id).map(|i| i.files.clone())).unwrap_or_default();
    match cx.text("file").map(str::trim).filter(|f| !f.is_empty()) {
        Some(name) => files.into_iter().enumerate().find(|(_, f)| f.name == name).ok_or_else(|| format!("no source called \"{name}\" (live.sources lists them)")),
        None => match files.len() {
            1 => Ok((0, files.into_iter().next().unwrap_or_else(|| unreachable!()))),
            _ => Err("this Live Log Space has several sources: say which with file (live.sources lists their names)".into()),
        },
    }
}

/// An agent on a Live Log Space that follows files on a Device: Allow
/// devices and that Device's box, for each Device but this computer.
fn gate_space(cx: &Ctx, id: u64) -> Result<(), String> {
    if cx.actor.is_some() {
        for d in devices_of(cx.w, id).iter().filter(|d| d.as_str() != LOCAL_DEVICE) {
            crate::devices::cmds::agent_gate(cx.w, Some(d.as_str()))?;
        }
    }
    Ok(())
}

/// [`gate_space`] for one Device.
fn gate_device(cx: &Ctx, device: &str) -> Result<(), String> {
    if cx.actor.is_some() && device != LOCAL_DEVICE {
        crate::devices::cmds::agent_gate(cx.w, Some(device))?;
    }
    Ok(())
}

/// Retry now: every source of the Live Log Space waiting to reconnect tries at once.
pub(super) fn retry_cmd(cx: &Ctx) -> Result<Value, String> {
    let id = space_of(cx)?;
    gate_space(cx, id)?;
    retry_space(cx.w, id);
    Ok(json!({ "space": id, "retrying": true }))
}

/// Cancel (the Break above the rows while older lines are read).
pub(super) fn cancel_load_cmd(cx: &Ctx) -> Result<Value, String> {
    let id = space_of(cx)?;
    control(cx.w, id, false, |ls| ls.cancel_load());
    Ok(json!({ "space": id }))
}

/// Back to Live Window (the Break of an Extended Live Log Space).
pub(super) fn back_to_window_cmd(cx: &Ctx) -> Result<Value, String> {
    let id = space_of(cx)?;
    gate_space(cx, id)?;
    if !back_to_window_space(cx.w, id) {
        return Err("not a Live Log Space".into());
    }
    Ok(json!({ "space": id }))
}

/// What the Commands on one source take.
pub(super) const FILE_ARGS: &[crate::command::args::Arg] = &[crate::command::args::Arg::optional("file", crate::command::args::ArgKind::Text, "The source's name (`live.sources` lists them); without, the only source of the Live Log Space.")];

/// Open in full: the whole Remote File is read into a copy on this computer,
/// which opens as a new Static Log Space.
pub(super) fn open_in_full_cmd(cx: &Ctx) -> Result<Value, String> {
    let id = space_of(cx)?;
    let (_, f) = file_of(cx, id)?;
    let Follow::File(path) = &f.what else { return Err(format!("{} is not a file: only a Remote File can be read in full", f.name)) };
    if f.device == LOCAL_DEVICE {
        return Err(format!("{} is on this computer: Open it as a file", f.name));
    }
    gate_device(cx, &f.device)?;
    download(cx.w, f.device.clone(), path.clone());
    Ok(json!({ "space": id, "file": f.name, "device": f.device, "path": path }))
}

pub(super) const SAVE_OUTPUT_ARGS: &[crate::command::args::Arg] = &[
    crate::command::args::Arg::optional("file", crate::command::args::ArgKind::Text, "The source's name (`live.sources` lists them); without, the only source."),
    crate::command::args::Arg::optional("path", crate::command::args::ArgKind::Path, "The .log file to write; without, `<source name>.log` in the downloads folder."),
];

/// Save output as .log…: what a Remote Command or a browser printed, held now.
pub(super) fn save_output_cmd(cx: &Ctx) -> Result<Value, String> {
    let id = space_of(cx)?;
    let (i, f) = file_of(cx, id)?;
    if !matches!(f.what, Follow::Command(_)) && !f.what.is_browser() {
        return Err(format!("{} is not the output of a command or a browser", f.name));
    }
    gate_device(cx, &f.device)?;
    let to = cx.text("path").map(str::trim).filter(|p| !p.is_empty()).map(crate::files::paths::expand);
    let shown = to.clone().unwrap_or_else(|| crate::files::paths::downloads_dir().join(format!("{}.log", f.name)));
    save_output_to(cx.w, id, i, to);
    Ok(json!({ "space": id, "file": f.name, "saving_to": shown.display().to_string() }))
}

pub(super) const EDIT_FILE_ARGS: &[crate::command::args::Arg] = &[
    crate::command::args::Arg::required("file", crate::command::args::ArgKind::Text, "The Remote File's name (`live.sources`): one added by its path."),
    crate::command::args::Arg::optional("path", crate::command::args::ArgKind::Text, "The file's new path on its Device; without, it stays."),
    crate::command::args::Arg::optional("device", crate::command::args::ArgKind::Text, "The Device it moves to; without, it stays."),
    crate::command::args::Arg::optional("start", crate::command::args::ArgKind::Text, "Starting Time: `newest`, `1h`, `24h` or a time (`10:00`, `2026-12-12 09:30`); without, it stays."),
];

/// Edit… on a Remote File, saved at once with the values given: the same
/// file with another Starting Time is read again; another path or Device
/// makes it another file in its place.
pub(super) fn edit_file_cmd(cx: &Ctx) -> Result<Value, String> {
    let id = space_of(cx)?;
    let (_, f) = file_of(cx, id)?;
    let Follow::File(path) = &f.what else { return Err(format!("{} is not a Remote File", f.name)) };
    let Some(was) = edit::kept_file(cx.w, id, &f.device, path) else { return Err(format!("{} was not added by its path (it came with a Live Glob or is on this computer): edit the glob", f.name)) };
    let device = cx.text("device").map(str::trim).filter(|d| !d.is_empty()).unwrap_or(&f.device).to_string();
    let new_path = cx.text("path").map(str::trim).filter(|p| !p.is_empty()).unwrap_or(path).to_string();
    let start = match cx.text("start").map(str::trim) {
        None => was,
        Some("") | Some("newest") => None,
        Some(t) => Some(t.to_string()),
    };
    if !new_path.starts_with('/') || new_path.ends_with('/') || log_core::device::is_glob(&new_path) {
        return Err(format!("type the path of one file on {device}: /var/log/api/app.log"));
    }
    gate_device(cx, &f.device)?;
    gate_device(cx, &device)?;
    edit::apply_file(cx.w, id, &f.device, path, &device, &new_path, start)?;
    Ok(json!({ "space": id, "device": device, "path": new_path }))
}

pub(super) const EDIT_GLOB_ARGS: &[crate::command::args::Arg] = &[
    crate::command::args::Arg::optional("glob", crate::command::args::ArgKind::Text, "The Live Glob now, as `/var/log/api/*.log`; without, the only Live Glob of the Log Space."),
    crate::command::args::Arg::required("to", crate::command::args::ArgKind::Text, "What it becomes: a path with a glob in the file name, `/var/log/api/*.log`."),
    crate::command::args::Arg::optional("device", crate::command::args::ArgKind::Text, "The Device the new glob is on; without, its Device stays. It must be connected."),
];

/// The Live Glob `glob` names (its path), or the only one of the Log Space.
fn glob_of(cx: &Ctx, id: u64) -> Result<edit::GlobSpec, String> {
    let all = edit::globs(cx.w, id);
    match cx.text("glob").map(str::trim).filter(|g| !g.is_empty()) {
        Some(p) => all.into_iter().find(|g| g.pat() == p).ok_or_else(|| format!("no Live Glob {p} in this Log Space")),
        None => match all.len() {
            1 => Ok(all.into_iter().next().unwrap_or_else(|| unreachable!())),
            0 => Err("this Log Space has no Live Glob".into()),
            _ => Err("this Log Space has several Live Globs: say which with glob".into()),
        },
    }
}

/// Edit glob…: the Live Glob becomes `to`; files that still match stay, others
/// leave, new matches join (the status bar says how many).
pub(super) fn edit_glob_cmd(cx: &Ctx) -> Result<Value, String> {
    let id = space_of(cx)?;
    let g = glob_of(cx, id)?;
    let device = cx.text("device").map(str::trim).filter(|d| !d.is_empty()).unwrap_or(&g.device).to_string();
    let to = cx.text("to").map(str::trim).unwrap_or_default().to_string();
    gate_device(cx, &g.device)?;
    gate_device(cx, &device)?;
    edit::edit_glob_to(cx.w, id, &g, &device, &to)?;
    Ok(json!({ "space": id, "from": g.pat(), "to": to, "device": device, "message": "the files are being listed; the status bar says what changed" }))
}

pub(super) const WATCH_GLOB_ARGS: &[crate::command::args::Arg] = &[
    crate::command::args::Arg::optional("glob", crate::command::args::ArgKind::Text, "The Live Glob as `/var/log/api/*.log`; without, the only one."),
    crate::command::args::Arg::required("on", crate::command::args::ArgKind::Bool, "true resumes watching (new matching files join), false stops it (its files keep reading)."),
];

/// Stop watching / Resume watching a Live Glob.
pub(super) fn watch_glob_cmd(cx: &Ctx) -> Result<Value, String> {
    let id = space_of(cx)?;
    let g = glob_of(cx, id)?;
    let on = cx.flag("on").ok_or("on is required")?;
    gate_device(cx, &g.device)?;
    edit::set_glob_stopped(cx.w, id, &g, !on);
    Ok(json!({ "space": id, "glob": g.pat(), "watching": on }))
}

pub(super) const EDIT_LOGCAT_ARGS: &[crate::command::args::Arg] = &[
    crate::command::args::Arg::optional("file", crate::command::args::ArgKind::Text, "The Logcat's name (`live.sources`); without, the only source."),
    crate::command::args::Arg::optional("buffers", crate::command::args::ArgKind::Texts, "Buffers to read: main, system, crash, events, radio, kernel…; without, they stay."),
    crate::command::args::Arg::optional("app", crate::command::args::ArgKind::Text, "Apps (`com.a, com.b`), empty for every app; without, it stays."),
    crate::command::args::Arg::optional("advanced", crate::command::args::ArgKind::Text, "Advanced options as JSON text: {\"device_filter\":\"OkHttp:D *:S\",\"pid\":123,\"regex\":\"…\",\"time\":…,\"layout\":…,\"extra\":\"…\"}; what is left out is its default. Without, they stay."),
];

/// Edit… on a Logcat, saved at once: it reads the new values from now on, the
/// lines before stay.
pub(super) fn edit_logcat_cmd(cx: &Ctx) -> Result<Value, String> {
    let id = space_of(cx)?;
    let (ix, f) = file_of(cx, id)?;
    if !matches!(f.what, Follow::Logcat(_)) {
        return Err(format!("{} is not a Logcat", f.name));
    }
    gate_device(cx, &f.device)?;
    let buffers = buffers_arg(cx)?;
    let app = cx.text("app").map(str::to_string);
    let advanced = match cx.text("advanced").map(str::trim).filter(|a| !a.is_empty()) {
        Some(t) => Some(serde_json::from_str::<log_core::adb::advanced::LogcatAdvanced>(t).map_err(|e| format!("advanced: {e}"))?),
        None => None,
    };
    logcat_edit::replace_with(cx.w, id, ix, buffers, app, advanced)?;
    Ok(json!({ "space": id, "file": f.name, "message": "the Logcat reads the new values from now on" }))
}

/// The `buffers` given, if any: a name no Logcat has is refused, not dropped.
fn buffers_arg(cx: &Ctx) -> Result<Option<Vec<String>>, String> {
    let Some(a) = cx.arg("buffers").and_then(Value::as_array) else { return Ok(None) };
    let b: Vec<String> = a.iter().filter_map(|b| b.as_str()).map(|b| b.trim().to_ascii_lowercase()).collect();
    if let Some(bad) = b.iter().find(|b| !crate::devices::adb_app::BUFFERS.contains(&b.as_str())) {
        return Err(format!("there is no logcat buffer \"{bad}\": use {}", crate::devices::adb_app::BUFFERS.join(", ")));
    }
    Ok(Some(b))
}

pub(super) const OPEN_LAST_BOOT_ARGS: &[crate::command::args::Arg] = &[
    crate::command::args::Arg::required("device", crate::command::args::ArgKind::Text, "The ADB Device to read the last boot's log of."),
    crate::command::args::Arg::optional("buffers", crate::command::args::ArgKind::Texts, "Buffers to read; without, the defaults."),
    crate::command::args::Arg::optional("app", crate::command::args::ArgKind::Text, "Apps (`com.a, com.b`); without, every app."),
    crate::command::args::Arg::optional("into", crate::command::args::ArgKind::Bool, "true adds it as a source of the Live Log Space of the View; else a new Log Space."),
];

/// Open last boot's log: the Logcat read once from the last boot of an ADB Device.
pub(super) fn open_last_boot_cmd(cx: &Ctx) -> Result<Value, String> {
    let device = cx.text("device").map(str::trim).unwrap_or_default().to_string();
    match cx.w.dev.get(&device) {
        Some(d) if d.kind.is_android() => {}
        Some(_) => return Err(format!("{device} is not an ADB Device")),
        None => return Err(format!("no Device called {device}")),
    }
    gate_device(cx, &device)?;
    let buffers = buffers_arg(cx)?.unwrap_or_default();
    let packages = log_core::device::adb::parse_packages(cx.text("app").unwrap_or_default());
    let into = if cx.flag("into") == Some(true) { Some(space_of(cx)?) } else { None };
    let spec = log_core::device::LogcatSpec { buffers, packages, advanced: Default::default() };
    android::open_last_boot(cx.w, &device, spec, into);
    Ok(json!({ "device": device, "message": "opening the last boot's log" }))
}

/// Sources: each source of the Live Log Space of the View, as the Sources panel lists it, and its Live Globs.
pub(super) fn sources_cmd(cx: &Ctx) -> Result<Value, String> {
    let id = space_of(cx)?;
    let info = cx.w.live.info.with_untracked(|m| m.get(&id).cloned()).ok_or("not a Live Log Space")?;
    let list: Vec<Value> = info
        .files
        .iter()
        .map(|f| {
            json!({
                "name": f.name,
                "device": f.device,
                "label": f.label,
                "status": f.status,
                "live": f.live,
                "held": f.held,
                "errors": f.errors,
                "kept": !sources::is_hidden_in(cx.w, id, &f.name),
                "offset_ms": f.offset_ms,
                "lost": f.lost.is_some(),
            })
        })
        .collect();
    // What `live.edit_glob` and `live.watch_glob` name one by.
    let globs: Vec<Value> = edit::globs(cx.w, id).iter().map(|g| json!({ "glob": g.pat(), "device": g.device, "watching": !g.stopped })).collect();
    Ok(json!({ "space": id, "sources": list, "globs": globs, "raw_time": info.raw_time, "offsets": info.offsets.iter().map(|(d, ms)| json!({ "device": d, "ms": ms })).collect::<Vec<_>>() }))
}

pub(super) const SET_SOURCE_ARGS: &[crate::command::args::Arg] = &[
    crate::command::args::Arg::required("source", crate::command::args::ArgKind::Text, "The source's name (`live.sources`)."),
    crate::command::args::Arg::required("on", crate::command::args::ArgKind::Bool, "true keeps its lines (ticked), false does not keep them from now on (unticked, its Scope's SOURCE condition)."),
];

/// Ticks or unticks a source in Sources.
pub(super) fn set_source_cmd(cx: &Ctx) -> Result<Value, String> {
    let id = space_of(cx)?;
    let name = cx.text("source").map(str::trim).unwrap_or_default().to_string();
    let on = cx.flag("on").ok_or("on is required")?;
    if !cx.w.live.info.with_untracked(|m| m.get(&id).is_some_and(|i| i.files.iter().any(|f| f.name == name))) {
        return Err(format!("no source called \"{name}\" (live.sources lists them)"));
    }
    sources::set_shown_in(cx.w, id, &name, on);
    Ok(json!({ "space": id, "source": name, "kept": on }))
}

const OPEN_REMOTE_ARGS: &[Arg] = &[
    DEVICE,
    Arg::required("paths", ArgKind::Paths, "Files on the Device (full paths; devices.list_dir lists them). A glob is not taken: list the folder and give the files."),
    Arg::required("mode", ArgKind::OneOf(&["static", "live"]), "static: each file copied whole once to this computer, then opened as a Static Log Space; live: followed as it grows in a Live Log Space."),
    Arg::optional("rotated", ArgKind::Bool, "static: also copy the Rotated Files of each (app.log.1, app.log.2.gz), as the picker's Rotated files option does."),
    Arg::optional("start_from", ArgKind::Text, "live: where each file starts, a span such as 1h or 24h, or a time (left out: its newest lines)."),
    Arg::optional("name", ArgKind::Text, "live: the new Live Log Space's name (left out: named after the Device)."),
    Arg::optional("format", ArgKind::Text, "live: the Log Format it reads with, by name or id (or \"Auto-detect\")."),
    Arg::optional("into", ArgKind::Int, "live: the id of a Live Log Space to add them to instead of a new one."),
];
const LOGCAT_ARGS: &[Arg] = &[
    DEVICE,
    Arg::optional("app", ArgKind::Text, "The app (package) whose lines it reads, several separated by commas (left out: the Device's App, else every app)."),
    Arg::optional("buffers", ArgKind::Texts, "The logcat buffers (main, system, crash, events, radio, kernel; left out: the Device's buffers)."),
    Arg::optional("space", ArgKind::Int, "The id of a Live Log Space to add the Logcat to instead of a new one."),
];
const FOLLOW_HERE_ARGS: &[Arg] = &[
    Arg::required("url", ArgKind::Text, "The web app's address, such as localhost:3000 or http://localhost:3000/app; its browser tab is opened (or found) and its console followed."),
    Arg::optional("pattern", ArgKind::Text, "The URL Pattern the tabs must match (left out: the address's host and port, every path: localhost:3000/*)."),
    Arg::optional("space", ArgKind::Int, "The id of a Live Log Space to add it to instead of a new one."),
];
const BUG_REPORT_ARGS: &[Arg] = &[Arg::optional("device", ArgKind::Text, "The ADB Device (left out: the Device of the tab shown, else of the Live Log Space shown).")];

/// Follow Android logcat…: with `device`, its Logcat is followed in a Live
/// Log Space (a new one, or `space`), with the `app` and `buffers` given or
/// the Device's own; the Device must be connected. Without, the Open
/// picker, at its "Android devices".
fn follow_logcat(cx: &Ctx) -> Result<Value, String> {
    if !cx.has_args() {
        let w = cx.window()?;
        crate::files::picker::actions::open_picker(w);
        return Ok(Value::Null);
    }
    let w = cx.w;
    let d = device_of(cx)?;
    allowed(cx, &d)?;
    if !d.kind.is_android() {
        return Err(format!("{} connects with {}: only an ADB Device has a Logcat", d.name, d.kind.label()));
    }
    connected(cx, &d)?;
    let app = text_of(cx, "app").unwrap_or_else(|| d.app().to_string());
    let buffers: Vec<String> = match buffers_arg(cx)? {
        Some(b) => b,
        None if d.logcat_buffers.is_empty() => log_core::device::adb::DEFAULT_BUFFERS.iter().map(|s| s.to_string()).collect(),
        None => d.logcat_buffers.clone(),
    };
    let spec = crate::devices::adb_app::chosen_logcat(&d, &buffers, &app);
    // With apps, a layout that has no pid on its lines reads nothing: refused, as the picker refuses.
    if let Some(why) = crate::devices::logcat_advanced::blocked_by(&spec.advanced, "", &spec.packages) {
        return Err(format!("Not followed: {why}"));
    }
    let into = live_space_arg(cx, "space")?;
    let id = super::follow_with(w, &d.name, vec![(log_core::device::Follow::Logcat(spec), None)], into, None, true);
    if id.is_none() {
        return Err(not_followed(w));
    }
    Ok(json!({ "device": d.name, "space": id }))
}

/// Why following just now opened nothing, as the status bar says it.
fn not_followed(w: crate::ws::Ws) -> String {
    w.toast.with_untracked(|t| t.as_ref().map(|t| t.text.clone())).unwrap_or_else(|| "nothing could be followed".into())
}

/// The Live Log Space `name` gives, if it does (it must be one).
fn live_space_arg(cx: &Ctx, name: &str) -> Result<Option<u64>, String> {
    match cx.arg(name).and_then(Value::as_u64) {
        None => Ok(None),
        Some(id) if super::spaces(cx.w).iter().any(|(i, _)| *i == id) => Ok(Some(id)),
        Some(id) => Err(format!("Log Space {id} is not a Live Log Space")),
    }
}

/// The Log Format `typed` names, as Set Log Format finds it.
fn format_arg(typed: &str) -> Result<log_core::log_format::FormatChoice, String> {
    use log_core::log_format::FormatChoice;
    let typed = typed.trim();
    if typed.eq_ignore_ascii_case("Auto-detect") {
        return Ok(FormatChoice::AutoDetect);
    }
    let lib = crate::formats::library();
    let f = lib.iter().find(|f| f.name == typed || f.id == typed).or_else(|| lib.iter().find(|f| f.name.eq_ignore_ascii_case(typed))).ok_or_else(|| format!("there is no Log Format \"{typed}\""))?;
    Ok(FormatChoice::Format(f.id.clone()))
}

/// Open files of a Device, as the Open picker's Device part does: `static`
/// copies each file whole once (with `rotated`, its Rotated Files too) and
/// opens the copies as a Static Log Space; `live` follows them in a Live Log
/// Space, from `start_from`. Both go in Recent. The Device must be connected.
fn open_remote(cx: &Ctx) -> Result<Value, String> {
    use crate::files::paths::{Recent, Verb};
    let w = cx.w;
    let d = device_of(cx)?;
    allowed(cx, &d)?;
    if !d.kind.has_files() {
        return Err(format!("{} connects with {}: it has no files to open", d.name, d.kind.label()));
    }
    connected(cx, &d)?;
    let files: Vec<String> = cx.arg("paths").and_then(Value::as_array).map(|a| a.iter().filter_map(|f| f.as_str().map(|s| s.trim().to_string())).filter(|f| !f.is_empty()).collect()).unwrap_or_default();
    if files.is_empty() {
        return Err("missing `paths`".into());
    }
    if let Some(bad) = files.iter().find(|f| f.ends_with('/') || log_core::device::is_glob(f)) {
        return Err(format!("\"{bad}\" is a folder or a glob: give the files (devices.list_dir lists a folder)"));
    }
    let live = match cx.text("mode") {
        Some("live") => true,
        Some("static") => false,
        _ => return Err("`mode` is static or live".into()),
    };
    let me = &d.name;
    if live {
        if cx.flag("rotated") == Some(true) {
            return Err("`rotated` is for mode static: a live Log Space follows the files given".into());
        }
        let choice = cx.text("format").map(format_arg).transpose()?;
        let into = live_space_arg(cx, "into")?;
        let name = text_of(cx, "name").filter(|n| !n.is_empty());
        let start = text_of(cx, "start_from").filter(|t| !t.is_empty());
        let what = files.iter().map(|f| (log_core::device::Follow::File(f.clone()), start.clone())).collect();
        let id = super::follow_with(w, me, what, into, name.clone(), true);
        if id.is_none() {
            return Err(not_followed(w));
        }
        if let (Some(id), Some(c)) = (id, choice) {
            super::set_format(w, id, c);
        }
        crate::files::picker::actions::keep_recent(w, Recent { name: name.unwrap_or_else(|| me.clone()), paths: files.iter().map(Into::into).collect(), device: Some(me.clone()), verb: Verb::Follow, glob: None, at: crate::files::paths::now() });
        return Ok(json!({ "device": me, "mode": "live", "files": files, "space": id }));
    }
    for k in ["start_from", "name", "format", "into"] {
        if cx.arg(k).is_some() {
            return Err(format!("`{k}` is for mode live: a copy opens as a new Static Log Space named after its files"));
        }
    }
    let recent = Recent { name: me.clone(), paths: files.iter().map(Into::into).collect(), device: Some(me.clone()), verb: Verb::Copy, glob: None, at: crate::files::paths::now() };
    if cx.flag("rotated") != Some(true) {
        crate::devices::open_files(w, me, files.clone(), None);
        crate::files::picker::actions::keep_recent(w, recent);
        return Ok(cx.note(format!("Copying {} of {me} into a new Static Log Space…", crate::kit::plural(files.len(), "file"))));
    }
    // The Rotated Files: each folder is listed first, as the picker's listing gives them.
    let slot = cx.later();
    let mut dirs: Vec<String> = files.iter().map(|f| log_core::device::dir_of(f)).collect();
    dirs.sort();
    dirs.dedup();
    let (name, said) = (me.clone(), cx.actor.clone());
    rotated_of_dirs(w, d.clone(), dirs, std::rc::Rc::new(files.clone()), Vec::new(), Box::new(move |r| match r {
        Err(e) => {
            slot.try_set(Some(Err(e)));
        }
        Ok(extra) => {
            let mut all = files.clone();
            all.extend(extra.iter().cloned());
            crate::ws::acting(said.as_deref(), || {
                crate::devices::open_files(w, &name, all.clone(), None);
                w.say(format!("Copying {} of {name} into a new Static Log Space…", crate::kit::plural(all.len(), "file")));
            });
            crate::files::picker::actions::keep_recent(w, recent);
            slot.try_set(Some(Ok(json!({ "device": name, "mode": "static", "files": files, "rotated": extra }))));
        }
    }));
    Ok(Value::Null)
}

/// The Rotated Files of `files` in each of the folders `dirs` of `d`, listed
/// one after the other; `done` gets all of them, or why a folder could not be read.
fn rotated_of_dirs(w: Ws, d: Device, mut dirs: Vec<String>, files: std::rc::Rc<Vec<String>>, mut acc: Vec<String>, done: Box<dyn FnOnce(Result<Vec<String>, String>)>) {
    let Some(dir) = dirs.pop() else { return done(Ok(acc)) };
    let (d2, dir2) = (d.clone(), dir.clone());
    crate::devices::list_dir(w, &d, &dir, move |r| match r {
        Err(e) => done(Err(e)),
        Ok(entries) => {
            for p in super::picker::rotated_in(&dir2, &entries, &files) {
                if !acc.contains(&p) {
                    acc.push(p);
                }
            }
            rotated_of_dirs(w, d2, dirs, files, acc, done);
        }
    });
}

/// Follow a browser…: the console of a web app of this computer, as the
/// Open picker's entry does: the browser opens `url` (or finds it open) and
/// the tabs of the URL Pattern are followed in a Live Log Space. It uses the
/// saved Device Browser of this computer, which the user adds once (an agent
/// does not make Devices of its own here) and must let agents use. The
/// answer comes when the browser is ready.
fn follow_browser_here(cx: &Ctx) -> Result<Value, String> {
    use super::follow_browser as fb;
    let w = cx.w;
    let Some(typed) = text_of(cx, "url") else {
        fb::open_dialog(cx.window()?);
        return Ok(Value::Null);
    };
    let device = match fb::find_device(&w.dev.list().get_untracked()) {
        Some(d) => d.clone(),
        None if cx.actor.is_some() => return Err(format!("this computer has no Device Browser yet: add one (devices.add, kind browser, host 127.0.0.1, port {}) or ask the user to", fb::PORT)),
        None => fb::device_for(w)?,
    };
    allowed(cx, &device)?;
    let pattern = text_of(cx, "pattern").filter(|p| !p.is_empty()).unwrap_or_else(|| fb::default_pattern(&typed));
    let into = live_space_arg(cx, "space")?;
    let slot = cx.later();
    let (said, name) = (cx.actor.clone(), device.name.clone());
    fb::start(w, device, &typed, &pattern, into, move |r| {
        slot.try_set(Some(r.map(|text| {
            crate::ws::acting(said.as_deref(), || w.say(text.clone()));
            json!({ "device": name, "message": text })
        })));
    })?;
    Ok(Value::Null)
}

