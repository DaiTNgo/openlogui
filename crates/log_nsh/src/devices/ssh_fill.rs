//! Helpers that fill the SSH form for the user: a pasted `user@host:port` or `ssh -p 2222 user@host`
//! split into User, Host and Port; the `Host` entries of `~/.ssh/config` offered in a popup under Host (a
//! pick fills the rest and sets Source as Import does); and, beside Key file, Browse… and the keys
//! of `~/.ssh`. The files are read through log_core's home helpers, so a test points them at a
//! temporary HOME.

use super::settings::{self, ADDING};
use log_core::device::{Device, SignIn};
use crate::kit::*;
use nsh_base::theme;
use crate::ws::*;
use nsh_core::keymap::When;
use nsh_core::overlay::{Align, Placement};
use log_core::remote::{quick, ssh_config};
use nsh_core::element::desktop::{MenuItem, popup_menu};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::rc::Rc;

/// How many `Host` entries of the config the popup under Host shows before "more".
const SUGGESTED: usize = 8;
/// The one line kept under Host, so what it says never moves the fields below.
const SLOT_H: f32 = 17.0; // token-ok: one line of hint text with its leading

/// The Host field of the SSH Device `name` was pasted into, left, or submitted with `text`: when
/// it is `user@host[:port]` or an `ssh` command, the draft takes its user, host and port apart and
/// says so once (what it took, and that a path after the host is not kept). Returns the host the field shows from now on; `None` when `text` is a plain host.
pub(super) fn take_address(w: Ws, name: &str, text: &str) -> Option<String> {
    let a = quick::split_address(text)?;
    if a.user.is_none() && a.port.is_none() && a.host == text.trim() {
        return None;
    }
    let mut filled = Vec::new();
    settings::edit(w, name, |d| filled = apply_address(d, &a));
    // The host is rewritten either way; the note says what else was taken and what was left out.
    let typed = text.trim();
    let path = !typed.starts_with("ssh ") && typed.strip_prefix("ssh://").unwrap_or(typed).contains('/');
    let kept = if path { "; its path is not kept" } else { "" };
    w.say(if filled.is_empty() { format!("Kept the host of the address{kept}") } else { format!("Filled {} from the address{kept}", filled.join(" and ")) });
    Some(a.host)
}

/// The draft takes the parts of the address; the names of the ones the address held besides the host.
fn apply_address(d: &mut Device, a: &quick::Address) -> Vec<&'static str> {
    let mut filled = Vec::new();
    d.host = a.host.clone();
    if let Some(user) = &a.user {
        d.user = user.clone();
        filled.push("user");
    }
    if let Some(port) = a.port {
        d.port = port;
        filled.push("port");
    }
    filled
}

/// Picking a `Host` of the config: its address, user, port, key file and Jump Server (kept when the
/// Host names none) go into the draft, its Source is that Host (as Import sets it), and an empty Name becomes the alias.
fn apply_fill(d: &mut Device, f: &ssh_config::HostFill) {
    d.host = f.host.clone();
    d.user = f.user.clone();
    d.port = f.port;
    if let Some(key) = &f.key_file {
        d.sign_in = SignIn::Key;
        d.key_path = key.clone();
    }
    // A Jump Server already chosen stays when the config names none.
    if f.jump.is_some() {
        d.jump = f.jump.clone();
    }
    d.imported = Some(f.alias.clone());
    if d.name.trim().is_empty() {
        d.name = f.alias.clone();
    }
}

/// The `Host`s of the config whose alias holds what is typed in Host (all of them while it is empty).
fn matching<'a>(fills: &'a [ssh_config::HostFill], typed: &str) -> Vec<&'a ssh_config::HostFill> {
    let typed = typed.trim().to_lowercase();
    fills.iter().filter(|f| typed.is_empty() || f.alias.to_lowercase().contains(&typed)).collect()
}

/// The row an arrow key highlights among `len` rows, wrapping; from none, Down takes the first and
/// Up the last.
fn step(at: Option<usize>, len: usize, down: bool) -> Option<usize> {
    let last = len.checked_sub(1)?;
    Some(match (at, down) {
        (None, true) => 0,
        (None, false) => last,
        (Some(i), true) if i < last => i + 1,
        (Some(_), true) => 0,
        (Some(0), false) => last,
        (Some(i), false) => i.min(len) - 1,
    })
}

