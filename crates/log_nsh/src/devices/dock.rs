//! The Devices panel of the left dock: one flat list sorted by name (no
//! groups, nothing nested), a filter on top (name, address, kind or tag:
//! `lab adb`), and the ▾ menu: Quick Connect, Import from ~/.ssh/config,
//! Add Device.
//!
//! A row says only what a Device is: its kind's icon with the connection's
//! dot, its name, its short address. A click opens its tab on Device
//! Settings; a double click opens it connecting. Closing the tab disconnects.
//! A right click opens its menu: Duplicate, Copy address, Delete Device…
//! (which asks on the row itself).

use nsh_icon_lucide::Lucide;
use super::{Conn, Retry, open, open_settings};
use log_core::device::{Device, Kind};
use crate::kit::*;
use crate::kit::Appearance;
use crate::kit::overlay::{MENU_CARD_W, menu_list, menu_popup_style, menu_row_with};
use nsh_base::{MenuEvent, menu};
use nsh_base::theme;
use crate::ws::*;
use nsh_core::element::{ElementRef, overlay};
use nsh_core::overlay::{Align, Placement};
use nsh_core::keymap::When;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;

pub fn kind_icon(k: Kind) -> nsh_icon::Icon {
    match k {
        Kind::Ssh => Lucide::KeyRound,
        Kind::Adb => Lucide::Smartphone,
        Kind::Serial => Lucide::Cable,
        Kind::Telnet => Lucide::SquareTerminal,
        Kind::Browser => Lucide::Globe,
    }
}

pub fn dot_color(c: Conn) -> AdaptiveColor {
    match c {
        Conn::On => theme().ok_dot(),
        Conn::Lost => theme().warn_dot(),
        Conn::Connecting => theme().ring,
        Conn::Off => theme().input,
    }
}

/// The panel under the dock's head (its ▾ menu and Quick Connect float: [`add_menu`]).
pub fn panel(w: Ws) -> View {
    let Ws { dev, .. } = w;
    let field = |id: &'static str, placeholder: &'static str, sig: Signal<String>| {
        field()
            .sized(FieldSize::Small)
            .words()
            .flex_1()
            .placeholder(placeholder)
            .value(sig)
            .on_change(move |s: &str| sig.set(s.to_string()))
            .test_id(id)
    };
    let q = dev.q;
    let filter = view().flex_none().flex_row().items_center().gap_1p5().px_2().pt_2().pb_1().child(icon(Lucide::Search, size::ICON_SM).text_color(theme().faint())).child(field("dev-filter", "Filter: name, address, kind or tag", q));

    // Built again only when the Devices or the filter change: a row stays
    // the same view while its tab opens or connects, so a double click on it
    // counts as one.
    // Focus goes to a neighbor row when the focused Device is deleted (the list as filtered).
    let rf = crate::kit::row_focus::RowFocus::new(move || {
        let q = q.get();
        dev.list.get().into_iter().filter(|d| d.matches(&q)).map(|d| d.name).collect()
    });
    let list = dynamic(move || {
        let all = dev.list.get();
        let q = q.get();
        let mut v = view().py_1().test_id("dev-list");
        if all.is_empty() {
            let add = |label: &'static str, id: &'static str, go: Box<dyn Fn()>| btn(label, id).tone(BtnTone::Accent).icon(Lucide::Plus).on_press(move || go()).mx_2().mb_1();
            return v
                .child(note("No Devices yet", NoteTone::Hint).mx_3p5().mt_2p5().mb_1p5())
                .child(add("Import from ~/.ssh/config…", "dev-import", Box::new(move || super::import_ssh_config(w))))
                .child(add("Add Device…", "dev-add", Box::new(move || super::add_device(w))));
        }
        let found: Vec<Device> = all.into_iter().filter(|d| d.matches(&q)).collect();
        if found.is_empty() {
            return v.child(empty_state(format!("No Device matches “{}”", q.trim()), NoteTone::Muted, "dev-none", Vec::new()));
        }
        for d in found {
            v = v.child(row(w, d, &rf));
        }
        v
    });

    view().flex_1().min_h(px(0.0)).test_id("devices-panel").child(filter).child(scroll().flex_1().min_h(px(0.0)).child(list))
}

