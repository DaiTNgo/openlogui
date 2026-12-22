//! The Device tab's right dock, like the log tab's: full height, one panel
//! at a time (Files, Transfers), picked in its footer (Files ⌘⌥1, Transfers
//! ⌘⌥2 with a dot while one runs, hide ⌘⌥B).
//!
//! Files: a toolbar (Upload and Download with their word; icons for New
//! folder, New file, Delete, Open in Shell, Follow the Shell's folder, Refresh), Up and Home
//! and the path (a folder, a file or a glob; what a glob does is said only
//! while one is typed), the dialogs that ask (Delete, a name taken), the
//! quick Filter, the list (sorted by its header, with
//! Permissions and Owner columns to turn on, a ⋯ menu per row, keys once it
//! was pressed), files and folders dropped on it upload, and the selection
//! with Open a copy and Follow. A double click (Enter) on a file Edits it
//! with the editor of this computer (`edit`).

mod panel;
mod toolbar;
mod path;
mod dialogs;
mod filter;
mod selection;
mod list;
mod logcat;
mod menus;
mod rows;
mod transfers;

pub use panel::*;
pub use toolbar::*;
pub use path::*;
pub use dialogs::*;
pub use filter::*;
pub use selection::*;
pub use list::*;
pub use logcat::*;
pub use menus::*;
pub use rows::*;
pub use transfers::*;

use nsh_icon_lucide::Lucide;
use super::files_view::{self, SortKey};
use super::{Conn, DPanel, Devs, FollowIn, Rt, View as DView, adb_app, base, edit, picked, xfer};
use log_core::device::{self, FileEntry, Kind};
use log_core::units::format_bytes;
use crate::kit::*;
use nsh_base::theme;
use nsh_base::{ContextMenuElement, ContextMenuEvents, MenuEvent, context_menu, menu};
use crate::kit::overlay::{menu_check_row, menu_list, menu_popup_style, menu_row, menu_sep};
use crate::ws::*;
use nsh_core::element::{input, overlay};
use nsh_core::keymap::When;
use nsh_core::overlay::{Align, Placement};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;

/// The tab's "transfers running" dot, a notch smaller than the status `size::DOT`.
const XFER_DOT: f32 = 6.0;
/// The header's Name starts where a row's name does (checkbox and icon before it) and ends where the row's menu button begins.
const NAME_INSET: f32 = 32.0;
/// The Size and Modified columns: wide enough for "Dec 13, 2026" and "1023.9 KB".
const META_COL_W: f32 = 56.0;
/// Width of the row menu: its longest item, "Open a copy and follow", with padding.
const ROW_MENU_W: f32 = 290.0;
/// The most folders the path field suggests, and how long it waits before listing another folder.
const SUGGEST_MAX: usize = 8;
const SUGGEST_WAIT_MS: u64 = 300;
/// The suggestions' width at least: a folder name of about 24 letters.
const SUGGEST_W: f32 = 200.0;
/// How long the path field waits after losing focus before it counts as left:
/// a press on a suggestion takes the focus first and is only a press a moment later.
const PATH_BLUR_WAIT_MS: u64 = 150;
/// How long after an edit begins the field is focused and its path selected (once it is laid out).
const PATH_FOCUS_WAIT_MS: u64 = 30;
/// A press on a suggestion not let go within this long is given up.
const PICK_ABORT_MS: u64 = 2000;
/// The path field's space before the first letter.
const PATH_PAD: f32 = sp::SM + sp::XXS;
/// The floating dialogs of Files: their width, and how much the panel behind them dims.
const DIALOG_W: f32 = 300.0;
const SCRIM_ALPHA: f32 = 0x66 as f32 / 255.0;
/// The list scrolls to the cursor's row once it is laid out.
const REVEAL_WAIT_MS: u64 = 30;
use std::path::PathBuf;

/// The dock, whenever it is on and the Shell side of the tab shows: it does
/// not come and go with the connection, so the Shell keeps its width
/// (ticket 23, row 4). Until the Device is connected, Files says so.
pub fn right_dock(w: Ws, name: String) -> impl IntoElement {
    let devs = w.dev;
    let n = name.clone();
    let shows = computed(move || devs.rt_with(&n, |rt| rt.dock && rt.view == DView::Shell) && devs.get(&n).is_some_and(|d| d.supported() && d.kind.has_files()));
    when(move || shows.get(), move || {
        let n = name.clone();
        let panel = computed(move || devs.rt_with(&n, |rt| (rt.panel, matches!(rt.conn, Conn::On | Conn::Lost))));
        let n = name.clone();
        let body = dynamic(move || match panel.get() {
            // Built untracked: what the panel reads while it is built must not
            // build it again.
            (DPanel::Files, true) => untracked(|| files_panel(w, n.clone())),
            (DPanel::Files, false) => not_connected(&n),
            (DPanel::Transfers, _) => untracked(|| transfers_panel(w, n.clone())),
        });
        view()
            .w(move || px(crate::bottom::dock_w(w, false)))
            .relative()
            .flex_none()
            .bg(theme().sidebar)
            .border_l(px(1.0))
            .border_color(theme().border)
            .test_id("device-dock")
            .child(view().flex_1().min_h(px(0.0)).child(body))
            .child(footer(w, name.clone()))
            .child(crate::bottom::dock_splitter(w, false))
    })
}

