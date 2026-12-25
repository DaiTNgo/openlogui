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
//! ([`prefs::agent_blocked_pref`]) and the Device's `agents` box
//! ([`log_core::device::agent_gate::BLOCKED_DEVICE_FIELDS`], [`log_core::device::agent_gate::device_change_allowed`]) are refused when
//! a Command that changes settings or edits a Device runs over MCP. The pure checks are
//! `log_core::device::agent_gate`; the Level::Devices gate on the window is `devices::cmds::agent_gate`.

use log_core::device::Device;
use log_core::prefs::Prefs;
use crate::ws::Ws;

pub use crate::command::Level;

use log_core::device::agent_gate::{check_control, check_devices};
pub use log_core::device::agent_gate::{command_allowed, command_steps_refusal};
#[cfg(test)]
use log_core::device::agent_gate::{BLOCKED_DEVICE_FIELDS, command_refusal, device_change_allowed, runs_command};

/// Whether a call at `level` may run, `device` being the Device it acts on
/// (its name) and `devices` the saved ones. `Err` says which switch or box
/// is off. Pure: the same check [`gate`] makes, for tests and callers that
/// hold the settings already.
pub fn check(p: &Prefs, level: Level, device: Option<&str>, devices: &[Device]) -> Result<(), String> {
    match level {
        Level::Read => Ok(()),
        Level::Control => check_control(p),
        Level::Devices => check_devices(p, device, devices),
    }
}

/// [`check`] on the window's settings and Devices now (on the UI thread), and the Proxy command
/// rule. Called before every MCP call that changes something.
pub fn gate(w: Ws, level: Level, device: Option<&str>) -> Result<(), String> {
    if level == Level::Devices {
        return crate::devices::cmds::agent_gate(w, device);
    }
    let p = w.set.prefs().get_untracked();
    w.dev.list().with_untracked(|l| check(&p, level, device, l))
}

#[cfg(test)]
mod tests {
    use super::*;
    use log_core::prefs;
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
