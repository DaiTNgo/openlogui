//! Device Settings: keepalive and port forward rules.

use crate::devices::settings::field;
use crate::devices::settings::number_of;
use crate::devices::settings::section_help;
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
        .child(view().test_id("set-keepalive-line").child(dynamic(move || {
            let line = draft(w, &nl).map(|d| d.keepalive_line()).unwrap_or_default();
            text(line).font_family(sans()).text_xs().text_color(theme().hint())
        })))
}

/// The warning under a rule that listens beyond this computer.
pub(in crate::devices) const EXPOSED_WARNING: &str = "Anyone on your network can use this tunnel";

/// Port forwards (SSH): the rules of this Device, one row each (type, listening address and port,
/// destination, a label), "Add rule", and a warning under a rule that listens beyond this
/// computer. Whether a rule is on is not here: the Device tab switches them (they are all off at
/// app start).
pub(super) fn port_forwards(v: View, w: Ws, n: &str, d: &Device) -> View {
    let mut v = v.child(section_help("Port forwards", "Rules are switched on from the Device tab and are all off when the app starts. A rule that is on keeps the Device connected."));
    for (i, f) in d.forwards.iter().enumerate() {
        v = v.child(forward_row(w, n, i, f.kind, &f.id));
    }
    let k = n.to_string();
    v.child(view().pt_2().child(crate::devices::tab::button("Add rule", "set-fwd-add", false, move || edit(w, &k, |d| d.forwards.push(Forward::new(ForwardKind::Local))))))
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
        .child(second)
        .child(view().test_id(&format!("set-fwd-{i}-warn")).child(dynamic(move || {
            let exposed = draft(w, &nw).and_then(|d| d.forwards.get(i).map(Forward::is_exposed)).unwrap_or(false);
            if exposed { view().child(text(EXPOSED_WARNING).font_family(sans()).text_xs().text_color(theme().warn_text())) } else { view() }
        })))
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
