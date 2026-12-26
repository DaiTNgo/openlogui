//! The Devices' Commands (openspec agent-group-mcp, tasks 4.5 and 5.10):
//! add, edit, delete, import from `~/.ssh/config`, connect, disconnect,
//! Transfer, and Quick Connect with the address to save. Devices are the
//! app's, not a View's: they run whatever the View of their [`Ctx`].
//!
//! What an agent never does here: change a Device's "Agents may use this
//! Device" box (no argument sets it, and every save goes through
//! `log_core::device::agent_gate::device_change_allowed`), or reach a Device it may not use.
//! Connect, Disconnect and Transfer need Allow devices (`needs`) and name
//! their Device in `device` (`device_arg`), which the MCP layer gives to
//! `mcp::gate` (it calls [`agent_gate`]); run by an agent, they check it again themselves. Add and
//! Edit with `variables` (the Device Variables) need Allow devices when an
//! agent sets them: their values fill a Terminal Command's steps.
//!
//! Add Device… and Quick Connect… ask the user without `args` (the new
//! Device's form, the Open picker's field); Device Settings' Save and the
//! picker's Quick Connect end in the same functions as these
//! ([`save_device`], `devices::quick_save`).

use super::Conn;
use crate::command::args::{Arg, ArgKind};
use crate::command::ctx::Ctx;
use log_core::device::{Device, Kind, SignIn, Store};
use crate::command::Level;
use crate::command::Command;
use nsh_core::prelude::{blocking, spawn, untracked};
use crate::ws::{Page, Ws};
use serde_json::{Value, json};

const KIND: Arg = Arg::optional("kind", ArgKind::OneOf(&["ssh", "adb", "serial", "telnet", "browser"]), "Connect with (ssh by default for a new Device).");
const HOST: Arg = Arg::optional("host", ArgKind::Text, "The host name or address (SSH, Telnet, ADB over Wi-Fi).");
const USER: Arg = Arg::optional("user", ArgKind::Text, "The user to sign in as.");
const PORT: Arg = Arg::optional("port", ArgKind::Int, "The port (22 for SSH, 23 for Telnet, 5555 for ADB by default).");
const SIGN_IN: Arg = Arg::optional("sign_in", ArgKind::OneOf(&["agent", "key", "password"]), "SSH: ssh-agent, a key file (key_path), or a password the user types when it connects.");
const KEY_PATH: Arg = Arg::optional("key_path", ArgKind::Path, "SSH: the key file, with sign_in key.");
const ASKS: Arg = Arg::optional("asks", ArgKind::Bool, "SSH: the Device asks more questions when signing in (a one-time code).");
const JUMP: Arg = Arg::optional("jump", ArgKind::Text, "SSH: the Device it is reached through (a Jump Server), by name; \"\" for none.");
const TAGS: Arg = Arg::optional("tags", ArgKind::Texts, "Its tags (all of them: they replace those it has).");
const DEFAULT_LOGS: Arg = Arg::optional("default_logs", ArgKind::Text, "Paths or globs of its logs (/var/log/api/*.log), comma-separated.");
const ADB_SERIAL: Arg = Arg::optional("adb_serial", ArgKind::Text, "ADB: the device's serial.");
const SERIAL_PORT: Arg = Arg::optional("serial_port", ArgKind::Text, "Serial: the port (/dev/tty.usbserial-1).");
const BAUD: Arg = Arg::optional("baud", ArgKind::Int, "Serial: the speed (115200 by default).");
const LOG_COMMAND: Arg = Arg::optional("log_command", ArgKind::Text, "Telnet: the command whose output is the log.");
const VARIABLES: Arg = Arg::optional("variables", ArgKind::Text, "Its Device Variables, one `name = value` a line (all of them: they replace those it has; \"\" for none). A name is letters, digits, - and _, and not args, device, user or only digits. Needs Allow devices.");
const LOGCAT_BUFFERS: Arg = Arg::optional("logcat_buffers", ArgKind::Texts, "ADB: its Logcat's default buffers: main, system, crash, events, radio, kernel (all of them: they replace those it has; none: main, system, crash).");
const LOGCAT_APP: Arg = Arg::optional("logcat_app", ArgKind::Text, "ADB: its Logcat's default apps (`com.a, com.b`; \"\" for every app). Needs Allow devices.");
pub(crate) const DEVICE: Arg = Arg::required("device", ArgKind::Text, "The Device's name, as the Devices dock lists it.");