/// The Host row of the form, added to `v`. In the Add Device dialog with `Host`s in
/// `~/.ssh/config`, they are offered in a popup over the form under it: typing opens it, as do a
/// press on the field and Down; Up and Down move, Enter or a press picks (the form is filled),
/// Esc, leaving the field or a press outside closes it. Below the row, a slot of one line says how
/// to open it or, once one is picked, where the fields came from. Nothing here moves a field.
pub(super) fn host_with_suggestions(v: View, w: Ws, name: &str, host_row: View) -> View {
    if name != ADDING {
        return v.child(host_row);
    }
    let jumps: Vec<String> = w.dev.list.with_untracked(|l| l.iter().filter(|o| o.kind == log_core::device::Kind::Ssh).map(|o| o.name.clone()).collect());
    let fills = Rc::new(ssh_config::config_host_fills(&jumps));
    if fills.is_empty() {
        return v.child(host_row);
    }
    let open = w.dev.host_menu;
    open.set(false);
    let anchor = element_ref();
    let width = signal(0.0f32);
    let focused = signal(false);
    let at: Signal<Option<usize>> = signal(None);
    let n = name.to_string();
    let typed = computed(move || settings::draft(w, &n).map(|d| d.host).unwrap_or_default());
    // What Host held when last looked at: only a change of it opens the popup.
    let seen = signal(typed.get_untracked());
    let f = fills.clone();
    effect(move || {
        let host = typed.get();
        if host == seen.get_untracked() {
            return;
        }
        seen.set(host.clone());
        at.set(None);
        open.set(focused.get_untracked() && !matching(&f, &host).is_empty());
    });
    anchor.on_focus_in(move || focused.set(true));
    anchor.on_focus_out(move || {
        focused.set(false);
        open.set(false);
    });
    let f = fills.clone();
    let show = Rc::new(move || {
        if !matching(&f, &typed.get_untracked()).is_empty() {
            at.set(None);
            open.set(true);
        }
    });
    let pressed = show.clone();
    let host_row = host_row.element_ref(&anchor).on_layout(move |b: &Bounds<Points>| width.set(b.size.width.0)).on_press_down(move |_: &PressEvent| pressed());

    // The keys take the key from the field, only while each has something to do.
    let keys = KeyOptions { when: When::Always, over_focused: nsh_core::keymap::OverFocused::Always, ..KeyOptions::default() };
    let f = fills.clone();
    let arrows = when(move || focused.get(), move || {
        for (key, down) in [("down", true), ("up", false)] {
            let (f, show) = (f.clone(), show.clone());
            on_key_with(key, keys, move |_| {
                if !open.get_untracked() {
                    show();
                }
                if open.get_untracked() {
                    let len = matching(&f, &typed.get_untracked()).len().min(SUGGESTED);
                    at.set(step(at.get_untracked(), len, down));
                }
            });
        }
        view()
    });
    let escape = when(move || open.get(), move || {
        on_key_with("escape", keys, move |_| open.set(false));
        view()
    });
    // With no row highlighted, Enter stays Add.
    let f = fills.clone();
    let n = name.to_string();
    let enter = when(move || open.get() && at.get().is_some(), move || {
        let (f, n) = (f.clone(), n.clone());
        on_key_with("enter", keys, move |_| {
            let picked = at.get_untracked().and_then(|i| matching(&f, &typed.get_untracked()).get(i).map(|f| (*f).clone()));
            if let Some(fill) = picked {
                pick(w, &n, &fill, seen);
            }
        });
        view()
    });

    let n = name.to_string();
    let list = when(move || open.get(), move || {
        let (f, n) = (fills.clone(), n.clone());
        let rows = dynamic(move || {
            let host = typed.get();
            let found = matching(&f, &host);
            let mut col = view().child(view().px_2p5().py_1().child(ui("From ~/.ssh/config").text_xs().text_color(theme().muted_foreground)));
            for (i, fill) in found.iter().take(SUGGESTED).enumerate() {
                let (n2, f2) = (n.clone(), (*fill).clone());
                col = col.child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .h(px(size::ROW_H))
                        .px_2p5()
                        .cursor_pointer()
                        .bg(move || if at.get() == Some(i) { theme().primary_row() } else { theme().background })
                        .hover(|s| s.bg(crate::kit::colors::fg_over(alpha::HOVER_OVERLAY)))
                        .focusable(false)
                        .label(format!("Fill from Host {}", fill.alias))
                        .test_id(&format!("set-host-pick-{}", fill.alias))
                        .on_press(move || pick(w, &n2, &f2, seen))
                        .child(ui(fill.alias.clone()).flex_none().text_xs().text_color(theme().foreground))
                        .child(mono(format!("{}@{}", fill.user, fill.host)).flex_1().min_w(px(0.0)).truncate().text_xs().text_color(theme().faint())),
                );
            }
            if found.len() > SUGGESTED {
                col = col.child(view().px_2p5().py_1().child(ui(format!("{} more: type to narrow", found.len() - SUGGESTED)).text_xs().text_color(theme().hint())));
            }
            col
        });
        let card = view().w(px(width.get_untracked())).py_1().rounded_lg().border_1().border_color(theme().border).bg(theme().background).test_id("set-host-suggestions").child(rows);
        crate::kit::overlay::popover_at(&anchor, Placement::Bottom, Align::Start, sp::XS, move || open.set(false), card)
    });

    let n = name.to_string();
    let source = dynamic(move || match settings::draft(w, &n).and_then(|d| d.imported) {
        Some(alias) => view().child(text(format!("Filled from Host {alias} of ~/.ssh/config")).font_family(sans()).text_xs().text_color(theme().hint()).test_id("set-host-source")),
        None => view().child(text("Type or press Down for the Hosts of ~/.ssh/config").font_family(sans()).text_xs().text_color(theme().hint())),
    });
    // The popup and the keys are out of the flow: they take no room and no gap.
    v.child(host_row)
        .child(view().min_h(px(SLOT_H)).child(source))
        .child(view().absolute().child(arrows).child(escape).child(enter).child(list))
}

