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
    w.palette.add(Command { log_only: true, ..Command::view("live.clear", "Live", "Clear", clear_cmd) });
    w.palette.add(Command { log_only: true, ..Command::view("live.load_more", "Live", "Load more", load_more_cmd) });
    w.palette.add(Command { keymap: Some(K::ToggleFollow), log_only: true, ..Command::window("live.follow", "Live", "Follow newest lines", follow_end) });
    w.palette.add(Command { log_only: true, asks: true, args: FOLLOW_OTHER_ARGS, ..Command::view("live.follow_other", "Live", "Follow other files…", follow_other_cmd) });
    w.palette.add(Command { log_only: true, on: Some(watch::shown_watched), args: WATCH_ARGS, ..Command::view("live.watch", "Live", "Watch", watch_cmd) });
}


/// The Devices' Commands that act on following, which `devices::cmds::commands` lists after Open a
/// browser (`shell::registry` passes them in): Follow browser tabs, and Take bug report (the Device
/// of the Live Log Space shown).
pub fn device_commands() -> Vec<crate::command::Command> {
    use crate::command::{Command, Level};
    vec![
        Command { args: FOLLOW_BROWSER_ARGS, palette: false, needs: Level::Devices, device_arg: Some("device"), ..Command::view("devices.follow_browser", "Devices", "Follow browser tabs", follow_browser) },
        // The Device of the tab shown, or of the Live Log Space shown (ADB). Not an agent tool in this change.
        Command::view("devices.take_bug_report", "Devices", "Take bug report", take_bug_report),
    ]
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
    use log_core::device::Kind;
    use log_core::device::browser_url::host_path;
    let w = cx.w;
    let d = device_of(cx)?;
    allowed(cx, &d)?;
    if d.kind != Kind::Browser {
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
    let name = name.filter(|n| crate::devices::bugreport::offered(w, n)).ok_or("Take bug report needs a connected Android Device: open its tab, or a Log Space that follows it")?;
    crate::devices::bugreport::take(w, &name);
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
    let mut out = cx.shared_note(if paused { format!("Resumed {name}") } else { format!("Paused {name} — new lines wait, nothing is lost") });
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
/// background, the View's Live Log Space, the Load More Step.
pub(super) fn load_more_cmd(cx: &Ctx) -> Result<Value, String> {
    let id = space_of(cx)?;
    let w = cx.w;
    if cx.on_screen() {
        load_more(w, None);
        return Ok(Value::Null);
    }
    let name = crate::spaces::show::name_of(w, id).unwrap_or_default();
    let mut r = (0, 0);
    control(w, id, false, |ls| r = ls.load_more(None));
    Ok(cx.shared_note(match r {
        (0, 0) => format!("{name}: nothing older to read"),
        (0, _) => format!("{name} holds the Full Read Limit — Open in full reads the whole file"),
        _ => format!("Loading {} older lines of {name}", held::grouped(limits(w).step)),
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