const ADD_ARGS: &[Arg] = &[Arg::required("name", ArgKind::Text, "The new Device's name."), KIND, HOST, USER, PORT, SIGN_IN, KEY_PATH, ASKS, JUMP, TAGS, DEFAULT_LOGS, ADB_SERIAL, SERIAL_PORT, BAUD, LOG_COMMAND, VARIABLES];
const EDIT_ARGS: &[Arg] = &[DEVICE, Arg::optional("new_name", ArgKind::Text, "Its new name."), KIND, HOST, USER, PORT, SIGN_IN, KEY_PATH, ASKS, JUMP, TAGS, DEFAULT_LOGS, ADB_SERIAL, SERIAL_PORT, BAUD, LOG_COMMAND, VARIABLES, LOGCAT_BUFFERS, LOGCAT_APP];
const DEVICE_ARGS: &[Arg] = &[DEVICE];
const TRANSFER_ARGS: &[Arg] = &[
    DEVICE,
    Arg::required("direction", ArgKind::OneOf(&["download", "upload"]), "download: files of the Device to this computer's Downloads folder; upload: files of this computer to the Device."),
    Arg::required("files", ArgKind::Paths, "download: paths on the Device; upload: paths on this computer."),
    Arg::optional("to", ArgKind::Text, "upload: the Device's folder they go in (left out: the folder its Files shows)."),
];
const LIST_DIR_ARGS: &[Arg] = &[DEVICE, Arg::optional("path", ArgKind::Text, "The folder on the Device (left out: its home folder, the first of its Default Logs' folder). A file's path lists the folder it is in.")];
const CONFIRM: Arg = Arg::required("confirm", ArgKind::Bool, "Must be true: it changes the Device's files for good (the user confirms it in the app). The status bar says which agent did it.");
const RENAME_ARGS: &[Arg] = &[DEVICE, Arg::required("path", ArgKind::Text, "The file or folder, its full path on the Device."), Arg::required("new_name", ArgKind::Text, "Its new name (a name, not a path)."), CONFIRM];
const MAKE_ARGS: &[Arg] = &[DEVICE, Arg::required("path", ArgKind::Text, "The full path of the new one on the Device (its folder must exist, its name must be free)."), CONFIRM];
const DELETE_FILES_ARGS: &[Arg] = &[DEVICE, Arg::required("paths", ArgKind::Paths, "Files and folders of the Device, full paths (a folder goes with all it holds)."), CONFIRM];
const DOWNLOAD_ARGS: &[Arg] = &[DEVICE, Arg::required("paths", ArgKind::Paths, "Files and folders of the Device, full paths; a folder ends in `/` (devices.list_dir tells which are folders)."), Arg::required("to", ArgKind::Text, "The folder of this computer they go in (made when missing). A file already there is refused.")];
const UPLOAD_FOLDER_ARGS: &[Arg] = &[DEVICE, Arg::required("from", ArgKind::Text, "The folder of this computer."), Arg::optional("to", ArgKind::Text, "The Device's folder it goes in (left out: the folder its Files shows).")];
const PATH_ARGS: &[Arg] = &[DEVICE, Arg::optional("path", ArgKind::Text, "A folder of the Device (left out: the folder its Files shows).")];
const DUPLICATE_ARGS: &[Arg] = &[DEVICE, Arg::required("name", ArgKind::Text, "The copy's name.")];
const WIFI_ARGS: &[Arg] = &[DEVICE];
const INSTALL_ARGS: &[Arg] = &[DEVICE, Arg::required("apks", ArgKind::Paths, "`.apk` files of this computer, each installed as its own Transfer.")];
const PAIR_ARGS: &[Arg] = &[
    DEVICE,
    Arg::required("pairing_code", ArgKind::Text, "Wireless debugging's six-digit \"Pair device with pairing code\"."),
    Arg::optional("host", ArgKind::Text, "The address the pairing dialog shows (left out: the Device's host)."),
    Arg::required("port", ArgKind::Int, "The port the pairing dialog shows (not the connect port)."),
];
const RESTART_ARGS: &[Arg] = &[DEVICE, Arg::optional("verbose", ArgKind::Bool, "Restart with the server's verbose log on."), Arg::required("confirm", ArgKind::Bool, "Must be true: every tool using the adb server loses its connection for a moment (the user confirms it in the app). The status bar says which agent did it.")];
const QUICK_ARGS: &[Arg] = &[Arg::required("address", ArgKind::Text, "user@host[:port][:/path], or a Device's name: saved as a Device (not connected).")];

