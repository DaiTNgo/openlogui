//! The Devices' Commands (openspec agent-group-mcp, tasks 4.5 and 5.10):
//! add, edit, delete, import from `~/.ssh/config`, connect, disconnect,
//! Transfer, and Quick Connect with the address to save. Devices are the
//! app's, not a View's: they run whatever the View of their [`Ctx`].
//!
//! What an agent never does here: change a Device's "Agents may use this
//! Device" box (no argument sets it, and every save goes through
//! `mcp::gate::device_change_allowed`), or reach a Device it may not use.
//! Connect, Disconnect and Transfer need Allow devices (`needs`) and name
//! their Device in `device` (`device_arg`), which the MCP layer gives to
//! `mcp::gate`; run by an agent, they check it again themselves. Add and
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
use log_core::device::{self, Device, Kind, SignIn, Store};
use crate::command::Level;
use crate::command::Command;
use nsh_core::prelude::{blocking, spawn};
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
const VARIABLES: Arg = Arg::optional("variables", ArgKind::Text, "Its Device Variables, one `name = value` a line, as its Settings' Variables field holds them (all of them: they replace those it has; \"\" for none). A name is letters, digits, - and _, and not args, device, user or only digits. Needs Allow devices.");
const DEVICE: Arg = Arg::required("device", ArgKind::Text, "The Device's name, as the Devices dock lists it.");

