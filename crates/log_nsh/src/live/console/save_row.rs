//! "Save as command" on a `!` line of the console: one row right under the line, where it is named and
//! takes lines above it in, and what it was saved as in its place.

use super::{Line, focus};
use super::panel::line_view;
use crate::commands;
use crate::kit::*;
use crate::terminal::{Kind, Ran, joinable, step_of};
use crate::ws::Ws;
use nsh_base::theme;
use nsh_core::keymap::When;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use nsh_icon_lucide::Lucide;
use std::time::Duration;

/// The name field: one of a kind, room for a command's name.
const NAME_W: f32 = 130.0;
/// The wait before the field, made with its row, can take the keyboard focus.
const FOCUS_WAIT: Duration = Duration::from_millis(30);

/// The number of the line being named, if one is.
fn naming(w: Ws) -> Option<u64> {
    w.cmds.saving().filter(|s| s.saved.is_none()).map(|s| s.line)
}

/// The line's shell command, without the `!` that says it is one (another is the shell's own).
fn cmd_of(l: &Line) -> &str {
    l.text.strip_prefix('!').unwrap_or(&l.text).trim()
}

/// The nearest line above those taken that can be saved with the line `id`: one that ended well on the
/// same Device, and that another line can follow.
fn next_above(w: Ws, id: u64) -> Option<u64> {
    let top = w.term.save_added.with(|v| v.iter().copied().min()).unwrap_or(id);
    w.term.lines.with(|v| {
        let typed = |l: &'_ Line| l.typed.as_ref().map(|t| t.id);
        let own = v.iter().rev().find(|l| typed(l) == Some(id))?.typed.as_ref()?;
        let fits = |l: &&Line| l.typed.as_ref().is_some_and(|t| t.id < top && t.ok && t.device == own.device) && savable(l) && joinable(cmd_of(l));
        v.iter().rev().find(fits).and_then(typed)
    })
}

/// The step that does what the line `id` and those added to it did.
fn step(w: Ws, id: u64) -> String {
    let added = w.term.save_added.get_untracked();
    w.term.lines.with_untracked(|v| {
        let ran: Vec<Ran> = v
            .iter()
            .filter_map(|l| l.typed.as_ref().filter(|t| t.id == id || added.contains(&t.id)).map(|t| Ran { text: cmd_of(l), from: t.folder.as_ref(), to: t.ended_in.as_ref() }))
            .collect();
        step_of(&ran)
    })
}

/// Whether `line` can be saved: a `!` line that does something and that the shell could run.
fn savable(l: &Line) -> bool {
    let cmd = cmd_of(l);
    l.kind == Kind::You && l.typed.as_ref().is_some_and(|t| !t.no_command) && !cmd.is_empty() && !only_cd(cmd)
}

/// `cmd` only changes the folder: as a command, which runs on its own, it does nothing.
fn only_cd(cmd: &str) -> bool {
    cmd.split_whitespace().next() == Some("cd") && !cmd.contains([';', '&', '|', '\n', '`']) && !cmd.contains("$(")
}

/// The console line `l`, the `i`th: "Save as command" after it, or its row under it.
pub(super) fn line_with_save(w: Ws, i: usize, l: &Line) -> View {
    let row = line_view(w, i, l);
    let Some(id) = l.typed.as_ref().map(|t| t.id) else { return row };
    let saving = w.cmds.saving();
    match saving.as_ref().filter(|s| s.line == id) {
        Some(s) => {
            let under = match &s.saved {
                None => name_row(w, id),
                Some((file, name)) => saved_row(w, file.clone(), name.clone()),
            };
            let row = if s.saved.is_none() { row.bg(theme().primary_row()).rounded_md() } else { row };
            view().child(row).child(under)
        }
        // Saved with the line whose row is open.
        None if w.term.save_added.with(|v| v.contains(&id)) => row.bg(theme().primary_row()).rounded_md().child(
            remove_btn("Leave this line out", format!("term-save-out-{i}")).in_row().tip("Leave this line out").on_press(move || {
                w.term.save_added.update(|v| v.retain(|x| *x != id));
                w.term.save_field.focus();
            }),
        ),
        // One row at a time: the other lines wait.
        None if savable(l) && saving.as_ref().is_none_or(|s| s.saved.is_some()) => {
            let text = l.text.clone();
            row.child(
                link_btn("Save as command", format!("term-save-{i}"))
                    .on_press(move || open(w, id, &text))
                    .ml_2p5()
                    .tooltip(crate::kit::overlay::tip("Save this line as a command")),
            )
        }
        None => row,
    }
}

fn open(w: Ws, id: u64, text: &str) {
    w.term.save_added.set(Vec::new());
    commands::name_line(w, id, text);
    let f = w.term.save_field;
    let len = w.cmds.saving_name().with_untracked(|n| n.encode_utf16().count()) as u32;
    w.root.run(|| {
        set_timeout(FOCUS_WAIT, move || {
            f.focus();
            // Not `select_all`, which is for text that is no field's.
            f.set_selection(0, len);
        })
    });
}

/// The row goes, and the keyboard focus to the prompt.
fn close(w: Ws) {
    cleared(w);
    focus(w);
}

fn save(w: Ws, id: u64) {
    match commands::save_line(w, &step(w, id)) {
        Some(name) => {
            w.term.save_focused.set(false);
            w.term.save_added.set(Vec::new());
            nsh_core::element::announce_for_accessibility(said(&name));
            focus(w);
        }
        None => w.term.save_field.focus(),
    }
}

