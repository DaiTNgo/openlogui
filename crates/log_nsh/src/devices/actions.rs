//! Devices: Device-level actions (Add, Duplicate, Remove, Quick Connect).

use crate::devices::disconnect;
use crate::devices::open;
use nsh_core::prelude::*;
use crate::ws::Ws;
use log_core::device::Store;
use log_core::device;
use nsh_core::element::desktop::MenuItem;
use nsh_core::element::desktop::popup_menu_at;
use super::add_dialog;
use super::browser;
use super::bugreport;
use super::cmds;

/// Add Device: the dialog with the Device Settings form, SSH chosen, nothing saved until Add
/// ([`add_dialog`]).
pub fn add_device(w: Ws) {
    add_dialog::open_empty(w);
}

/// The menu of a Device's row in the dock (right click): Duplicate, Copy
/// address, Delete Device…. Nothing that connects, disconnects or opens
/// Settings: a double click, a click and the tab's status bar do those.
pub fn row_menu(w: Ws, name: &str, at: Point<Points>) {
    let _ = popup_menu_at(menu_items(w, name, w.dev.deleting), at);
}

/// The items of that menu, which the Device's tab has too. `ask`: where Delete Device… asks (`Devs::deleting`:
/// under the row, `Devs::deleting_tab`: under the tab).
pub fn menu_items(w: Ws, name: &str, ask: Signal<Option<String>>) -> Vec<MenuItem> {
    let (a, b, c, e) = (name.to_string(), name.to_string(), name.to_string(), name.to_string());
    let mut items = vec![
        MenuItem::new("Duplicate").on_select(move || duplicate(w, &a)),
        MenuItem::new("Copy address").on_select(move || copy_address(w, &b)),
    ];
    // Take bug report: a connected ADB Device's; greyed with its reason while one runs.
    if bugreport::offered(w, name) {
        let running = bugreport::busy(w, name);
        items.push(MenuItem::new(if running { bugreport::BUSY } else { "Take bug report" }).disabled(running).on_select(move || bugreport::take(w, &e)));
    }
    items.push(MenuItem::separator());
    items.push(MenuItem::new("Delete Device…").on_select(move || ask.set(Some(c.clone()))));
    items
}

/// Duplicate: the Add Device dialog filled from `name` (see [`Store::copy_of`]); the copy is saved
/// when Add is pressed, not before, and is not connected.
pub fn duplicate(w: Ws, name: &str) {
    match Store::load().copy_of(name) {
        Ok(d) => add_dialog::open(w, d, Some(name.to_string())),
        Err(e) => w.say(format!("Could not duplicate: {e}")),
    }
}

/// Copy address: the Device's whole address on the clipboard.
pub fn copy_address(w: Ws, name: &str) {
    let Some(d) = w.dev.get(name) else { return };
    let addr = d.copy_address();
    let _ = set_clipboard_text(addr.clone());
    w.say(format!("Copied {addr}"));
}

/// Deletes a Device, from Device Settings' Remove or its row's Delete
/// Device…: its tab disconnects and closes; a Live Log Space reading it
/// keeps the lines it has.
pub fn remove(w: Ws, name: &str) {
    w.dev.deleting.set(None);
    w.dev.deleting_tab.set(None);
    disconnect(w, name);
    let mut store = Store::load();
    match store.remove(name) {
        Ok(()) => {
            // A browser's hub goes with its Device (a source reading a tab keeps its own clone).
            browser::drop_hub(name);
            super::conn::close_tab(w, name);
            w.dev.rt.update(|m| {
                m.remove(name);
            });
            w.dev.drafts.update(|m| {
                m.remove(name);
            });
            w.dev.reload();
            w.say(format!("Deleted {name}"));
        }
        Err(e) => w.say(format!("Could not delete: {e}")),
    }
}

pub fn import_ssh_config(w: Ws) {
    // The same run as "Devices: Import from ~/.ssh/config".
    if let Err(e) = cmds::import_ssh(&crate::command::ctx::Ctx::shown(w)) {
        w.say(e);
    }
}

/// Quick Connect from the Open picker: saves `user@host[:port][:/path]` as
/// a Device (made if new) and gives its name and the path typed, without
/// leaving the picker, which then lists the Device. A new Device signs in as
/// `sign_in` (a key file: `~/.ssh/id_ed25519`, else `id_rsa`), through the
/// Jump Server `jump` when one is given. A Device already saved keeps its own.
/// "Workspace: Quick Connect…" with `address` saves it here too
/// (`devices::cmds`); `Err` says why it could not.
pub fn quick_save(w: Ws, typed: &str, sign_in: device::SignIn, jump: Option<String>) -> Result<(String, Option<String>), String> {
    let mut store = Store::load();
    let before: Vec<String> = store.devices().into_iter().map(|d| d.name).collect();
    match store.quick_connect(typed) {
        Ok((name, path)) => {
            let new = !before.contains(&name);
            if new && (sign_in != device::SignIn::Agent || jump.is_some()) {
                if let Some(mut d) = store.devices().into_iter().find(|d| d.name == name) {
                    d.sign_in = sign_in;
                    if sign_in == device::SignIn::Key {
                        let ssh = crate::files::paths::home().join(".ssh");
                        let key = ["id_ed25519", "id_ecdsa", "id_rsa"].iter().map(|k| ssh.join(k)).find(|p| p.is_file()).unwrap_or_else(|| ssh.join("id_ed25519"));
                        d.key_path = key.display().to_string();
                    }
                    d.jump = jump;
                    if let Err(e) = store.put(&name, &d) {
                        w.say(e);
                    }
                }
            }
            w.dev.reload();
            w.dev.quick.set(None);
            if let Some(p) = &path {
                w.dev.update(&name, |rt| {
                    rt.path = p.clone();
                    rt.dir = device::dir_of(&p);
                });
            }
            Ok((name, path))
        }
        Err(e) => Err(e),
    }
}

pub fn quick_connect(w: Ws, typed: &str) {
    let mut store = Store::load();
    match store.quick_connect(typed) {
        Ok((name, path)) => {
            w.dev.reload();
            w.dev.quick.set(None);
            if let Some(p) = path {
                w.dev.update(&name, |rt| {
                    rt.path = p.clone();
                    rt.dir = device::dir_of(&p);
                });
            }
            open(w, &name);
        }
        Err(e) => w.say(e),
    }
}