const ADD_ARGS: &[Arg] = &[Arg::required("name", ArgKind::Text, "The new Device's name."), KIND, HOST, USER, PORT, SIGN_IN, KEY_PATH, ASKS, JUMP, TAGS, DEFAULT_LOGS, ADB_SERIAL, SERIAL_PORT, BAUD, LOG_COMMAND, VARIABLES];
const EDIT_ARGS: &[Arg] = &[DEVICE, Arg::optional("new_name", ArgKind::Text, "Its new name."), KIND, HOST, USER, PORT, SIGN_IN, KEY_PATH, ASKS, JUMP, TAGS, DEFAULT_LOGS, ADB_SERIAL, SERIAL_PORT, BAUD, LOG_COMMAND, VARIABLES];
const LOGCAT_BUFFERS: Arg = Arg::optional("logcat_buffers", ArgKind::Texts, "ADB: the Logcat's default buffers (main, system, crash, events, radio, kernel; all of them: they replace those it has; none: main, system, crash).");
const LOGCAT_APP: Arg = Arg::optional("logcat_app", ArgKind::Text, "ADB: the default app (package) whose lines its Logcat reads, several separated by commas; \"\" for every app. Needs Allow devices: it is the Device Variable `package`.");
const DEVICE_ARGS: &[Arg] = &[DEVICE];
const TRANSFER_ARGS: &[Arg] = &[
    DEVICE,
    Arg::required("direction", ArgKind::OneOf(&["download", "upload"]), "download: files of the Device to this computer's Downloads folder; upload: files of this computer to the Device."),
    Arg::required("files", ArgKind::Paths, "download: paths on the Device; upload: paths on this computer."),
    Arg::optional("to", ArgKind::Text, "upload: the Device's folder they go in (left out: the folder its Files shows)."),
];
const FOLLOW_BROWSER_ARGS: &[Arg] = &[
    DEVICE,
    Arg::optional("urls", ArgKind::Texts, "Open tabs to read, by URL as get_state lists them under the Device's `tabs` (the scheme, query and #fragment are not compared). A service worker is read by its URL too."),
    Arg::optional("pattern", ArgKind::Text, "A URL Pattern on host/path, such as localhost:3000/*: every tab that matches, those opened later too."),
    Arg::optional("space", ArgKind::Int, "The id of one of the Device's Live Log Spaces to read into (left out: a new one named after the Device)."),
];
const LIST_DIR_ARGS: &[Arg] = &[DEVICE, Arg::optional("path", ArgKind::Text, "The folder on the Device (left out: its home folder, the first of its Default Logs' folder). A file's path lists the folder it is in.")];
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
const CONFIRM: Arg = Arg::required("confirm", ArgKind::Bool, "Must be true: it changes the Device's files for good (the user confirms it in the app). The status bar says which agent did it.");
const RENAME_ARGS: &[Arg] = &[DEVICE, Arg::required("path", ArgKind::Text, "The file or folder, its full path on the Device."), Arg::required("new_name", ArgKind::Text, "Its new name (a name, not a path)."), CONFIRM];
const MAKE_ARGS: &[Arg] = &[DEVICE, Arg::required("path", ArgKind::Text, "The full path of the new one on the Device (its folder must exist, its name must be free)."), CONFIRM];
const DELETE_FILES_ARGS: &[Arg] = &[DEVICE, Arg::required("paths", ArgKind::Paths, "Files and folders of the Device, full paths (a folder goes with all it holds)."), CONFIRM];
const BUG_REPORT_ARGS: &[Arg] = &[Arg::optional("device", ArgKind::Text, "The ADB Device (left out: the Device of the tab shown, else of the Live Log Space shown).")];
const DOWNLOAD_ARGS: &[Arg] = &[DEVICE, Arg::required("paths", ArgKind::Paths, "Files and folders of the Device, full paths; a folder ends in `/` (devices.list_dir tells which are folders)."), Arg::required("to", ArgKind::Text, "The folder of this computer they go in (made when missing). A file already there is refused.")];
const UPLOAD_FOLDER_ARGS: &[Arg] = &[DEVICE, Arg::required("from", ArgKind::Text, "The folder of this computer."), Arg::optional("to", ArgKind::Text, "The Device's folder it goes in (left out: the folder its Files shows).")];
const PATH_ARGS: &[Arg] = &[DEVICE, Arg::optional("path", ArgKind::Text, "A folder of the Device (left out: the folder its Files shows).")];
const DUPLICATE_ARGS: &[Arg] = &[DEVICE, Arg::required("name", ArgKind::Text, "The copy's name.")];
const WIFI_ARGS: &[Arg] = &[DEVICE];
const INSTALL_ARGS: &[Arg] = &[DEVICE, Arg::required("apks", ArgKind::Paths, "`.apk` files of this computer, each installed as its own Transfer.")];
const PAIR_ARGS: &[Arg] = &[
    DEVICE,
    Arg::required("code", ArgKind::Text, "Wireless debugging's six-digit \"Pair device with pairing code\"."),
    Arg::optional("host", ArgKind::Text, "The address the pairing dialog shows (left out: the Device's host)."),
    Arg::required("port", ArgKind::Int, "The port the pairing dialog shows (not the connect port)."),
];
const RESTART_ARGS: &[Arg] = &[DEVICE, Arg::optional("verbose", ArgKind::Bool, "Restart with the server's verbose log on."), Arg::required("confirm", ArgKind::Bool, "Must be true: every tool using the adb server loses its connection for a moment (the user confirms it in the app). The status bar says which agent did it.")];
const QUICK_ARGS: &[Arg] = &[Arg::required("address", ArgKind::Text, "user@host[:port][:/path], or a Device's name: saved as a Device (not connected).")];

