//! A page's tab in a window of its own (ADR-0057): the window, its head, and what it shares with the main one.
//! Which pages are in one: `ws/windows.rs`. Opened beside the app's root, so that neither a new Theme, which builds
//! the main window again, nor closing the main window (macOS) takes it away.

use super::main_window::MainWindow;
use super::status_bar::toast_view;
use crate::kit::overlay::tip;
use crate::kit::*;
use crate::ws::*;
use nsh_base::theme;
use nsh_core::desktop::WindowAttributes;
use nsh_core::element::desktop::{current_window, open_window, window as app_window};
use nsh_core::platform::Os;
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;

/// The size a page's window opens with the first time.
const PAGE_WINDOW_W: f32 = 760.0;
const PAGE_WINDOW_H: f32 = 560.0;
/// The least it can be: the head of a Command's page keeps its buttons.
const PAGE_WINDOW_MIN_W: f32 = 420.0;
const PAGE_WINDOW_MIN_H: f32 = 240.0;

/// Whether `p` can go to a window of its own.
pub(super) fn can_move(p: &Page) -> bool {
    matches!(p, Page::Command(_))
}

/// Open in New Window: the tab of `p` moves to a window of its own.
pub(super) fn open(w: Ws, p: &Page) {
    if !can_move(p) || untracked(|| w.windows.has(p)) || !w.pages.with_untracked(|v| v.contains(p)) {
        return;
    }
    let id = w.windows.free_id();
    let attrs = || {
        let mut attrs = WindowAttributes::default();
        attrs.min_size = Some(Some(size(px(PAGE_WINDOW_MIN_W), px(PAGE_WINDOW_MIN_H))));
        attrs
    };
    let opened = open_window(
        app_window()
            .id(format!("page-{id}"))
            .title(move || w.windows.page(id).map(|p| super::tab_bar::page_name(w, &p)).unwrap_or_default())
            .attributes(attrs)
            .default_size(size(px(PAGE_WINDOW_W), px(PAGE_WINDOW_H)))
            .restore_bounds(true)
            // Its tab is back in the strip; it was closed if its page was.
            .on_open_change(move |_| window_closed(w, id))
            .content(move || content(w, id)),
    );
    let Some(window) = opened else { return };
    let showed = w.page.with_untracked(|s| s.as_ref() == Some(p));
    moved_to_window(w, p, id, window);
    super::page::left_front(w, showed);
}

fn content(w: Ws, id: u32) -> View {
    let this = current_window();
    let focused = this.clone();
    effect(move || {
        if focused.state().is_some_and(|s| s.focused) {
            untracked(|| w.windows.went_to(Some(id)));
        }
    });
    // What this window shows, not every change of the list.
    let page = computed(move || w.windows.page(id));
    view()
        .flex_1()
        .relative()
        .child(dynamic(move || {
            // Built again for a new Theme or font, like the main window.
            w.theme.font_generation().get();
            data_font::scale();
            crate::kit::tokens::track();
            let shown = page.get();
            untracked(|| match shown {
                Some(p) => body(w, id, p),
                None => view(),
            })
        }))
        .child(drag_cursor())
        .child(crate::commands::set_dialog::overlay(w, Some(id)))
        .child(crate::commands::cmd_menu::overlay(w, Some(id)))
        .child(close_keys(w, this))
}

fn body(w: Ws, id: u32, p: Page) -> View {
    let back = p.clone();
    let head = view()
        .h(px(size::text_h(size::TAB_BAR_H)))
        .flex_none()
        .flex_row()
        .items_stretch()
        .bg(theme().muted)
        .border_b(px(1.0))
        .border_color(theme().border)
        .test_id("page-window-head")
        .child(super::tab_bar::tab_in_window(w, &p))
        .child(spacer())
        .child(view().flex_none().self_center().pr_2().child(ibtn(Lucide::SquareSplitHorizontal, "Back to Tab", "page-window-back").no_tip().on_press(move || back_to_tab(w, &back)).tooltip(tip("Back to Tab"))));
    // The note of what is done here: always there, so that one that comes moves nothing.
    let foot = small_toolbar(true).accessibility_label("Status Bar").test_id("page-window-status").child(spacer()).child(toast_view(w, Some(id)));
    view().flex_1().bg(theme().background).text_color(theme().foreground).test_id("page-window").child(head).child(super::page_view(w, p)).child(foot)
}

/// Close Tab's Shortcut closes this window, and the tab goes back. The macOS menu bar has the standard ⌘W then.
fn close_keys(w: Ws, this: nsh_core::element::desktop::WindowRef) -> impl IntoElement {
    dynamic(move || {
        if w.palette.held().get() {
            return view();
        }
        for s in w.palette.keymap().with(|m| m.shortcuts(log_core::keymap::Command::CloseTab).to_vec()) {
            let stroke = stroke_of(&s);
            if crate::palette::bindable(&stroke).is_some() {
                let this = this.clone();
                on_key(&stroke, move |_| this.close());
            }
        }
        view()
    })
}

/// Called once, at the app's start.
pub(crate) fn install(w: Ws, main: MainWindow) {
    effect(move || {
        if main.has_keys() {
            untracked(|| w.windows.went_to(None));
        }
    });
    // Something was shown in the main window from a page's.
    let seen = stored(0u64);
    effect(move || {
        let n = w.windows.main_asked().get();
        if seen.replace(n) != n {
            untracked(|| main.come_forward());
        }
    });
    // Off macOS the app ends with its main window: the last window closed ends it.
    if os() != Os::MacOs {
        effect(move || {
            if !main.is_open() {
                untracked(|| w.windows.close_all());
            }
        });
    }
}
