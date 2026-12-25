//! The New Set and Edit Set dialogs.

use super::actions::{change, find, move_into, project_root, set_name_ok, set_taken};
use super::cmds::add_set;
use super::model::{self, CmdSet, SetKind};
use super::state::SetForm;
use super::store;
use crate::command::ctx::Ctx;
use crate::kit::*;
use crate::ws::*;
use log_core::device::Device;
use nsh_core::prelude::*;
use serde_json::json;
use std::path::PathBuf;

/// Over this many rows the Devices scroll.
const SCROLLS_OVER: usize = 6;

/// New Set…: `for_cmd`, the command that moves into it once made (Move to Set › New Set…).
pub(crate) fn open_new(w: Ws, for_cmd: Option<String>) {
    if let Err(e) = project_root(w) {
        return w.say(e);
    }
    let c = w.cmds;
    c.set_name.set(String::new());
    c.set_only.set(false);
    c.set_devs.set(Vec::new());
    c.set_projects.set(Vec::new());
    c.set_form.set(Some(SetForm { edit: None, for_cmd }));
}

/// Edit Set….
pub(crate) fn open_edit(w: Ws, s: &CmdSet) {
    let c = w.cmds;
    c.set_name.set(String::new());
    c.set_only.set(!s.devices.is_empty());
    c.set_devs.set(s.devices.clone());
    c.set_projects.set(s.projects.clone());
    c.set_form.set(Some(SetForm { edit: Some(s.clone()), for_cmd: None }));
}

fn close(w: Ws) {
    w.cmds.set_form.set(None);
}

/// The Devices chosen: none is every Device.
fn chosen(w: Ws) -> Vec<String> {
    if w.cmds.set_only.get() { w.cmds.set_devs.get() } else { Vec::new() }
}

/// Why the typed name of a new Set cannot be used (nothing typed says nothing).
fn name_error(w: Ws, name: &str) -> Option<String> {
    let n = name.trim();
    if n.is_empty() {
        None
    } else if !set_name_ok(n) {
        Some("Letters, digits, spaces, - _ and . (not first) only".to_string())
    } else if set_taken(w, n) {
        Some(format!("You have a Set named {n} already"))
    } else {
        None
    }
}

/// Whether Create Set / Save can be pressed.
fn ready(w: Ws) -> bool {
    let c = w.cmds;
    if c.set_only.get() && c.set_devs.with(|d| d.is_empty()) {
        return false;
    }
    if c.set_form.with(|f| f.as_ref().is_some_and(|f| f.edit.is_some())) {
        return true;
    }
    let name = c.set_name.get();
    !name.trim().is_empty() && name_error(w, &name).is_none()
}

/// Whether anything is not as the dialog opened.
fn changed(w: Ws) -> bool {
    let c = w.cmds;
    let Some(form) = c.set_form.get_untracked() else { return false };
    match form.edit {
        Some(s) => untracked(|| chosen(w)) != s.devices || c.set_projects.get_untracked() != s.projects || c.set_only.get_untracked() == s.devices.is_empty(),
        None => !c.set_name.with_untracked(|n| n.is_empty()) || c.set_only.get_untracked() || !c.set_devs.with_untracked(|d| d.is_empty()),
    }
}

/// Create Set, or Save (and Enter in Name).
fn confirm(w: Ws) {
    let c = w.cmds;
    let Some(form) = c.set_form.get_untracked() else { return };
    if !untracked(|| ready(w)) {
        return;
    }
    let devs = untracked(|| chosen(w));
    match form.edit {
        None => create(w, devs, form.for_cmd),
        Some(s) => save(w, &s, devs),
    }
}

/// The same run as "Commands: Add Set…" with the name and Devices given; then
/// the command that asked for the Set moves into it.
fn create(w: Ws, devs: Vec<String>, for_cmd: Option<String>) {
    let name = w.cmds.set_name.get_untracked().trim().to_string();
    match add_set(&Ctx::shown(w).with_args(json!({ "name": name, "devices": devs }))) {
        Ok(_) => {
            close(w);
            if let Some(cmd) = for_cmd.and_then(|n| find(w, &n)) {
                move_into(w, &cmd, &model::sets_dir().join(format!("{name}.toml")));
            }
        }
        Err(e) => w.say(e),
    }
}

/// Save: the Devices and, for a named Set, the Projects, as one step of ⌘Z.
fn save(w: Ws, s: &CmdSet, devs: Vec<String>) {
    let projects = (s.kind == SetKind::Named).then(|| w.cmds.set_projects.get_untracked());
    if devs != s.devices || projects.as_ref().is_some_and(|p| *p != s.projects) {
        let f = s.file.clone();
        if !change(w, &[&s.file], format!("Saved {}", s.label()), || store::set_meta(&f, projects.as_deref(), Some(&devs))) {
            return;
        }
    }
    close(w);
}

/// The dialog's layer.
pub(crate) fn overlay(w: Ws) -> impl IntoElement {
    let c = w.cmds;
    when(move || c.set_form.with(|f| f.is_some()), move || {
        dialog_with(
            size::DIALOG_TOP,
            Scrim::new().overlay_id("cmds-set-overlay").backdrop_id("cmds-set-backdrop"),
            move || close(w),
            move || {
                // A slip must not lose a change: only an untouched dialog closes on the backdrop.
                if !changed(w) {
                    close(w);
                }
            },
            untracked(|| card(w)),
        )
    })
}

