//! Device Settings: keepalive and port forward rules.

use crate::devices::settings::field;
use crate::devices::settings::number_of;
use crate::devices::settings::problems_of;
use crate::devices::settings::section_help;
use crate::devices::settings::section_with;
use crate::devices::settings::slot;
use crate::devices::settings::slot_with;
use crate::devices::settings::target;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device::Device;
use log_core::remote::server::Forward;
use log_core::remote::server::ForwardKind;
use nsh_base::theme;
use nsh_core::element::input;
use super::fields::segments;
use super::form::ADDING;
use super::form::draft;
use super::form::edit;
use super::form::port_of;

/// Keepalive (SSH): "Keepalive every N s" and "Lost after N missed", and what they make together.
pub(super) fn keepalive(v: View, w: Ws, n: &str) -> View {
    let nl = n.to_string();
    v.child(section_help("Keepalive", "ServerAliveInterval and ServerAliveCountMax in ~/.ssh/config."))
        .child(
            view()
                .flex_row()
                .gap_2p5()
                .child(field(w, n, "Keepalive every (s)", "set-keepalive", true, |d| d.keepalive_secs.to_string(), |d, s| d.keepalive_secs = number_of(s)))
                .child(field(w, n, "Lost after (missed)", "set-keepalive-missed", true, |d| d.keepalive_missed.to_string(), |d, s| d.keepalive_missed = number_of(s))),
        )
        .child(view().test_id("set-keepalive-line").child(slot(w, n, &["set-keepalive", "set-keepalive-missed"], move || {
            Some((draft(w, &nl).map(|d| d.keepalive_line()).unwrap_or_default(), theme().hint(), None))
        })))
}

/// Said under a rule that listens beyond this computer.
pub(in crate::devices) const EXPOSED_WARNING: &str = "Anyone on your network can use this";

/// Port forwards (SSH): the rules of this Device, one row each (type, listening address and port,
/// destination, a label), "Add rule" at the end of the heading's line, and under each rule's
/// Listen on who can use it. Whether a rule is on is not here: the Device tab switches them (they are all off at
/// app start).
pub(super) fn port_forwards(v: View, w: Ws, n: &str, d: &Device) -> View {
    let k = n.to_string();
    let add = crate::devices::tab::button("Add rule", "set-fwd-add", false, move || edit(w, &k, |d| d.forwards.push(Forward::new(ForwardKind::Local))));
    let help = text("Rules are switched on from the Device tab and are all off when the app starts. A rule that is on keeps the Device connected.").font_family(sans()).text_xs().text_color(theme().hint());
    let mut v = v.child(section_with("Port forwards", Some(add)).child(help));
    for (i, f) in d.forwards.iter().enumerate() {
        v = v.child(forward_row(w, n, i, f.kind, &f.id));
    }
    v
}

pub(super) fn forward_row(w: Ws, n: &str, i: usize, kind: ForwardKind, id: &str) -> View {
    let kinds = ForwardKind::ALL
        .iter()
        .map(|&k| {
            let name = n.to_string();
            (k.label().to_string(), kind == k, format!("set-fwd-{i}-{}", k.label().to_lowercase()), Box::new(move || edit(w, &name, |d| change_kind(d, i, k))) as Box<dyn Fn()>)
        })
        .collect();
    let del = n.to_string();
    let nw = n.to_string();
    let mut fields = view().flex_row().gap_2p5().child(rule_field(w, n, i, if kind == ForwardKind::Remote { "Listen on (server)" } else { "Listen on" }, "bind-addr", if kind == ForwardKind::Remote { "server default" } else { "127.0.0.1" }, |f| f.bind_addr.clone(), |f, s| f.bind_addr = s.trim().to_string()));
    fields = fields.child(rule_field(w, n, i, "Port", "bind-port", "", |f| if f.bind_port == 0 { String::new() } else { f.bind_port.to_string() }, |f, s| f.bind_port = port_of(s)));
    let mut second = view().flex_row().gap_2p5();
    if kind.has_destination() {
        second = second
            .child(rule_field(w, n, i, if kind == ForwardKind::Remote { "To (here)" } else { "To (from the server)" }, "dest-host", "db.internal", |f| f.dest_host.clone(), |f, s| f.dest_host = s.trim().to_string()))
            .child(rule_field(w, n, i, "Port", "dest-port", "", |f| if f.dest_port == 0 { String::new() } else { f.dest_port.to_string() }, |f, s| f.dest_port = port_of(s)));
    } else {
        second = second.child(text("A SOCKS5 proxy: each program names where it goes.").font_family(sans()).text_xs().text_color(theme().hint()));
    }
    second = second.child(rule_field(w, n, i, "Label", "label", "optional", |f| f.label.clone(), |f, s| f.label = s.to_string()));
    // A rule saved has a switch here too (it uses the saved rule: Save first to switch an edited one).
    let mut head = view().flex_row().items_center().gap_2p5().child(segments(kinds));
    if !id.is_empty() && n != ADDING {
        head = head.child(crate::devices::forwards::switch_cell(w, n, id));
    }
    view()
        .gap_1()
        .pb_2p5()
        .child(head.child(crate::devices::tab::button("Delete", &format!("set-fwd-{i}-delete"), false, move || edit(w, &del, |d| {
            if i < d.forwards.len() {
                d.forwards.remove(i);
            }
        }))))
        .child(fields)
        .child(view().test_id(&format!("set-fwd-{i}-warn")).child(listen_slot(w, &nw, i)))
        .child(second)
}