/// The Devices' Commands (Quick Connect is the Workspace's). `between`: the Commands of `live` that
/// are listed after Open a browser, and `after`: those listed last (`live::cmds::device_commands`),
/// passed in by `shell::registry`.
pub fn commands(between: Vec<Command>, after: Vec<Command>) -> Vec<Command> {
    let d = |id: &'static str, title: &'static str, run: fn(&Ctx) -> Result<Value, String>| Command::view(id, "Devices", title, run);
    // On a Device an agent must be allowed to use: Allow devices, and the Device named in `device`.
    let on_device = |id: &'static str, title: &'static str, args: &'static [Arg], run: fn(&Ctx) -> Result<Value, String>| Command { args, palette: false, needs: Level::Devices, device_arg: Some("device"), ..d(id, title, run) };
    let mut list = vec![
        Command { asks: true, args: QUICK_ARGS, keymap: Some(log_core::keymap::Command::QuickConnect), ..Command::view("workspace.quick_connect", "Workspace", "Quick Connect…", quick_connect) },
        Command { asks: true, args: ADD_ARGS, ..d("devices.add", "Add Device…", add) },
        Command { args: EDIT_ARGS, palette: false, ..d("devices.edit", "Edit Device", edit) },
        Command { args: DEVICE_ARGS, palette: false, ..d("devices.delete", "Delete Device", delete) },
        // Imports every host at once: nothing to ask.
        d("devices.import_ssh", "Import from ~/.ssh/config", import_ssh),
        on_device("devices.connect", "Connect", DEVICE_ARGS, connect),
        on_device("devices.disconnect", "Disconnect", DEVICE_ARGS, disconnect),
        on_device("devices.transfer", "Transfer", TRANSFER_ARGS, transfer),
        // A Device Browser: start its browser, and read the console of its tabs. Neither runs script in a page.
        on_device("devices.open_browser", "Open a browser", DEVICE_ARGS, open_browser),
    ];
    // Follow browser tabs, Take bug report and Follow Android logcat follow Live Log Spaces: `live` makes them (`between`).
    list.extend(between);
    list.extend([
        // The read side of the picker's Device part, and what its Follow and Copy do.
        on_device("devices.list_dir", "List a folder", LIST_DIR_ARGS, list_dir_cmd),
        // Device Files changes: an agent says `confirm: true` where the user confirms in the app.
        on_device("devices.delete_files", "Delete files of a Device", DELETE_FILES_ARGS, super::agent_files::delete_files),
        on_device("devices.rename", "Rename a file of a Device", RENAME_ARGS, super::agent_files::rename),
        on_device("devices.mkdir", "New folder on a Device", MAKE_ARGS, super::agent_files::mkdir),
        on_device("devices.new_file", "New file on a Device", MAKE_ARGS, super::agent_files::new_file),
        on_device("devices.download", "Download to…", DOWNLOAD_ARGS, super::agent_files::download),
        on_device("devices.upload_folder", "Upload a folder", UPLOAD_FOLDER_ARGS, super::agent_files::upload_folder),
        on_device("devices.refresh", "Refresh Files", PATH_ARGS, super::agent_files::refresh_files),
        on_device("devices.follow_logs", "Follow logs in a folder", PATH_ARGS, super::agent_files::follow_logs),
        on_device("devices.test", "Test a Device", DEVICE_ARGS, test_device),
        on_device("devices.duplicate", "Duplicate a Device", DUPLICATE_ARGS, duplicate),
        on_device("adb.wifi", "Switch to Wi-Fi", WIFI_ARGS, super::agent_adb::wifi),
        on_device("adb.install", "Install APK", INSTALL_ARGS, super::agent_adb::install),
        on_device("adb.pair", "Pair with code", PAIR_ARGS, super::agent_adb::pair),
        on_device("adb.restart_server", "Restart adb server", RESTART_ARGS, super::agent_adb::restart_server),
        on_device("devices.cancel_bug_report", "Cancel bug report", DEVICE_ARGS, super::agent_adb::cancel_bug_report),
    ]);
    // Open files of a Device and Follow a browser… follow Live Log Spaces too (`after`).
    list.extend(after);
    list
}

/// The saved Device `device` names.
pub(crate) fn device_of(cx: &Ctx) -> Result<Device, String> {
    let name = cx.text("device").map(str::trim).ok_or("missing `device`")?;
    cx.w.dev.get(name).ok_or_else(|| format!("there is no Device \"{name}\""))
}

