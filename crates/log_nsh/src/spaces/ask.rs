//! What the Log Spaces menu asks before it acts: a new name (Rename…, for a
//! Log Space or one of its files). A small card over the window: Enter does
//! it, Esc or a click outside cancels. (Remove Log Space asks nothing: it
//! says what it did, with Undo.) The other question: "Use ‹format› for every
//! file?", after a Log Format was chosen for a Log Space of several files
//! whose files read alone with other formats; there Enter, Esc and a click
//! outside all keep those formats, and only its second button writes. And
//! "End the shell and `command`?", for Close on a Log Terminal whose command
//! runs.

use crate::spaces::actions::Target;
use crate::command::ctx::Ctx;
use crate::kit::*;
use crate::ws::*;
use log_core::log_format::FormatChoice;
use nsh_core::keymap::When;
use nsh_core::prelude::*;
use serde_json::json;

/// What is being asked.
#[derive(Clone, PartialEq, Debug)]
pub enum Ask {
    Rename(Target),
    /// A Log Format was chosen for the Log Space `id` (already applied to it)
    /// while some of its files read alone with another one: `files` are
    /// those files, each with the name of the format it reads with. Asks
    /// whether to use `choice` for every file too.
    EveryFile { id: u64, choice: FormatChoice, files: Vec<(String, String)> },
    /// Close Log Terminal while `command` runs in the Terminal Log Space `id`.
    CloseTerminal { id: u64, command: String },
}

/// How many files the EveryFile card lists before "and N more".
const EVERY_FILE_LISTED: usize = 3;

/// The Log Spaces menu's questions: one field of [`Ws`].
#[derive(Clone, Copy)]
pub struct SpaceAsk {
    pub(in crate::spaces) ask: Signal<Option<Ask>>,
    /// The name typed (Rename…).
    pub(in crate::spaces) text: Signal<String>,
    field: ElementRef,
}

impl Default for SpaceAsk {
    fn default() -> Self {
        Self::new()
    }
}

impl SpaceAsk {
    pub fn new() -> Self {
        SpaceAsk { ask: signal(None), text: signal(String::new()), field: element_ref() }
    }
}

/// The name a Rename… starts with: the Log Space's, or the file's.
fn current_name(w: Ws, t: Target) -> Option<String> {
    let id = match t {
        Target::Space(id) | Target::File(id, _) => id,
    };
    w.spaces.with_untracked(|v| {
        let e = v.iter().find(|e| e.id == id)?;
        match t {
            Target::Space(_) => Some(e.name.clone()),
            Target::File(_, i) => e.loaded.as_ref().map_or_else(|| e.names.get(i).cloned(), |sp| sp.files.get(i).map(|f| f.name.clone())),
        }
    })
}

/// Rename…: asks for the new name of `t`.
pub fn rename(w: Ws, t: Target) {
    let Some(name) = current_name(w, t) else { return };
    w.ask.text.set(name);
    w.ask.ask.set(Some(Ask::Rename(t)));
}

/// "Use ‹format› for every file?": asks whether `choice`, just applied to the
/// Log Space `id`, is also each of `files`' (name, format it reads with now)
/// own. Nothing to ask when `files` is empty.
pub fn every_file(w: Ws, id: u64, choice: FormatChoice, files: Vec<(String, String)>) {
    if files.is_empty() {
        return;
    }
    w.ask.ask.set(Some(Ask::EveryFile { id, choice, files }));
}

/// The name of the format `choice` names: the library's, or "Auto-detect".
fn choice_name(choice: &FormatChoice) -> String {
    let lib = crate::formats::library();
    choice.format(&lib).map_or_else(|| "Auto-detect".to_string(), |f| f.name.clone())
}

/// "End the shell and `command`?", asked by Close while a command runs.
pub fn close_terminal(w: Ws, id: u64, command: String) {
    w.ask.ask.set(Some(Ask::CloseTerminal { id, command }));
}

fn cancel(w: Ws) {
    w.ask.ask.set(None);
}

/// "Use ‹format› for every file": the only way an EveryFile card writes anything.
fn use_every(w: Ws, runs: Runs) {
    let Some(Ask::EveryFile { id, choice, .. }) = w.ask.ask.get_untracked() else { return };
    w.ask.ask.set(None);
    (runs.every)(w, id, choice);
}

