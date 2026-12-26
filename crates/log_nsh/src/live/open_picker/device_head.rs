//! The head of the Open picker once a Device is chosen: the Device, Files or Command, and the field, which then holds
//! the path or the command alone. `w.pk.q()` stays the one text (`prod-2:/var/log/`, `prod-2$ dmesg -w`): each control
//! here shows a part of it and writes it whole.

use nsh_icon_lucide::Lucide;
use crate::files::picker::{Choice, LABEL_W, Pick, Section};
use crate::kit::tokens::AppTheme;
use crate::kit::row_focus::once_shown;
use crate::kit::*;
use crate::live::open_picker::head;
use crate::live::picker::{Typed, followable, on_device, parse, start_dir};
use crate::ws::*;
use nsh_base::theme;
use nsh_core::prelude::*;

/// What is read of the Device: its files (an ADB Device: its Logcat), or what a command prints.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Side {
    Files,
    Command,
}

/// The Device chosen, and what is read of it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct OnDevice {
    pub(super) name: String,
    pub(super) side: Side,
    /// An ADB Device: its Logcat has no path to type.
    pub(super) android: bool,
}

/// The Device of the picker's text. None while a name is only typed: `prod` may still become `prod-2`, so a name alone
/// counts when it was picked, and a typed one once its `:` or `$` is there.
pub(super) fn on(w: Ws) -> Option<OnDevice> {
    let q = w.pk.q().get();
    if w.pk.opt().quick().get() || crate::files::paths::is_local(q.trim()) {
        return None;
    }
    let (name, side) = match parse(&q)? {
        Typed::Device(d) if w.pk.opt().chosen().get() => (d, Side::Files),
        Typed::Device(_) => return None,
        Typed::Path(d, _) => (d, Side::Files),
        Typed::Command(d, _) => (d, Side::Command),
    };
    let d = w.dev.get(&name).filter(|d| d.kind.has_files())?;
    Some(OnDevice { name, side, android: d.kind.is_android() })
}

/// The path or the command of the text `q`, as typed (`parse` trims it).
fn part_of(q: &str, side: Side) -> &str {
    match side {
        Side::Files => q.split_once(':').map_or("", |(_, p)| p),
        Side::Command => q.split_once('$').map_or("", |(_, c)| c.strip_prefix(' ').unwrap_or(c)),
    }
}

/// The text of the Device `name` with `part` as its path or command.
fn whole(name: &str, side: Side, part: &str) -> String {
    match side {
        Side::Files => format!("{name}:{part}"),
        Side::Command => format!("{name}$ {part}"),
    }
}

/// The path meant by `s`: one with no `/` at its start is in the folder listed (`start`), not in `/`. Always, not only
/// for the first letter: letters typed fast come before the field shows the folder.
fn placed(s: &str, start: &str) -> String {
    if s.is_empty() || s.starts_with(['/', '~']) { s.to_string() } else { format!("{start}{s}") }
}

/// `s` when it names a Device itself (`prod-3:/srv/`, `prod-3$ dmesg`), also typed after the folder `start`.
fn other_device(w: Ws, s: &str, side: Side, start: &str) -> Option<String> {
    [Some(s), s.strip_prefix(start)].into_iter().flatten().map(str::trim_start).find(|t| {
        let name = match parse(t) {
            Some(Typed::Command(d, _)) => d,
            // In a command only a path after the `:`: `echo:x` is a command's own.
            Some(Typed::Path(d, p)) if side == Side::Files || p.starts_with('/') => d,
            _ => return false,
        };
        w.dev.get(&name).is_some_and(|d| d.kind.has_files())
    }).map(str::to_string)
}

/// What the field shows: the path or the command once a Device is chosen, else the whole text.
pub(super) fn field_text(w: Ws) -> String {
    let q = w.pk.q().get();
    match on(w) {
        Some(d) => part_of(&q, d.side).to_string(),
        None => q,
    }
}

/// `s` was typed in the field.
pub(super) fn typed(w: Ws, s: &str) {
    let q = w.pk.q().get_untracked();
    let Some(d) = untracked(|| on(w)) else {
        // Typing leaves the chosen section: the start list is back to All.
        if q != s {
            w.pk.apply(Pick::Section(Section::All));
            w.pk.opt().apply(Choice::Chosen(false));
        }
        w.pk.apply(Pick::Q(s.to_string()));
        return;
    };
    let old = part_of(&q, d.side);
    if s == old || (d.android && d.side == Side::Files) {
        return;
    }
    let start = untracked(|| start_dir(w, &d.name));
    let q = untracked(|| other_device(w, s, d.side, &start)).unwrap_or_else(|| match d.side {
        Side::Files => whole(&d.name, d.side, &placed(s, &start)),
        Side::Command => whole(&d.name, d.side, s),
    });
    w.pk.apply(Pick::Q(q));
}

/// What the empty field says.
pub(super) fn placeholder(w: Ws) -> String {
    match on(w) {
        Some(OnDevice { side: Side::Command, name, .. }) => format!("Command to run on {name}"),
        Some(OnDevice { name, .. }) => start_dir(w, &name),
        None if w.pk.opt().quick().get() => "user@host[:port][:/path]".to_string(),
        None => "Open a file, folder, *.log or user@host:/path".to_string(),
    }
}