/// The gate at `Level::Devices` on the window now: Allow control, Allow devices, the Device's
/// "Agents may use this Device" box, and, for one that is not connected, that its Route runs no
/// command on this computer (`mcp::gate::gate` calls it).
pub(crate) fn agent_gate(w: Ws, device: Option<&str>) -> Result<(), String> {
    let p = w.set.prefs().get_untracked();
    w.dev.list.with_untracked(|l| log_core::device::agent_gate::check_devices(&p, device, l))?;
    if let Some(name) = device {
        let connected = w.dev.rt_of(name).conn == Conn::On;
        w.dev.list.with_untracked(|l| log_core::device::agent_gate::command_refusal(l, name, connected))?;
    }
    Ok(())
}

/// Run by an agent: the same check as the MCP layer's (Allow devices, the
/// Device's box), so no way round it reaches the Device.
pub(crate) fn allowed(cx: &Ctx, d: &Device) -> Result<(), String> {
    if cx.actor.is_some() {
        agent_gate(cx.w, Some(d.name.as_str()))?;
    }
    Ok(())
}

pub(crate) fn text_of(cx: &Ctx, name: &str) -> Option<String> {
    cx.text(name).map(|t| t.trim().to_string())
}

/// The Device fields `args` give, set on `d`.
fn apply_fields(cx: &Ctx, d: &mut Device) -> Result<(), String> {
    if let Some(k) = cx.text("kind") {
        let kind = Kind::ALL.into_iter().find(|x| x.word() == k).ok_or_else(|| format!("there is no Connection Type {k}"))?;
        if kind != d.kind {
            // Its usual port, unless one is given.
            d.port = Device::new(&d.name, kind).port;
            d.kind = kind;
        }
    }
    if let Some(t) = text_of(cx, "host") {
        d.host = t;
    }
    if let Some(t) = text_of(cx, "user") {
        d.user = t;
    }
    if let Some(p) = cx.arg("port").and_then(Value::as_i64) {
        d.port = u16::try_from(p).ok().filter(|&p| p > 0).ok_or("`port` is from 1 to 65535")?;
    }
    if let Some(s) = cx.text("sign_in") {
        d.sign_in = match s {
            "key" => SignIn::Key,
            "password" => SignIn::Password,
            _ => SignIn::Agent,
        };
    }
    if let Some(t) = text_of(cx, "key_path") {
        d.key_path = crate::files::paths::expand(&t).display().to_string();
    }
    if let Some(b) = cx.flag("asks") {
        d.asks = b;
    }
    if let Some(j) = text_of(cx, "jump") {
        d.jump = match j.as_str() {
            "" => None,
            j if j == d.name => return Err("a Device cannot be its own Jump Server".into()),
            j => Some(cx.w.dev.get(j).filter(|x| x.kind.can_be_jump_server()).map(|x| x.name).ok_or_else(|| format!("there is no SSH Device \"{j}\" to go through"))?),
        };
    }
    if let Some(tags) = cx.arg("tags").and_then(Value::as_array) {
        d.tags = tags.iter().filter_map(|t| t.as_str()).map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
    }
    if let Some(t) = text_of(cx, "default_logs") {
        d.default_logs = t;
    }
    if let Some(t) = text_of(cx, "adb_serial") {
        d.adb_serial = t;
    }
    if let Some(t) = text_of(cx, "serial_port") {
        d.serial_port = t;
    }
    if let Some(b) = cx.arg("baud").and_then(Value::as_u64) {
        d.baud = u32::try_from(b).map_err(|_| "`baud` is too large")?;
    }
    if let Some(t) = text_of(cx, "log_command") {
        d.log_command = t;
    }
    if cx.arg("logcat_buffers").is_some() || cx.arg("logcat_app").is_some() {
        if !d.kind.is_android() {
            return Err("`logcat_buffers` and `logcat_app` are for ADB Devices".into());
        }
    }
    if let Some(b) = cx.arg("logcat_buffers").and_then(Value::as_array) {
        let asked: Vec<String> = b.iter().filter_map(|t| t.as_str()).map(|t| t.trim().to_lowercase()).filter(|t| !t.is_empty()).collect();
        if let Some(bad) = asked.iter().find(|t| !super::adb_app::BUFFERS.contains(&t.as_str())) {
            return Err(format!("there is no logcat buffer \"{bad}\" (main, system, crash, events, radio, kernel)"));
        }
        // In the buffers' own order, and the defaults saved as none, as Device Settings saves them.
        let ordered: Vec<String> = super::adb_app::BUFFERS.iter().filter(|x| asked.iter().any(|y| y == *x)).map(|s| s.to_string()).collect();
        let defaults: Vec<String> = log_core::device::adb::DEFAULT_BUFFERS.iter().map(|s| s.to_string()).collect();
        d.logcat_buffers = if ordered == defaults { Vec::new() } else { ordered };
    }
    if let Some(t) = cx.text("logcat_app") {
        if cx.actor.is_some() {
            agent_gate(cx.w, None)?;
        }
        d.set_app(t);
    }
    if let Some(t) = cx.text("variables") {
        // A value fills a Terminal Command's step on the Device: Allow devices, as for running one.
        if cx.actor.is_some() {
            agent_gate(cx.w, None)?;
        }
        d.variables = vars_arg(t)?;
    }
    Ok(())
}

