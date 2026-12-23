//! What a Device keeps, edited in the Open picker: its Default Logs (the group at the top, and a
//! pin on each file row) and its Device Variables (under the list). Each change is saved at once.

use crate::files::picker::PIN_W;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::live::open_picker::head;
use crate::live::picker::{Typed, default_logs, parse, rotated_or_archive};
use crate::ws::*;
use log_core::device::{Device, Kind, not_kept_text, parse_vars};
use nsh_base::theme;
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;

/// The Devices without what the picker edits, so that a save does not make the list again (the
/// pressed pin keeps the keyboard). `package` stays: the Logcat row names it.
pub(super) fn devices_but_kept(w: Ws) -> Memo<Vec<Device>> {
    computed(move || {
        w.dev.list().with(|l| {
            l.iter()
                .map(|d| {
                    let mut d = d.clone();
                    d.default_logs.clear();
                    d.variables.retain(|(n, _)| n == "package");
                    d
                })
                .collect()
        })
    })
}

/// The stored Default Logs of `device`.
fn stored(w: Ws, device: &str) -> Vec<String> {
    w.dev.get(device).map(|d| default_logs(&d)).unwrap_or_default()
}

/// Adds `path` to the Default Logs of `device`, or takes it out; the other entries stay.
fn toggle(w: Ws, device: &str, path: &str) {
    let has = untracked(|| stored(w, device)).iter().any(|x| x == path);
    let path = path.to_string();
    crate::devices::cmds::keep_on_device(w, device, move |d| {
        let mut l = default_logs(d);
        if has {
            l.retain(|x| *x != path);
        } else if !l.contains(&path) {
            l.push(path.clone());
        }
        d.default_logs = l.join(", ");
    });
}

/// The end of a row that has a pin, or the same room empty: the rows line up.
fn pin_slot(button: Option<View>) -> View {
    let slot = view().flex_none().flex_row().justify_end().w(px(PIN_W + sp::LG)).pr(px(sp::LG));
    match button {
        Some(b) => slot.child(b),
        None => slot,
    }
}

/// "Keep" (not a Default Log) or "Default" (pinned: a press takes it out). `folder`: the folder
/// entry that already makes it one, when there is one.
fn pin(w: Ws, device: &str, path: String, shown: String, folder: Option<String>, id: String) -> View {
    let is = {
        let (device, path) = (device.to_string(), path.clone());
        move || stored(w, &device).iter().any(|x| *x == path)
    };
    let by_folder = {
        let device = device.to_string();
        let is = is.clone();
        move || folder.as_ref().filter(|f| !is() && stored(w, &device).contains(f)).cloned()
    };
    // Default Logs are kept comma or space separated: such a path cannot be one.
    let cannot = path.contains([',', ' ']);
    let label = {
        let (is, by_folder) = (is.clone(), by_folder.clone());
        move || SharedString::from(if is() || by_folder().is_some() { "Default" } else { "Keep" })
    };
    let name = {
        let (is, by_folder, shown) = (is.clone(), by_folder.clone(), shown);
        move || {
            SharedString::from(match by_folder() {
                _ if is() => format!("Remove {shown} from default logs"),
                Some(f) => format!("{shown} is a default log with its folder {f}"),
                None if cannot => format!("{shown} cannot be a default log: its path has a space or a comma"),
                None => format!("Keep {shown} in default logs"),
            })
        }
    };
    let device = device.to_string();
    btn(label, id)
        .size(BtnSize::Small)
        .width(PIN_W)
        .name(name)
        .disabled(move || by_folder().is_some() || (cannot && !is()))
        .on_press(move || toggle(w, &device, &path))
}

/// A row of the list with its pin at the end.
pub(super) fn with_pin(row: View, button: Option<View>) -> View {
    view().flex_none().flex_row().items_center().child(view().flex_1().min_w(px(0.0)).child(row)).child(pin_slot(button))
}

/// The pin of the file `name` of the folder `dir`; none for an archive that is not kept.
pub(super) fn file_pin(w: Ws, device: &str, dir: &str, name: &str) -> Option<View> {
    let full = format!("{dir}{name}");
    let archive = name.ends_with(".gz") || name.ends_with(".zip");
    if archive && !untracked(|| stored(w, device)).contains(&full) {
        return None;
    }
    let folder = (!rotated_or_archive(name)).then(|| dir.to_string());
    Some(pin(w, device, full, name.to_string(), folder, format!("pk-pin-{name}")))
}

