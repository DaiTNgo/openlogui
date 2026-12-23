//! Device Settings: the ADB server section.

use crate::devices::settings::draft_field;
use crate::devices::settings::section;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device::AdbHost;
use log_core::device::Kind;
use super::form::draft;
use super::form::edit;
use super::form::port_of;

/// What of an ADB Device's adb server remakes the form: which of the three, and which SSH Device.
pub(super) fn adb_server_shape(on: &AdbHost) -> (u8, String) {
    match on {
        AdbHost::Local => (0, String::new()),
        AdbHost::Ssh { device } => (1, device.clone()),
        AdbHost::Address { .. } => (2, String::new()),
    }
}

/// What "Devices adb sees" is titled: it names the server when it is not This Computer.
pub fn devices_title(on: &AdbHost) -> String {
    match on.on_words() {
        Some(w) => format!("Devices adb sees {w}"),
        None => "Devices adb sees".to_string(),
    }
}

/// [`adb_fix_words`] as the form says it. `link` (a Device's own Settings): the setting of This
/// Computer's adb is a link there; the Add Device dialog names it in plain text, since leaving the
/// dialog would drop the draft.
pub(super) fn adb_fix(w: Ws, on: &AdbHost, link: bool) -> View {
    let line = if link && *on == AdbHost::Local {
        view()
            .flex_row()
            .flex_wrap()
            .items_center()
            .child(note("To fix it, install Android SDK Platform-Tools, or set ", NoteTone::Hint))
            .child(link_btn("Settings › Devices › ADB program", "set-adb-settings-link").on_press(move || w.open_settings(log_core::prefs::SetPage::Devices)))
            .child(note(". Then Try again.", NoteTone::Hint))
    } else {
        view().child(note(adb_fix_words(on), NoteTone::Hint))
    };
    line.test_id("set-adb-found-fix")
}

/// How to fix an adb server that cannot be reached or has no adb, for that server.
fn adb_fix_words(on: &AdbHost) -> String {
    match on {
        AdbHost::Local => "To fix it, install Android SDK Platform-Tools, or set Settings › Devices › ADB program. Then Try again.".to_string(),
        AdbHost::Ssh { device } => format!("To fix it, install Android SDK Platform-Tools on {device}, with `adb` on its PATH or in ~/Android/Sdk/platform-tools. Then Try again."),
        AdbHost::Address { .. } => "To fix it, start the server there with `adb -a nodaemon server start`. Then Try again.".to_string(),
    }
}

/// Said under the address of a server that is not behind an SSH connection.
pub const ADDRESS_NOTE: &str = "The adb server there must be started with `adb -a nodaemon server start`. Everything between this computer and it, files and pairing codes included, is not encrypted: prefer an SSH Device on a network you do not trust.";

/// "adb server": This Computer (the default), Through an SSH Device, or At an address, and what
/// each needs; for an SSH Device, Restart adb server on it….
pub(super) fn adb_server_part(v: View, w: Ws, n: &str) -> View {
    let now = draft(w, n).map(|d| d.adb_server).unwrap_or_default();
    let ssh_names: Vec<String> = w.dev.list.with_untracked(|l| l.iter().filter(|o| o.kind == Kind::Ssh).map(|o| o.name.clone()).collect());
    let (a, b, c) = (n.to_string(), n.to_string(), n.to_string());
    let first = ssh_names.first().cloned();
    // The values are `adb_server_shape`'s numbers.
    let places = vec![segment(0u8, "This Computer", "set-adb-server-local"), segment(1u8, "Through an SSH Device", "set-adb-server-ssh"), segment(2u8, "At an address", "set-adb-server-address")];
    let choose = segments("adb server", places)
        .value(adb_server_shape(&now).0)
        .on_change(move |place: u8| match place {
            0 => edit(w, &a, |d| d.adb_server = AdbHost::Local),
            1 => {
                if let Some(first) = first.clone() {
                    edit(w, &b, |d| {
                        if d.adb_server.ssh_device().is_none() {
                            d.adb_server = AdbHost::Ssh { device: first }
                        }
                    })
                }
            }
            _ => edit(w, &c, |d| {
                if !matches!(d.adb_server, AdbHost::Address { .. }) {
                    d.adb_server = AdbHost::Address { host: String::new(), port: 5037 }
                }
            }),
        })
        .self_start();
    let mut v = v.child(section("adb server")).child(choose);
    match &now {
        AdbHost::Local => {}
        AdbHost::Ssh { device } => {
            let which: Vec<_> = ssh_names.iter().map(|name| segment(name.clone(), name.clone(), format!("set-adb-server-via-{name}"))).collect();
            if which.is_empty() {
                v = v.child(note("Add an SSH Device first: it is the machine the phone is plugged into.", NoteTone::Hint).mt_1p5());
            } else {
                let nm = n.to_string();
                v = v.child(view().pt_1p5().child(segments("SSH Device of the adb server", which).value(device.clone()).on_change(move |pick: String| edit(w, &nm, |d| d.adb_server = AdbHost::Ssh { device: pick.clone() })).self_start()));
                v = v.child(note(format!("The adb server of {device}, reached over its connection. Connecting this Device connects {device} first, and starts adb there when no server runs."), NoteTone::Hint).mt_1p5());
                let nm = n.to_string();
                let on: std::rc::Rc<dyn Fn() -> AdbHost> = std::rc::Rc::new(move || draft(w, &nm).map(|d| d.adb_server).unwrap_or_default());
                v = v.child(view().pt_1p5().child(crate::devices::adb_server::controls(w, on, "set-adb-server", false, std::rc::Rc::new(|| {}))));
            }
        }
        AdbHost::Address { .. } => {
            v = v
                .child(
                    view()
                        .flex_row()
                        .gap_2p5()
                        .pt_1p5()
                        .child(draft_field(
                            w,
                            n,
                            "Host *",
                            "set-adb-host",
                            true,
                            |d| match &d.adb_server {
                                AdbHost::Address { host, .. } => host.clone(),
                                _ => String::new(),
                            },
                            |d, s| {
                                if let AdbHost::Address { host, .. } = &mut d.adb_server {
                                    *host = s.trim().to_string()
                                }
                            },
                        ))
                        .child(draft_field(
                            w,
                            n,
                            "Port *",
                            "set-adb-port",
                            true,
                            |d| match &d.adb_server {
                                AdbHost::Address { port, .. } => port.to_string(),
                                _ => String::new(),
                            },
                            |d, s| {
                                if let AdbHost::Address { port, .. } = &mut d.adb_server {
                                    *port = port_of(s)
                                }
                            },
                        )),
                )
                .child(note(ADDRESS_NOTE, NoteTone::Warn).mt_1p5().test_id("set-adb-server-note"));
        }
    }
    v
}