/// The Device Variables `variables` gives, one `name = value` a line (`parse_vars`); `Err` names each line it would not keep, and
/// why (a bad name, a reserved one, a name written twice).
fn vars_arg(text: &str) -> Result<Vec<(String, String)>, String> {
    let (vars, bad) = log_core::device::parse_vars(text);
    if bad.is_empty() {
        return Ok(vars);
    }
    let why: Vec<String> = bad.iter().map(|b| format!("line {} `{}` ({})", b.line, b.text, b.why)).collect();
    Err(format!("`variables` not kept: {}", why.join("; ")))
}

/// Writes `d`, saved as `old_name` (a new one: its own name): Device
/// Settings' Save and the Commands' Add and Edit. Renamed, it disconnects
/// first, and its tab (if open) follows the new name. An agent cannot
/// change "Agents may use this Device" (`agent`: who asks).
pub(crate) fn save_device(w: Ws, old_name: &str, d: &Device, agent: bool) -> Result<(), String> {
    save_device_from(w, old_name, d, agent, None)
}

/// [`save_device`] for a Device made by Duplicate: `from` is the Device it copies (see `Store::put_from`).
pub(crate) fn save_device_from(w: Ws, old_name: &str, d: &Device, agent: bool, from: Option<&str>) -> Result<(), String> {
    let old = w.dev.get(old_name);
    if agent {
        log_core::device::agent_gate::device_change_allowed(old.as_ref(), d)?;
    }
    let renamed = old.is_some() && d.name != old_name;
    if renamed {
        super::disconnect(w, old_name);
    }
    let mut store = Store::load();
    store.put_from(old_name, d, from)?;
    w.dev.reload();
    if renamed {
        // The tab and what it was doing follow.
        let rt = w.dev.rt_of(old_name);
        w.dev.rt.update(|m| {
            m.remove(old_name);
            m.insert(d.name.clone(), rt);
        });
        let page = Page::Device(old_name.to_string());
        if w.pages.with_untracked(|v| v.contains(&page)) {
            super::conn::tab_closed(w, old_name);
            // In its place, or in its window.
            let new = Page::Device(d.name.clone());
            crate::ws::rename_page(w, &page, new.clone());
            crate::ws::show_page(w, new);
        }
    }
    Ok(())
}

/// A Default Log (the Open picker) or a Device Variable (the Commands dock) of `name`: saved at once, and put on
/// its Settings' unsaved draft too, so that draft's Save does not undo it.
pub(crate) fn keep_on_device(w: Ws, name: &str, change: impl Fn(&mut Device)) {
    let Some(mut d) = untracked(|| w.dev.get(name)) else { return };
    change(&mut d);
    if let Err(e) = save_device(w, name, &d, false) {
        return w.say(e);
    }
    if w.dev.drafts.with_untracked(|m| m.contains_key(name)) {
        w.dev.drafts.update(|m| {
            if let Some(d) = m.get_mut(name) {
                change(d);
            }
        });
    }
}

/// Quick Connect…: `address` (`user@host[:port][:/path]`) is saved as a
/// Device, as the Open picker's Quick Connect saves it; it does not
/// connect (`devices.connect` does, once the user lets agents use it).
/// Without, the Open picker with its Quick Connect field.
fn quick_connect(cx: &Ctx) -> Result<Value, String> {
    let Some(typed) = text_of(cx, "address") else {
        crate::files::cmds::quick_connect(cx.window()?);
        return Ok(Value::Null);
    };
    let (name, path) = super::quick_save(cx.w, &typed, SignIn::Agent, None)?;
    Ok(json!({ "device": name, "path": path }))
}

/// `Err` unless `d` is connected (a Device the app cannot connect has no
/// connection to wait for).
pub(crate) fn connected(cx: &Ctx, d: &Device) -> Result<(), String> {
    if cx.w.dev.rt_of(&d.name).conn != Conn::On {
        return Err(format!("{} is not connected: run devices.connect first", d.name));
    }
    Ok(())
}

