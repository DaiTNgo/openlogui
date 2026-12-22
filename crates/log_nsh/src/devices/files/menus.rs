//! Device Files: columns menu, rename row, folder menu and context menus.

use crate::devices::files::COLS_MENU_W;
use crate::devices::FollowIn;
use crate::devices::files::is_adb;
use crate::devices::files::is_ssh;
use crate::devices::files::upload_into;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::overlay::menu_check_row;
use crate::kit::overlay::menu_list;
use crate::kit::overlay::menu_popup_style;
use crate::kit::overlay::menu_row;
use crate::kit::overlay::menu_sep;
use nsh_base::ContextMenuElement;
use nsh_base::ContextMenuEvents;
use nsh_base::MenuEvent;
use nsh_base::context_menu;
use nsh_base::menu;
use nsh_base::theme;
use nsh_core::element::input;
use nsh_core::overlay::Align;
use nsh_core::overlay::Placement;
use nsh_icon_lucide::Lucide;
use super::NAME_INSET;
use super::super::files_view;

/// The Columns button of the header and its menu: Permissions and Owner, on or off (checkable items; the menu
/// stays open while they are ticked). `open` is the menu's state.
pub(super) fn cols_menu(w: Ws, open: Signal<bool>) -> View {
    let fv = w.dev.fview;
    let item = |label: &'static str, id: &'static str, on: fn(&files_view::FilesView) -> bool, flip: fn(&mut files_view::FilesView)| {
        menu_check_row(label, move || on(&fv.get()), id, move || {
            let mut v = fv.get_untracked();
            flip(&mut v);
            fv.set(v);
            v.save();
        })
    };
    let list = menu_list("dev-cols-menu")
        .child(item("Permissions", "dev-col-perm", |v| v.perm, |v| v.perm = !v.perm))
        .child(item("Owner", "dev-col-owner", |v| v.owner, |v| v.owner = !v.owner));
    let trigger = box_btn(size::BTN_SM, size::BTN_XS)
        .rounded_md()
        .label("Columns")
        .test_id("dev-cols")
        .child(icon(Lucide::Columns3, size::ICON_SM).text_color(theme().muted_foreground));
    view().flex_none().child(
        menu()
            .open(move || Some(open.get()))
            .on_open_change(move |e: &MenuEvent| {
                if let MenuEvent::OpenChange(now, _) = e {
                    open.set(*now);
                }
            })
            .placement(Placement::Bottom)
            .align(Align::End)
            .offset(Points(sp::XS))
            .popup_style(menu_popup_style(COLS_MENU_W))
            .trigger(trigger)
            .child(list),
    )
}

/// The two places a Follow can read into, under `caption`: items `<id>-new` and
/// `<id>-open` of the menu `m`. Asked at each Follow; the choice is not remembered.
pub(super) fn follow_rows(m: View, caption: impl Into<SharedString>, id: &str, bold: bool, go: impl Fn(FollowIn) + Clone + 'static) -> View {
    let other = go.clone();
    let m = match caption.into() {
        c if c.is_empty() => m,
        c => m.child(view().px_2p5().pt_1().child(ui(c).text_xs().text_color(theme().faint()))),
    };
    m.child(menu_row("New Live Log Space", "", false, bold, &format!("{id}-new"), move || go(FollowIn::New)))
        .child(menu_row("The open Live Log Space of this Device", "", false, false, &format!("{id}-open"), move || other(FollowIn::Open)))
}

/// The name field of a row being renamed, or of a new folder or file at the
/// top of the list: Enter saves, Esc cancels, a click elsewhere saves a
/// Rename and cancels a new one; a name refused is said under it.
pub(super) fn edit_row(w: Ws, name: &str, ed: &crate::devices::Edit, folder: bool) -> View {
    let text = crate::devices::edit_text(name);
    // The name without its extension is selected (a folder's whole name).
    let stem = match text.rfind('.') {
        Some(i) if i > 0 && !folder => i,
        _ => text.encode_utf16().count(),
    };
    let stem = text[..stem.min(text.len())].encode_utf16().count() as u32;
    let (id, what) = match &ed.kind {
        crate::devices::EditKind::Rename(_) => ("dev-rename-name", "New name"),
        crate::devices::EditKind::NewFolder => ("dev-mkdir-name", "Name of the new folder"),
        crate::devices::EditKind::NewFile => ("dev-newfile-name", "Name of the new file"),
    };
    let (na, nb, nc, nd) = (name.to_string(), name.to_string(), name.to_string(), name.to_string());
    let devs = w.dev;
    let mut v = view().pl_2p5().pr_1p5().py_1().test_id("dev-edit-row").child(
        view()
            .flex_row()
            .items_center()
            .gap_1p5()
            .child(icon(if folder { Lucide::Folder } else { Lucide::File }, size::ICON).text_color(theme().muted_foreground))
            .child(
                input()
                    .flex_1()
                    .h(px(size::ROW_H))
                    .px_1p5()
                    .rounded_md()
                    .border_1()
                    .border_color(if ed.error.is_some() { theme().destructive } else { theme().primary_border() })
                    .bg(theme().background)
                    .font_family(crate::kit::mono_family())
                    .text_xs()
                    .label(format!("{what}: Enter saves, Esc cancels"))
                    .value(text.clone())
                    .selected_range((0, stem))
                    .auto_focus(true)
                    .on_focus(move || crate::devices::set_list_focus(devs, &nd, false))
                    .on_change(move |s: &str| crate::devices::set_edit_text(&na, s))
                    .on_submit(move |s: &str| crate::devices::edit_commit(w, &nb, s))
                    .on_key_press({
                        let n = nc.clone();
                        move |k: &str| {
                            if k.eq_ignore_ascii_case("escape") {
                                crate::devices::edit_cancel(w, &n);
                            }
                        }
                    })
                    .on_blur(move || crate::devices::edit_blur(w, &nc))
                    .test_id(id),
            ),
    );
    if let Some(e) = &ed.error {
        v = v.child(ui(e.clone()).pl(px(NAME_INSET - sp::LG)).text_xs().text_color(theme().destructive).whitespace_normal().test_id("dev-edit-error"));
    }
    v
}

