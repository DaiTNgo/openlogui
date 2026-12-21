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
    w.palette.add(Command { log_only: true, args: LOAD_MORE_ARGS, ..Command::view("live.load_more", "Live", "Load more", load_more_cmd) });
    w.palette.add(Command { keymap: Some(K::ToggleFollow), log_only: true, ..Command::window("live.follow", "Live", "Follow newest lines", follow_end) });
    w.palette.add(Command { log_only: true, asks: true, args: FOLLOW_OTHER_ARGS, ..Command::view("live.follow_other", "Live", "Follow other files…", follow_other_cmd) });
    w.palette.add(Command { log_only: true, on: Some(watch::shown_watched), args: WATCH_ARGS, ..Command::view("live.watch", "Live", "Watch", watch_cmd) });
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
            crate::mcp::gate::gate(cx.w, crate::mcp::Level::Devices, Some(d.as_str()))?;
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
    // `all`: up to the Full Read Limit; `lines`: that many; else the Load More Step.
    let n = if cx.flag("all") == Some(true) { Some(limits(w).full) } else { cx.arg("lines").and_then(Value::as_u64).map(|n| n as usize) };
    if n == Some(0) {
        return Err("lines must be at least 1".into());
    }
    if cx.on_screen() {
        load_more(w, n);
        return Ok(Value::Null);
    }
    let name = w.name_of(id).unwrap_or_default();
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
    w.open_picker();
    // One Device: the picker is on it. Several (or this computer's files
    // with a Device): the picker starts empty, for any Device to be typed.
    w.pk.q.set(match devices.as_slice() {
        [one] => format!("{one}:"),
        _ => String::new(),
    });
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
            crate::mcp::gate::gate(cx.w, crate::mcp::Level::Devices, Some(d.as_str()))?;
        }
    }
    Ok(())
}

/// [`gate_space`] for one Device.
fn gate_device(cx: &Ctx, device: &str) -> Result<(), String> {
    if cx.actor.is_some() && device != LOCAL_DEVICE {
        crate::mcp::gate::gate(cx.w, crate::mcp::Level::Devices, Some(device))?;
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
    let buffers = cx.arg("buffers").and_then(Value::as_array).map(|a| a.iter().filter_map(|b| b.as_str().map(|s| s.trim().to_string())).collect::<Vec<_>>());
    let app = cx.text("app").map(str::to_string);
    let advanced = match cx.text("advanced").map(str::trim).filter(|a| !a.is_empty()) {
        Some(t) => Some(serde_json::from_str::<log_core::adb::advanced::LogcatAdvanced>(t).map_err(|e| format!("advanced: {e}"))?),
        None => None,
    };
    logcat_edit::replace_with(cx.w, id, ix, buffers, app, advanced)?;
    Ok(json!({ "space": id, "file": f.name, "message": "the Logcat reads the new values from now on" }))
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
        Some(d) if d.kind == log_core::device::Kind::Adb => {}
        Some(_) => return Err(format!("{device} is not an ADB Device")),
        None => return Err(format!("no Device called {device}")),
    }
    gate_device(cx, &device)?;
    let buffers: Vec<String> = cx.arg("buffers").and_then(Value::as_array).map(|a| a.iter().filter_map(|b| b.as_str().map(|s| s.trim().to_string())).collect()).unwrap_or_default();
    let packages = log_core::device::adb::parse_packages(cx.text("app").unwrap_or_default());
    let into = if cx.flag("into") == Some(true) { Some(space_of(cx)?) } else { None };
    let spec = log_core::device::LogcatSpec { buffers, packages, advanced: Default::default() };
    android::open_last_boot(cx.w, &device, spec, into);
    Ok(json!({ "device": device, "message": "opening the last boot's log" }))
}

/// Sources: each source of the Live Log Space of the View, as the Sources panel lists it.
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
    Ok(json!({ "space": id, "sources": list, "raw_time": info.raw_time, "offsets": info.offsets.iter().map(|(d, ms)| json!({ "device": d, "ms": ms })).collect::<Vec<_>>() }))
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
