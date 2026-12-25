//! Device Settings: Route (Jump Server, proxy, command).

use crate::devices::settings::draft_field;
use crate::devices::settings::field_hint;
use crate::devices::settings::outlined;
use crate::devices::settings::problems_of;
use crate::devices::settings::section;
use crate::devices::settings::slot;
use crate::devices::settings::target;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device::Device;
use log_core::device::RouteChoice;
use log_core::remote::server::ProxyKind;
use nsh_base::SelectEntry;
use nsh_base::SelectEvent;
use nsh_base::SelectItem;
use nsh_base::SelectValue;
use nsh_base::select;
use nsh_base::theme;
use super::form::draft;
use super::form::edit;
use super::form::port_of;
use super::fields::region;

/// The Jump Server menu and its trigger share this width: room for a name and its `user@host`.
pub(super) const ROUTE_MENU_W: f32 = 320.0;
/// The menu shows this many Devices before it scrolls; with more SSH Devices than this it has a filter.
pub(super) const ROUTE_MENU_ROWS: usize = 8;
/// A hop count past which the route line stops following Jump Servers (`MAX_JUMPS` is 4).
pub(super) const ROUTE_LINE_HOPS: usize = 16;

/// Why `other` cannot be the Jump Server of the Device `name`: it is that Device, or it already
/// goes through it (a loop). `None` when it can.
pub(super) fn jump_blocked(list: &[Device], name: &str, other: &str) -> Option<&'static str> {
    if other == name {
        return Some("this Device");
    }
    let mut cur = other;
    for _ in 0..=list.len() {
        let Some(next) = list.iter().find(|o| o.name == cur).and_then(|o| o.jump.as_deref()) else { return None };
        if next == name {
            return Some("goes through this Device");
        }
        cur = next;
    }
    None
}

/// Where a Jump Server is reached, in the route line: `user@host`, with the port when it is not 22.
pub(super) fn hop_at(d: &Device) -> String {
    let at = if d.user.is_empty() { d.host.clone() } else { format!("{}@{}", d.user, d.host) };
    if d.port == 22 { at } else { format!("{at}:{}", d.port) }
}

/// The route line as hops, each a run of (text, faint) pieces: this computer, the Jump Servers from
/// the outermost in, then `d`'s own address, where it goes (`user@host:port`; "(host)" faint while
/// Host is empty). Built from addresses, not names.
pub(super) fn route_hops(list: &[Device], d: &Device, this: &str) -> Vec<Vec<(String, bool)>> {
    let mut jumps: Vec<Vec<(String, bool)>> = Vec::new();
    let mut seen: Vec<&str> = vec![d.name.as_str()];
    let mut cur = d.jump.as_deref();
    while let Some(j) = cur {
        if seen.contains(&j) || jumps.len() >= ROUTE_LINE_HOPS {
            break;
        }
        seen.push(j);
        match list.iter().find(|o| o.name == j) {
            Some(o) => {
                jumps.push(vec![(hop_at(o), false)]);
                cur = o.jump.as_deref();
            }
            None => {
                jumps.push(vec![(j.to_string(), true)]);
                break;
            }
        }
    }
    jumps.reverse();
    let last = if d.host.is_empty() {
        let mut parts = Vec::new();
        if !d.user.is_empty() {
            parts.push((format!("{}@", d.user), false));
        }
        parts.push(("(host)".to_string(), true));
        parts
    } else if d.user.is_empty() {
        vec![(format!("{}:{}", d.host, d.port), false)]
    } else {
        vec![(format!("{}@{}:{}", d.user, d.host, d.port), false)]
    };
    let mut hops = vec![vec![(this.to_string(), false)]];
    // A Proxy is a hop of the line; a Proxy command is one too, said as the Device row says it.
    if let Some(p) = &d.proxy {
        hops.push(vec![(if p.host.trim().is_empty() { format!("{} (proxy)", p.kind.label()) } else { format!("{} {}:{}", p.kind.label(), p.host.trim(), p.port) }, false)]);
    } else if d.command.is_some() {
        hops.push(vec![("via command".to_string(), false)]);
    }
    hops.extend(jumps);
    hops.push(last);
    hops
}