/// The Devices' Commands (Quick Connect is the Workspace's).
pub fn commands() -> Vec<Command> {
    let d = |id: &'static str, title: &'static str, run: fn(&Ctx) -> Result<Value, String>| Command::view(id, "Devices", title, run);
    // On a Device an agent must be allowed to use: Allow devices, and the Device named in `device`.
    let on_device = |id: &'static str, title: &'static str, args: &'static [Arg], run: fn(&Ctx) -> Result<Value, String>| Command { args, palette: false, needs: Level::Devices, device_arg: Some("device"), ..d(id, title, run) };
    vec![
        Command { asks: true, args: QUICK_ARGS, key: "mod+shift+o".into(), ..Command::view("workspace.quick_connect", "Workspace", "Quick Connect…", quick_connect) },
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
        on_device("devices.follow_browser", "Follow browser tabs", FOLLOW_BROWSER_ARGS, follow_browser),
        // The Device of the tab shown, or of the Live Log Space shown (ADB), or `device`. It only reads the Device and saves a file.
        Command { args: BUG_REPORT_ARGS, needs: Level::Devices, device_arg: Some("device"), ..d("devices.take_bug_report", "Take bug report", take_bug_report) },
        // With `device`: follows its Logcat; without, the Open picker, whose "Android devices" lists what adb sees.
        Command { asks: true, args: LOGCAT_ARGS, needs: Level::Devices, device_arg: Some("device"), ..d("devices.follow_logcat", "Follow Android logcat…", follow_logcat) },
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
        on_device("workspace.open_remote", "Open files of a Device", OPEN_REMOTE_ARGS, open_remote),
        // "Follow a browser…" of This Computer: its own Device Browser is used (the user adds it once).
        Command { asks: true, args: FOLLOW_HERE_ARGS, needs: Level::Devices, ..d("workspace.follow_browser", "Follow a browser…", follow_browser_here) },
    ]
}

/// Take bug report: on the ADB Device of the Device tab shown, else of the Live Log Space shown.
fn take_bug_report(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let page = w.page.get_untracked();
    let name = match page {
        Some(Page::Device(n)) => Some(n),
        Some(_) => None,
        None => crate::live::shown(w).and_then(|(id, _, _)| crate::live::devices_of(w, id).into_iter().find(|n| super::bugreport::offered(w, n))),
    };
    // `device` names it; an agent's call is gated on it (Allow devices, its box).
    let name = cx.text("device").map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).or(name);
    if let Some(n) = &name {
        let d = cx.w.dev.get(n).ok_or_else(|| format!("there is no Device \"{n}\""))?;
        allowed(cx, &d)?;
    }
    let name = name.filter(|n| super::bugreport::offered(w, n)).ok_or("Take bug report needs a connected Android Device: open its tab, or a Log Space that follows it")?;
    super::bugreport::take(w, &name);
    if cx.actor.is_some() {
        cx.shared_note(format!("Taking a bug report of {name}"));
    }
    Ok(json!({ "device": name }))
}

/// The saved Device `device` names.
pub(super) fn device_of(cx: &Ctx) -> Result<Device, String> {
    let name = cx.text("device").map(str::trim).ok_or("missing `device`")?;
    cx.w.dev.get(name).ok_or_else(|| format!("there is no Device \"{name}\""))
}

/// Run by an agent: the same check as the MCP layer's (Allow devices, the
/// Device's box), so no way round it reaches the Device.
pub(super) fn allowed(cx: &Ctx, d: &Device) -> Result<(), String> {
    if cx.actor.is_some() {
        crate::mcp::gate::gate(cx.w, Level::Devices, Some(d.name.as_str()))?;
    }
    Ok(())
}

pub(super) fn text_of(cx: &Ctx, name: &str) -> Option<String> {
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
            j => Some(cx.w.dev.get(j).filter(|x| x.kind == Kind::Ssh).map(|x| x.name).ok_or_else(|| format!("there is no SSH Device \"{j}\" to go through"))?),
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
        if d.kind != Kind::Adb {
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
            crate::mcp::gate::gate(cx.w, Level::Devices, None)?;
        }
        d.set_app(t);
    }
    if let Some(t) = cx.text("variables") {
        // A value fills a Terminal Command's step on the Device: Allow devices, as for running one.
        if cx.actor.is_some() {
            crate::mcp::gate::gate(cx.w, Level::Devices, None)?;
        }
        d.variables = vars_arg(t)?;
    }
    Ok(())
}

/// The Device Variables `variables` gives, read as Device Settings' field
/// reads them (`parse_vars`); `Err` names each line it would not keep, and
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
        crate::mcp::gate::device_change_allowed(old.as_ref(), d)?;
    }
    let renamed = old.is_some() && d.name != old_name;
    if renamed {
        super::disconnect(w, old_name);
    }
    let mut store = Store::load();
    store.put_from(old_name, d, from)?;
    crate::commands::android::device_saved(d.kind);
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
            w.close_page(&page);
            w.show_page(Page::Device(d.name.clone()));
        }
    }
    Ok(())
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