/// Does what is asked. (An EveryFile card has nothing to confirm: Enter keeps
/// the files' formats, like Esc.)
fn confirm(w: Ws, runs: Runs) {
    let Some(a) = w.ask.ask.get_untracked() else { return };
    w.ask.ask.set(None);
    match a {
        Ask::EveryFile { .. } => {}
        Ask::CloseTerminal { id, .. } => crate::live::terminal::close_now(w, id),
        Ask::Rename(t) => {
            let new = w.ask.text.get_untracked().trim().to_string();
            if new.is_empty() || Some(&new) == current_name(w, t).as_ref() {
                return;
            }
            // The same run as "Log Space: Rename…" with the name typed.
            let (space, file) = match t {
                Target::Space(id) => (id, None),
                Target::File(id, i) => (id, Some(i)),
            };
            let _ = (runs.rename)(&Ctx::shown(w).with_args(json!({ "space": space, "file": file, "name": new })));
        }
    }
}

/// What the cards run that a Live Log Space also takes part in, passed in by the
/// window (`live` is above this folder): the Rename… Command, and "Use ‹format› for every file".
#[derive(Clone, Copy)]
pub struct Runs {
    pub rename: fn(&Ctx) -> Result<serde_json::Value, String>,
    pub every: fn(Ws, u64, FormatChoice),
}

pub fn overlay(w: Ws, runs: Runs) -> impl IntoElement {
    let a = w.ask;
    when(move || a.ask.with(|x| x.is_some()), move || {
        let always = KeyOptions { when: When::Always, ..KeyOptions::default() };
        let ask = a.ask.get_untracked();
        let (title, body, go, danger): (String, Option<String>, &str, bool) = match &ask {
            Some(Ask::Rename(Target::Space(_))) => ("Rename Log Space".into(), None, "Rename", false),
            Some(Ask::Rename(Target::File(..))) => ("Rename file in this Log Space".into(), Some("Only its name here changes; the file on disk keeps its name.".into()), "Rename", false),
            Some(Ask::EveryFile { choice, .. }) => (format!("Use {} for every file?", choice_name(choice)), None, "", false),
            Some(Ask::CloseTerminal { command, .. }) => (format!("End the shell and `{command}`?"), None, "Close", true),
            None => (String::new(), None, "", false),
        };
        let renaming = matches!(ask, Some(Ask::Rename(_)));
        let mut card = dialog_card(size::DIALOG_MD)
            .test_id("space-ask")
            .on_press(|| {})
            .child(dialog_title(title));
        if let Some(b) = body {
            card = card.child(note(b, NoteTone::Muted));
        }
        if renaming {
            card = card.child(
                field()
                    .words()
                    .label("New name")
                    .auto_focus(true)
                    .value(a.text)
                    .on_change(move |s: &str| a.text.set(s.to_string()))
                    .on_submit(move |_: &str| confirm(w, runs))
                    .element_ref(&a.field)
                    .test_id("space-ask-input"),
            );
        }
        if let Some(Ask::EveryFile { choice, files, .. }) = &ask {
            // Up to three files with the format each reads with, then "and N more".
            for (i, (file, format)) in files.iter().take(EVERY_FILE_LISTED).enumerate() {
                card = card.child(note_line(format!("{file} — {format}"), NoteTone::Muted).test_id(&format!("space-ask-file-{i}")));
            }
            if files.len() > EVERY_FILE_LISTED {
                card = card.child(note_line(format!("and {} more", files.len() - EVERY_FILE_LISTED), NoteTone::Hint).test_id("space-ask-more"));
            }
            // Enter, Esc and a click outside keep the files' formats: "Keep
            // their formats" is the default; only the other button writes.
            on_key_with("enter", always, move |_| cancel(w));
            card = card.child(
                dialog_foot(vec![
                    btn("Keep their formats", "space-ask-keep").primary(true).on_press(move || cancel(w)),
                    btn(format!("Use {} for every file", choice_name(choice)), "space-ask-every").on_press(move || use_every(w, runs)),
                ])
                .flex_wrap(),
            );
            return dialog(size::DIALOG_TOP, Scrim::new().backdrop_id("space-ask-backdrop"), move || cancel(w), card);
        }
        let go_btn = btn(go, "space-ask-go")
            .primary(true)
            .tone(if danger { BtnTone::Danger } else { BtnTone::Accent })
            .on_press(move || confirm(w, runs));
        card = card.child(dialog_foot(vec![btn("Cancel", "space-ask-cancel").on_press(move || cancel(w)), go_btn]));
        if !renaming {
            on_key_with("enter", always, move |_| confirm(w, runs));
        }
        dialog(size::DIALOG_TOP, Scrim::new().backdrop_id("space-ask-backdrop"), move || cancel(w), card)
    })
}
