//! What the Log Spaces menu asks before it acts: a new name (Rename…, for a
//! Log Space or one of its files). The name is edited in place: Enter or a
//! click outside keeps the new one, Esc the old. (Remove Log Space asks nothing: it
//! says what it did, with Undo.) The other question: "Use ‹format› for every
//! file?", after a Log Format was chosen for a Log Space of several files
//! whose files read alone with other formats; there Enter, Esc and a click
//! outside all keep those formats, and only its second button writes.

use crate::spaces::actions::Target;
use crate::command::ctx::Ctx;
use crate::kit::*;
use crate::kit::overlay::{hint_at, question_at, question_card};
use crate::ws::*;
use log_core::log_format::FormatChoice;
use nsh_core::keymap::When;
use nsh_core::overlay::{Align, Placement};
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
}

/// What renaming a file of a Log Space does not do.
const FILE_NAME_HINT: &str = "Only its name here changes; the file on disk keeps its name.";

/// Where the question shows: at what the user pressed, so the eyes stay there (ADR-0054).
#[derive(Clone, Copy)]
pub enum Place {
    /// At the row of the Log Space or file in the sidebar, which draws it ([`every_file_at`], [`rename_in_row`]).
    Row,
    /// At the name in the title bar, which draws it ([`every_file_at`], [`rename_field`]).
    Title,
    /// Hung from this control, above it.
    At(ElementRef),
    /// A dialog in the window: asked from the Command Palette or a Shortcut.
    Window,
}

impl PartialEq for Place {
    /// Two controls are never the same place: a signal is told of each.
    fn eq(&self, other: &Self) -> bool {
        matches!((self, other), (Place::Row, Place::Row) | (Place::Title, Place::Title) | (Place::Window, Place::Window))
    }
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
    at: Signal<Place>,
    /// What the change already made says once an EveryFile question is answered "keep".
    said: Signal<String>,
    /// What was renamed last, and where: that place takes the keyboard focus back.
    back: Signal<Option<(Target, Place)>>,
}

impl Default for SpaceAsk {
    fn default() -> Self {
        Self::new()
    }
}