/// Follow Android logcat…: with `device`, its Logcat is followed in a Live
/// Log Space (a new one, or `space`), with the `app` and `buffers` given or
/// the Device's own; the Device must be connected. Without, the Open
/// picker, at its "Android devices".
fn follow_logcat(cx: &Ctx) -> Result<Value, String> {
    if !cx.has_args() {
        let w = cx.window()?;
        w.open_picker();
        return Ok(Value::Null);
    }
    let w = cx.w;
    let d = device_of(cx)?;
    allowed(cx, &d)?;
    if d.kind != Kind::Adb {
        return Err(format!("{} connects with {}: only an ADB Device has a Logcat", d.name, d.kind.label()));
    }
    connected(cx, &d)?;
    let app = text_of(cx, "app").unwrap_or_else(|| d.app().to_string());
    let buffers: Vec<String> = match cx.arg("buffers").and_then(Value::as_array) {
        Some(a) => {
            let b: Vec<String> = a.iter().filter_map(|b| b.as_str()).map(|b| b.trim().to_ascii_lowercase()).collect();
            if let Some(bad) = b.iter().find(|b| !super::adb_app::BUFFERS.contains(&b.as_str())) {
                return Err(format!("there is no logcat buffer \"{bad}\": use {}", super::adb_app::BUFFERS.join(", ")));
            }
            b
        }
        None if d.logcat_buffers.is_empty() => log_core::device::adb::DEFAULT_BUFFERS.iter().map(|s| s.to_string()).collect(),
        None => d.logcat_buffers.clone(),
    };
    let spec = super::adb_app::chosen_logcat(&d, &buffers, &app);
    // With apps, a layout that has no pid on its lines reads nothing: refused, as the picker refuses.
    if let Some(why) = crate::live::logcat_advanced::blocked_by(&spec.advanced, "", &spec.packages) {
        return Err(format!("Not followed: {why}"));
    }
    let into = live_space_arg(cx, "space")?;
    let id = crate::live::follow_with(w, &d.name, vec![(device::Follow::Logcat(spec), None)], into, None, true);
    Ok(json!({ "device": d.name, "space": id }))
}

/// The Live Log Space `name` gives, if it does (it must be one).
fn live_space_arg(cx: &Ctx, name: &str) -> Result<Option<u64>, String> {
    match cx.arg(name).and_then(Value::as_u64) {
        None => Ok(None),
        Some(id) if crate::live::spaces(cx.w).iter().any(|(i, _)| *i == id) => Ok(Some(id)),
        Some(id) => Err(format!("Log Space {id} is not a Live Log Space")),
    }
}