/// Files before the Device is connected: what it will show.
fn not_connected(name: &str) -> View {
    view()
        .flex_1()
        .test_id("dev-files-wait")
        .child(text(format!("Files show once {name} is connected.")).font_family(sans()).text_xs().text_color(theme().faint()).p_3())
}

fn footer(w: Ws, name: String) -> View {
    let devs = w.dev;
    let btn = |p: DPanel, path: nsh_icon::Icon, tip: String, id: &'static str| {
        let (n, n2, n3) = (name.clone(), name.clone(), name.clone());
        let on = move || devs.rt_with(&n, |rt| rt.panel) == p;
        let on2 = on.clone();
        box_btn(size::ROW_H, size::BTN_SM).rounded_md()
            .relative()
            .label(tip)
            .test_id(id)
            .on_press(move || devs.update(&n2, |rt| rt.panel = p))
            .child(icon(path, size::ICON).text_color(move || if on2() { theme().primary } else { theme().muted_foreground }))
            .child(when(move || p == DPanel::Transfers && devs.rt_with(&n3, |rt| rt.running()) > 0, || view().absolute().top_0p5().right_0p5().w(px(XFER_DOT)).h(px(XFER_DOT)).rounded_full().bg(theme().primary).test_id("dev-xdot")))
    };
    let n = name.clone();
    view()
        .h(px(size::SMALL_BAR_H))
        .flex_none()
        .flex_row()
        .items_center()
        .gap_0p5()
        .px_1p5()
        .bg(theme().muted)
        .border_t(px(1.0))
        .border_color(theme().border)
        .test_id("device-dock-footer")
        .child(btn(DPanel::Files, Lucide::Folder, format!("Files  {}", crate::palette::key_label("mod+alt+1")), "dev-panel-files"))
        .child(btn(DPanel::Transfers, Lucide::ArrowDownUp, format!("Transfers  {}", crate::palette::key_label("mod+alt+2")), "dev-panel-transfers"))
        .child(spacer())
        .child(bar_btn(Lucide::PanelRight, format!("Hide the right dock  {}", crate::palette::key_label("mod+alt+b")), "dev-hide-dock", || true, move || devs.update(&n, |rt| rt.dock = false)))
}

/// A `file:` URL of a drop, as a path of this computer.
fn path_of_uri(uri: &str) -> PathBuf {
    PathBuf::from(super::files_view::path_of_file_url(uri, cfg!(windows)))
}

fn tool(path: nsh_icon::Icon, tip: String, id: &'static str, enabled: bool, on: bool, go: impl Fn() + 'static) -> View {
    box_btn(size::ROW_H, size::BTN).rounded_md()
        .opacity(if enabled { 1.0 } else { alpha::MUTED })
        .bg(if on { theme().primary_soft() } else { theme().sidebar })
        .tooltip(crate::kit::overlay::tip(tip.clone()))
        .label(tip)
        .test_id(id)
        .on_press(move || {
            if enabled {
                go()
            }
        })
        .child(icon(path, size::ICON).text_color(if on { theme().primary } else { theme().muted_foreground }))
}

/// A toolbar button with its icon and a word (Upload, Download): the
/// commands used most say what they do without a tooltip.
fn tool_text(path: nsh_icon::Icon, text: &'static str, tip: String, id: &'static str, enabled: bool, go: impl Fn() + 'static) -> View {
    tool_label(path, text.to_string(), tip, id, enabled, go)
}

/// [`tool_text`] with words that change (Take bug report's percentage).
fn tool_label(path: nsh_icon::Icon, text: String, tip: String, id: &'static str, enabled: bool, go: impl Fn() + 'static) -> View {
    row_btn()
        .h(px(size::BTN))
        .px_1p5()
        .gap_1()
        .rounded_md()
        .flex_none()
        .opacity(if enabled { 1.0 } else { alpha::MUTED })
        .bg(theme().sidebar)
        .tooltip(crate::kit::overlay::tip(tip.clone()))
        .label(tip)
        .test_id(id)
        .on_press(move || {
            if enabled {
                go()
            }
        })
        .child(icon(path, size::ICON).text_color(theme().muted_foreground))
        .child(ui(text).text_xs().text_color(theme().fg_2()))
}
