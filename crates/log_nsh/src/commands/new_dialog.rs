//! The New Command dialog: Script, Name, Set. Nothing is written until Create.

use super::actions::{add_command, check_name, free_name, mine, name_for, sets};
use super::model::{args_for, vars_of};
use super::state::NewForm;
use super::store::CmdText;
use super::tab::shell_warnings;
use crate::kit::*;
use crate::ws::*;
use nsh_core::keymap::When;
use nsh_core::prelude::*;
use std::path::PathBuf;

/// The lines of the Script field before it grows.
const SCRIPT_ROWS: u32 = 4;

/// New Command…: into the Set file `set` (`None`: My commands).
pub(crate) fn open(w: Ws, set: Option<PathBuf>) {
    let c = w.cmds;
    if c.new_form.with_untracked(|f| f.is_some()) {
        return;
    }
    c.new_script.set(String::new());
    c.new_name.set(String::new());
    c.new_form.set(Some(NewForm { named: false, set: set.unwrap_or_else(|| mine(w)) }));
}

fn close(w: Ws) {
    w.cmds.new_form.set(None);
}

fn named(w: Ws) -> bool {
    w.cmds.new_form.with_untracked(|f| f.as_ref().is_some_and(|f| f.named))
}

/// Changes what the open dialog holds.
fn set_form(w: Ws, change: impl FnOnce(&mut NewForm)) {
    w.cmds.new_form.update(|f| {
        if let Some(f) = f {
            change(f);
        }
    });
}

/// Why the typed name cannot be used (nothing typed says nothing).
fn name_error(w: Ws, name: &str) -> Option<String> {
    if name.trim().is_empty() { None } else { check_name(w, name).err() }
}

/// There is a script, and a name that can be used.
fn ready(w: Ws) -> bool {
    let c = w.cmds;
    !c.new_script.with(|s| s.trim().is_empty()) && check_name(w, &c.new_name.get()).is_ok()
}

/// What the Script field holds now; the Name follows its first word until the Name is typed in.
fn set_script(w: Ws, script: &str) {
    let c = w.cmds;
    c.new_script.set(script.to_string());
    if !named(w) {
        let name = if script.trim().is_empty() { String::new() } else { untracked(|| free_name(w, &name_for(script.trim()))) };
        c.new_name.set(name);
    }
}

/// Create (Enter in Name, ⌘/Ctrl+Enter): writes the command once and opens its tab.
fn create(w: Ws) {
    let c = w.cmds;
    let Some(form) = c.new_form.get_untracked() else { return };
    let script = c.new_script.get_untracked();
    // The file may have changed since it was last looked at.
    crate::commands::reload_now(w);
    let Ok(name) = untracked(|| check_name(w, &c.new_name.get())) else { return };
    if script.trim().is_empty() {
        return;
    }
    let run = script.lines().map(|l| l.trim_end().to_string()).filter(|l| !l.is_empty()).collect();
    let text = CmdText { name, args: args_for(&script, ""), run, ..CmdText::default() };
    match add_command(w, &form.set, text) {
        Ok(()) => close(w),
        Err(e) => w.say(e),
    }
}

/// What is said under the Script: how to write a value, or the ones it takes.
fn script_hint(script: &str) -> SharedString {
    let vars = vars_of(script);
    if vars.is_empty() {
        return SharedString::from("One step per line. Write {name} for a value typed when it runs.");
    }
    SharedString::from(format!("Asks for {} when it runs.", vars.iter().map(|v| format!("{{{v}}}")).collect::<Vec<_>>().join(", ")))
}

/// The dialog's layer.
pub(crate) fn overlay(w: Ws) -> impl IntoElement {
    let c = w.cmds;
    // Open or not: the Set chosen in it does not make it anew.
    let open = computed(move || c.new_form.with(|f| f.is_some()));
    when(move || open.get(), move || {
        let always = KeyOptions { when: When::Always, ..KeyOptions::default() };
        on_key_with("mod+enter", always, move |_| create(w));
        dialog_with(
            size::DIALOG_TOP,
            Scrim::new().overlay_id("cmds-new-overlay").backdrop_id("cmds-new-backdrop"),
            move || close(w),
            move || {
                // A slip must not lose what was typed.
                if c.new_script.with_untracked(|s| s.is_empty()) && !named(w) {
                    close(w);
                }
            },
            untracked(|| card(w)),
        )
    })
}

fn card(w: Ws) -> View {
    let c = w.cmds;
    let (script, name) = (c.new_script, c.new_name);
    let choices = sets(w).into_iter().filter(|s| s.here).map(|s| segment(s.file.clone(), s.label(), format!("cmds-new-set-{}", s.name))).collect();
    let script_field = view()
        .gap_1()
        .child(
            text_area(SCRIPT_ROWS)
                .w_full()
                .label("Script")
                .auto_focus(true)
                .value(script)
                .on_change(move |s: &str| set_script(w, s))
                .test_id("cmds-new-script"),
        )
        .child(note(move || script_hint(&script.get()), NoteTone::Muted).test_id("cmds-new-hint"))
        .child(dynamic(move || shell_warnings(&script.get())));
    let name_field = view()
        .gap_1()
        .child(
            field()
                .w_full()
                .error_when(move || name_error(w, &name.get()).is_some())
                .label("Name")
                .value(name)
                .on_change(move |s: &str| {
                    set_form(w, |f| f.named = true);
                    name.set(s.to_string());
                })
                .submit_behavior(nsh_core::SubmitBehavior::Submit)
                .on_submit(move |s: &str| {
                    name.set(s.to_string());
                    create(w)
                })
                .test_id("cmds-new-name"),
        )
        .child(message_slot("cmds-new-name", move || name_error(w, &name.get()), || None));
    let set_field = dropdown("Set", "cmds-new-set", choices).value(move || c.new_form.with(|f| f.as_ref().map(|f| f.set.clone()).unwrap_or_default())).width(size::NAME_SM_W).on_change(move |f: PathBuf| set_form(w, |x| x.set = f));
    dialog_card(size::DIALOG_MD)
        .test_id("cmds-new-dialog")
        .child(dialog_title("New Command"))
        .child(view().flex_row().child(labelled("Script", script_field).min_w(px(0.0))))
        .child(
            view()
                .flex_row()
                .gap_2p5()
                .child(labelled("Name", name_field).min_w(px(0.0)))
                .child(view().flex_none().flex_row().child(labelled("Set", set_field))),
        )
        .child(dialog_foot(vec![
            btn("Cancel", "cmds-new-cancel").on_press(move || close(w)),
            btn("Create", "cmds-new-create").tip(crate::kit::with_key("Create", &crate::kit::key_label("mod+enter"))).primary(true).disabled(move || !ready(w)).on_press(move || create(w)),
        ]))
}
