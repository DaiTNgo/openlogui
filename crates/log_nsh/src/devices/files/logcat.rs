//! Device Files: the Logcat row and its menu.

use crate::devices::files::CURSOR_EDGE;
use crate::devices::files::ctx_menu;
use crate::devices::files::follow_rows;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::overlay::menu_list;
use crate::kit::overlay::menu_row;
use log_core::device::Kind;
use nsh_base::theme;
use super::NAME_INSET;
use super::ROW_MENU_W;
use super::super::Rt;
use super::super::adb_app;

/// The Logcat, the first row of every folder of an ADB Device's Files: `logcat`,
/// what it reads (the Device's buffers), its ⋯ menu, and under it the App
/// field. Ticking it and pressing Follow adds a Logcat to the Live Log Space,
/// as a file is added; there is no Open a copy of it.
pub(super) fn logcat_row(w: Ws, name: &str, rt: &Rt, app: Signal<String>, apps: Signal<Vec<String>>) -> View {
    let devs = w.dev;
    let on = rt.logcat_tick;
    let menu_open = rt.menu.as_deref() == Some(crate::devices::LOGCAT_KEY);
    let buffers = devs.get(name).map(|d| adb_app::buffers_text(&d)).unwrap_or_default();
    let (n1, n2, n4) = (name.to_string(), name.to_string(), name.to_string());
    let dots = view().cursor_pointer().w(px(size::BTN_SM)).h(px(size::BTN_SM)).rounded_md().items_center().justify_center();
    let line = row_btn()
        .h(px(size::ROW_H))
        .gap_1p5()
        .pl_2p5()
        .pr_1p5()
        .focusable(false)
        .bg(if on { theme().primary_row() } else { theme().sidebar })
        .hover_row(on, theme().primary_row())
        .border_l(px(CURSOR_EDGE))
        .border_color(if on { theme().primary_row() } else { theme().sidebar })
        .label(format!("logcat · reads {buffers} · click selects it, then Follow reads it live"))
        .test_id("dev-logcat")
        .on_press(move |p: &PressEvent| crate::devices::logcat_pressed(w, &n1, p))
        .child(icon(crate::devices::dock::kind_icon(Kind::Adb), size::ICON).text_color(theme().fg_2()))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .gap_1p5()
                .child(mono("logcat").flex_none().text_color(theme().foreground).test_id("dev-logcat-name"))
                .child(mono(buffers).flex_shrink(1.0).min_w(px(0.0)).truncate().text_xs().text_color(theme().faint()).test_id("dev-logcat-buffers")),
        )
        .child(
            dots.bg(if menu_open { theme().primary_soft() } else if on { theme().primary_row() } else { theme().sidebar })
                .hover_in_hover_bg()
                .tooltip(crate::kit::overlay::tip("More for logcat"))
                .label("More for logcat")
                .test_id("dev-more-logcat")
                .on_press(move || {
                    if devs.rt_with(&n2, |rt| rt.menu.as_deref() == Some(crate::devices::LOGCAT_KEY)) {
                        devs.update(&n2, |rt| rt.menu = None);
                    } else {
                        crate::devices::logcat_context(w, &n2, None);
                    }
                })
                .child(ui("⋯").text_sm().text_color(theme().muted_foreground)),
        );
    // A right click on the row opens its menu at the pointer; the ⋯ opens it too (under the row).
    let (na, nb, nc) = (name.to_string(), name.to_string(), name.to_string());
    let line = ctx_menu(
        line,
        move || menu_open,
        move || crate::devices::logcat_context(w, &na, None),
        move || devs.update(&nb, |rt| rt.menu = None),
        move || logcat_menu(w, &nc),
        ROW_MENU_W,
    );
    let field = adb_app::app_field(app, apps, "dev-logcat-app", move |s| devs.update(&n4, |rt| rt.adb.app = s));
    view()
        .flex_none()
        .border_b(px(1.0))
        .border_color(theme().line_soft())
        .test_id("dev-logcat-row")
        .child(line)
        .child(view().pl(px(NAME_INSET)).pr_2().pb_1p5().child(field))
}

/// The menu of the Logcat row: Follow in a Log Space (new or open), and Logcat settings…
/// (no Open a copy). Follow acts on the selection when the Logcat is in it.
pub(super) fn logcat_menu(w: Ws, name: &str) -> View {
    let (together, files) = w.dev.rt_with(name, |rt| (rt.logcat_tick, crate::devices::picked_files(rt)));
    let files: Vec<String> = if together { files.into_iter().filter(|p| !crate::devices::is_archive(p)).collect() } else { Vec::new() };
    let (a, b, c) = (name.to_string(), name.to_string(), name.to_string());
    let m = follow_rows(menu_list("dev-logcat-menu"), "Follow in a Log Space", "dev-m-logcat-follow", true, move |choice| crate::devices::follow_sources(w, &a, files.clone(), true, choice));
    m.child(menu_row("Open last boot's log", "", false, false, "dev-m-logcat-last-boot", Box::new(move || crate::devices::open_last_boot(w, &c))))
        .child(menu_row("Logcat settings…", "", false, false, "dev-m-logcat-settings", Box::new(move || crate::devices::open_logcat_settings(w, &b))))
}
