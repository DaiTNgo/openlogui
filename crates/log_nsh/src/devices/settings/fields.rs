//! Device Settings: text fields, section help and segmented controls.

use crate::devices::settings::section;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device::Device;
use log_core::device::Kind;
use nsh_base::theme;
use nsh_core::element::input;
use super::form::ADDING;
use super::form::HINT_LINE_H;
use super::form::clear_field;
use super::form::draft;
use super::form::edit;
use super::test_foot::pointed;
use nsh_icon_lucide::Lucide;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

thread_local! {
    /// The fields by (the form's key, the field's id), for a refusal to focus the first wrong one.
    static TARGETS: RefCell<HashMap<(String, String), ElementRef>> = RefCell::new(HashMap::new());
    /// Set as Add Device opens: its Host takes the focus once, not at every rebuild of the form.
    static FOCUS_HOST: Cell<bool> = const { Cell::new(false) };
}

pub(in crate::devices) fn focus_host_once() {
    FOCUS_HOST.with(|f| f.set(true));
}

/// The ref for the element of the field `id` of the form of `key`.
pub(super) fn target(key: &str, id: &str) -> ElementRef {
    let r = element_ref();
    TARGETS.with(|t| t.borrow_mut().insert((key.to_string(), id.to_string()), r));
    r
}

/// Scrolls the field `id` of the form of `key` into view and gives it the focus.
pub(super) fn focus_field(key: &str, id: &str) {
    let found = TARGETS.with(|t| t.borrow().get(&(key.to_string(), id.to_string())).copied());
    if let Some(r) = found {
        r.reveal(RevealOptions::default().vertical(ScrollAlignment::Nearest));
        r.focus();
    }
}

/// What the form of `key` says is wrong with the fields `ids`, on one line.
pub(super) fn problems_of(w: Ws, key: &str, ids: &[&str]) -> Option<String> {
    let said = w.dev.form_error.with(|e| {
        e.as_ref().filter(|e| e.key == key).map(|e| ids.iter().filter_map(|id| e.of(id)).collect::<Vec<_>>().join(" · ")).unwrap_or_default()
    });
    (!said.is_empty()).then_some(said)
}

/// What a slot says while nothing is wrong: the words, their color and a test id.
pub(super) type Hint = Option<(String, AdaptiveColor, Option<&'static str>)>;

/// The one line under a field or a row: what is wrong with one of `ids`, else `hint`. It keeps
/// its height, so neither moves what follows.
pub(in crate::devices) fn slot(w: Ws, key: &str, ids: &'static [&'static str], hint: impl Fn() -> Hint + 'static) -> View {
    let key = key.to_string();
    slot_with(ids[0], move || problems_of(w, &key, ids), hint)
}

/// [`slot`] with its own rule for what is wrong; the error line's test id is `<id>-error`.
pub(super) fn slot_with(id: &str, error: impl Fn() -> Option<String> + 'static, hint: impl Fn() -> Hint + 'static) -> View {
    let id = format!("{id}-error");
    view().min_h(px(HINT_LINE_H)).min_w(px(0.0)).child(dynamic(move || match error() {
        Some(t) => view()
            .flex_row()
            .items_center()
            .gap_1()
            .min_w(px(0.0))
            .test_id(&id)
            .child(icon(Lucide::CircleAlert, size::ICON_SM).text_color(theme().destructive))
            .child(view().flex_1().min_w(px(0.0)).child(text(t).font_family(sans()).text_xs().truncate().text_color(theme().destructive))),
        None => match hint() {
            Some((t, color, test_id)) => {
                let line = text(t).font_family(sans()).text_xs().text_color(color);
                view().child(match test_id {
                    Some(id) => line.test_id(id),
                    None => line,
                })
            }
            None => view(),
        },
    }))
}

/// A section's heading with one grey line of help under it.
pub(super) fn section_help(title: &str, help: &str) -> View {
    section(title).child(text(help.to_string()).font_family(sans()).text_xs().text_color(theme().hint()))
}

/// `part`, outlined while the last Test failed at it (`at`: "sign-in", "route"). The line is
/// always there, clear when not, and the margin takes back its room.
pub(super) fn outlined(w: Ws, key: &str, at: &'static str, part: View) -> View {
    let key = key.to_string();
    view()
        .mx(px(-3.0))
        .px(px(2.0))
        .border_1()
        .rounded_md()
        .border_color(move || if pointed(w, &key, at) { theme().error_edge() } else { no_ground() })
        .child(part)
}

/// A labeled text field of the draft.
pub(super) fn field(w: Ws, name: &str, label: &str, id: &str, mono_font: bool, get: fn(&Device) -> String, set: fn(&mut Device, &str)) -> View {
    field_hint(w, name, label, id, mono_font, "", get, set)
}

