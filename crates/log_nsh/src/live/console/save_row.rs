//! "Save as command" on a `!` line of the console: one row right under the line, where it is named, and
//! what it was saved as in its place.

use super::{Line, focus};
use super::panel::line_view;
use crate::commands;
use crate::kit::*;
use crate::terminal::{Kind, step_in};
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

/// Whether `line` can be saved: a `!` line that does something and that the shell could run.
fn savable(l: &Line) -> bool {
    let cmd = l.text.trim_start_matches('!').trim();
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
                None => name_row(w, step_in(l.typed.as_ref().and_then(|t| t.folder.as_ref()), l.text.trim_start_matches('!').trim())),
                Some((file, name)) => saved_row(w, file.clone(), name.clone()),
            };
            let row = if s.saved.is_none() { row.bg(theme().primary_row()).rounded_md() } else { row };
            view().child(row).child(under)
        }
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
    commands::name_line(w, id, text);
    let f = w.term.save_field;
    w.root.run(|| {
        set_timeout(FOCUS_WAIT, move || {
            f.focus();
            f.select_all();
        })
    });
}

/// The row goes, and the keyboard focus to the prompt.
fn close(w: Ws) {
    w.term.save_focused.set(false);
    w.cmds.close_saving();
    focus(w);
}

fn save(w: Ws, run: &str) {
    match commands::save_line(w, run) {
        Some(name) => {
            w.term.save_focused.set(false);
            nsh_core::element::announce_for_accessibility(said(&name));
            focus(w);
        }
        None => w.term.save_field.focus(),
    }
}

fn said(name: &str) -> String {
    format!("Saved. Type /{name} to run it.")
}

/// `/`, the name, Save, ×; under them why a name was refused.
fn name_row(w: Ws, run: String) -> View {
    let (name, bad) = (w.cmds.saving_name(), w.cmds.saving_bad());
    let run2 = run.clone();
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
                    save(w, &run)
                })
                .on_focus(move || w.term.save_focused.set(true))
                .on_blur(move || w.term.save_focused.set(false))
                .test_id("term-save-name"),
        )
        .child(btn("Save", "term-save-do").primary(true).on_press(move || save(w, &run2)))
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
        cleared(w);
        return false;
    }
    if w.term.save_focused.get_untracked() {
        let f = w.term.save_field;
        w.root.run(|| set_timeout(FOCUS_WAIT, move || f.focus()));
    }
    true
}

/// The console was emptied.
pub(super) fn cleared(w: Ws) {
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
