//! The ADB Device's own actions for agents: Switch to Wi-Fi, Install APK, Pair with code, Restart
//! adb server, Cancel bug report. Each ends in what the Device Settings button or Files action
//! calls. Left to the user: Pair with QR code, and the questions pairing or a program of another
//! version ask (an agent is told, and the user answers in the app). Pairing and Switch to Wi-Fi
//! save the address they found on the Device, as Settings does once Save is pressed.

use crate::ws::Ws;
use log_core::device::{Device, Kind};
use super::cmds::{allowed, connected, device_of, save_device};
use super::*;
use crate::command::ctx::Ctx;
use serde_json::{Value, json};

/// The ADB Device `cx` names, that an agent may use.
fn adb_device(cx: &Ctx, what: &str) -> Result<Device, String> {
    let d = device_of(cx)?;
    allowed(cx, &d)?;
    if d.kind != Kind::Adb {
        return Err(format!("{what} is for ADB Devices: {} connects with {}", d.name, d.kind.label()));
    }
    Ok(d)
}

/// Why `confirm` is asked for the Restart: running programs on this computer or another lose their adb connection.
pub(crate) const RESTART_CONFIRM: &str = "this restarts the adb server, and every tool using it loses its connection for a moment: pass `confirm: true` once the user wants it";

fn answer(slot: crate::command::ctx::Later, r: Result<Value, String>) {
    slot.try_set(Some(r));
}

/// Saves what a pairing or a Wi-Fi switch found on the Device, as the Settings form's Save does.
fn move_to(w: Ws, name: &str, host: String, port: u16, serial: Option<String>) -> Result<(), String> {
    let mut d = w.dev.get(name).ok_or_else(|| format!("there is no Device \"{name}\""))?;
    if let Some(s) = serial {
        d.adb_serial = s;
    } else {
        d.adb_serial.clear();
    }
    d.adb_any = None;
    d.host = host;
    d.port = port;
    save_device(w, name, &d, true)
}

/// Switch to Wi-Fi: a phone connected over USB is put on TCP port 5555 and the Device moves to its
/// Wi-Fi address (serial kept), saved. Same as the button of Device Settings.
pub(super) fn wifi(cx: &Ctx) -> Result<Value, String> {
    let d = adb_device(cx, "Switch to Wi-Fi")?;
    connected(cx, &d)?;
    if !log_core::device::remote().android(&d).and_then(|a| a.adb_info(&d)).is_some_and(|i| i.reach == "USB") {
        return Err(format!("{} is not connected over USB: Switch to Wi-Fi needs the cable", d.name));
    }
    cx.shared_note(format!("Switching {} to Wi-Fi", d.name));
    let slot = cx.later();
    let (w, name) = (cx.w, d.name.clone());
    w.root.run(|| {
        spawn(async move {
            let r = blocking(move || log_core::device::remote().need_android(&d, "cannot switch to Wi-Fi")?.switch_to_wifi(&d, &|_| {})).await.unwrap_or_else(|e| Err(e.to_string()));
            answer(
                slot,
                r.and_then(|sw| {
                    move_to(w, &name, sw.host.clone(), sw.port, Some(sw.serial.clone()))?;
                    Ok(json!({ "device": name, "host": sw.host, "port": sw.port, "serial": sw.serial, "said": sw.said }))
                }),
            );
        })
    });
    Ok(Value::Null)
}

/// Install APK: each `.apk` of this computer is its own Transfer row "Install <name>" on the Device tab.
pub(super) fn install(cx: &Ctx) -> Result<Value, String> {
    let d = adb_device(cx, "Install APK")?;
    connected(cx, &d)?;
    let given: Vec<String> = cx.arg("apks").and_then(Value::as_array).map(|a| a.iter().filter_map(|f| f.as_str().map(|s| s.trim().to_string())).filter(|f| !f.is_empty()).collect()).unwrap_or_default();
    if given.is_empty() {
        return Err("missing `apks`".into());
    }
    let paths: Vec<std::path::PathBuf> = given.iter().map(|f| crate::files::paths::expand(f)).collect();
    let bad: Vec<String> = given.iter().zip(&paths).filter(|(_, p)| !p.is_file() || !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("apk"))).map(|(g, _)| g.clone()).collect();
    if !bad.is_empty() {
        return Err(format!("not .apk files of this computer: {}", bad.join(", ")));
    }
    cx.shared_note(format!("Installing {} on {}", crate::kit::plural(paths.len(), "APK"), d.name));
    follow::install(cx.w, &d.name, paths);
    Ok(json!({ "device": d.name, "installing": given, "progress": "the Device's `transfers` in get_state" }))
}