/// Fills the form from `fill` and shuts the popup; the Host it puts in is not typing (`seen`).
fn pick(w: Ws, name: &str, fill: &ssh_config::HostFill, seen: Signal<String>) {
    w.dev.host_menu.set(false);
    seen.set(fill.host.clone());
    settings::edit(w, name, |d| apply_fill(d, fill));
}

/// The Key file field with Browse… (the system's file dialog, starting at `~/.ssh`) and, when
/// `~/.ssh` has keys with a `.pub`, a menu of them, on its row: the field keeps its height.
pub(super) fn key_row(w: Ws, name: &str, key_field: View) -> View {
    key_row_in(w, name, "set", key_field)
}

/// [`key_row`] with `prefix` for the ids of its buttons (`set-key-browse`), for a second key field on the page.
pub(super) fn key_row_in(w: Ws, name: &str, prefix: &str, key_field: View) -> View {
    let a = name.to_string();
    let mut row = view().flex_row().items_end().gap_2().child(key_field).child(super::tab::button("Browse…", &format!("{prefix}-key-browse"), false, move || browse_key(w, &a)));
    let keys = ssh_config::config_identity_files();
    if !keys.is_empty() {
        let b = name.to_string();
        row = row.child(super::tab::button("~/.ssh keys", &format!("{prefix}-key-menu"), false, move || key_menu(w, &b, keys.clone())));
    }
    row
}

/// "Use only this key": its field with Browse… (a `.pub` file, the dialog starting at `~/.ssh`).
pub(super) fn preferred_key_row(w: Ws, name: &str, key_field: View) -> View {
    let a = name.to_string();
    view().flex_row().items_end().gap_2().child(key_field).child(super::tab::button("Browse…", "set-preferred-key-browse", false, move || browse_into(w, &a, "Public key", |d, p| d.preferred_key = p)))
}

fn browse_key(w: Ws, name: &str) {
    browse_into(w, name, "Key file", |d, p| d.key_path = p);
}

