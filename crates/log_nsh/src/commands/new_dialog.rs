//! The New Command dialog: Script, Name, Set. Nothing is written until Create.

use super::actions::{add_command, find, free_name, mine, name_for, sets};
use super::model;
use super::store::CmdText;
use super::tab::{shell_warnings, vars_of};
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
    if c.new_open.get_untracked() {
        return;
    }
    c.new_script.set(String::new());
    c.new_name.set(String::new());
    c.new_named.set(false);
    c.new_set.set(set.unwrap_or_else(|| mine(w)));
    c.new_open.set(true);
}

fn close(w: Ws) {
    w.cmds.new_open.set(false);
}

/// The name as Create takes it.
fn typed_name(name: &str) -> String {
    name.trim().trim_start_matches('/').to_string()
}

/// Why the typed name cannot be used (nothing typed says nothing).
fn name_error(w: Ws, name: &str) -> Option<String> {
    let n = typed_name(name);
    if name.trim().is_empty() {
        None
    } else if n.is_empty() || !n.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_') {
        Some("A name is letters, digits, - and _".to_string())
    } else if find(w, &n).is_some() || model::builtins().iter().any(|b| b.name == n) {
        Some(format!("/{n} is already a command"))
    } else {
        None
    }
}

/// There is a script, and a name that can be used.
fn ready(w: Ws) -> bool {
    let c = w.cmds;
    let name = c.new_name.get();
    !c.new_script.with(|s| s.trim().is_empty()) && !typed_name(&name).is_empty() && name_error(w, &name).is_none()
}

/// What the Script field holds now; the Name follows its first word until the Name is typed in.
fn set_script(w: Ws, script: &str) {
    let c = w.cmds;
    c.new_script.set(script.to_string());
    if !c.new_named.get_untracked() {
        let name = if script.trim().is_empty() { String::new() } else { untracked(|| free_name(w, &name_for(script.trim()))) };
        c.new_name.set(name);
    }
}

/// Create (Enter in Name, ⌘/Ctrl+Enter): writes the command once and opens its tab.
fn create(w: Ws) {
    let c = w.cmds;
    if !c.new_open.get_untracked() || !untracked(|| ready(w)) {
        return;
    }
    let script = c.new_script.get_untracked();
    let args = vars_of(&script).iter().map(|v| format!("<{v}>")).collect::<Vec<_>>().join(" ");
    let run = script.lines().map(|l| l.trim_end().to_string()).filter(|l| !l.is_empty()).collect();
    let text = CmdText { name: typed_name(&c.new_name.get_untracked()), args, run, ..CmdText::default() };
    match add_command(w, &c.new_set.get_untracked(), text) {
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
    when(move || c.new_open.get(), move || {
        let always = KeyOptions { when: When::Always, ..KeyOptions::default() };
        on_key_with("mod+enter", always, move |_| create(w));
        dialog_with(
            size::DIALOG_TOP,
            Scrim::new().overlay_id("cmds-new-overlay").backdrop_id("cmds-new-backdrop"),
            move || close(w),
            move || {
                // A slip must not lose what was typed.
                if c.new_script.with_untracked(|s| s.is_empty()) && !c.new_named.get_untracked() {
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
                    c.new_named.set(true);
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
    let set_field = dropdown("Set", "cmds-new-set", choices).value(c.new_set).width(size::NAME_SM_W).on_change(move |f: PathBuf| c.new_set.set(f));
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
            btn("Create", "cmds-new-create").primary(true).disabled(move || !ready(w)).on_press(move || create(w)),
        ]))
}