/// List a folder: the entries of a folder of the Device, as the picker lists
/// it (folders first): name, kind, size and time. The answer comes when the
/// Device has answered.
fn list_dir_cmd(cx: &Ctx) -> Result<Value, String> {
    let d = device_of(cx)?;
    allowed(cx, &d)?;
    if !d.kind.has_files() {
        return Err(format!("{} connects with {}: it has no files to list", d.name, d.kind.label()));
    }
    connected(cx, &d)?;
    let dir = log_core::device::dir_of(&text_of(cx, "path").filter(|p| !p.is_empty()).unwrap_or_else(|| d.home()));
    let slot = cx.later();
    let name = d.name.clone();
    let shown = dir.clone();
    super::list_dir(cx.w, &d, &dir, move |r| {
        slot.try_set(Some(r.map(|v| json!({ "device": name, "path": shown, "entries": super::entries_json(&v) }))));
    });
    Ok(Value::Null)
}

/// Test: reaches the Device as Device Settings' Test does and says what it found. A host key never
/// seen, a password or a one-time code are the user's to answer: an agent's Test refuses them, and
/// the answer says so. Saves nothing.
fn test_device(cx: &Ctx) -> Result<Value, String> {
    use log_core::device::ConnEvent;
    let d = device_of(cx)?;
    allowed(cx, &d)?;
    Store::validate_reach(&d).map_err(|e| e.message)?;
    cx.shared_note(format!("Testing {}", d.name));
    let slot = cx.later();
    let (w, name) = (cx.w, d.name.clone());
    if d.kind.has_tabs() {
        let ep = super::browser::endpoint_of(&d);
        w.root.run(|| {
            spawn(async move {
                let r = super::browser::test_off_ui(ep).await;
                slot.try_set(Some(r.map(|said| json!({ "device": name, "ok": true, "said": said }))));
            })
        });
        return Ok(Value::Null);
    }
    if !matches!(d.kind, Kind::Ssh | Kind::Adb) {
        return Err(format!("{} connects with {}: it has no Test", d.name, d.kind.label()));
    }
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<ConnEvent>();
    let asked = std::rc::Rc::new(std::cell::Cell::new(false));
    let seen = asked.clone();
    w.root.run(|| {
        spawn(async move {
            while let Some(ev) = rx.recv().await {
                match ev {
                    ConnEvent::Ask { reply, .. } => {
                        seen.set(true);
                        let _ = reply.send(None);
                    }
                    // An agent never trusts a key, and never replaces one.
                    ConnEvent::HostKey { reply, .. } | ConnEvent::HostKeyChanged { reply, .. } => {
                        seen.set(true);
                        let _ = reply.send(false);
                    }
                    _ => {}
                }
            }
        })
    });
    let dd = d.clone();
    w.root.run(|| {
        spawn(async move {
            let r = blocking(move || log_core::device::remote().need_connection(&dd)?.probe(&dd, tx)).await.unwrap_or_else(|e| Err(e.to_string()));
            slot.try_set(Some(match r {
                Ok(said) => Ok(json!({ "device": name, "ok": true, "said": said })),
                Err(e) if asked.get() => Err(format!("{e} (it asked a question only the user answers, in the app: a host key, a password or a code)")),
                Err(e) => Err(e),
            }));
        })
    });
    Ok(Value::Null)
}

/// Duplicate: a copy of the Device under `name`, saved (not connected): not marked for agents, with
/// no Server of its own yet. An agent's copy has no Port Forwards (the user's) and no Route of a
/// command (also the user's: the copy is refused then).
fn duplicate(cx: &Ctx) -> Result<Value, String> {
    let from = device_of(cx)?;
    allowed(cx, &from)?;
    let name = text_of(cx, "name").filter(|n| !n.is_empty()).ok_or("missing `name`")?;
    if cx.w.dev.get(&name).is_some() || Store::load().devices().iter().any(|d| d.name == name) {
        return Err(format!("a Device is already called {name}"));
    }
    let mut copy = Store::load().copy_of(&from.name)?;
    copy.name = name.clone();
    let dropped = copy.forwards.len();
    if cx.actor.is_some() {
        copy.forwards.clear();
    }
    save_device_from(cx.w, &name, &copy, cx.actor.is_some(), Some(&from.name))?;
    cx.note(format!("Duplicated {} as {name}", from.name));
    Ok(json!({ "device": name, "copy_of": from.name, "agents": false, "port_forwards_not_copied": if cx.actor.is_some() { dropped } else { 0 } }))
}