/// The ▾ of the dock's head (`trigger`, with `anchor` its element ref) as the trigger of its `Menu`, and the Quick
/// Connect field, while the Devices panel shows: both float under the ▾, over the panel, and push nothing down.
pub fn add_menu(w: Ws, anchor: ElementRef, trigger: View) -> View {
    let Ws { dev, open_menu, .. } = w;
    let set_menu = move |on: bool| crate::files::picker::actions::set_open_menu(w, on);
    // Quick Connect: `user@host[:port][:/path]`, Enter opens it. It floats
    // under the ▾ too, like the menu, over the panel.
    let quick = when(move || dev.quick.get().is_some(), move || {
        let typed = signal(dev.quick.get_untracked().unwrap_or_default());
        let body = view()
            .px_2()
            .py_1()
            .gap_1()
            .child(cap("Quick Connect"))
            .child(
                view().flex_row().gap_1p5().child(
                    field()
                        .flex_1()
                        .placeholder("user@host[:port][:/path]")
                        .value(typed)
                        .on_change(move |s: &str| typed.set(s.to_string()))
                        .auto_focus(true)
                        .on_submit(move |s: &str| super::quick_connect(w, s))
                        .test_id("dev-quick"),
                ),
            )
            .child(note("Opens the Device with that address, saving it when it is new.", NoteTone::Hint));
        let card = popover_card(MENU_CARD_W).test_id("dev-quick-card").child(body);
        crate::kit::overlay::popover_at(&anchor, Placement::Bottom, Align::End, sp::XS, move || dev.quick.set(None), card)
    });

    let list = menu_list("dev-menu")
        .child(menu_row_with("Quick Connect…", "user@host, opened at once", w.palette.shortcut(log_core::keymap::Command::QuickConnect), false, false, "dev-menu-quick", move || dev.quick.set(Some(String::new()))))
        .child(menu_row_with("Import from ~/.ssh/config…", "every Host that is not a Device yet", "", false, false, "dev-menu-import", move || super::import_ssh_config(w)))
        .child(menu_row_with("Add Device…", "SSH, ADB or Browser", "", false, false, "dev-menu-add", move || super::add_device(w)));
    let menu = menu()
        .open(move || Some(open_menu.get()))
        .on_open_change(move |e: &MenuEvent| {
            if let MenuEvent::OpenChange(now, _) = e {
                if *now {
                    // Quick Connect floats where the menu does: one at a time.
                    dev.quick.set(None);
                }
                set_menu(*now);
            }
        })
        .placement(Placement::Bottom)
        .align(Align::End)
        .offset(Points(sp::XS))
        .popup_style(menu_popup_style(MENU_CARD_W))
        .trigger(trigger)
        .child(list);
    view().child(quick).child(menu)
}

