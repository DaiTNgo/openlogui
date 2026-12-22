//! Device Settings: text fields, section help and segmented controls.

use crate::devices::settings::section;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device::Device;
use log_core::device::Kind;
use log_core::device::free_name_by;
use nsh_base::theme;
use nsh_core::element::input;
use super::form::ADDING;
use super::form::draft;
use super::form::edit;

/// A section's heading with one grey line of help under it.
pub(super) fn section_help(title: &str, help: &str) -> View {
    section(title).child(text(help.to_string()).font_family(sans()).text_xs().text_color(theme().hint()))
}

/// A labeled text field of the draft.
pub(super) fn field(w: Ws, name: &str, label: &str, id: &str, mono_font: bool, get: fn(&Device) -> String, set: fn(&mut Device, &str)) -> View {
    field_hint(w, name, label, id, mono_font, "", get, set)
}

/// A labeled text field of the draft with `placeholder` (what an empty field stands for, or an
/// example of what goes in it; empty: none). A Name in the Add Device dialog and an SSH User have
/// placeholders of their own.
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
    let outlined = move || w.dev.form_error.with(|e| e.as_ref().is_some_and(|e| e.key == nk && (e.field == Some(fid.as_str()) || (adb_address && e.field == Some("set-adb-serial")))));
    let ssh = draft(w, name).is_some_and(|d| d.kind == Kind::Ssh);
    // An SSH Host takes a pasted `user@host:port` or `ssh …` apart (on a paste, on leaving it, on Enter).
    let ssh_host = ssh && id == "set-host";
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
        // Enter in a one-line field is Add; the cursor starts on Name.
        let ns = name.to_string();
        input = input.on_submit(move |typed: &str| {
            if ssh_host {
                if let Some(host) = crate::devices::ssh_fill::take_address(w, &ns, typed) {
                    value.set(host);
                }
            }
            crate::devices::add_dialog::add(w)
        });
        if id == "set-name" {
            input = input.placeholder(move || name_hint(w)).auto_focus(true);
        }
    }
    view().flex_1().gap_1().child(ui(label.to_string()).text_xs().text_color(theme().muted_foreground)).child(input)
}

/// The Add Device dialog's Name placeholder: the name Add will give the draft while Name is empty
/// (its host, `browser-9222`, an ADB serial), made free against the Devices there are; what asks
/// for a name while there is nothing to take one from yet.
pub(super) fn name_hint(w: Ws) -> String {
    let base = draft(w, ADDING).map(|d| d.default_name()).unwrap_or_default();
    if base.is_empty() {
        return "A name for this Device".to_string();
    }
    w.dev.list.with(|l| free_name_by(&base, |n| l.iter().any(|o| o.name == n)))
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