/// Why a Device cannot be made `kind` (devices-review 04).
fn not_built(kind: Kind) -> String {
    format!("{} Devices are not built yet", kind.label())
}

/// Add Device…: a Device called `name` with the fields given, saved (not
/// connected). Without (a Shortcut, the Command Palette), a new Device's
/// form opens; its Save ends in [`save_device`] as this does.
fn add(cx: &Ctx) -> Result<Value, String> {
    let Some(name) = text_of(cx, "name") else {
        super::add_device(cx.window()?);
        return Ok(Value::Null);
    };
    if name.is_empty() {
        return Err("`name` is empty".into());
    }
    if cx.w.dev.get(&name).is_some() || Store::load().devices().iter().any(|d| d.name == name) {
        return Err(format!("a Device is already called {name}"));
    }
    let kind = cx.text("kind").and_then(|k| Kind::ALL.into_iter().find(|x| x.word() == k)).unwrap_or(Kind::Ssh);
    let mut d = Device::new(&name, kind);
    apply_fields(cx, &mut d)?;
    if !d.kind.built() {
        return Err(not_built(d.kind));
    }
    save_device(cx.w, &name, &d, cx.actor.is_some())?;
    Ok(cx.note(format!("Added the Device {name}")))
}

/// Edit Device: the fields given change, the others stay (`new_name`
/// renames it), as Device Settings' Save writes them.
fn edit(cx: &Ctx) -> Result<Value, String> {
    let old = device_of(cx)?;
    let mut d = old.clone();
    apply_fields(cx, &mut d)?;
    // Its own type stays, built or not; another is only one that is built.
    if d.kind != old.kind && !d.kind.built() {
        return Err(not_built(d.kind));
    }
    if let Some(n) = text_of(cx, "new_name") {
        if n.is_empty() {
            return Err("`new_name` is empty".into());
        }
        d.name = n;
    }
    if d == old {
        return Ok(json!({ "device": d.name, "changed": false }));
    }
    save_device(cx.w, &old.name, &d, cx.actor.is_some())?;
    Ok(cx.note(format!("Saved {}", d.name)))
}

/// Delete Device: it disconnects, its tab closes, it is deleted (a Live Log
/// Space reading it keeps its lines). Cannot be undone.
fn delete(cx: &Ctx) -> Result<Value, String> {
    let d = device_of(cx)?;
    if d.jump_for > 0 {
        return Err(format!("{} is the Jump Server of {}: change those first", d.name, crate::kit::plural(d.jump_for, "Device")));
    }
    super::remove(cx.w, &d.name);
    if cx.w.dev.get(&d.name).is_some() {
        return Err(format!("could not delete {}", d.name));
    }
    Ok(json!({ "deleted": d.name }))
}

/// Import from ~/.ssh/config: every host there with no Device yet becomes
/// one ("Agents may use this Device" off on each).
pub(crate) fn import_ssh(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let made = Store::load().import_ssh_config().map_err(|e| format!("Could not import: {e}"))?;
    if made.is_empty() {
        return Ok(cx.note("Every host of ~/.ssh/config is a Device already".to_string()));
    }
    w.dev.reload();
    let out = cx.note(format!("Imported {} from ~/.ssh/config: {}", made.len(), made.join(", ")));
    Ok(json!({ "imported": made, "message": out["message"] }))
}

/// Connect: the Device connects in the background, without opening its
/// tab or a Shell (as a Terminal Command connects it); the Devices dock
/// shows when it is connected. A question it asks when signing in waits
/// in its tab for the user.
fn connect(cx: &Ctx) -> Result<Value, String> {
    let d = device_of(cx)?;
    allowed(cx, &d)?;
    if !d.supported() {
        return Err(format!("{} connects with {}: only SSH and Browser Devices connect for now", d.name, d.kind.label()));
    }
    let conn = cx.w.dev.rt_of(&d.name).conn;
    if conn == Conn::On {
        return Ok(json!({ "device": d.name, "connected": true }));
    }
    if conn != Conn::Connecting {
        super::connect_quiet(cx.w, &d.name);
    }
    Ok(json!({ "device": d.name, "connected": false, "connecting": true }))
}

/// Disconnect: the Device's connection ends (a Live Log Space reading it
/// keeps its own until it closes), its tab shows it off. A command running in
/// its Shell is the user's: they are asked first.
fn disconnect(cx: &Ctx) -> Result<Value, String> {
    let d = device_of(cx)?;
    allowed(cx, &d)?;
    super::end_shell(cx.w, &d.name, super::End::Disconnect, super::EndFrom::Command);
    if cx.w.dev.rt_of(&d.name).conn == super::Conn::Off {
        return Ok(json!({ "device": d.name, "connected": false }));
    }
    Ok(json!({ "device": d.name, "connected": true, "disconnecting": true, "next": "it disconnects within a second, unless a command runs in its Shell: then the user is asked first (get_state tells)" }))
}