/// Route (SSH): one of Direct, Jump Server, Proxy, Proxy command (ADR-0045), then what the chosen
/// way needs, and the route line.
pub(super) fn route(v: View, w: Ws, n: &str) -> View {
    let ways = RouteChoice::ALL
        .iter()
        .map(|&c| {
            let id = format!("set-route-{}", match c {
                RouteChoice::Direct => "direct",
                RouteChoice::Jump => "jump",
                RouteChoice::Proxy => "proxy",
                RouteChoice::Command => "command",
            });
            segment(c, c.label(), id)
        })
        .collect();
    let (k, nv) = (n.to_string(), n.to_string());
    let chosen = move || draft(w, &nv).map_or(RouteChoice::Direct, |d| d.route_choice());
    let part = view().gap_1().child(segments("Route", ways).value(chosen).on_change(move |c| edit(w, &k, |d| d.set_route(c))).self_start());
    let nr = n.to_string();
    let part = part.child(region(w, n, |d| d.route_choice(), move |d| {
        let part = view().gap_1();
        match d.route_choice() {
            RouteChoice::Direct => part.child(route_line(w, &nr)),
            RouteChoice::Jump => jump_route(part, w, &nr),
            RouteChoice::Proxy => proxy_route(part, w, &nr, &d).child(route_line(w, &nr)),
            RouteChoice::Command => command_route(part, w, &nr).child(route_line(w, &nr)),
        }
    }));
    v.child(section("Route")).child(outlined(w, n, "route", part))
}

/// Route › Proxy: its type (SOCKS5, SOCKS4, HTTP), host, port, user; the password is asked.
pub(super) fn proxy_route(v: View, w: Ws, n: &str, d: &Device) -> View {
    let kind = d.proxy.as_ref().map(|p| p.kind).unwrap_or_default();
    let kinds = [ProxyKind::Socks5, ProxyKind::Socks4, ProxyKind::Http].iter().map(|&k| segment(k, k.label(), format!("set-proxy-{}", k.label().to_lowercase()))).collect();
    let (name, nv) = (n.to_string(), n.to_string());
    let chosen = move || draft(w, &nv).and_then(|d| d.proxy.as_ref().map(|p| p.kind)).unwrap_or(kind);
    let types = segments("Proxy type", kinds).value(chosen).on_change(move |k: ProxyKind| {
        edit(w, &name, |d| {
            if let Some(p) = d.proxy.as_mut() {
                // The port follows the type while it still holds the old type's usual one.
                if p.port == p.kind.default_port() {
                    p.port = k.default_port();
                }
                p.kind = k;
            }
        })
    });
    v.child(view().pt_2().child(types.self_start()))
        .child(view().flex_row().gap_2p5().pt_1p5().items_end()
            .child(field_hint(w, n, "Proxy host", "set-proxy-host", true, "proxy.corp", |d| d.proxy.as_ref().map(|p| p.host.clone()).unwrap_or_default(), |d, s| {
                if let Some(p) = d.proxy.as_mut() {
                    p.host = s.to_string();
                }
            }))
            .child(draft_field(w, n, "Port", "set-proxy-port", true, |d| d.proxy.as_ref().map(|p| p.port.to_string()).unwrap_or_default(), |d, s| {
                if let Some(p) = d.proxy.as_mut() {
                    p.port = port_of(s);
                }
            })))
        .child(slot(w, n, &["set-proxy-host", "set-proxy-port"], || None))
        .child(field_hint(w, n, "User (optional)", "set-proxy-user", true, "", |d| d.proxy.as_ref().map(|p| p.user.clone()).unwrap_or_default(), |d, s| {
            if let Some(p) = d.proxy.as_mut() {
                p.user = s.to_string();
            }
        }))
        .child(note("With a user, the proxy's password is asked when connecting; kept in the Keychain only if you say so there.", NoteTone::Hint).mt_1p5())
}

/// Route › Proxy command: the command, as OpenSSH's `ProxyCommand`, and what it means.
pub(super) fn command_route(v: View, w: Ws, n: &str) -> View {
    v.child(view().pt_2().child(field_hint(w, n, "Command", "set-proxy-command", true, "ssh -W %h:%p gw.corp", |d| d.command.clone().unwrap_or_default(), |d, s| d.command = Some(s.to_string()))))
        .child(slot(w, n, &["set-proxy-command"], || None))
        .child(note("Runs on this computer each time this Device connects; its input and output carry the SSH connection. %h host, %p port, %r user, %n the host as typed, %% a %.", NoteTone::Warn).mt_1p5().test_id("set-proxy-command-note"))
}

/// The route line's height: two lines and the space above them, whatever the chain.
const ROUTE_LINE_H: f32 = 40.0; // token-ok: two lines of mono hint text under their gap
/// More hops than this and the middle of the line is left out.
const ROUTE_LINE_SHOWN: usize = 4;

/// The hops the line shows: the first two, how many more, and the Device; all of them when few.
fn shortened(mut hops: Vec<Vec<(String, bool)>>) -> Vec<Vec<(String, bool)>> {
    if hops.len() > ROUTE_LINE_SHOWN {
        let out = hops.len() - 3;
        hops.splice(2..2 + out, [vec![(format!("… {out} more"), true)]]);
    }
    hops
}