/// Browse… for a file of `~/.ssh`, put into the draft by `set`.
fn browse_into(w: Ws, name: &str, title: &'static str, set: fn(&mut Device, String)) {
    let n = name.to_string();
    w.root.run(|| {
        spawn(async move {
            let dialog = nsh_core::file_dialog::OpenDialog::files().title(title).button_label("Use").directory(ssh_config::config_ssh_dir());
            if let Ok(Some(mut paths)) = nsh_core::element::pick_paths(dialog).await {
                if let Some(path) = paths.pop() {
                    settings::edit(w, &n, |d| set(d, path.display().to_string()));
                }
            }
        })
    });
}

fn key_menu(w: Ws, name: &str, keys: Vec<String>) {
    let items: Vec<MenuItem> = keys
        .into_iter()
        .map(|path| {
            let label = std::path::Path::new(&path).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
            let n = name.to_string();
            MenuItem::new(label).on_select(move || {
                settings::edit(w, &n, |d| {
                    d.sign_in = SignIn::Key;
                    d.key_path = path.clone();
                })
            })
        })
        .collect();
    let _ = popup_menu(items);
}

#[cfg(test)]
mod tests {
    use super::*;
    use log_core::device::Kind;

    #[test]
    fn an_address_fills_user_host_and_port() {
        let mut d = Device::new("", Kind::Ssh);
        let a = quick::split_address("deploy@10.20.4.12:2222").unwrap();
        assert_eq!(apply_address(&mut d, &a), vec!["user", "port"]);
        assert_eq!((d.user.as_str(), d.host.as_str(), d.port), ("deploy", "10.20.4.12", 2222));
    }

    #[test]
    fn an_address_without_a_port_keeps_the_port() {
        let mut d = Device::new("", Kind::Ssh);
        d.port = 2200;
        let a = quick::split_address("ssh deploy@host").unwrap();
        assert_eq!(apply_address(&mut d, &a), vec!["user"]);
        assert_eq!((d.user.as_str(), d.host.as_str(), d.port), ("deploy", "host", 2200));
    }

    #[test]
    fn the_hosts_offered_are_those_whose_alias_holds_what_is_typed() {
        let host = |alias: &str| ssh_config::HostFill { alias: alias.into(), host: "10.0.0.1".into(), user: "me".into(), port: 22, key_file: None, jump: None };
        let fills = [host("bastion"), host("Prod-db")];
        let aliases = |typed: &str| matching(&fills, typed).iter().map(|f| f.alias.as_str()).collect::<Vec<_>>();
        assert_eq!(aliases(""), vec!["bastion", "Prod-db"]);
        assert_eq!(aliases(" prod "), vec!["Prod-db"]);
        assert!(aliases("deploy@10.0.0.1").is_empty());
    }

    #[test]
    fn the_arrows_move_the_highlight_and_wrap() {
        assert_eq!(step(None, 3, true), Some(0));
        assert_eq!(step(None, 3, false), Some(2));
        assert_eq!(step(Some(2), 3, true), Some(0));
        assert_eq!(step(Some(0), 3, false), Some(2));
        assert_eq!(step(Some(1), 3, false), Some(0));
        assert_eq!(step(None, 0, true), None);
    }

    #[test]
    fn a_picked_host_fills_the_form_and_the_source() {
        let mut d = Device::new("", Kind::Ssh);
        let f = ssh_config::HostFill { alias: "db".into(), host: "10.0.1.9".into(), user: "dba".into(), port: 2222, key_file: Some("/home/me/.ssh/id_db".into()), jump: Some("bastion".into()) };
        apply_fill(&mut d, &f);
        assert_eq!((d.name.as_str(), d.host.as_str(), d.user.as_str(), d.port), ("db", "10.0.1.9", "dba", 2222));
        assert_eq!((d.sign_in, d.key_path.as_str(), d.jump.as_deref(), d.imported.as_deref()), (SignIn::Key, "/home/me/.ssh/id_db", Some("bastion"), Some("db")));
    }

    #[test]
    fn a_picked_host_keeps_a_typed_name_and_the_sign_in_it_has_no_key_for() {
        let mut d = Device::new("lab", Kind::Ssh);
        d.sign_in = SignIn::Password;
        let f = ssh_config::HostFill { alias: "db".into(), host: "db".into(), user: "me".into(), port: 22, key_file: None, jump: None };
        apply_fill(&mut d, &f);
        assert_eq!((d.name.as_str(), d.sign_in), ("lab", SignIn::Password));
    }
}