/// Open a browser: starts the Chrome or Edge the Device's Settings name (the
/// one found on this computer when it names none) with the Device's port and
/// the app's own profile for it, apart from the app, as the button in Device
/// Settings does. It runs in the background (the browser may take seconds to
/// answer): run `devices.connect` when it is up. Needs Allow devices and the
/// Device's box like every Command on a Device; the program it starts is the
/// user's own setting (no argument names one).
fn open_browser(cx: &Ctx) -> Result<Value, String> {
    let d = device_of(cx)?;
    allowed(cx, &d)?;
    if !d.kind.has_tabs() {
        return Err(format!("{} connects with {}: only a Device Browser opens a browser", d.name, d.kind.label()));
    }
    super::browser::open_a_browser(cx.w, &d.name, d.browser_path.clone(), d.port, nsh_core::prelude::signal(super::browser::Note::None));
    Ok(json!({ "device": d.name, "opening": true, "port": d.port, "next": "run devices.connect once the browser is up (it answers on 127.0.0.1:<port>)" }))
}

/// Transfer: files downloaded from the Device to this computer's
/// Downloads folder (never over a file there), or uploaded to its folder
/// `to`. Each runs in the background; the Device's Transfers lists it.
fn transfer(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let d = device_of(cx)?;
    allowed(cx, &d)?;
    if w.dev.rt_of(&d.name).conn != Conn::On {
        return Err(format!("{} is not connected: run devices.connect first", d.name));
    }
    let files: Vec<String> = cx.arg("files").and_then(Value::as_array).map(|a| a.iter().filter_map(|f| f.as_str().map(|s| s.trim().to_string())).collect()).unwrap_or_default();
    if files.is_empty() {
        return Err("missing `files`".into());
    }
    if cx.text("direction") == Some("upload") {
        let paths: Vec<std::path::PathBuf> = files.iter().map(|f| crate::files::paths::expand(f)).collect();
        let missing: Vec<&String> = files.iter().zip(&paths).filter(|(_, p)| !p.is_file()).map(|(f, _)| f).collect();
        if !missing.is_empty() {
            return Err(format!("no file at {}", missing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")));
        }
        let mut dir = text_of(cx, "to").filter(|t| !t.is_empty()).unwrap_or_else(|| w.dev.rt_of(&d.name).dir);
        if dir.is_empty() {
            dir = d.home();
        }
        if !dir.ends_with('/') {
            dir.push('/');
        }
        super::upload_to(w, &d.name, paths, dir.clone());
        return Ok(json!({ "device": d.name, "uploading": files, "to": dir }));
    }
    if cx.arg("to").is_some() {
        return Err("`to` is for upload: a download goes to the Downloads folder".into());
    }
    super::download(w, &d.name, files.clone());
    Ok(json!({ "device": d.name, "downloading": files, "to": crate::files::paths::tilde(&crate::files::paths::downloads_dir()) }))
}

#[cfg(test)]
mod tests {
    use super::vars_arg;

    #[test]
    fn variables_are_read_as_the_settings_field_reads_them() {
        let v = vars_arg("log_dir = /srv/api/logs\n\n# a note\nservice=api\nq = a=b").unwrap();
        assert_eq!(v, [("log_dir".to_string(), "/srv/api/logs".to_string()), ("service".to_string(), "api".to_string()), ("q".to_string(), "a=b".to_string())]);
        // Empty: none (they replace those it has).
        assert!(vars_arg("").unwrap().is_empty());
        // A line it would not keep: refused, with its line and why.
        let err = vars_arg("log_dir = /x\nlog dir = /y").unwrap_err();
        assert!(err.contains("line 2 `log dir = /y`") && err.contains("letters, digits"), "{err}");
        let err = vars_arg("no value").unwrap_err();
        assert!(err.contains("name = value"), "{err}");
        let err = vars_arg("a = 1\na = 2").unwrap_err();
        assert!(err.contains("written again"), "{err}");
        // Reserved names, as the field refuses them.
        for name in ["args", "device", "user", "1", "22"] {
            let err = vars_arg(&format!("{name} = x")).unwrap_err();
            assert!(err.contains(&format!("`{name} = x`")), "{name}: {err}");
        }
    }
}
