//! What a Device keeps, edited in the Open picker: its Default Logs (the group at the top, and a
//! pin on each file row). Each change is saved at once.

use crate::files::picker::PIN_W;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::live::open_picker::head;
use crate::live::picker::{default_logs, rotated_or_archive};
use crate::ws::*;
use log_core::device::Device;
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
    let slot = view().flex_none().flex_row().justify_end().w(px(size::text_h(PIN_W) + sp::LG)).pr(px(sp::LG));
    match button {
        Some(b) => slot.child(b),
        None => slot,
    }
}

/// The pin of `path`: on while it is a Default Log (a press takes it out). `folder`: the folder
/// entry that already makes it one, when there is one.
fn pin(w: Ws, device: &str, path: String, shown: String, folder: Option<String>, id: String) -> View {
    let is = {
        let (device, path) = (device.to_string(), path.clone());
        computed(move || stored(w, &device).contains(&path))
    };
    let by_folder = {
        let device = device.to_string();
        computed(move || folder.as_ref().filter(|f| !is.get() && stored(w, &device).contains(f)).cloned())
    };
    // Default Logs are kept comma or space separated: such a path cannot be one.
    let cannot = path.contains([',', ' ']);
    let says = move || {
        SharedString::from(match by_folder.get() {
            _ if is.get() => format!("Stop ticking {shown} every time"),
            Some(f) => format!("{shown} is ticked with its folder {f}"),
            None if cannot => format!("{shown} cannot be pinned: its path has a space or a comma"),
            None => format!("Tick {shown} every time"),
        })
    };
    let device = device.to_string();
    ibtn(Lucide::Pin, "Pin", id)
        .no_tip()
        .in_row()
        .name(says.clone())
        .checked(move || is.get() || by_folder.get().is_some())
        .disabled(move || by_folder.get().is_some() || (cannot && !is.get()))
        .on_press(move || toggle(w, &device, &path))
        .tooltip(overlay::tip_live(says))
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

/// "Pinned on <device>": its Default Logs, the entries it had when it was chosen. One taken out stays, to be
/// kept again, and one kept below shows here the next time: no row moves under a press. `tick`: a
/// file's entry is ticked like its row (not on ADB, which follows its Logcat).
pub(super) fn group(w: Ws, device: &str, tick: bool) -> View {
    let (kept_for, entries) = w.live.pk.kept.get();
    let entries = if kept_for == device { entries } else { Vec::new() };
    // None: the pins of the rows below say what they do.
    if entries.is_empty() {
        return view();
    }
    let mut v = view().flex_none().test_id("pk-dlogs").child(head(format!("Pinned on {device}")));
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