/// Pair with code…: `host:port` of Wireless debugging's "Pair device with pairing code" and its
/// code. Once paired, the Device takes the connect address adb found (saved). A question (a program
/// of another version than the running server) is the user's: it is said, nothing is done.
pub(super) fn pair(cx: &Ctx) -> Result<Value, String> {
    let d = adb_device(cx, "Pair with code")?;
    let code = cx.text("pairing_code").map(str::trim).filter(|c| !c.is_empty()).ok_or("missing `pairing_code`")?.to_string();
    let host = cx.text("host").map(str::trim).filter(|h| !h.is_empty()).map(str::to_string).unwrap_or_else(|| d.host.trim().to_string());
    let port = cx.arg("port").and_then(Value::as_u64).and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0).ok_or("missing `port` (the one the pairing dialog shows, not the connect port)")?;
    if host.is_empty() {
        return Err("missing `host`: the address the pairing dialog shows".into());
    }
    if let Some(ssh) = d.adb_server.ssh_device() {
        crate::devices::cmds::agent_gate(cx.w, Some(ssh))?;
    }
    cx.shared_note(format!("Pairing {} with {host}:{port}", d.name));
    let slot = cx.later();
    let (w, name, on) = (cx.w, d.name.clone(), d.adb_server.clone());
    let addr = format!("{host}:{port}");
    w.root.run(|| {
        spawn(async move {
            use log_core::device::PairError;
            let r = blocking(move || log_core::device::remote().need_adb_servers().map_err(PairError::Failed)?.pair(&on, &addr, &code, false)).await.unwrap_or_else(|e| Err(PairError::Failed(e.to_string())));
            answer(
                slot,
                match r {
                    Ok(p) => match p.connect {
                        Some((h, pt)) => move_to(w, &name, h.clone(), pt, None).map(|()| json!({ "device": name, "paired": p.said, "host": h, "port": pt })),
                        None => Ok(json!({ "device": name, "paired": p.said, "connect_address_found": false, "mdns_off": p.mdns_off, "next": "set `host` and `port` (the connect ones Wireless debugging shows) with devices.edit" })),
                    },
                    Err(PairError::Ask(q)) => Err(format!("not paired: {q} Only the user answers this, in the app (Settings of the Device > Pair with code)")),
                    Err(PairError::Failed(e)) => Err(e),
                },
            );
        })
    });
    Ok(Value::Null)
}

/// Restart adb server (`verbose`: with its log on): the server this Device reaches. The user's
/// question is the required `confirm: true`.
pub(super) fn restart_server(cx: &Ctx) -> Result<Value, String> {
    let d = adb_device(cx, "Restart adb server")?;
    if cx.flag("confirm") != Some(true) {
        return Err(format!("adb.restart_server: {RESTART_CONFIRM}"));
    }
    if !log_core::device::adb_server::can_restart(&d.adb_server) {
        return Err("a server at an address is never restarted from here".into());
    }
    if let Some(ssh) = d.adb_server.ssh_device() {
        crate::devices::cmds::agent_gate(cx.w, Some(ssh))?;
    }
    let verbose = cx.flag("verbose").unwrap_or(false);
    cx.shared_note(log_core::device::adb_server::restart_label(&d.adb_server).trim_end_matches('…').to_string());
    let slot = cx.later();
    let (w, name, on) = (cx.w, d.name.clone(), d.adb_server.clone());
    w.root.run(|| {
        spawn(async move {
            let r = blocking(move || log_core::device::remote().need_adb_servers()?.restart_adb_server(&on, verbose)).await.unwrap_or_else(|e| Err(e.to_string()));
            answer(slot, r.map(|()| json!({ "device": name, "restarted": true, "verbose": verbose, "note": "devices are found again in a moment" })));
        })
    });
    Ok(Value::Null)
}

/// Cancel while the phone makes the bug report: the shell closes and nothing is downloaded.
pub(super) fn cancel_bug_report(cx: &Ctx) -> Result<Value, String> {
    let d = adb_device(cx, "Cancel bug report")?;
    if !cx.w.dev.rt_with(&d.name, |rt| rt.bug.as_ref().is_some_and(|b| !b.pulling)) {
        return Err(format!("no bug report is being taken on {} (one that is downloading is cancelled in its Transfer)", d.name));
    }
    bugreport::cancel(cx.w, &d.name);
    Ok(cx.shared_note(format!("Cancelling the bug report of {}", d.name)))
}