/// "Default logs of <device>": the entries it had when it was chosen. One taken out stays, to be
/// kept again, and one kept below shows here the next time: no row moves under a press. `tick`: a
/// file's entry is ticked like its row (not on ADB, which follows its Logcat).
pub(super) fn group(w: Ws, device: &str, tick: bool) -> View {
    let (kept_for, entries) = w.live.pk.kept.get();
    let entries = if kept_for == device { entries } else { Vec::new() };
    let mut v = view().flex_none().test_id("pk-dlogs").child(head(format!("Default logs of {device}")));
    if entries.is_empty() {
        return v.child(view().px_3p5().py_1().child(note("None yet. Keep on a file adds one, ticked each time.", NoteTone::Hint)));
    }
    let ticks = w.live.pk.ticks.get();
    for e in entries {
        let folder = e.ends_with('/');
        let content = view()
            .flex_row()
            .items_center()
            .gap_2()
            .flex_1()
            .min_w(px(0.0))
            .child(icon(if folder { Lucide::Folder } else { Lucide::File }, size::ICON).text_color(theme().hint()))
            .child(mono(e.clone()).flex_1().min_w(px(0.0)).truncate().text_xs().text_color(theme().foreground));
        let id = format!("pk-dlog-{e}");
        let row = if folder {
            // A folder ticks its logs as it is listed: a press lists it.
            let to = format!("{device}:{e}");
            let on = tick && ticks.iter().any(|t| t.starts_with(&e));
            list_row(&id).size(RowSize::Large).on_press(move || crate::files::picker::nav(w, to.clone())).child(tick_box(on, size::ICON, theme().primary, Lucide::Check)).child(content)
        } else if tick {
            let path = e.clone();
            checkbox(format!("Follow {e}"), &id).checked(ticks.contains(&e)).label(content).row(RowSize::Large).tinted().on_change(move |on| {
                let mut t = w.live.pk.ticks.get_untracked();
                t.retain(|x| *x != path);
                if on {
                    t.push(path.clone());
                }
                w.live.pk.ticks.set(t);
            })
        } else {
            list_row(&id).size(RowSize::Large).inert().face().child(content)
        };
        v = v.child(with_pin(row, Some(pin(w, device, e.clone(), e.clone(), None, format!("pk-dlog-pin-{e}")))));
    }
    v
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

/// Under the list: the Variables of the Device typed (none for a Browser, a command or anything
/// that is not a saved Device).
pub(crate) fn variables(w: Ws) -> impl IntoElement {
    let pk_q = w.pk.q();
    let chosen = computed(move || {
        let q = pk_q.get();
        if q.trim().is_empty() || w.pk.opt().quick().get() || crate::files::paths::is_local(q.trim()) {
            return None;
        }
        match parse(&q)? {
            Typed::Device(d) | Typed::Path(d, _) => w.dev.get(&d).filter(|d| d.kind != Kind::Browser).map(|d| d.name),
            Typed::Command(..) => None,
        }
    });
    dynamic(move || match chosen.get() {
        Some(name) => untracked(|| editor(w, name)),
        None => view(),
    })
}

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
                                .test_id(&format!("pk-var-name-{i}")),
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
                                    .test_id(&format!("pk-var-value-{i}")),
                            ),
                        )
                        .child(remove_btn(format!("Remove variable {n}"), format!("pk-var-remove-{i}")).on_press(move || {
                            rows.update(|l| l.retain(|x| x.id != r.id));
                            s3();
                        })),
                );
            }
            v
        })
    };
    let said = dynamic(move || {
        let mut v = view().test_id("pk-vars-line");
        for (i, s) in not_kept_text(&parse_vars(&lines(&rows.get())).1).into_iter().enumerate() {
            v = v.child(view().test_id(&format!("pk-vars-not-kept-{i}")).child(note(s, NoteTone::Warn)));
        }
        v
    });
    view()
        .flex_none()
        .test_id("pk-vars")
        .child(head(format!("Variables of {device} · fill {{name}} in commands")))
        .child(
            view().flex_col().gap_1p5().px_3p5().pb_2().child(list).child(said).child(view().flex_row().child(btn("Add variable", "pk-var-add").size(BtnSize::Small).icon(Lucide::Plus).on_press(move || {
                let id = take();
                rows.update(|l| l.push(row_of(id, "", "", true)));
            }))),
        )
}