/// The route line: this computer, the proxy or command or Jump Servers, then the Device. A long
/// chain is shortened in the middle; the whole path is its label and its tooltip.
pub(super) fn route_line(w: Ws, n: &str) -> impl IntoElement {
    let nr = n.to_string();
    dynamic(move || {
        let Some(d) = draft(w, &nr) else { return view() };
        let hops = w.dev.list.with(|l| route_hops(l, &d, crate::kit::os_words::this_computer_here()));
        let full = hops.iter().map(|h| h.iter().map(|(t, _)| t.as_str()).collect::<String>()).collect::<Vec<_>>().join(" → ");
        let mut row = view()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_1p5()
            .pt_1p5()
            .h(px(size::text_h(ROUTE_LINE_H)))
            .overflow_hidden()
            .focusable(true)
            .label(full.clone())
            .tooltip(crate::kit::overlay::tip_wrapped(full))
            .test_id("set-route");
        for (i, hop) in shortened(hops).into_iter().enumerate() {
            if i > 0 {
                row = row.child(mono("→").text_xs().text_color(theme().faint()));
            }
            // A hop longer than the row is cut in its middle: a host is told apart by its end.
            let mut one = view().flex_row().min_w(px(0.0)).max_w(relative(1.0));
            for (t, faint) in hop {
                one = one.child(mono(t).flex_shrink(1.0).min_w(px(0.0)).number_of_lines(1u32).text_overflow(nsh_core::EllipsizeMode::Middle).text_xs().text_color(if faint { theme().faint() } else { theme().muted_foreground }));
            }
            row = row.child(one);
        }
        row
    })
}