fn card(w: Ws) -> View {
    let c = w.cmds;
    let Some(form) = c.set_form.get_untracked() else { return view() };
    let title = match &form.edit {
        None => "New Set".to_string(),
        Some(s) => format!("Edit {}", s.label()),
    };
    let mut card = dialog_card(size::DIALOG_MD).test_id("cmds-set-dialog").child(dialog_title(title));
    if form.edit.is_none() {
        card = card.child(name_field(w));
    }
    if let Some(n) = &form.for_cmd {
        card = card.child(note(format!("/{n} moves into it."), NoteTone::Muted).test_id("cmds-set-moves"));
    }
    card = card.child(runs_on(w, form.edit.as_ref()));
    if let Some(s) = form.edit.as_ref().filter(|s| s.kind == SetKind::Named) {
        card = card.child(used_in(w, s));
    }
    let (label, id) = if form.edit.is_none() { ("Create Set", "cmds-set-create") } else { ("Save", "cmds-set-save") };
    card.child(dialog_foot(vec![
        btn("Cancel", "cmds-set-cancel").on_press(move || close(w)),
        btn(label, id).primary(true).disabled(move || !ready(w)).on_press(move || confirm(w)),
    ]))
}

fn name_field(w: Ws) -> View {
    let name = w.cmds.set_name;
    let input = view()
        .gap_1()
        .child(
            field()
                .words()
                .w_full()
                .placeholder("prod-ops")
                .error_when(move || name_error(w, &name.get()).is_some())
                .label("Name")
                .value(name)
                .auto_focus(true)
                .on_change(move |s: &str| name.set(s.to_string()))
                .submit_behavior(nsh_core::SubmitBehavior::Submit)
                .on_submit(move |s: &str| {
                    name.set(s.to_string());
                    confirm(w)
                })
                .test_id("cmds-set-name"),
        )
        .child(message_slot("cmds-set-name", move || name_error(w, &name.get()), || None));
    view().flex_row().child(labelled("Name", input).min_w(px(0.0)))
}

/// Adds or takes `x` of a ticked list.
fn flip<T: PartialEq + Clone + 'static>(list: Signal<Vec<T>>, x: &T) {
    list.update(|v| match v.iter().position(|y| y == x) {
        Some(i) => {
            v.remove(i);
        }
        None => v.push(x.clone()),
    });
}

/// Why a name the Set holds is not one of the Devices offered.
fn why_not_offered(w: Ws, x: &str) -> String {
    if x.starts_with('#') {
        return "a tag written in the file".to_string();
    }
    match w.dev.get(x) {
        Some(d) => format!("{} runs no commands", d.kind.label()),
        None => "not a saved Device".to_string(),
    }
}

/// "Every Device" or "Only these": the saved Devices that run commands, and
/// what the Set already names and they do not offer.
fn runs_on(w: Ws, s: Option<&CmdSet>) -> View {
    let c = w.cmds;
    let devs: Vec<Device> = w.dev.list().get_untracked().into_iter().filter(|d| d.kind.runs_commands()).collect();
    let mut rows: Vec<(String, Option<String>)> = Vec::new();
    for x in s.map(|s| s.devices.clone()).unwrap_or_default() {
        if !devs.iter().any(|d| d.name == x) {
            let why = untracked(|| why_not_offered(w, &x));
            rows.push((x, Some(why)));
        }
    }
    rows.extend(devs.into_iter().map(|d| (d.name, None)));
    let choice = segments("Runs on", vec![segment(false, "Every Device", "cmds-runs-every"), segment(true, "Only these", "cmds-runs-only")])
        .value(c.set_only)
        .on_change(move |v: bool| c.set_only.set(v));
    let list = move || {
        if !c.set_only.get() {
            return view();
        }
        let mut list = view().p_1();
        if rows.is_empty() {
            list = list.child(note("No saved SSH or ADB Device yet.", NoteTone::Hint).mx_2().my_1());
        }
        for (name, why) in rows.clone() {
            let (at, x) = (name.clone(), name.clone());
            let mut content = view().flex_1().min_w(px(0.0)).flex_row().items_center().gap_2().child(ui(name.clone()).flex_1().min_w(px(0.0)).truncate());
            if let Some(why) = why {
                content = content.child(note(why, NoteTone::Muted));
            }
            list = list.child(
                checkbox(name.clone(), format!("cmds-set-dev-{name}"))
                    .checked(move || c.set_devs.with(|d| d.contains(&at)))
                    .label(content)
                    .row(RowSize::Medium)
                    .on_change(move |_| flip(c.set_devs, &x)),
            );
        }
        // A long list scrolls at a height of its own: a scroll with only a most height collapses.
        let list = if rows.len() > SCROLLS_OVER { view().child(scroll().h(px(size::NAME_W)).child(list)) } else { list };
        view().child(compact_card().test_id("cmds-set-devices").child(list))
    };
    view().flex_row().child(labelled("Runs on", view().gap_1p5().child(choice).child(dynamic(list))).min_w(px(0.0)))
}

/// The Projects a named Set is used in, this one marked.
fn used_in(w: Ws, s: &CmdSet) -> View {
    let c = w.cmds;
    let root = project_root(w).ok();
    let mut all: Vec<PathBuf> = s.projects.clone();
    if let Some(r) = &root {
        if !all.contains(r) {
            all.insert(0, r.clone());
        }
    }
    let mut list = view();
    for p in all {
        let shown = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let shown = if root.as_ref() == Some(&p) { format!("{shown} (this Project)") } else { shown };
        let (at, x) = (p.clone(), p.clone());
        list = list.child(
            checkbox(shown.clone(), format!("cmds-set-project-{}", p.display()))
                .checked(move || c.set_projects.with(|v| v.contains(&at)))
                .label(ui(shown).flex_1().min_w(px(0.0)).truncate())
                .row(RowSize::Medium)
                .on_change(move |_| flip(c.set_projects, &x))
                .tooltip(crate::kit::overlay::tip(p.display().to_string())),
        );
    }
    view().flex_row().child(labelled("Used in Projects", list).min_w(px(0.0)))
}
