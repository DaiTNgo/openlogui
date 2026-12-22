//! "Name this Device", which Add opens before it writes, and "Rename Device", the head of Device
//! Settings' Rename…: the Name field, filled and selected. A name already taken is said under it,
//! with the free one to use. Add's also asks Tags and whether agents may use the Device; both are
//! edits of the draft, so Back keeps them.

use super::settings::{self, ADDING};
use super::{Naming, add_dialog};
use crate::files::picker::DIALOG_TOP;
use crate::kit::*;
use crate::ws::*;
use log_core::device::Store;
use nsh_core::prelude::*;

/// Opens the dialog with `initial` in the field: `rename` is the saved Device renamed, None the
/// one being added.
pub(super) fn open(w: Ws, rename: Option<String>, initial: String) {
    w.dev.name_text.set(initial.clone());
    w.dev.name_error.set(None);
    w.dev.naming.set(Some(Naming { rename, initial }));
}

/// Rename… of the saved Device `name`.
pub(super) fn rename(w: Ws, name: &str) {
    open(w, Some(name.to_string()), name.to_string());
}

/// Back, Cancel and Esc: the dialog goes. In Add Device, a name typed stays with the draft.
pub(crate) fn back(w: Ws) {
    let Some(n) = w.dev.naming.get_untracked() else { return };
    w.dev.naming.set(None);
    let typed = w.dev.name_text.get_untracked().trim().to_string();
    if n.rename.is_none() && typed != n.initial {
        settings::edit(w, ADDING, |d| d.name = typed);
    }
}

fn refuse(w: Ws, why: String, free: Option<String>) {
    w.dev.name_error.set(Some((why, free)));
}

/// Save (Enter): writes the Device under the name in the field.
pub(crate) fn confirm(w: Ws) {
    let Some(n) = w.dev.naming.get_untracked() else { return };
    let name = w.dev.name_text.get_untracked().trim().to_string();
    if name.is_empty() {
        return refuse(w, "A Device needs a name".to_string(), None);
    }
    if n.rename.as_deref() != Some(name.as_str()) {
        let free = Store::load().free_name(&name);
        if free != name {
            return refuse(w, format!("A Device is already called {name}"), Some(free));
        }
    }
    let done = match &n.rename {
        None => add_dialog::save(w, &name),
        Some(old) => write_rename(w, old, &name),
    };
    if let Err(e) = done {
        refuse(w, e, None);
    }
}

/// Renames the saved Device `old` (its tab follows); what its form holds unsaved stays unsaved.
fn write_rename(w: Ws, old: &str, name: &str) -> Result<(), String> {
    if old == name {
        w.dev.naming.set(None);
        return Ok(());
    }
    let Some(mut d) = w.dev.get(old) else { return Err(format!("{old} is not a saved Device any more")) };
    d.name = name.to_string();
    let draft = w.dev.drafts.with_untracked(|m| m.get(old).cloned());
    w.dev.drafts.update(|m| {
        m.remove(old);
    });
    let saved = super::cmds::save_device(w, old, &d, false);
    if let Some(mut draft) = draft {
        let key = if saved.is_ok() {
            draft.name = name.to_string();
            name
        } else {
            old
        };
        w.dev.drafts.update(|m| {
            m.insert(key.to_string(), draft);
        });
    }
    saved?;
    w.dev.naming.set(None);
    w.say(format!("Renamed {old} to {name}"));
    Ok(())
}

/// The dialog's layer, mounted over the Add Device card's.
pub(crate) fn overlay(w: Ws) -> impl IntoElement {
    when(move || w.dev.naming.with(|n| n.is_some()), move || dialog(DIALOG_TOP, Scrim::new().inert().backdrop_id("name-dialog-backdrop"), move || back(w), card(w)))
}

fn card(w: Ws) -> View {
    let renaming = w.dev.naming.with_untracked(|n| n.as_ref().is_some_and(|n| n.rename.is_some()));
    let value = w.dev.name_text;
    let free = dynamic(move || match w.dev.name_error.get().and_then(|(_, free)| free) {
        None => view(),
        Some(free) => link_btn(format!("Use {free}"), "name-dialog-use-free").on_press(move || {
            value.set(free.clone());
            w.dev.name_error.set(None);
        }),
    });
    // As high as the button, so that a refusal does not move Back and Save.
    let error = view()
        .flex_row()
        .items_center()
        .gap_2()
        .h(px(size::BTN_SM))
        .child(view().flex_1().min_w(px(0.0)).child(message_slot("name-dialog", move || w.dev.name_error.with(|e| e.as_ref().map(|(why, _)| why.clone())), || None)))
        .child(view().flex_none().child(free));
    dialog_card(size::DIALOG_SM)
        .test_id("name-dialog")
        .child(dialog_title(if renaming { "Rename Device" } else { "Name this Device" }))
        .child(
            field()
                .words()
                .error_when(move || w.dev.name_error.with(|e| e.is_some()))
                .label("Name")
                .value(value)
                .auto_focus(true)
                .select_text_on_focus(true)
                .on_change(move |s: &str| {
                    value.set(s.to_string());
                    w.dev.name_error.set(None);
                })
                .on_submit(move |s: &str| {
                    value.set(s.to_string());
                    confirm(w)
                })
                .test_id("set-name"),
        )
        .child(error)
        .children((!renaming).then(|| view().child(settings::tags_and_agents(w, w.dev.tag_text))))
        .child(dialog_foot(vec![
            btn(if renaming { "Cancel" } else { "Back" }, "name-dialog-back").on_press(move || back(w)),
            btn("Save", "name-dialog-save").primary(true).on_press(move || confirm(w)),
        ]))
}