fn said(name: &str) -> String {
    format!("Saved. Type /{name} to run it.")
}

/// "Add line above": takes the next one in; the name and the focus in its field stay.
fn add_btn(w: Ws, id: u64) -> impl IntoElement {
    let next = computed(move || next_above(w, id));
    let none = computed(move || next.with(|n| n.is_none()));
    dynamic(move || {
        let b = btn("Add line above", "term-save-add").disabled(none.get());
        let b = if none.get() { b.tip("No earlier line to add") } else { b };
        b.on_press(move || {
            if let Some(n) = next.get_untracked() {
                w.term.save_added.update(|v| v.push(n));
            }
            w.term.save_field.focus();
        })
    })
}

/// `/`, the name, Save, "Add line above", ×; under them why a name was refused.
fn name_row(w: Ws, id: u64) -> View {
    let (name, bad) = (w.cmds.saving_name(), w.cmds.saving_bad());
    let row = view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(mono("/").text_color(theme().muted_foreground))
        .child(
            field()
                .width(NAME_W)
                .label("Command name")
                .error_when(move || bad.with(|e| e.is_some()))
                .value(name)
                .element_ref(&w.term.save_field)
                .on_change(move |s: &str| {
                    name.set(s.to_string());
                    bad.set(None);
                })
                .submit_behavior(nsh_core::SubmitBehavior::Submit)
                .on_submit(move |s: &str| {
                    name.set(s.to_string());
                    save(w, id)
                })
                .on_focus(move || w.term.save_focused.set(true))
                .on_blur(move || w.term.save_focused.set(false))
                .test_id("term-save-name"),
        )
        .child(btn("Save", "term-save-do").primary(true).on_press(move || save(w, id)))
        .child(add_btn(w, id))
        .child(ibtn(Lucide::X, "Cancel", "term-save-x").icon_color(theme().hint()).no_tip().on_press(move || close(w)));
    view().ml_4().mt_1().gap_1().test_id("term-save-form").child(row).child(message_slot("term-save", move || bad.get(), || None))
}

/// What the line was saved as, with Edit and Undo.
fn saved_row(w: Ws, file: std::path::PathBuf, name: String) -> View {
    let (file2, name2) = (file.clone(), name.clone());
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .ml_4()
        .mt_1()
        .test_id("term-saved")
        .child(note_line(said(&name), NoteTone::Muted))
        .child(link_btn("Edit", "term-saved-edit").on_press(move || commands::edit_at(w, &file, &name)))
        .child(link_btn("Undo", "term-saved-undo").on_press(move || {
            commands::unsave(w, &file2, &name2);
            focus(w);
        }))
}

/// Esc in the name field closes its row. ⌘Z in the empty prompt takes back the line just saved: the
/// field, which has nothing to undo, would keep the key.
pub(super) fn keys(w: Ws) -> View {
    let t = w.term;
    let always = KeyOptions { when: When::Always, ..KeyOptions::default() };
    view()
        .child(when(move || t.save_focused.get(), move || {
            on_key_with("escape", always, move |_| close(w));
            view()
        }))
        .child(when(move || t.focused.get() && t.q.with(String::is_empty) && commands::saved_last(w), move || {
            on_key_with("mod+z", always, move |_| w.undo());
            view()
        }))
}

/// Lines were added: the row whose line went is closed, and one that moved up with its line keeps the
/// keyboard focus. Whether a line is being named, which then stays in sight.
pub(super) fn kept(w: Ws) -> bool {
    let Some(id) = untracked(|| naming(w)) else { return false };
    if !w.term.lines.with_untracked(|v| v.iter().any(|l| l.typed.as_ref().is_some_and(|t| t.id == id))) {
        let had_focus = w.term.save_focused.get_untracked();
        cleared(w);
        if had_focus {
            w.root.run(|| focus(w));
        }
        return false;
    }
    // A line that went is not saved: none is that is not seen.
    let gone = |x: &u64| !w.term.lines.with_untracked(|v| v.iter().any(|l| l.typed.as_ref().is_some_and(|t| t.id == *x)));
    if w.term.save_added.with_untracked(|v| v.iter().any(gone)) {
        w.term.save_added.update(|v| v.retain(|x| !gone(x)));
    }
    if w.term.save_focused.get_untracked() {
        let f = w.term.save_field;
        w.root.run(|| set_timeout(FOCUS_WAIT, move || f.focus()));
    }
    true
}

/// The console was emptied: a line being named went, and the prompt has the keyboard focus again.
pub(super) fn emptied(w: Ws) {
    let named = untracked(|| naming(w)).is_some();
    cleared(w);
    if named {
        focus(w);
    }
}

fn cleared(w: Ws) {
    w.term.save_added.set(Vec::new());
    w.term.save_focused.set(false);
    w.cmds.close_saving();
}

#[cfg(test)]
mod tests {
    use super::only_cd;

    #[test]
    fn a_line_that_only_changes_the_folder() {
        assert!(only_cd("cd") && only_cd("cd ~/app") && only_cd("cd  '/srv/my app'"));
        assert!(!only_cd("cd ~/app && ./deploy.sh") && !only_cd("cd /x; ls") && !only_cd("cdk deploy"));
    }
}