/// Route › Jump Server: a Jump Server, or none: a menu under its trigger (None (direct) first, then the SSH
/// Devices by name with their `user@host`, a filter when there are many; the ones that would loop
/// are greyed), and the route line from addresses.
pub(super) fn jump_route(v: View, w: Ws, n: &str) -> View {
    let key = n.to_string();
    let open = w.dev.route_menu;
    if open.with_untracked(|o| o.as_deref() == Some(n)) {
        open.set(None);
    }
    // What the picker shows follows the draft: a pick keeps the trigger, and the focus on it.
    let kj = key.clone();
    let jump = computed(move || draft(w, &kj).and_then(|d| d.jump));
    let current = computed(move || match jump.get() {
        None => ("None (direct)".to_string(), String::new()),
        Some(j) if j.is_empty() => ("Choose a Jump Server".to_string(), String::new()),
        Some(j) => {
            let at = w.dev.list.with(|l| l.iter().find(|o| o.name == j).map(hop_at).unwrap_or_default());
            (j, at)
        }
    });
    // Values of the picker's items: the two actions, and `d:` + a Device's name (so no Device's name can
    // be taken for an action).
    const PICK_NONE: &str = "@none";
    const PICK_NEW: &str = "@new";
    let chosen = move || {
        SelectValue::Controlled(match jump.get() {
            None => Some(PICK_NONE.into()),
            Some(j) if j.is_empty() => None,
            Some(j) => Some(format!("d:{j}").into()),
        })
    };
    // The trigger: the kit's box. `Select` makes it the combobox (role, label, expanded, keys, Down/Space/Return
    // to open, typeahead) and opens the list on a press, so it carries no `on_press` of its own.
    let ke = key.clone();
    let value = view()
        .flex_1()
        .min_w(px(0.0))
        .flex_row()
        .items_center()
        .gap_1p5()
        .child(dynamic(move || ui(current.get().0).flex_shrink(1.0).min_w(px(0.0)).number_of_lines(1u32).text_color(theme().foreground)))
        .child(view().flex_1().min_w(px(0.0)).child(dynamic(move || mono(current.get().1).text_xs().number_of_lines(1u32).text_color(theme().faint()))));
    let trigger = select_trigger(FieldSize::Medium, value, "set-route-menu", Some(ROUTE_MENU_W), move || problems_of(w, &ke, &["set-route-menu"]).is_some());

    // The open state stays `route_menu` (the Add Device dialog's Esc reads it).
    let km = key.clone();
    let on = computed(move || Some(open.with(|o| o.as_deref() == Some(km.as_str()))));
    let ks = key.clone();
    // Items: None (direct) first, Add new Jump Server… second, then the SSH Devices by name; the title
    // carries the address too, so the search finds a Device by either. A Device that would loop is
    // disabled (the row says why).
    let items = move || {
        w.dev.list.with(|l| {
            let mut items = vec![SelectItem::new(PICK_NONE, "None (direct)"), SelectItem::new(PICK_NEW, "Add new Jump Server…")];
            for o in l.iter().filter(|o| o.kind.can_be_jump_server()) {
                items.push(SelectItem::new(format!("d:{}", o.name), format!("{} {}", o.name, hop_at(o))).disabled(jump_blocked(l, &ks, &o.name).is_some()));
            }
            items
        })
    };
    let many = move || w.dev.list.with(|l| l.iter().filter(|o| o.kind.can_be_jump_server()).count() > ROUTE_MENU_ROWS);
    let kr = key.clone();
    // A row as it looked in the hand-made list: the name, then its `user@host` (or why it is off) in
    // mono, faint.
    let render = move |e: &SelectEntry| {
        let (label, hint, id) = match e.value.as_ref() {
            PICK_NONE => ("None (direct)".to_string(), String::new(), "set-jump-none".to_string()),
            PICK_NEW => ("Add new Jump Server…".to_string(), "a new SSH Device".to_string(), "set-newjump-item".to_string()),
            v => {
                let name = v.strip_prefix("d:").unwrap_or(v).to_string();
                let hint = w.dev.list.with(|l| match jump_blocked(l, &kr, &name) {
                    Some(why) => why.to_string(),
                    None => l.iter().find(|o| o.name == name).map(hop_at).unwrap_or_default(),
                });
                let id = format!("set-jump-{name}");
                (name, hint, id)
            }
        };
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .w_full()
            .h(px(size::text_h(size::ROW_H)))
            .px_2p5()
            .test_id(&id)
            .child(ui(label).flex_shrink(1.0).min_w(px(0.0)).number_of_lines(1u32).text_color(theme().foreground))
            .child(view().flex_1().min_w(px(0.0)).child(mono(hint).text_xs().number_of_lines(1u32).text_color(theme().faint())))
    };
    let kc = key.clone();
    let list_h = ROUTE_MENU_ROWS as f32 * size::text_h(size::ROW_H) + 2.0 * sp::XS;
    let picker = select()
        .test_id("set-route-list")
        .items(items)
        .value(chosen)
        .open(on)
        .searchable(many)
        .search_placeholder("Filter: name or address")
        .search_accessibility_label("Filter Jump Servers")
        .search_test_id("set-route-filter")
        .accessibility_label(computed(move || Some(SharedString::from(format!("Jump Server: {}", current.get().0)))))
        .offset(Points(sp::XS))
        .popup_class("rounded-lg border border-border bg-background")
        .list_class(format!("py-1 max-h-[{list_h}px]"))
        .item_class("focus:bg-accent selected:bg-accent disabled:opacity-50")
        .empty(empty_state("No SSH Device matches", NoteTone::Hint, "set-route-empty", Vec::new()))
        .trigger(trigger)
        .render_item(render)
        .on_open_change({
            let k = key.clone();
            move |e: &SelectEvent| {
                if let SelectEvent::OpenChange(next, _) = e {
                    open.set(if *next { Some(k.clone()) } else { None });
                }
            }
        })
        .on_change(move |v: &Option<SharedString>| match v.as_deref() {
            Some(PICK_NONE) => edit(w, &kc, |d| d.jump = None),
            Some(PICK_NEW) => crate::devices::jump_new::open(w, &kc),
            Some(v) => {
                let name = v.strip_prefix("d:").unwrap_or(v).to_string();
                edit(w, &kc, move |d| d.jump = Some(name));
            }
            None => {}
        });

    v.child(view().pt_2().element_ref(&target(n, "set-route-menu")).child(picker))
        .child(slot(w, n, &["set-route-menu"], || None))
        .child(route_line(w, n))
        .child(crate::devices::jump_new::panel(w, n))
}

#[cfg(test)]
mod tests {
    use super::*;
    use log_core::device::Kind;
    use crate::devices::settings::{By, adb_entered_by, adb_points_at, tcpip_note_shown};

    fn ssh(name: &str, user: &str, host: &str, jump: Option<&str>) -> Device {
        let mut d = Device::new(name, Kind::Ssh);
        d.user = user.to_string();
        d.host = host.to_string();
        d.jump = jump.map(str::to_string);
        d
    }

    fn line(hops: Vec<Vec<(String, bool)>>) -> String {
        hops.into_iter().map(|h| h.into_iter().map(|(t, _)| t).collect::<String>()).collect::<Vec<_>>().join(" → ")
    }

