//! Device Files: the selection bar (Open a copy, Follow).

use crate::devices::files::short;
use crate::devices::files::ROW_MENU_W;
use crate::devices::files::follow_rows;
use crate::kit::overlay::menu_list;
use crate::kit::overlay::menu_popup_style;
use nsh_base::MenuEvent;
use nsh_base::menu;
use nsh_core::overlay::Align;
use nsh_core::overlay::Placement;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device;
use nsh_base::theme;
use super::super::Conn;
use super::super::Rt;
use super::super::picked;

/// What will be read, Open a copy, Follow. Always there, so a row ticked
/// near the foot does not go under it (ticket 23, row 6): with nothing
/// ticked it says how to pick and its buttons are off. Folders ticked are
/// not read: it says they are for Download and Delete.
pub(super) fn selection(w: Ws, name: &str, files: Memo<Rt>) -> impl IntoElement {
    let n = name.to_string();
    // The Follow menu: where the Follow reads into.
    let open = signal(false);
    dynamic(move || {
        let rt = files.get();
        let all = picked(&rt);
        let picks = crate::devices::picked_files(&rt);
        let names: Vec<String> = picks.iter().map(|p| short(p)).collect();
        let glob = device::is_glob(&rt.path);
        // The Logcat row of an ADB Device, ticked: read live with the files, first.
        let logcat = rt.logcat_tick;
        let reads = picks.len() + usize::from(logcat);
        let what = if logcat {
            let named: Vec<String> = std::iter::once("logcat".to_string()).chain(names.iter().cloned()).collect();
            format!("{} selected: {}", named.len(), named.join(", "))
        } else if all.is_empty() {
            "Select files, or type a glob, to read them".to_string()
        } else if glob {
            format!("{} in {} — {} now", &rt.path[rt.dir.len()..], rt.dir, plural(picks.len(), "file"))
        } else if picks.len() < all.len() {
            format!("{} selected · {} to read", all.len(), plural(picks.len(), "file"))
        } else {
            format!("{} selected: {}", names.len(), names.join(", "))
        };
        // Follow reads the Logcat and the files; Open a copy only the files.
        let live = rt.conn == Conn::On && reads > 0;
        let copy_live = rt.conn == Conn::On && !picks.is_empty();
        let (a, b, c) = (n.clone(), n.clone(), n.clone());
        let picks_shown = !all.is_empty() || logcat;
        let follow = match (logcat, picks.len()) {
            (false, 0) => "Follow".to_string(),
            (false, k) => format!("Follow {}", plural(k, "file")),
            (true, 0) => "Follow logcat".to_string(),
            (true, k) => format!("Follow logcat and {}", plural(k, "file")),
        };
        let (p1, p2) = (picks.clone(), picks);
        let mut head = view()
            .flex_row()
            .items_center()
            .gap_1p5()
            .child(ui(what).flex_1().min_w(px(0.0)).truncate().text_xs().text_color(if picks_shown { theme().foreground } else { theme().faint() }).test_id("dev-selection-text"));
        // Clear: a stray click would lose a selection of many rows otherwise unseen.
        if picks_shown && !glob {
            head = head.child(
                pressable()
                    .px_1p5()
                    .rounded_md()
                    .label("Clear the selection")
                    .test_id("dev-clear-selection")
                    .on_press(move || crate::devices::clear_selection(w, &c))
                    .child(ui("Clear").text_xs().text_color(theme().primary)),
            );
        }
        view()
            .flex_none()
            .gap_1p5()
            .px_2p5()
            .py_2()
            .border_t(px(1.0))
            .border_color(theme().border)
            .bg(theme().background)
            .test_id("dev-selection")
            .child(head)
            .child(
                view()
                    .flex_row()
                    .gap_1p5()
                    .child(spacer())
                    .child(
                        crate::devices::tab::button("Open a copy", "dev-copy", false, move || {
                            if copy_live {
                                crate::devices::open_files(w, &a, p1.clone(), None)
                            }
                        })
                        .opacity(if copy_live { 1.0 } else { alpha::DIM }),
                    )
                    .child(if live {
                        let trigger = crate::devices::tab::button_face(follow, "dev-follow", true);
                        let list = follow_rows(menu_list("dev-follow-menu"), "", "dev-follow", false, move |choice| {
                            if logcat {
                                crate::devices::follow_sources(w, &b, p2.clone(), true, choice)
                            } else {
                                crate::devices::open_files(w, &b, p2.clone(), Some(choice))
                            }
                        });
                        view().flex_none().child(
                            menu()
                                .open(move || Some(open.get()))
                                .on_open_change(move |e: &MenuEvent| {
                                    if let MenuEvent::OpenChange(now, _) = e {
                                        open.set(*now);
                                    }
                                })
                                .placement(Placement::Top)
                                .align(Align::End)
                                .offset(Points(sp::XS))
                                .popup_style(menu_popup_style(ROW_MENU_W))
                                .trigger(trigger)
                                .child(list),
                        )
                    } else {
                        crate::devices::tab::button(follow, "dev-follow", true, || {}).opacity(alpha::DIM)
                    }),
            )
    })
}
