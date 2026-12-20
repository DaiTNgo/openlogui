//! The Name fields of Options: what a new Log Space and each file are called.

use crate::kit::*;
use nsh_base::theme;
use crate::files::paths as picker;
use crate::spaces::timeline::{file_names, numbered};
use crate::ws::*;
use nsh_core::element::input;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::path::PathBuf;
use std::rc::Rc;
use super::*;

/// The picker's Name fields: what the user typed over the suggested names
/// (a new Log Space's; each file's, by path). Untouched fields show the
/// suggestion, numbered when the name is taken.
#[derive(Clone, Copy)]
pub struct PkNames {
    pub space: Signal<Option<String>>,
    pub files: Signal<Vec<(PathBuf, String)>>,
}

/// A Name field as it shows: its text, the small note beside it, and whether
/// the name is taken (the field turns red and Open is off).
pub struct NameField {
    pub value: String,
    pub note: String,
    pub bad: bool,
}

impl PkNames {
    pub fn new() -> Self {
        PkNames { space: signal(None), files: signal(Vec::new()) }
    }

    pub fn reset(self) {
        self.space.set(None);
        self.files.set(Vec::new());
    }

    /// The Log Space's field (None when the files go into an open space),
    /// and each file's, for opening `paths`.
    pub fn fields(self, w: Ws, paths: &[PathBuf]) -> (Option<NameField>, Vec<NameField>) {
        let target = local_into(w).and_then(|id| w.spaces.with(|v| v.iter().find(|e| e.id == id).cloned()));
        let in_target: Vec<String> = target.as_ref().map(|t| t.names.clone()).unwrap_or_default();
        let suggested = match local_into(w).filter(|_| w.pk.opt.follow_local.get()) {
            // Into a Live Log Space: a name another Device's file has is suggested as `name@This Mac`.
            Some(id) => live_file_names(w, id, paths),
            None => file_names(paths, &in_target),
        };
        let edits = self.files.get();
        let edit_of = |p: &PathBuf| edits.iter().find(|(q, _)| q == p).map(|(_, v)| v.clone());
        let values: Vec<String> = paths.iter().zip(&suggested).map(|(p, s)| edit_of(p).unwrap_or_else(|| s.clone())).collect();
        let files = paths
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let t = values[i].trim();
                let bad = t.is_empty() || in_target.iter().any(|n| n == t) || values.iter().enumerate().any(|(j, v)| j != i && v.trim() == t);
                let base = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                let note = if bad {
                    if t.is_empty() { "needs a name".to_string() } else { "taken".to_string() }
                } else if edit_of(p).is_none() && suggested[i] != base {
                    format!("{base} is taken")
                } else {
                    String::new()
                };
                NameField { value: values[i].clone(), note, bad }
            })
            .collect();
        let space = target.is_none().then(|| {
            let taken = w.spaces.with(|v| v.iter().map(|e| e.name.clone()).collect::<Vec<_>>());
            let base = suggested_base(w, paths);
            let suggested = numbered(&base, &taken);
            let typed = self.space.get();
            let value = typed.clone().unwrap_or_else(|| suggested.clone());
            let t = value.trim().to_string();
            let bad = t.is_empty() || taken.contains(&t);
            let note = if bad {
                if t.is_empty() { "A Log Space needs a name".to_string() } else { format!("A Log Space named {t} already exists") }
            } else if typed.is_none() && suggested != base {
                format!("{base} is taken, so it got a number")
            } else {
                String::new()
            };
            NameField { value, note, bad }
        });
        (space, files)
    }

    /// The names to open `paths` with (the space's, None when it goes into
    /// an open one; each file's), or None while one of them is taken.
    pub fn chosen(self, w: Ws, paths: &[PathBuf]) -> Option<(Option<String>, Vec<String>)> {
        let (space, files) = self.fields(w, paths);
        if space.as_ref().is_some_and(|s| s.bad) || files.iter().any(|f| f.bad) {
            return None;
        }
        Some((space.map(|s| s.value.trim().to_string()), files.into_iter().map(|f| f.value.trim().to_string()).collect()))
    }
}

/// The names to suggest for `paths` of this Mac followed into the Live Log
/// Space `id`: the file's name; with the Device's name after an `@` when
/// a file of another Device has it; numbered when one of this Mac has it.
fn live_file_names(w: Ws, id: u64, paths: &[PathBuf]) -> Vec<String> {
    let mut taken: Vec<(String, String)> = w.live.info().with_untracked(|m| m.get(&id).map(|i| i.files.iter().map(|f| (f.name.clone(), crate::kit::os_words::shown_device_here(&f.device))).collect()).unwrap_or_default());
    let here = crate::kit::os_words::shown_device_here(crate::kit::os_words::LOCAL_DEVICE);
    paths
        .iter()
        .map(|p| {
            let base = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let n = log_core::live::sources::suggest_name(&base, &here, &taken);
            taken.push((n.clone(), here.clone()));
            n
        })
        .collect()
}