/// A labeled text field of the draft with `placeholder` (what an empty field stands for, or an
/// example of what goes in it; empty: none). An SSH User has a placeholder of its own.
#[allow(clippy::too_many_arguments)]
pub(in crate::devices) fn field_hint(w: Ws, name: &str, label: &str, id: &str, mono_font: bool, placeholder: &str, get: fn(&Device) -> String, set: fn(&mut Device, &str)) -> View {
    let n = name.to_string();
    let value = signal(draft(w, name).map(|d| get(&d)).unwrap_or_default());
    // The form body does not run again per keystroke, so the field follows
    // the draft itself: a Revert or a Refresh puts the saved text back. What
    // is typed stays while the draft already says the same (a Port of "abc"
    // is 0 in the draft, and the field keeps "abc").
    let nf = name.to_string();
    effect(move || {
        let Some(d) = draft(w, &nf) else { return };
        let cur = get(&d);
        let mut probe = d;
        set(&mut probe, &value.get_untracked());
        if get(&probe) != cur {
            value.set(cur);
        }
    });
    let creating = name == ADDING;
    // The field the form's error line is about is outlined in the error color.
    let (nk, fid) = (name.to_string(), id.to_string());
    // An ADB Device with neither a serial nor an address is reported at the serial; over Wi-Fi the
    // form shows the Address instead, and that is the field that takes it.
    let adb_address = id == "set-host" && draft(w, name).is_some_and(|d| d.kind == Kind::Adb);
    let outlined = move || {
        w.dev.form_error.with(|e| e.as_ref().is_some_and(|e| e.key == nk && (e.of(&fid).is_some() || (adb_address && e.of("set-adb-serial").is_some())))) || pointed(w, &nk, &fid)
    };
    let ssh = draft(w, name).is_some_and(|d| d.kind == Kind::Ssh);
    // An SSH Host takes a pasted `user@host:port` or `ssh …` apart (on a paste, on leaving it, on Enter).
    let ssh_host = ssh && id == "set-host";
    let cleared = id.to_string();
    let pasted = signal(false);
    let mut input = input()
        .h(px(size::SMALL_BAR_H))
        .px_2()
        .rounded_md()
        .border_1()
        .border_color(move || if outlined() { theme().error_edge() } else { theme().border })
        .bg(theme().background)
        .font_family(if mono_font { mono_family() } else { sans() })
        .text_xs()
        .element_ref(&target(name, id))
        .label(label.to_string())
        .value(value)
        .on_change(move |s: &str| {
            value.set(s.to_string());
            let typed = s.to_string();
            let pasted_now = pasted.get_untracked();
            if pasted_now {
                pasted.set(false);
            }
            let set_to = typed.clone();
            clear_field(w, &n, &cleared);
            edit(w, &n, move |d| set(d, &set_to));
            if ssh_host && pasted_now {
                if let Some(host) = crate::devices::ssh_fill::take_address(w, &n, &typed) {
                    value.set(host);
                }
            }
        })
        .test_id(id);
    if !placeholder.is_empty() {
        input = input.placeholder(placeholder.to_string());
    }
    if ssh_host {
        let nb = name.to_string();
        input = input.on_paste(move |_: &nsh_core::PasteEvent| pasted.set(true)).on_blur(move || {
            if let Some(host) = crate::devices::ssh_fill::take_address(w, &nb, &value.get_untracked()) {
                value.set(host);
            }
        });
    }
    // An SSH or Telnet User left empty stands for the login of this computer.
    if id == "set-user" && draft(w, name).is_some_and(|d| matches!(d.kind, Kind::Ssh | Kind::Telnet)) {
        if let Some(user) = log_core::fs_util::user_name().filter(|u| !u.is_empty()) {
            input = input.placeholder(user);
        }
    }
    if creating {
        // Enter in a one-line field is Add; the cursor starts on Host.
        let ns = name.to_string();
        input = input.on_submit(move |typed: &str| {
            if ssh_host {
                if let Some(host) = crate::devices::ssh_fill::take_address(w, &ns, typed) {
                    value.set(host);
                }
            }
            crate::devices::add_dialog::add(w)
        });
        if id == "set-host" && FOCUS_HOST.with(|f| f.replace(false)) {
            input = input.auto_focus(true);
        }
    }
    view().flex_1().gap_1().child(ui(label.to_string()).text_xs().text_color(theme().muted_foreground)).child(input)
}

/// A segmented choice (`Sign in`, `Route`).
pub(in crate::devices) fn segments(items: Vec<(String, bool, String, Box<dyn Fn()>)>) -> View {
    segments_of(items.into_iter().map(|(label, on, id, go)| (label, on, id, Some(go))).collect())
}

/// A segmented choice (`Connect with`): a segment with no action is seen but
/// not pickable, greyed, "not built yet" in its tooltip (devices-review 04).
pub(super) fn segments_of(items: Vec<(String, bool, String, Option<Box<dyn Fn()>>)>) -> View {
    let items = items
        .into_iter()
        .map(|(label, on, id, go)| match go {
            Some(go) => Seg::new(label, id, on, move || go()),
            None => Seg::disabled(label, id, on, "Not built yet"),
        })
        .collect();
    view().self_start().child(crate::kit::segments("Choice", SegSize::Regular, items))
}