    #[test]
    fn route_line_is_made_of_addresses() {
        let list = vec![ssh("bastion", "deploy", "bastion", None)];
        let mut d = ssh("pi", "pi", "10.0.0.5", Some("bastion"));
        assert_eq!(line(route_hops(&list, &d, "This Mac")), "This Mac → deploy@bastion → pi@10.0.0.5:22");
        d.jump = None;
        assert_eq!(line(route_hops(&list, &d, "This Mac")), "This Mac → pi@10.0.0.5:22");
        d.user.clear();
        assert_eq!(line(route_hops(&list, &d, "This Mac")), "This Mac → 10.0.0.5:22");
    }

    #[test]
    fn route_line_shows_host_faint_while_it_is_empty() {
        let d = ssh("", "", "", None);
        let hops = route_hops(&[], &d, "This Mac");
        assert_eq!(hops.last().unwrap(), &vec![("(host)".to_string(), true)]);
        let d = ssh("", "pi", "", None);
        assert_eq!(route_hops(&[], &d, "This Mac").last().unwrap(), &vec![("pi@".to_string(), false), ("(host)".to_string(), true)]);
    }

    #[test]
    fn route_line_follows_a_chain_from_the_outermost_jump() {
        let mut inner = ssh("inner", "ops", "10.1.0.2", Some("outer"));
        inner.port = 2222;
        let list = vec![ssh("outer", "deploy", "bastion", None), inner];
        let d = ssh("pi", "pi", "10.0.0.5", Some("inner"));
        assert_eq!(line(route_hops(&list, &d, "This Mac")), "This Mac → deploy@bastion → ops@10.1.0.2:2222 → pi@10.0.0.5:22");
    }

    #[test]
    fn a_long_route_line_is_shortened_in_the_middle() {
        let hop = |t: &str| vec![(t.to_string(), false)];
        let all = vec![hop("This Mac"), hop("a"), hop("b"), hop("c"), hop("pi")];
        assert_eq!(line(shortened(all)), "This Mac → a → … 2 more → pi");
        assert_eq!(line(shortened(vec![hop("This Mac"), hop("a"), hop("b"), hop("pi")])), "This Mac → a → b → pi");
    }

    #[test]
    fn adb_points_at_its_serial_else_its_address() {
        let mut d = Device::new("pixel", Kind::Adb);
        assert_eq!((adb_points_at(&d), adb_entered_by(&d)), (None, None));
        d.host = "192.168.1.20".into();
        assert_eq!((adb_points_at(&d), adb_entered_by(&d)), (Some("Address 192.168.1.20:5555".to_string()), Some(By::Wifi)));
        d.adb_serial = " R58N ".into();
        // Switch to Wi-Fi keeps the serial (it checks the phone at the address is the same one): the address is how it is reached.
        assert_eq!((adb_points_at(&d), adb_entered_by(&d)), (Some("Address 192.168.1.20:5555 (serial R58N)".to_string()), Some(By::Wifi)));
        d.host.clear();
        assert_eq!((adb_points_at(&d), adb_entered_by(&d)), (Some("Serial R58N".to_string()), Some(By::Usb)));
        d.adb_any = Some(log_core::adb::Any::Usb);
        d.adb_serial.clear();
        assert_eq!((adb_points_at(&d), adb_entered_by(&d)), (Some("Any USB device".to_string()), Some(By::AnyUsb)));
        d.adb_any = Some(log_core::adb::Any::Emulator);
        assert_eq!((adb_points_at(&d), adb_entered_by(&d)), (Some("Any emulator".to_string()), Some(By::AnyEmulator)));
    }

    #[test]
    fn the_tcpip_note_is_for_port_5555_on_an_address_only() {
        let mut d = Device::new("pixel", Kind::Adb);
        assert!(!tcpip_note_shown(&d), "no address yet");
        d.host = "192.168.1.20".into();
        assert!(tcpip_note_shown(&d));
        d.port = 40123;
        assert!(!tcpip_note_shown(&d), "a paired port is encrypted");
    }

    #[test]
    fn jump_menu_greys_self_and_loops() {
        let list = vec![ssh("a", "u", "a", Some("b")), ssh("b", "u", "b", Some("c")), ssh("c", "u", "c", None), ssh("d", "u", "d", None)];
        assert_eq!(jump_blocked(&list, "c", "c"), Some("this Device"));
        assert_eq!(jump_blocked(&list, "c", "a"), Some("goes through this Device"));
        assert_eq!(jump_blocked(&list, "c", "b"), Some("goes through this Device"));
        assert_eq!(jump_blocked(&list, "c", "d"), None);
        assert_eq!(jump_blocked(&list, "", "a"), None, "a Device not saved yet is in no chain");
    }
}

