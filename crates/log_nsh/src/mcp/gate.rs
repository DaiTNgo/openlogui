//! The three levels an agent works at over MCP, checked in one place
//! (openspec `agent-group-mcp`, design decision 8; ADR-0025).
//!
//! [`gate`] is called before every MCP call that changes something: it
//! reads Settings › Agents (Allow control, Allow devices) and, for a call on
//! a Device, that Device's "Agents may use this Device" box. Each refusal
//! says which switch or box is off. [`Level`] is the one definition of the
//! levels; Commands say which they need with it (`needs` in
//! `list_commands`).
//!
//! Agents never grant themselves more: the keys of the Agents page
//! ([`blocked_pref`]) and the Device's `agents` box
//! ([`BLOCKED_DEVICE_FIELDS`], [`device_change_allowed`]) are refused when
//! a Command that changes settings or edits a Device runs over MCP.

use log_core::device::Device;
use log_core::prefs::{self, Prefs, SetPage};
use crate::ws::Ws;

pub use crate::command::Level;

/// Why a call that changes something is refused while Allow control is off.
pub const CONTROL_OFF: &str = "running commands is off: turn on \"Allow control\" in Settings > Agents > MCP Server";

/// Why a call on a Device is refused while Allow devices is off.
pub const DEVICES_OFF: &str = "using Devices is off: turn on \"Allow devices\" in Settings > Agents (it needs \"Allow control\")";

/// Why an agent cannot change a switch of the Agents page or a Device's box.
pub const USER_ONLY: &str = "only the user can change this, in the app";

/// The fields of a Device agents never change (the "Agents may use this Device" box).
pub const BLOCKED_DEVICE_FIELDS: &[&str] = &["agents"];

/// Why a call on the Device `name` is refused: its box is not ticked.
pub fn not_marked(name: &str) -> String {
    format!("Device \"{name}\" is not allowed for agents: the user can tick \"Agents may use this Device\" in its Settings")
}

/// Whether a call at `level` may run, `device` being the Device it acts on
/// (its name) and `devices` the saved ones. `Err` says which switch or box
/// is off. Pure: the same check [`gate`] makes, for tests and callers that
/// hold the settings already.
pub fn check(p: &Prefs, level: Level, device: Option<&str>, devices: &[Device]) -> Result<(), String> {
    if level == Level::Read {
        return Ok(());
    }
    if !p.switch(prefs::MCP_CONTROL) {
        return Err(CONTROL_OFF.to_string());
    }
    if level == Level::Control {
        return Ok(());
    }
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

/// Commands agents never run: a Reader Plugin is code the app loads, so Install, Attach, Reload
/// and Remove are the user's, in Settings › Plugins (ADR-0037, ADR-0025). Agents read the list
/// (`get_state` `include: ["plugins"]`) and pick an installed one (`log_format.set_reader`).
pub const USER_ONLY_COMMANDS: &[&str] = &["plugin.install", "plugin.attach", "plugin.reload", "plugin.remove"];

/// A Command asked over MCP: refused when it is one of [`USER_ONLY_COMMANDS`].
pub fn command_allowed(id: &str) -> Result<(), String> {
    if USER_ONLY_COMMANDS.contains(&id) { Err(format!("\"{id}\": {USER_ONLY}")) } else { Ok(()) }
}

/// The settings agents never change: every key of Settings › Agents (MCP
/// Server, Allow control, Allow devices, Port).
pub fn blocked_pref(key: &str) -> bool {
    prefs::def_of(key).is_some_and(blocked)
}

/// The Agents page, and a program the app runs (the ADB program, the Editor).
fn blocked(d: &prefs::Def) -> bool {
    d.page == SetPage::Agents || matches!(d.kind, prefs::Kind::Path { .. } | prefs::Kind::Command { .. })
}

/// The keys [`blocked_pref`] refuses, in the page's order.
pub fn blocked_prefs() -> Vec<&'static str> {
    prefs::DEFS.iter().filter(|d| blocked(d)).map(|d| d.key).collect()
}

