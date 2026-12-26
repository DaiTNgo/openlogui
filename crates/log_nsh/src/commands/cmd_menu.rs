//! A command's menu: the same list for the ⋯ of its Commands tab and for its row in the dock, and Rename….
//! An option chosen here is written to the command's file at once; its tab, if
//! one was opened, follows. A built-in has Shortcut, Pin and Duplicate only.

use super::actions::{rename, set_ask, set_types, whole};
use super::model::{Source, TermCmd};
use crate::commands::{copy, delete, move_into, pinned, set_dialog, sets, toggle_pin};
use crate::kit::*;
use crate::ws::*;
use log_core::device::Kind;
use nsh_core::element::desktop::MenuItem;
use nsh_core::prelude::*;

/// The items after "Run…": Rename…, Move to Set, Shortcut…, Pin, Ask before running, Connection Types, Duplicate, Delete.
pub(crate) fn items(w: Ws, c: &TermCmd) -> Vec<MenuItem> {
    // The dock's rows hold a command without its steps.
    let c = whole(w, c);
    let built = c.from == Source::Built;
    let mut items = Vec::new();
    if !built {
        let x = c.clone();
        items.push(MenuItem::new("Rename…").on_select(move || open_rename(w, &x)));
        items.push(MenuItem::submenu("Move to Set", move_items(w, &c)));
    }
    let key = if c.key.is_empty() { "none".to_string() } else { crate::kit::key_label(&c.key) };
    items.push(MenuItem::new(format!("Shortcut…  {key}")).on_select(move || w.open_settings(log_core::prefs::SetPage::Keymap)));
    items.push(MenuItem::separator());
    let name = c.name.clone();
    items.push(MenuItem::new("Pin to the Terminal").checked(pinned(w, &c.name)).on_select(move || toggle_pin(w, &name)));
    if !built {
        let x = c.clone();
        items.push(MenuItem::new("Ask before running").checked(c.ask).on_select(move || set_ask(w, &x, !x.ask)));
        items.push(MenuItem::submenu("Connection Types", type_items(w, &c)));
    }
    items.push(MenuItem::separator());
    let x = c.clone();
    items.push(MenuItem::new("Duplicate").on_select(move || copy(w, &x)));
    if !built {
        items.push(MenuItem::new("Delete").on_select(move || delete(w, &c)));
    }
    items
}

/// The Sets used here, the command's own ticked, then "New Set…".
fn move_items(w: Ws, c: &TermCmd) -> Vec<MenuItem> {
    let mut to = Vec::new();
    for s in sets(w) {
        let own = c.from.file() == Some(s.file.as_path());
        if !s.here && !own {
            continue;
        }
        let (x, f) = (c.clone(), s.file.clone());
        to.push(MenuItem::new(s.label()).checked(own).on_select(move || move_into(w, &x, &f)));
    }
    let x = c.clone();
    to.push(MenuItem::separator());
    to.push(MenuItem::new("New Set…").on_select(move || set_dialog::open_new(w, Some(x.clone()))));
    to
}

/// SSH and ADB, ticked where it runs; the last one ticked cannot be unticked.
fn type_items(w: Ws, c: &TermCmd) -> Vec<MenuItem> {
    Kind::command_kinds()
        .into_iter()
        .map(|k| {
            let x = c.clone();
            let next = flipped(&c.types, k);
            MenuItem::new(k.label())
                .checked(c.types.is_empty() || c.types.contains(&k))
                .disabled(next.is_none())
                .on_select(move || {
                    if let Some(types) = flipped(&x.types, k) {
                        set_types(w, &x, types);
                    }
                })
        })
        .collect()
}

/// `types` with `k` ticked or unticked; every type ticked is written as none.
/// `None` when `k` is the last one ticked: it stays.
fn flipped(types: &[Kind], k: Kind) -> Option<Vec<Kind>> {
    let offered = Kind::command_kinds();
    let on: Vec<Kind> = offered.iter().copied().filter(|x| types.is_empty() || types.contains(x)).collect();
    if on == [k] {
        return None;
    }
    let next: Vec<Kind> = offered.iter().copied().filter(|x| on.contains(x) != (*x == k)).collect();
    Some(if next == offered { Vec::new() } else { next })
}

// ----- Rename… ------------------------------------------------------------------

fn open_rename(w: Ws, c: &TermCmd) {
    w.cmds.rename_text.set(c.name.clone());
    w.cmds.rename_bad.set(None);
    w.cmds.asked_in.set(untracked(|| w.windows.front()));
    w.cmds.renaming.set(Some(c.clone()));
}

fn back(w: Ws) {
    w.cmds.renaming.set(None);
}

/// Save (Enter): renames, or says why not under the field.
fn confirm(w: Ws) {
    let Some(c) = w.cmds.renaming.get_untracked() else { return };
    match rename(w, &c, &w.cmds.rename_text.get_untracked()) {
        Ok(()) => back(w),
        Err(e) => w.cmds.rename_bad.set(Some(e)),
    }
}

/// The "Rename Command" dialog's layer, in the window `here` (`Ws::windows`; None: the main one).
pub(crate) fn overlay(w: Ws, here: Option<u32>) -> impl IntoElement {
    when(move || w.cmds.renaming.with(|c| c.is_some()) && w.windows.host(w.cmds.asked_in.get()) == here, move || dialog(size::DIALOG_TOP, Scrim::new().inert().backdrop_id("cmd-rename-backdrop"), move || back(w), card(w)))
}

fn card(w: Ws) -> View {
    let value = w.cmds.rename_text;
    // As high as a small button, so that a refusal does not move Cancel and Save.
    let error = view().h(px(size::text_h(size::BTN_SM))).child(message_slot("cmd-rename", move || w.cmds.rename_bad.get(), || None));
    dialog_card(size::DIALOG_SM)
        .test_id("cmd-rename")
        .child(dialog_title("Rename Command"))
        .child(
            field()
                .error_when(move || w.cmds.rename_bad.with(|e| e.is_some()))
                .label("Name")
                .value(value)
                .auto_focus(true)
                .select_text_on_focus(true)
                .on_change(move |s: &str| {
                    value.set(s.to_string());
                    w.cmds.rename_bad.set(None);
                })
                .on_submit(move |s: &str| {
                    value.set(s.to_string());
                    confirm(w)
                })
                .test_id("cmd-rename-name"),
        )
        .child(error)
        .child(dialog_foot(vec![
            btn("Cancel", "cmd-rename-cancel").on_press(move || back(w)),
            btn("Save", "cmd-rename-save").primary(true).on_press(move || confirm(w)),
        ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_connection_type_stays() {
        assert_eq!(flipped(&[], Kind::Ssh), Some(vec![Kind::Adb]));
        assert_eq!(flipped(&[Kind::Adb], Kind::Adb), None);
        assert_eq!(flipped(&[Kind::Adb], Kind::Ssh), Some(Vec::new()));
        assert_eq!(flipped(&[Kind::Telnet], Kind::Ssh), Some(vec![Kind::Ssh]));
    }
}