/// `Err` unless `d` is connected (a Device the app cannot connect has no
/// connection to wait for).
pub(super) fn connected(cx: &Ctx, d: &Device) -> Result<(), String> {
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
    let slot = crate::mcp::cmds::later();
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
    let slot = crate::mcp::cmds::later();
    let (w, name) = (cx.w, d.name.clone());
    if d.kind == Kind::Browser {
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
                    ConnEvent::HostKey { reply, .. } => {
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
            let r = blocking(move || log_core::device::remote().probe(&dd, tx)).await.unwrap_or_else(|e| Err(e.to_string()));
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
        let what = files.iter().map(|f| (device::Follow::File(f.clone()), start.clone())).collect();
        let id = crate::live::follow_with(w, me, what, into, name.clone(), true);
        if let (Some(id), Some(c)) = (id, choice) {
            crate::live::set_format(w, id, c);
        }
        crate::files::picker::keep_recent(w, Recent { name: name.unwrap_or_else(|| me.clone()), paths: files.iter().map(Into::into).collect(), device: Some(me.clone()), verb: Verb::Follow, glob: None, at: crate::files::paths::now() });
        return Ok(json!({ "device": me, "mode": "live", "files": files, "space": id }));
    }
    for k in ["start_from", "name", "format", "into"] {
        if cx.arg(k).is_some() {
            return Err(format!("`{k}` is for mode live: a copy opens as a new Static Log Space named after its files"));
        }
    }
    let recent = Recent { name: me.clone(), paths: files.iter().map(Into::into).collect(), device: Some(me.clone()), verb: Verb::Copy, glob: None, at: crate::files::paths::now() };
    if cx.flag("rotated") != Some(true) {
        super::open_files(w, me, files.clone(), false);
        crate::files::picker::keep_recent(w, recent);
        return Ok(cx.note(format!("Copying {} of {me} into a new Static Log Space…", crate::kit::plural(files.len(), "file"))));
    }
    // The Rotated Files: each folder is listed first, as the picker's listing gives them.
    let slot = crate::mcp::cmds::later();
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
                super::open_files(w, &name, all.clone(), false);
                w.say(format!("Copying {} of {name} into a new Static Log Space…", crate::kit::plural(all.len(), "file")));
            });
            crate::files::picker::keep_recent(w, recent);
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
    super::list_dir(w, &d, &dir, move |r| match r {
        Err(e) => done(Err(e)),
        Ok(entries) => {
            for p in crate::live::picker::rotated_in(&dir2, &entries, &files) {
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
    use crate::live::follow_browser as fb;
    let w = cx.w;
    let Some(typed) = text_of(cx, "url") else {
        fb::open_dialog(cx.window()?);
        return Ok(Value::Null);
    };
    let device = match fb::find_device(&w.dev.list.get_untracked()) {
        Some(d) => d.clone(),
        None if cx.actor.is_some() => return Err(format!("this computer has no Device Browser yet: add one (devices.add, kind browser, host 127.0.0.1, port {}) or ask the user to", fb::PORT)),
        None => fb::device_for(w)?,
    };
    allowed(cx, &device)?;
    let pattern = text_of(cx, "pattern").filter(|p| !p.is_empty()).unwrap_or_else(|| fb::default_pattern(&typed));
    let into = live_space_arg(cx, "space")?;
    let slot = crate::mcp::cmds::later();
    let (said, name) = (cx.actor.clone(), device.name.clone());
    fb::start(w, device, &typed, &pattern, into, move |r| {
        slot.try_set(Some(r.map(|text| {
            crate::ws::acting(said.as_deref(), || w.say(text.clone()));
            json!({ "device": name, "message": text })
        })));
    })?;
    Ok(Value::Null)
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
/// keeps its own until it closes), its tab shows it off.
fn disconnect(cx: &Ctx) -> Result<Value, String> {
    let d = device_of(cx)?;
    allowed(cx, &d)?;
    super::disconnect(cx.w, &d.name);
    Ok(json!({ "device": d.name, "connected": false }))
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
    if d.kind != Kind::Browser {
        return Err(format!("{} connects with {}: only a Device Browser opens a browser", d.name, d.kind.label()));
    }
    super::browser::open_a_browser(cx.w, &d.name, d.browser_path.clone(), d.port, nsh_core::prelude::signal(super::browser::Note::None));
    Ok(json!({ "device": d.name, "opening": true, "port": d.port, "next": "run devices.connect once the browser is up (it answers on 127.0.0.1:<port>)" }))
}

/// Follow browser tabs: the console of the open tabs at `urls`, and of the
/// tabs a URL Pattern matches, is read in a Live Log Space, as Follow in the
/// Device's tab does. The Device must be connected. Reading lines afterwards
/// needs only the read level.
fn follow_browser(cx: &Ctx) -> Result<Value, String> {
    use super::browser::{FollowRequest, follow, follow_picks};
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
        Some(id) if crate::live::spaces(w).iter().any(|(i, _)| *i == id) => Some(id),
        Some(id) => return Err(format!("Log Space {id} is not a Live Log Space")),
    };
    let said = follow(w, FollowRequest { device: d.name.clone(), picks, into, name: None })?;
    Ok(cx.note(said))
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
