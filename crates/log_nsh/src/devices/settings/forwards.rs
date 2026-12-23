//! Device Settings: keepalive and port forward rules.

use crate::devices::settings::draft_field;
use crate::devices::settings::number_of;
use crate::devices::settings::problems_of;
use crate::devices::settings::section_help;
use crate::devices::settings::section_with;
use crate::devices::settings::slot;
use crate::devices::settings::target;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device::Device;
use log_core::remote::server::Forward;
use log_core::remote::server::ForwardKind;
use nsh_base::theme;
use super::form::ADDING;
use super::form::draft;
use super::form::edit;
use super::form::port_of;
use super::fields::region;

/// Keepalive (SSH): "Keepalive every N s" and "Lost after N missed", and what they make together.
pub(super) fn keepalive(v: View, w: Ws, n: &str) -> View {
    let nl = n.to_string();
    v.child(section_help("Keepalive", "ServerAliveInterval and ServerAliveCountMax in ~/.ssh/config."))
        .child(
            view()
                .flex_row()
                .gap_2p5()
                .child(draft_field(w, n, "Keepalive every (s)", "set-keepalive", true, |d| d.keepalive_secs.to_string(), |d, s| d.keepalive_secs = number_of(s)))
                .child(draft_field(w, n, "Lost after (missed)", "set-keepalive-missed", true, |d| d.keepalive_missed.to_string(), |d, s| d.keepalive_missed = number_of(s))),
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
pub(super) fn port_forwards(v: View, w: Ws, n: &str) -> View {
    let k = n.to_string();
    let add = btn("Add rule", "set-fwd-add").on_press(move || edit(w, &k, |d| d.forwards.push(Forward::new(ForwardKind::Local))));
    let help = note("Rules are switched on from the Device tab and are all off when the app starts. A rule that is on keeps the Device connected.", NoteTone::Hint);
    let nl = n.to_string();
    let rules = computed(move || draft(w, &nl).map(|d| d.forwards.iter().enumerate().map(|(i, f)| (i, f.id.clone())).collect::<Vec<_>>()).unwrap_or_default());
    let nr = n.to_string();
    // By place and id: adding a rule keeps the ones above it.
    let rows = each(rules, |r: &(usize, String)| r.clone(), move |r, _| {
        let (i, id) = r.get_untracked();
        forward_row(w, &nr, i, &id)
    });
    v.child(section_with("Port forwards", Some(add)).child(help)).child(rows)
}

pub(super) fn forward_row(w: Ws, n: &str, i: usize, id: &str) -> View {
    let kinds = ForwardKind::ALL.iter().map(|&k| segment(k, k.label(), format!("set-fwd-{i}-{}", k.label().to_lowercase()))).collect();
    let (name, nv) = (n.to_string(), n.to_string());
    let chosen = move || draft(w, &nv).and_then(|d| d.forwards.get(i).map(|f| f.kind)).unwrap_or(ForwardKind::Local);
    let types = segments("Forward type", kinds).value(chosen).on_change(move |k| edit(w, &name, |d| change_kind(d, i, k)));
    let del = n.to_string();
    // A rule saved has a switch here too (it uses the saved rule: Save first to switch an edited one).
    let mut head = view().flex_row().items_center().gap_2p5().child(types.self_start());
    if !id.is_empty() && n != ADDING {
        head = head.child(crate::devices::forwards::switch_cell(w, n, id));
    }
    let nr = n.to_string();
    view()
        .gap_1()
        .pb_2p5()
        .child(head.child(btn("Delete", format!("set-fwd-{i}-delete")).on_press(move || edit(w, &del, |d| {
            if i < d.forwards.len() {
                d.forwards.remove(i);
            }
        }))))
        .child(region(w, n, move |d| d.forwards.get(i).map(|f| f.kind), move |d| d.forwards.get(i).map_or_else(view, |f| rule_fields(w, &nr, i, f.kind))))
}

/// What a rule of `kind` needs: where it listens, who can use it, and its destination.
fn rule_fields(w: Ws, n: &str, i: usize, kind: ForwardKind) -> View {
    let mut fields = view().flex_row().gap_2p5().child(rule_field(w, n, i, if kind == ForwardKind::Remote { "Listen on (server)" } else { "Listen on" }, "bind-addr", if kind == ForwardKind::Remote { "server default" } else { "127.0.0.1" }, |f| f.bind_addr.clone(), |f, s| f.bind_addr = s.trim().to_string()));
    fields = fields.child(rule_field(w, n, i, "Port", "bind-port", "", |f| if f.bind_port == 0 { String::new() } else { f.bind_port.to_string() }, |f, s| f.bind_port = port_of(s)));
    let mut second = view().flex_row().gap_2p5();
    if kind.has_destination() {
        second = second
            .child(rule_field(w, n, i, if kind == ForwardKind::Remote { "To (here)" } else { "To (from the server)" }, "dest-host", "db.internal", |f| f.dest_host.clone(), |f, s| f.dest_host = s.trim().to_string()))
            .child(rule_field(w, n, i, "Port", "dest-port", "", |f| if f.dest_port == 0 { String::new() } else { f.dest_port.to_string() }, |f, s| f.dest_port = port_of(s)));
    } else {
        second = second.child(note("A SOCKS5 proxy: each program names where it goes.", NoteTone::Hint));
    }
    second = second.child(rule_field(w, n, i, "Label", "label", "optional", |f| f.label.clone(), |f, s| f.label = s.to_string()));
    view()
        .gap_1()
        .child(fields)
        .child(view().test_id(&format!("set-fwd-{i}-warn")).child(listen_slot(w, n, i)))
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
    message_slot(&format!("set-fwd-{i}"), error, move || {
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
    let mut input = field()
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
    labelled(label.to_string(), input)
}