/// The menu of the folder shown (a right click on the list's empty space).
pub(super) fn dir_menu(w: Ws, name: &str) -> View {
    let devs = w.dev;
    let dir = devs.rt_with(name, |rt| rt.dir.clone());
    let n = name.to_string();
    let (a, b, c, d, e, f) = (n.clone(), n.clone(), n.clone(), n.clone(), n.clone(), n.clone());
    let (d1, d2, d3) = (dir.clone(), dir.clone(), dir.clone());
    let mut m = menu_list("dev-dir-menu").child(menu_row("New folder", "", false, false, "dev-dm-mkdir", Box::new(move || crate::devices::start_new(w, &a, true))));
    if !is_adb(devs, name) {
        m = m.child(menu_row("New file", "", false, false, "dev-dm-newfile", Box::new(move || crate::devices::start_new(w, &b, false))));
    }
    m = m
        .child(menu_row("Upload here…", "", false, false, "dev-dm-upload", Box::new(move || upload_into(w, &c, d1.clone(), false))))
        .child(menu_sep())
        .child(menu_row("Refresh", if apple_keys() { "⌘R" } else { "F5" }, false, false, "dev-dm-refresh", Box::new(move || crate::devices::refresh(w, &d))))
        .child(menu_row("Copy path", "", false, false, "dev-dm-copy-path", Box::new(move || {
            let _ = set_clipboard_text(d2.clone());
        })));
    if is_ssh(devs, name) {
        m = m.child(menu_row("Open in Shell", "cd", false, false, "dev-dm-cd", Box::new(move || crate::devices::cd_shell(w, &e, &d3))));
    }
    let _ = f;
    m
}

/// `trigger` with a `ContextMenu` on it (nsh-base): a right click opens `items` at the pointer, with the arrow
/// keys, Return, Escape and a press outside. The app keeps which menu is open (`open`): `opened` runs when the user
/// asks for it (select the row first there), `closed` when it closes however it did; setting the state true from
/// the app (the ⋯) opens it under the trigger. The items are made when it opens, not with the row.
pub(super) fn ctx_menu(trigger: View, open: impl Fn() -> bool + 'static, opened: impl Fn() + 'static, closed: impl Fn() + 'static, items: impl Fn() -> View + 'static, width: f32) -> View {
    view().child(ctx_menu_of(trigger, open, opened, closed, items, width, false))
}

/// [`ctx_menu`] around something that fills its parent (the list).
pub(super) fn ctx_menu_fill(trigger: View, open: impl Fn() -> bool + 'static, opened: impl Fn() + 'static, closed: impl Fn() + 'static, items: impl Fn() -> View + 'static, width: f32) -> View {
    view().flex_1().min_h(px(0.0)).child(ctx_menu_of(trigger, open, opened, closed, items, width, true))
}

pub(super) fn ctx_menu_of(trigger: View, open: impl Fn() -> bool + 'static, opened: impl Fn() + 'static, closed: impl Fn() + 'static, items: impl Fn() -> View + 'static, width: f32, fill: bool) -> ContextMenuElement {
    let m = context_menu()
        .open(move || Some(open()))
        .on_open_change(move |e: &ContextMenuEvents| {
            if let ContextMenuEvents::OpenChange(now, _) = e {
                if *now {
                    opened()
                } else {
                    closed()
                }
            }
        })
        .popup_style(menu_popup_style(width))
        .trigger(trigger)
        .child(dynamic(move || untracked(|| items())));
    if fill { m.flex_1().min_h(px(0.0)) } else { m }
}