/// Files or Command: each keeps its text while the picker is open.
fn set_side(w: Ws, side: Side) {
    let Some(d) = untracked(|| on(w)) else { return };
    if d.side == side {
        return;
    }
    let q = w.pk.q().get_untracked();
    let had = w.live.pk.other.get_untracked();
    let kept = match parse(&had) {
        Some(Typed::Command(n, _)) => n == d.name && side == Side::Command,
        Some(Typed::Device(n) | Typed::Path(n, _)) => n == d.name && side == Side::Files,
        None => false,
    };
    w.live.pk.other.set(q);
    w.pk.opt().apply(Choice::Chosen(true));
    w.pk.opt().apply(Choice::Pop(None));
    w.pk.apply(Pick::Q(match side {
        _ if kept => had,
        Side::Files => d.name,
        Side::Command => whole(&d.name, side, ""),
    }));
    w.pk.field().focus();
}

/// Another Device: the path or the command stays, the other side's too.
fn set_device(w: Ws, name: &str) {
    let q = w.pk.q().get_untracked();
    if untracked(|| on(w)).is_none_or(|d| d.name == name) {
        return;
    }
    w.live.pk.other.update(|o| {
        if !o.is_empty() {
            *o = on_device(o, name);
        }
    });
    crate::files::picker::nav(w, on_device(&q, name));
}

/// The Device and Files / Command, before the field; nothing until a Device is chosen.
pub(super) fn controls(w: Ws) -> impl IntoElement {
    let now = computed(move || on(w));
    // Made again for another kind of Device or another list of them: a switch pressed keeps the keyboard.
    let kind = computed(move || {
        now.get().map(|d| {
            let mut names: Vec<String> = followable(w).into_iter().map(|d| d.name).collect();
            if !names.contains(&d.name) {
                names.insert(0, d.name);
            }
            (d.android, names)
        })
    });
    dynamic(move || {
        let Some((android, names)) = kind.get() else { return view() };
        let devices = names.into_iter().map(|n| segment(n.clone(), n.clone(), format!("pk-device-is-{n}"))).collect();
        let device = dropdown("Device", "pk-device", devices).width(DEVICE_W).value(move || now.get().map(|d| d.name).unwrap_or_default()).on_change(move |n: String| set_device(w, &n));
        let sides = vec![segment(Side::Files, if android { "Logcat" } else { "Files" }, "pk-side-files"), segment(Side::Command, "Command", "pk-side-command")];
        let side = segments("Read", sides).size(SegSize::Small).value(move || now.get().map_or(Side::Files, |d| d.side)).on_change(move |s| set_side(w, s));
        view()
            .flex_none()
            .flex_row()
            .items_center()
            .gap_2p5()
            .child(device.tooltip(overlay::tip_live(move || SharedString::from(now.get().map(|d| d.name).unwrap_or_default()))))
            .child(side)
    })
}
/// The Device's dropdown, a label's width and its chevron's room: the field beside it keeps the most room. A longer
/// name is cut, and its tooltip says it.
const DEVICE_W: f32 = LABEL_W + size::BTN + sp::LG;

/// In place of a list while no command is typed: a few that fill the field. A `<part>` is chosen, to type over.
pub(crate) fn examples(w: Ws, name: &str, android: bool) -> View {
    let all: [(&str, &str); 3] = if android {
        [("logcat -b crash", "Crashes only"), ("logcat -b events", "System events"), ("logcat -s <tag>", "One tag")]
    } else {
        [("journalctl -f", "System log"), ("docker logs -f <container>", "A container"), ("kubectl logs -f <pod>", "A Kubernetes pod")]
    };
    all.into_iter().enumerate().fold(view().py_1().child(head("Examples".into())), |v, (i, (command, what))| {
        let q = whole(name, Side::Command, command);
        v.child(
            list_row(format!("pk-example-{i}"))
                .size(RowSize::Large)
                .on_press(move || {
                    w.pk.apply(Pick::Q(q.clone()));
                    let f = w.pk.field();
                    let end = command.len() as u32;
                    let part = command.find('<').map_or(end, |i| i as u32);
                    once_shown(move || {
                        f.focus();
                        f.set_selection(part, end);
                    });
                })
                .child(icon(Lucide::Terminal, size::ICON).text_color(theme().hint()))
                .child(mono(command).flex_1().min_w(px(0.0)).truncate().text_xs().text_color(theme().foreground))
                .child(ui(what).flex_none().text_xs().text_color(theme().muted_foreground)),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_goes_in_and_comes_out_as_typed() {
        for (side, part) in [(Side::Files, "/var/log/"), (Side::Files, "/a$b: c"), (Side::Files, ""), (Side::Command, "tail -f  x "), (Side::Command, "a:/b"), (Side::Command, "")] {
            assert_eq!(part_of(&whole("prod-2", side, part), side), part);
        }
    }

    #[test]
    fn a_name_alone_is_in_the_folder_listed() {
        assert_eq!(placed("sys*", "/var/log/"), "/var/log/sys*");
        for whole in ["", "/", "/srv/a", "~/a"] {
            assert_eq!(placed(whole, "/var/log/"), whole);
        }
    }
}