/// A setting change asked over MCP: refused for the Agents page's keys.
pub fn pref_change_allowed(key: &str) -> Result<(), String> {
    if blocked_pref(key) { Err(format!("\"{key}\": {USER_ONLY}")) } else { Ok(()) }
}

/// The Commands that write a Terminal Command's steps (ADR-0025, "No shell text of the
/// agent's own"): a new Command, and an import of a `.toml` (it holds steps). Agents
/// read and organize Terminal Commands, they never create or edit one.
pub const STEP_COMMANDS: &[&str] = &["commands.new", "commands.import"];

/// A Command asked over MCP: refused when it would write a Terminal Command's steps.
pub fn command_steps_refusal(id: &str) -> Result<(), String> {
    if STEP_COMMANDS.contains(&id) { Err(format!("\"{id}\" writes a Terminal Command's steps: {USER_ONLY}")) } else { Ok(()) }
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
    // Port Forwards are the user's: a rule opens a port on this computer or on the Device.
    if new.forwards != old.map_or(&[][..], |o| o.forwards.as_slice()) {
        return Err(format!("Port Forwards of \"{}\": {USER_ONLY}", new.name));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use log_core::device::Kind;

    fn dev(name: &str, agents: bool) -> Device {
        let mut d = Device::new(name, Kind::Ssh);
        d.agents = agents;
        d
    }

    fn prefs(control: bool, devices: bool) -> Prefs {
        let mut p = Prefs::default();
        p.set(prefs::MCP_SERVER, "true".into());
        p.set(prefs::MCP_CONTROL, control.to_string());
        p.set(prefs::MCP_DEVICES, devices.to_string());
        p
    }

    #[test]
    fn an_agent_never_connects_a_device_whose_route_runs_a_command() {
        let mut bastion = dev("bastion", true);
        bastion.command = Some("ssh -W %h:%p gw".into());
        let mut db = dev("db", true);
        db.jump = Some("bastion".into());
        let plain = dev("plain", true);
        let all = [bastion.clone(), db, plain];
        for name in ["bastion", "db"] {
            let why = command_refusal(&all, name, false).unwrap_err();
            assert!(why.contains(&format!("\"{name}\"")) && why.contains("runs a command on this computer"), "{why}");
            assert_eq!(command_refusal(&all, name, true), Ok(()), "one the user connected is read, not started");
        }
        assert_eq!(command_refusal(&all, "plain", false), Ok(()));
        // A loop in the chain does not hang.
        let mut a = dev("a", true);
        a.jump = Some("b".into());
        let mut b = dev("b", true);
        b.jump = Some("a".into());
        assert!(!runs_command(&[a, b], "a"));
    }

    #[test]
    fn read_needs_no_switch_but_the_server() {
        let list = [dev("prod-2", false)];
        assert_eq!(check(&prefs(false, false), Level::Read, None, &list), Ok(()));
        assert_eq!(check(&prefs(false, false), Level::Read, Some("prod-2"), &list), Ok(()));
    }

    #[test]
    fn control_needs_allow_control() {
        let err = check(&prefs(false, false), Level::Control, None, &[]).unwrap_err();
        assert!(err.contains("Allow control"), "{err}");
        assert_eq!(check(&prefs(true, false), Level::Control, None, &[]), Ok(()));
    }

    #[test]
    fn devices_needs_both_switches_and_the_box() {
        let list = [dev("prod-2", false), dev("test-gw", true)];
        // Allow control off: that is the switch named (Allow devices cannot be on without it).
        let err = check(&prefs(false, false), Level::Devices, Some("test-gw"), &list).unwrap_err();
        assert!(err.contains("Allow control"), "{err}");
        let err = check(&prefs(true, false), Level::Devices, Some("test-gw"), &list).unwrap_err();
        assert!(err.contains("Allow devices"), "{err}");
        assert_eq!(check(&prefs(true, true), Level::Devices, Some("test-gw"), &list), Ok(()));
        assert_eq!(check(&prefs(true, true), Level::Devices, None, &list), Ok(()));
    }

    #[test]
    fn an_unmarked_device_is_refused_by_name() {
        let list = [dev("prod-2", false), dev("test-gw", true)];
        let err = check(&prefs(true, true), Level::Devices, Some("prod-2"), &list).unwrap_err();
        assert!(err.contains("\"prod-2\"") && err.contains("not allowed for agents"), "{err}");
        let err = check(&prefs(true, true), Level::Devices, Some("nope"), &list).unwrap_err();
        assert!(err.contains("no Device") && err.contains("nope"), "{err}");
    }

    #[test]
    fn agents_never_write_the_steps_of_a_terminal_command() {
        for id in ["commands.new", "commands.import"] {
            let err = command_steps_refusal(id).unwrap_err();
            assert!(err.contains(id) && err.contains("only the user"), "{err}");
        }
        // Organizing them is open: pin, move, copy, delete, Use here, a new Set.
        for id in ["commands.pin", "commands.move", "commands.copy", "commands.delete", "commands.use_here", "commands.add_set"] {
            assert_eq!(command_steps_refusal(id), Ok(()), "{id}");
        }
    }

    #[test]
    fn an_agent_never_installs_attaches_reloads_or_removes_a_plugin() {
        for id in ["plugin.install", "plugin.attach", "plugin.reload", "plugin.remove"] {
            let err = command_allowed(id).unwrap_err();
            assert!(err.contains(id) && err.contains("only the user"), "{err}");
        }
        // Choosing an installed plugin for a Log Format is the agent's.
        assert_eq!(command_allowed("log_format.set_reader"), Ok(()));
    }

    #[test]
    fn agents_never_change_their_own_switches_or_a_devices_box() {
        // The ADB program and the Editor are programs the app runs: the user's too.
        assert_eq!(blocked_prefs(), [prefs::EDITOR, prefs::ADB_PROGRAM, prefs::MCP_SERVER, prefs::MCP_CONTROL, prefs::MCP_DEVICES, prefs::MCP_PORT]);
        for k in blocked_prefs() {
            let err = pref_change_allowed(k).unwrap_err();
            assert!(err.contains("only the user"), "{err}");
        }
        assert_eq!(pref_change_allowed("syntaxColor"), Ok(()));
        assert!(BLOCKED_DEVICE_FIELDS.contains(&"agents"));
        let (off, on) = (dev("prod-2", false), dev("prod-2", true));
        assert!(device_change_allowed(Some(&off), &on).is_err());
        assert!(device_change_allowed(Some(&on), &off).is_err());
        assert!(device_change_allowed(None, &on).is_err());
        let mut renamed = off.clone();
        renamed.host = "10.0.0.2".into();
        assert_eq!(device_change_allowed(Some(&off), &renamed), Ok(()));
        assert_eq!(device_change_allowed(None, &off), Ok(()));
        let mut routed = off.clone();
        routed.command = Some("nc %h %p".into());
        assert!(device_change_allowed(Some(&off), &routed).unwrap_err().contains("Route"));
        assert!(device_change_allowed(None, &routed).is_err());
        assert_eq!(device_change_allowed(Some(&routed), &routed), Ok(()));
    }

    #[test]
    fn agents_never_add_delete_or_change_a_port_forward() {
        use log_core::remote::server::{Forward, ForwardKind};
        let plain = dev("prod-2", false);
        let mut f = Forward::new(ForwardKind::Local);
        f.id = "r1".into();
        f.bind_port = 8080;
        let mut with = plain.clone();
        with.forwards.push(f);
        // Add, delete, and change a rule are all refused; saving a Device that keeps its rules is not.
        assert!(device_change_allowed(Some(&plain), &with).unwrap_err().contains("Port Forwards"));
        assert!(device_change_allowed(Some(&with), &plain).unwrap_err().contains("only the user"));
        assert!(device_change_allowed(None, &with).is_err());
        let mut changed = with.clone();
        changed.forwards[0].bind_port = 9090;
        assert!(device_change_allowed(Some(&with), &changed).is_err());
        let mut renamed = with.clone();
        renamed.host = "10.0.0.2".into();
        assert_eq!(device_change_allowed(Some(&with), &renamed), Ok(()));
    }
}
