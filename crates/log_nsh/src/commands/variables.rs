//! The Device Variables dialog (the ▾ of the Commands dock): the values each Device fills in a command's `{name}`. What
//! is typed is saved to the Device as it is typed; Done only closes.

use super::run::shown_device;
use crate::kit::*;
use crate::kit::tokens::AppTheme;
use crate::ws::*;
use log_core::device::{not_kept_text, parse_vars};
use nsh_base::theme;
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;

/// More rows than this scroll, at a height of their own: the dialog stays in the window.
const SCROLLS_OVER: usize = 6;

/// The Devices a command can have a value for: all but a Browser, which runs none.
fn devices(w: Ws) -> Vec<String> {
    w.dev.list().with(|l| l.iter().filter(|d| !d.kind.has_tabs()).map(|d| d.name.clone()).collect())
}

/// Whether there is a Device to keep them with.
pub(super) fn can_open(w: Ws) -> bool {
    !untracked(|| devices(w)).is_empty()
}

/// Device Variables…: on the Device of the tab shown, else the first one.
pub(super) fn open(w: Ws) {
    let all = untracked(|| devices(w));
    let shown = shown_device(w).filter(|d| all.contains(d));
    w.cmds.vars_of.set(shown.or_else(|| all.first().cloned()));
}

/// The dialog's layer.
pub(crate) fn overlay(w: Ws) -> impl IntoElement {
    let of = w.cmds.vars_of;
    // Open or not: the Device chosen in it does not make it anew.
    let open = computed(move || of.with(|d| d.is_some()));
    let close = move || of.set(None);
    when(move || open.get(), move || {
        dialog(size::DIALOG_TOP, Scrim::new().overlay_id("vars-overlay").backdrop_id("vars-backdrop"), close, untracked(|| card(w)))
    })
}

fn card(w: Ws) -> View {
    let of = w.cmds.vars_of;
    let chosen = computed(move || of.get().unwrap_or_default());
    let choices = devices(w).into_iter().map(|n| segment(n.clone(), n.clone(), format!("vars-device-{n}"))).collect();
    let device = dropdown("Device", "vars-device", choices).value(move || chosen.get()).width(size::NAME_W).on_change(move |n: String| of.set(Some(n)));
    dialog_card(size::DIALOG_LG)
        .test_id("vars-dialog")
        .child(dialog_title("Device Variables"))
        .child(note("Write {log_dir} in a command; each Device fills in its own value.", NoteTone::Muted))
        .child(view().flex_row().child(labelled("Device", device)))
        .child(dynamic(move || {
            let name = chosen.get();
            untracked(|| editor(w, name))
        }))
        .child(dialog_foot(vec![btn("Done", "vars-done").on_press(move || of.set(None))]))
}

/// A row of the Variables editor.
#[derive(Clone, Copy, PartialEq)]
struct Var {
    id: u64,
    name: Signal<String>,
    value: Signal<String>,
    /// Just added: its name takes the keyboard.
    fresh: bool,
}

fn row_of(id: u64, name: &str, value: &str, fresh: bool) -> Var {
    Var { id, name: signal(name.to_string()), value: signal(value.to_string()), fresh }
}

/// The rows as `parse_vars` reads them, one `name = value` a line; an empty row is no line. A `=`
/// or a leading `#` in a name would be read as something else: it is shown as `?`, not kept.
fn lines(rows: &[Var]) -> String {
    rows.iter()
        .filter_map(|r| {
            let (n, v) = (r.name.get(), r.value.get());
            let n = n.trim().replace(['=', '#'], "?");
            (!n.is_empty() || !v.trim().is_empty()).then(|| format!("{n} = {v}"))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The rows of the Device `device`, saved as they are typed.
fn editor(w: Ws, device: String) -> View {
    let next = signal(0u64);
    let rows: Signal<Vec<Var>> = signal(Vec::new());
    let take = move || {
        let id = next.get_untracked();
        next.set(id + 1);
        id
    };
    // The rows follow what the Device holds when something else writes it; while it holds what
    // they say, they are left alone (a row half typed stays).
    let d = device.clone();
    effect(move || {
        let Some(d) = w.dev.get(&d) else { return };
        if untracked(|| parse_vars(&lines(&rows.get())).0) != d.variables {
            untracked(|| rows.set(d.variables.iter().map(|(n, v)| row_of(take(), n, v, false)).collect()));
        }
    });
    let d = device.clone();
    let save = std::rc::Rc::new(move || {
        let vars = untracked(|| parse_vars(&lines(&rows.get())).0);
        if untracked(|| w.dev.get(&d)).is_some_and(|d| d.variables != vars) {
            crate::devices::cmds::keep_on_device(w, &d, move |d| d.variables = vars.clone());
        }
    });
    let list = {
        let save = save.clone();
        dynamic(move || {
            let mut v = view().flex_col().gap_1p5();
            let long = rows.with(|r| r.len() > SCROLLS_OVER);
            for (i, r) in rows.get().into_iter().enumerate() {
                let (s1, s2, s3) = (save.clone(), save.clone(), save.clone());
                let n = i + 1;
                v = v.child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .child(
                            field()
                                .width(size::NAME_SM_W)
                                .label(format!("Variable {n} name"))
                                .placeholder("name")
                                .auto_focus(r.fresh)
                                .value(r.name)
                                .on_change(move |s: &str| {
                                    r.name.set(s.to_string());
                                    s1();
                                })
                                .test_id(&format!("vars-name-{i}")),
                        )
                        .child(ui("=").text_xs().text_color(theme().faint()))
                        .child(
                            view().flex_row().flex_1().min_w(px(0.0)).child(
                                field()
                                    .w_full()
                                    .label(format!("Variable {n} value"))
                                    .placeholder("value")
                                    .value(r.value)
                                    .on_change(move |s: &str| {
                                        r.value.set(s.to_string());
                                        s2();
                                    })
                                    .test_id(&format!("vars-value-{i}")),
                            ),
                        )
                        .child(remove_btn(format!("Remove variable {n}"), format!("vars-remove-{i}")).on_press(move || {
                            rows.update(|l| l.retain(|x| x.id != r.id));
                            s3();
                        })),
                );
            }
            if long { view().child(scroll().h(px(size::NAME_W)).child(v)) } else { v }
        })
    };
    let said = dynamic(move || {
        let mut v = view().test_id("vars-line");
        for (i, s) in not_kept_text(&parse_vars(&lines(&rows.get())).1).into_iter().enumerate() {
            v = v.child(view().test_id(&format!("vars-not-kept-{i}")).child(note(s, NoteTone::Warn)));
        }
        v
    });
    let add = btn("Add variable", "vars-add").size(BtnSize::Small).icon(Lucide::Plus).on_press(move || {
        let id = take();
        rows.update(|l| l.push(row_of(id, "", "", true)));
    });
    view().flex_col().gap_1p5().child(list).child(said).child(view().flex_row().child(add))
}
