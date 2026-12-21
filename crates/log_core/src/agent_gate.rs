//! What an agent over MCP may do with a Device, as pure checks on the settings and the saved Devices
//! (openspec `agent-group-mcp`, ADR-0025): Allow control, Allow devices, a Device's "Agents may use
//! this Device" box, a Route that runs a command, and the edits of a Device agents never make.
//! The window's gate (`log_nsh::mcp::gate`, `log_nsh::devices`) reads the settings and calls these.

use crate::device::Device;
use crate::prefs::{self, Prefs, USER_ONLY};

/// Why a call that changes something is refused while Allow control is off.
pub const CONTROL_OFF: &str = "running commands is off: turn on \"Allow control\" in Settings > Agents > MCP Server";

/// Why a call on a Device is refused while Allow devices is off.
pub const DEVICES_OFF: &str = "using Devices is off: turn on \"Allow devices\" in Settings > Agents (it needs \"Allow control\")";

/// The fields of a Device agents never change (the "Agents may use this Device" box).
pub const BLOCKED_DEVICE_FIELDS: &[&str] = &["agents"];

/// Why a call on the Device `name` is refused: its box is not ticked.
pub fn not_marked(name: &str) -> String {
    format!("Device \"{name}\" is not allowed for agents: the user can tick \"Agents may use this Device\" in its Settings")
}

/// Allow control: `Err` says that the switch is off.
pub fn check_control(p: &Prefs) -> Result<(), String> {
    if !p.switch(prefs::MCP_CONTROL) {
        return Err(CONTROL_OFF.to_string());
    }
    Ok(())
}

/// Allow control and Allow devices, and for a call on a Device (`device`, its name; `devices` the
/// saved ones) its "Agents may use this Device" box. `Err` says which switch or box is off.
pub fn check_devices(p: &Prefs, device: Option<&str>, devices: &[Device]) -> Result<(), String> {
    check_control(p)?;
    if !p.switch(prefs::MCP_DEVICES) {
        return Err(DEVICES_OFF.to_string());
    }
    let Some(name) = device else { return Ok(()) };
    match devices.iter().find(|d| d.name == name) {
        None => Err(format!("there is no Device \"{name}\"")),
        Some(d) if !d.agents => Err(not_marked(name)),
        Some(_) => Ok(()),
    }
}

/// Whether connecting `name` runs a Proxy command on this computer: its own Route is one, or
/// the Route of a Jump Server in its chain (ADR-0045).
pub fn runs_command(devices: &[Device], name: &str) -> bool {
    let mut cur = Some(name);
    for _ in 0..=devices.len() {
        let Some(d) = cur.and_then(|n| devices.iter().find(|d| d.name == n)) else { return false };
        if d.command.is_some() {
            return true;
        }
        cur = d.jump.as_deref().filter(|j| !j.is_empty());
    }
    false
}

/// Why an agent may not connect, reconnect or Test `name`: its route chain runs a command the
/// user wrote on this computer, and only the user starts that. `Ok` for a Device that is
/// `connected` (reading what the user connected, running nothing new) or that runs none.
pub fn command_refusal(devices: &[Device], name: &str, connected: bool) -> Result<(), String> {
    if !connected && runs_command(devices, name) {
        return Err(format!("Device \"{name}\" runs a command on this computer to connect (its Route is a Proxy command, or goes through one): only the user connects it, in the app"));
    }
    Ok(())
}

/// [`check`] on the window's settings and Devices now (on the UI thread), and the Proxy command
/// rule. Called before every MCP call that changes something.
pub fn gate(w: Ws, level: Level, device: Option<&str>) -> Result<(), String> {
    let p = w.set.prefs.get_untracked();
    w.dev.list.with_untracked(|l| check(&p, level, device, l))?;
    if level == Level::Devices {
        if let Some(name) = device {
            let connected = w.dev.rt_of(name).conn == crate::devices::Conn::On;
            w.dev.list.with_untracked(|l| command_refusal(l, name, connected))?;
        }
    }
    Ok(())
}

/// A Device edit asked over MCP (`old` as saved, `new` as asked): refused
/// when it would change the "Agents may use this Device" box, or make a new
/// Device (`old` None) with it ticked.
pub fn device_change_allowed(old: Option<&Device>, new: &Device) -> Result<(), String> {
    if new.agents != old.is_some_and(|o| o.agents) {
        return Err(format!("\"Agents may use this Device\" of \"{}\": {USER_ONLY}", new.name));
    }
    // A Proxy command is a command run on this computer: only the user sets or changes the Route
    // that holds one or a proxy (ADR-0045).
    let (old_command, old_proxy) = old.map_or((None, None), |o| (o.command.as_ref(), o.proxy.as_ref()));
    if new.command.as_ref() != old_command || new.proxy.as_ref() != old_proxy {
        return Err(format!("Route of \"{}\": {USER_ONLY}", new.name));
    }
    Ok(())
}