impl SpaceAsk {
    pub fn new() -> Self {
        SpaceAsk { ask: signal(None), text: signal(String::new()), field: element_ref(), at: signal(Place::Window), said: signal(String::new()), back: signal(None) }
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

/// Rename…: asks for the new name of `t`: in place of the name (`Place::Row`, `Place::Title`), or in a dialog.
pub fn rename(w: Ws, t: Target, at: Place) {
    let Some(name) = current_name(w, t) else { return };
    w.ask.text.set(name);
    w.ask.at.set(at);
    w.ask.back.set(None);
    w.ask.ask.set(Some(Ask::Rename(t)));
}

/// "Use ‹format› for every file?": asks whether `choice`, just applied to the
/// Log Space `id`, is also each of `files`' (name, format it reads with now)
/// own. Nothing to ask when `files` is empty. `said` is the note of the change already made: it shows
/// once the user keeps the files' formats, not while the question is open.
pub fn every_file(w: Ws, id: u64, choice: FormatChoice, files: Vec<(String, String)>, at: Place, said: String) {
    if files.is_empty() {
        return;
    }
    w.ask.at.set(at);
    w.ask.said.set(said);
    w.ask.ask.set(Some(Ask::EveryFile { id, choice, files }));
}

/// The name of the format `choice` names: the library's, or "Auto-detect".
fn choice_name(choice: &FormatChoice) -> String {
    let lib = crate::formats::library();
    choice.format(&lib).map_or_else(|| "Auto-detect".to_string(), |f| f.name.clone())
}

fn cancel(w: Ws) {
    w.ask.ask.set(None);
}

/// "Keep their formats".
fn keep(w: Ws, runs: Runs) {
    let Some(Ask::EveryFile { id, .. }) = w.ask.ask.get_untracked() else { return };
    w.ask.ask.set(None);
    (runs.kept)(w, id, w.ask.said.get_untracked());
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
    /// The files keep their formats: says the note of the Log Space's own change.
    pub kept: fn(Ws, u64, String),
}

/// Whether the name of `t` at `at` (its row, the title bar) is the field of its new name now. Tracked.
pub fn renamed_here(w: Ws, t: Target, at: Place) -> bool {
    w.ask.at.get() == at && w.ask.ask.with(|a| *a == Some(Ask::Rename(t)))
}

/// The field over the name in the row of `t` while it is renamed: the row keeps its height and what it shows.
/// `name_at` is where the name starts in the row, `anchor` the row.
pub fn rename_in_row(w: Ws, runs: Runs, t: Target, name_at: f32, anchor: ElementRef) -> View {
    view()
        .absolute()
        .left(px(name_at - sp::XS))
        .right(px(size::BTN_XS + sp::SM))
        .top(px(0.0))
        .bottom(px(0.0))
        .justify_center()
        .pointer_events(PointerEvents::BoxNone)
        .child(when(move || renamed_here(w, t, Place::Row), move || rename_field(w, runs, t, Place::Row, anchor)))
}

/// The field of the new name of `t`, put where its name is at `at` while [`renamed_here`]. Enter keeps the name and
/// so does a press elsewhere, as in Device Files; Esc puts the old one back. A file's hint hangs under `anchor`.
pub fn rename_field(w: Ws, runs: Runs, t: Target, at: Place, anchor: ElementRef) -> View {
    let done = move |keep: bool| {
        w.ask.back.set(Some((t, at)));
        if keep { confirm(w, runs) } else { cancel(w) }
    };
    on_key_with("escape", KeyOptions { when: When::Always, ..KeyOptions::default() }, move |_| done(false));
    let text = w.ask.text;
    // The row may be made again under the field (a Live Log Space reconnects): what was typed stays, and its
    // going is not a press elsewhere.
    let gone = std::rc::Rc::new(std::cell::Cell::new(false));
    cleanup({
        let gone = gone.clone();
        move || gone.set(true)
    });
    let untouched = untracked(|| current_name(w, t)) == Some(text.get_untracked());
    let file = matches!(t, Target::File(..));
    let input = field()
        .words()
        .sized(FieldSize::Small)
        .label("New name: Enter saves, Esc cancels")
        .auto_focus(true)
        .select_text_on_focus(untouched)
        .value(text)
        .on_change(move |s: &str| text.set(s.to_string()))
        .on_submit(move |_: &str| done(true))
        .on_blur(move || {
            if !gone.get() && untracked(|| renamed_here(w, t, at)) {
                confirm(w, runs);
            }
        })
        .test_id("space-ask-input");
    view().child(input).children(file.then(|| hint_at(&anchor, "space-ask-hint", FILE_NAME_HINT, move || done(false))))
}

/// Gives `el`, where the name of `t` is at `at`, the focus it had before the name was edited.
pub fn focus_after_rename(w: Ws, t: Target, at: Place, el: ElementRef) {
    effect(move || {
        if w.ask.back.get() == Some((t, at)) && w.ask.ask.with(|a| a.is_none()) {
            set_timeout(std::time::Duration::from_millis(30), move || {
                if w.ask.back.get_untracked() == Some((t, at)) {
                    el.focus();
                    // Once: made again later (another tab, a Live reconnect), it takes no focus.
                    w.ask.back.set(None);
                }
            });
        }
    });
}

/// The files of an EveryFile question, each with the format it reads with: up to three, then "and N more".
fn every_lines(files: &[(String, String)]) -> Vec<View> {
    let mut v: Vec<View> = files.iter().take(EVERY_FILE_LISTED).enumerate().map(|(i, (file, format))| view().child(note_line(format!("{file} — {format}"), NoteTone::Muted).test_id(&format!("space-ask-file-{i}")))).collect();
    if files.len() > EVERY_FILE_LISTED {
        v.push(view().child(note_line(format!("and {} more", files.len() - EVERY_FILE_LISTED), NoteTone::Hint).test_id("space-ask-more")));
    }
    v
}

/// "Keep their formats" (the default) and the only button that writes.
fn every_buttons(w: Ws, runs: Runs, choice: &FormatChoice, default: &ElementRef) -> Vec<View> {
    vec![
        // `face()`: the focus needs a ref on the button itself.
        btn("Keep their formats", "space-ask-keep").primary(true).face().on_press(move || keep(w, runs)).focusable(true).element_ref(default),
        btn(format!("Use {} for every file", choice_name(choice)), "space-ask-every").on_press(move || use_every(w, runs)),
    ]
}

/// The EveryFile question hung from `anchor`. The format is applied already, so nothing waits for the answer.
fn every_popover(w: Ws, runs: Runs, anchor: &ElementRef, placement: Placement) -> View {
    let Some(Ask::EveryFile { choice, files, .. }) = w.ask.ask.get_untracked() else { return view() };
    let default = element_ref();
    let card = question_card("space-ask", format!("Use {} for every file?", choice_name(&choice)), every_lines(&files), every_buttons(w, runs, &choice, &default));
    view().child(question_at(anchor, placement, Align::Start, default, move |_| keep(w, runs), card))
}

/// The EveryFile question of the Log Space `id` asked at `at` (its row, the title bar): put there, it hangs under `anchor`.
pub fn every_file_at(w: Ws, runs: Runs, id: u64, at: Place, anchor: ElementRef) -> View {
    let here = move || w.ask.at.get() == at && w.ask.ask.with(|a| matches!(a, Some(Ask::EveryFile { id: i, .. }) if *i == id));
    view().absolute().child(when(here, move || every_popover(w, runs, &anchor, Placement::Bottom)))
}

pub fn overlay(w: Ws, runs: Runs) -> impl IntoElement {
    let a = w.ask;
    // Those are drawn at the name.
    let at_name = move || matches!(a.at.get(), Place::Row | Place::Title);
    when(move || a.ask.with(|x| x.is_some()) && !at_name(), move || {
        if let Place::At(anchor) = a.at.get_untracked() {
            return every_popover(w, runs, &anchor, Placement::Top).into_element();
        }
        let always = KeyOptions { when: When::Always, ..KeyOptions::default() };
        let ask = a.ask.get_untracked();
        let (title, body, go, danger): (String, Option<String>, &str, bool) = match &ask {
            Some(Ask::Rename(Target::Space(_))) => ("Rename Log Space".into(), None, "Rename", false),
            Some(Ask::Rename(Target::File(..))) => ("Rename file in this Log Space".into(), Some(FILE_NAME_HINT.into()), "Rename", false),
            Some(Ask::EveryFile { choice, .. }) => (format!("Use {} for every file?", choice_name(choice)), None, "", false),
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
            // Enter, Esc and a click outside keep the files' formats: "Keep
            // their formats" is the default; only the other button writes.
            on_key_with("enter", always, move |_| keep(w, runs));
            card = card.children(every_lines(files)).child(dialog_foot(every_buttons(w, runs, choice, &element_ref())).flex_wrap());
            return dialog(size::DIALOG_TOP, Scrim::new().backdrop_id("space-ask-backdrop"), move || keep(w, runs), card).into_element();
        }
        let go_btn = btn(go, "space-ask-go")
            .primary(true)
            .tone(if danger { BtnTone::Danger } else { BtnTone::Accent })
            .on_press(move || confirm(w, runs));
        card = card.child(dialog_foot(vec![btn("Cancel", "space-ask-cancel").on_press(move || cancel(w)), go_btn]));
        if !renaming {
            on_key_with("enter", always, move |_| confirm(w, runs));
        }
        dialog(size::DIALOG_TOP, Scrim::new().backdrop_id("space-ask-backdrop"), move || cancel(w), card).into_element()
    })
}