/// Under rule `i`'s Listen on: why the rules are refused, when this is the rule refused; else
/// who can use it.
fn listen_slot(w: Ws, name: &str, i: usize) -> View {
    let (ne, nh) = (name.to_string(), name.to_string());
    let error = move || {
        let said = problems_of(w, &ne, &["set-forwards"])?;
        draft(w, &ne).filter(|d| d.forwards.iter().position(|f| f.problem().is_some()) == Some(i)).map(|_| said)
    };
    slot_with(&format!("set-fwd-{i}"), error, move || {
        let (exposed, remote) = draft(w, &nh).and_then(|d| d.forwards.get(i).map(|f| (f.is_exposed(), f.kind == ForwardKind::Remote))).unwrap_or_default();
        Some(if exposed {
            (EXPOSED_WARNING.to_string(), theme().warn_text(), None)
        } else if remote {
            ("Listens on the server".to_string(), theme().hint(), None)
        } else {
            ("This computer only".to_string(), theme().hint(), None)
        })
    })
}

/// A rule becomes another kind: the address it listens on goes back to that kind's default (a
/// Remote rule's is the server's, empty), and Dynamic drops its destination.
pub(super) fn change_kind(d: &mut Device, i: usize, kind: ForwardKind) {
    let Some(f) = d.forwards.get_mut(i) else { return };
    if f.kind == kind {
        return;
    }
    f.kind = kind;
    f.bind_addr = kind.default_bind().to_string();
    if !kind.has_destination() {
        f.dest_host.clear();
        f.dest_port = 0;
    }
}

/// One text field of rule `i` of the draft, following the draft as the form's other fields do.
#[allow(clippy::too_many_arguments)]
pub(super) fn rule_field(w: Ws, name: &str, i: usize, label: &str, part: &str, placeholder: &str, get: fn(&Forward) -> String, set: fn(&mut Forward, &str)) -> View {
    let n = name.to_string();
    let read = move |d: &Device| d.forwards.get(i).map(get).unwrap_or_default();
    let value = signal(draft(w, name).map(|d| read(&d)).unwrap_or_default());
    let nf = name.to_string();
    effect(move || {
        let Some(d) = draft(w, &nf) else { return };
        let cur = read(&d);
        let mut probe = d;
        if let Some(f) = probe.forwards.get_mut(i) {
            set(f, &value.get_untracked());
        }
        if read(&probe) != cur {
            value.set(cur);
        }
    });
    let mut input = input()
        .h(px(size::SMALL_BAR_H))
        .px_2()
        .rounded_md()
        .border_1()
        .border_color(theme().border)
        .bg(theme().background)
        .font_family(mono_family())
        .text_xs()
        .element_ref(&target(name, &format!("set-fwd-{i}-{part}")))
        .label(label.to_string())
        .value(value)
        .on_change(move |s: &str| {
            value.set(s.to_string());
            let typed = s.to_string();
            edit(w, &n, move |d| {
                if let Some(f) = d.forwards.get_mut(i) {
                    set(f, &typed);
                }
            });
        })
        .test_id(&format!("set-fwd-{i}-{part}"));
    if !placeholder.is_empty() {
        input = input.placeholder(placeholder.to_string());
    }
    view().flex_1().gap_1().child(ui(label.to_string()).text_xs().text_color(theme().muted_foreground)).child(input)
}