/// The Name fields under the list: the new Log Space's, then one per file.
pub(crate) fn names_panel(w: Ws, now: IntoNow) -> View {
    let names = w.pk.names;
    // Rebuilt only when the files change, so typing keeps the caret in its field.
    let body = dynamic(move || {
        let paths = Rc::new(local_named(w));
        let into_new = now.id.get().is_none();
        let mut v = view().py_0p5().gap_1();
        if paths.is_empty() {
            return v;
        }
        let label = |t: &'static str| ui(t).w(px(LABEL_W)).flex_none().text_xs().text_color(theme().muted_foreground);
        // `note_w`: a fixed slot for the note, when something follows it.
        let field = |value: Rc<dyn Fn() -> NameField>, w_px: f32, note_w: Option<f32>, id: String, label_text: &'static str, on: Rc<dyn Fn(String)>| {
            let (v1, v2, v3, v4) = (value.clone(), value.clone(), value.clone(), value);
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .min_w(px(0.0))
                .child(
                    input()
                        .w(px(w_px))
                        .flex_none()
                        .h(px(size::BTN))
                        .px_1p5()
                        .rounded_md()
                        .border_1()
                        .border_color(move || if v1().bad { theme().error_edge() } else { theme().border })
                        .font_family(crate::kit::mono_family())
                        .text_xs()
                        .label(label_text)
                        .value(move || v2().value)
                        .on_change(move |s: &str| on(s.to_string()))
                        .test_id(&id),
                )
                .child({
                    let note = ui(move || SharedString::from(v3().note)).truncate().text_xs().text_color(move || if v4().bad { theme().destructive } else { theme().faint() }).test_id(&format!("{id}-note"));
                    match note_w {
                        Some(nw) => note.w(px(nw)).flex_none(),
                        None => note,
                    }
                })
        };
        if into_new {
            let p = paths.clone();
            let value: Rc<dyn Fn() -> NameField> = Rc::new(move || names.fields(w, &p).0.unwrap_or(NameField { value: String::new(), note: String::new(), bad: false }));
            v = v.child(view().flex_row().items_center().child(label("Name")).child(field(value, SPACE_NAME_W, None, "pk-space-name".into(), "Log Space name", Rc::new(move |s| names.space.set(Some(s))))));
        } else {
            // Into an open Log Space: its name, off, in the field's place, so
            // the rows keep their places (ticket 20).
            // Read by the text itself, so a rename does not make the fields again.
            let into = move || SharedString::from(now.id.get().and_then(|id| now.rows.with(|r| r.iter().find(|x| x.id == id).map(|x| x.name.clone()))).unwrap_or_default());
            v = v.child(
                view().flex_row().items_center().child(label("Name")).child(
                    view()
                        .w(px(SPACE_NAME_W))
                        .h(px(size::BTN))
                        .flex_none()
                        .flex_row()
                        .items_center()
                        .px_1p5()
                        .rounded_md()
                        .border_1()
                        .border_color(theme().border)
                        .opacity(alpha::DISABLED)
                        .test_id("pk-space-name-off")
                        .child(mono(into).truncate().text_color(theme().faint())),
                ),
            );
        }
        for (i, path) in paths.iter().enumerate() {
            let p = paths.clone();
            let value: Rc<dyn Fn() -> NameField> = Rc::new(move || names.fields(w, &p).1.remove(i));
            let at = path.clone();
            let on = Rc::new(move |s: String| {
                let mut e = names.files.get();
                match e.iter_mut().find(|(q, _)| *q == at) {
                    Some(x) => x.1 = s,
                    None => e.push((at.clone(), s)),
                }
                names.files.set(e);
            });
            let row = view()
                .flex_row()
                .items_center()
                .child(label(if i == 0 { if paths.len() > 1 { "File names" } else { "File name" } } else { "" }))
                .child(field(value, FILE_NAME_W, Some(NAME_NOTE_W), format!("pk-name-{i}"), "File name", on))
                .child(mono(picker::tilde(path)).flex_1().min_w(px(0.0)).ml_2().truncate().text_xs().text_color(theme().ghost()));
            v = v.child(row);
        }
        v
    });
    // Scrolls on its own, so many files (a glob) never push Open out of the dialog.
    view().flex_none().test_id("pk-names").child(scroll().h(px(NAMES_H)).child(body))
}