/// One Device: its kind's icon with the connection's dot, its name (one
/// weight whether its tab shows or not: ticket 25), its short address. Click: its Settings. Double click: connect. Right click:
/// its menu ([`super::row_menu`]); while it asks "Delete …?", the question.
fn row(w: Ws, d: Device, rf: &crate::kit::row_focus::RowFocus<String>) -> View {
    let name = d.name.clone();
    let n = d.name.clone();
    // What the row shows of the Device's runtime state: the connection, what a lost one does next,
    // and why it failed while it is off. A memo, so a transfer chunk or another Device's write does not make the row again.
    // Read after the Delete? branch below, which therefore keeps its own overlay while one runs.
    let state = {
        let n = n.clone();
        computed(move || w.dev.rt.with(|m| m.get(&n).map(|r| (r.conn, r.retry, if r.conn == Conn::Off { r.error.clone() } else { String::new() }))).unwrap_or_default())
    };
    let look = dynamic(move || {
        if w.dev.deleting.with(|x| x.as_deref() == Some(n.as_str())) {
            return ask_delete(w, n.clone());
        }
        let shown = super::shown(w).as_deref() == Some(n.as_str());
        // Just added (the dialog's Add): the accent of a shown row for a moment, with no tab.
        let fresh = w.dev.just_added.with(|j| j.as_deref() == Some(n.as_str()));
        let on = shown || fresh;
        let (conn, retry, error) = state.get();
        let tip = match conn {
            Conn::On => format!("{} · connected", d.full()),
            Conn::Connecting => format!("{} · connecting", d.full()),
            Conn::Lost if retry == Retry::Stopped && d.asks => format!("{} · connection lost, waits for you", d.full()),
            Conn::Lost if retry == Retry::Stopped => format!("{} · connection lost, stopped retrying", d.full()),
            Conn::Lost => format!("{} · connection lost, retrying", d.full()),
            Conn::Off if !error.is_empty() => format!("{} · {error}", d.full()),
            Conn::Off => d.full(),
        };
        let row = list_row(format!("dev-look-{}", d.name))
            .appearance(RowAppearance::Sidebar)
            .selected(on)
            .face()
            .label(format!("{tip}\nClick: Settings · Double-click: connect"))
            .child(
                view()
                    .relative()
                    .flex_none()
                    .w(px(size::ICON_LG))
                    .h(px(size::ICON_LG))
                    .child(icon(kind_icon(d.kind), size::ICON).text_color(if on { theme().primary } else { theme().muted_foreground }))
                    .child(view().absolute().right(px(-2.0)).bottom(px(-1.0)).w(px(size::DOT)).h(px(size::DOT)).rounded_full().border_1().border_color(theme().sidebar).bg(dot_color(conn)).test_id(&format!("dev-dot-{}", d.name))), // token-ok: negative offset
            )
            .child(ui(d.name.clone()).flex_1().min_w(px(0.0)).truncate().text_color(if on { theme().primary } else { theme().foreground }))
            .child(text(d.short()).max_w(percentage(0.5)).truncate().font_family(sans()).text_xs().whitespace_nowrap().text_color(theme().faint()));
        if fresh { row.test_id("dev-just-added") } else { row }
    });
    let (m, asking) = (name.clone(), name.clone());
    view()
        .cursor_pointer()
        .test_id(&format!("dev-{name}"))
        .element_ref(&rf.item(&name))
        .on_focus(rf.on_focus(&name))
        .on_blur(rf.on_blur(&name))
        .on_press(move |e: &PressEvent| {
            if w.dev.deleting.with_untracked(|x| x.as_deref() == Some(asking.as_str())) {
                return;
            }
            if e.clicks >= 2 { open(w, &name) } else { open_settings(w, &name) }
        })
        .on_context_menu(move |e: &ContextMenuEvent| super::row_menu(w, &m, e.page_position))
        .child(look)
}

/// Delete Device… asks on the row: the same question as Device Settings'
/// Remove, with Delete and Cancel. Esc or a press anywhere else is Cancel.
/// The name is cut in its middle when the dock is narrow; the buttons always show.
fn ask_delete(w: Ws, name: String) -> View {
    let cancel = move || w.dev.deleting.set(None);
    let always = KeyOptions { when: When::Always, ..KeyOptions::default() };
    on_key_with("escape", always, move |_| cancel());
    let me = element_ref();
    let n = name.clone();
    view()
        .px_2p5()
        .py_1p5()
        .gap_1p5()
        .bg(theme().background)
        .border_l_1()
        .border_color(theme().destructive)
        .element_ref(&me)
        .test_id(&format!("dev-ask-delete-{name}"))
        .child(
            view()
                .flex_row()
                .items_center()
                .child(ui("Delete ").flex_none().text_color(theme().destructive))
                .child(ui(name.clone()).flex_shrink(1.0).min_w(px(0.0)).number_of_lines(1u32).text_overflow(nsh_core::EllipsizeMode::Middle).text_color(theme().destructive).font_weight(FontWeight::MEDIUM))
                .child(ui("?").flex_none().text_color(theme().destructive)),
        )
        .child(note_line("This cannot be undone.", NoteTone::Muted))
        .child(
            view()
                .flex_row()
                .gap_1p5()
                .justify_end()
                .child(btn("Cancel", "dev-delete-cancel").on_press(cancel))
                .child(btn("Delete", "dev-delete-go").appearance(Appearance::Primary).tone(BtnTone::Danger).on_press(move || super::remove(w, &n))),
        )
        .child(overlay().anchor(&me).on_press_outside(move |_: &Point<Points>| cancel()))
}
