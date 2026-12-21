//! Commands of Live: register, and what they do.

use super::*;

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
    w.palette.add(Command { log_only: true, args: RECONNECT_ARGS, ..Command::view("live.reconnect", "Live", "Reconnect", reconnect_cmd) });
}

/// What Reconnect takes.
pub(super) const RECONNECT_ARGS: &[crate::palette::args::Arg] =
    &[crate::palette::args::Arg::optional("space", crate::palette::args::ArgKind::Int, "The Live Log Space's id (left out: the one the target's tab shows).")];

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
            crate::mcp::gate(cx.w, crate::mcp::Level::Devices, Some(d.as_str()))?;
        }
    }
    retry_space(cx.w, id);
    Ok(cx.shared_note("Reconnecting".to_string()))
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
    let i = if cx.view.is_user() { w.shown_tab() } else { w.tabs.with_untracked(|v| v.iter().position(|t| !t.is_user() && t.view == cx.view)) };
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
/// its Follow ends in the same [`follow`]. Run by an agent on a Device: Allow
/// devices and that Device's box (`mcp::gate`).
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
    if cx.actor.is_some() && !local {
        crate::mcp::gate::gate(cx.w, crate::command::Level::Devices, Some(device.as_str()))?;
    }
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
    let name = w.name_of(id).unwrap_or_default();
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
    let name = w.name_of(id).unwrap_or_default();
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
    let name = w.name_of(id).unwrap_or_default();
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
    w.open_picker();
    // One Device: the picker is on it. Several (or this computer's files
    // with a Device): the picker starts empty, for any Device to be typed.
    w.pk.q.set(match devices.as_slice() {
        [one] => format!("{one}:"),
        _ => String::new(),
    });
    w.live.pk.into.set(Some(id));
}
