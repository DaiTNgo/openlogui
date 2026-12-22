//! The Device tab's right dock, like the log tab's: full height, one panel
//! at a time (Files, Transfers), picked in its footer (Files ⌘⌥1, Transfers
//! ⌘⌥2 with the number running over it, hide ⌘⌥B).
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
mod progress;
mod rows;
mod transfers;

use panel::{files_panel, is_adb, is_ssh};
use toolbar::{bug_strip, toolbar};
use path::{edit_path, path_row, short};
use dialogs::{ask_delete, big_box, clash_box, edit_box};
use filter::filter_field;
use selection::selection;
use list::{COLS_MENU_W, FILTER_W, LINK_NUDGE, OWNER_COL_W, PERM_COL_W, PERM_WHO_W, listing};
use logcat::logcat_row;
use menus::{cols_menu, ctx_menu, ctx_menu_fill, dir_menu, edit_row, follow_rows};
use rows::{file_row, list_box, upload_into};
use transfers::transfers_panel;

use nsh_icon_lucide::Lucide;
use super::{Conn, DPanel, View as DView};
use crate::kit::*;
use crate::kit::Appearance;
use nsh_base::theme;
use crate::ws::*;
use nsh_core::prelude::*;

/// The header's Name starts where a row's name does (checkbox and icon before it) and ends where the row's menu button begins.
const NAME_INSET: f32 = 32.0;
/// The Size and Modified columns: wide enough for "Dec 13, 2026" and "1023.9 KB".
const META_COL_W: f32 = 56.0;
/// Width of the row menu: its longest item, "Open a copy and follow", with padding.
const ROW_MENU_W: f32 = 290.0;
/// The most folders the path field suggests, and how long it waits before listing another folder.
const SUGGEST_MAX: usize = 8;
const SUGGEST_WAIT_MS: u64 = 300;
/// The suggestions' least width, a folder name of about 26 letters: as wide as the path field when that is more.
const SUGGEST_W: f32 = size::NAME_W;
/// The rows of suggestions that show at once; a longer list scrolls.
const SUGGEST_ROWS: usize = 10;
/// How long the path field waits after losing focus before it counts as left:
/// a press on a suggestion takes the focus first and is only a press a moment later.
const PATH_BLUR_WAIT_MS: u64 = 150;
/// How long after an edit begins the field is focused and its path selected (once it is laid out).
const PATH_FOCUS_WAIT_MS: u64 = 30;
/// A press on a suggestion not let go within this long is given up.
const PICK_ABORT_MS: u64 = 2000;
/// The space of a kit field before its first letter, for the path's end that fits.
const PATH_PAD: f32 = sp::MD;
/// The floating dialogs of Files: their width, and how much the panel behind them dims.
const DIALOG_W: f32 = 300.0;
const SCRIM_ALPHA: f32 = 0x66 as f32 / 255.0;
/// The list scrolls to the cursor's row once it is laid out.
const REVEAL_WAIT_MS: u64 = 30;
use std::path::PathBuf;

/// The dock, whenever it is on and the Shell side of the tab shows: it does
/// not come and go with the connection, so the Shell keeps its width
/// (ticket 23, row 4). Until the Device is connected, Files says so.
pub fn right_dock(w: Ws, name: String, frame: impl Fn(View) -> View + 'static) -> impl IntoElement {
    let frame = std::rc::Rc::new(frame);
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
        frame(view()
            .relative()
            .flex_none()
            .bg(theme().sidebar)
            .border_l(px(1.0))
            .border_color(theme().border)
            .test_id("device-dock")
            .child(view().flex_1().min_h(px(0.0)).child(body))
            .child(footer(w, name.clone())))
    })
}

/// Files before the Device is connected: what it will show.
fn not_connected(name: &str) -> View {
    empty_state(format!("Files show once {name} is connected."), NoteTone::Hint, "dev-files-wait", Vec::new())
}

fn footer(w: Ws, name: String) -> View {
    let devs = w.dev;
    let btn = |p: DPanel, path: nsh_icon::Icon, tip: String, id: &'static str| {
        let (n, n2, n3) = (name.clone(), name.clone(), name.clone());
        // Only Transfers counts: this Device's, the user's and agents' alike.
        let running = computed(move || if p == DPanel::Transfers { devs.rt_with(&n3, |rt| rt.running()) } else { 0 });
        let said = tip.clone();
        dock_btn(path, tip, id, move || devs.rt_with(&n, |rt| rt.panel) == p)
            .name(move || {
                SharedString::from(match running.get() {
                    0 => said.clone(),
                    k => format!("Transfers, {k} running"),
                })
            })
            .on_press(move || devs.update(&n2, |rt| rt.panel = p))
            .relative()
            .child(count_badge(move || running.get(), "dev-xbadge"))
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
        .child(btn(DPanel::Files, Lucide::Folder, format!("Files  {}", crate::kit::key_label("mod+alt+1")), "dev-panel-files"))
        .child(btn(DPanel::Transfers, Lucide::ArrowDownUp, format!("Transfers  {}", crate::kit::key_label("mod+alt+2")), "dev-panel-transfers"))
        .child(spacer())
        .child(dock_btn(Lucide::PanelRight, format!("Hide the right dock  {}", crate::kit::key_label("mod+alt+b")), "dev-hide-dock", true).on_press(move || devs.update(&n, |rt| rt.dock = false)))
}

/// A `file:` URL of a drop, as a path of this computer.
fn path_of_uri(uri: &str) -> PathBuf {
    PathBuf::from(super::files_view::path_of_file_url(uri, cfg!(windows)))
}

fn tool(path: nsh_icon::Icon, tip: String, id: &'static str, enabled: bool, on: bool, go: impl Fn() + 'static) -> View {
    let b = ibtn(path, tip, id).size(BtnSize::Medium).disabled(!enabled);
    let b = if on { b.checked(true) } else { b };
    b.on_press(go)
}

/// A toolbar button with its icon and a word (Upload, Download): the
/// commands used most say what they do without a tooltip.
fn tool_text(path: nsh_icon::Icon, text: &'static str, tip: String, id: &'static str, enabled: bool, go: impl Fn() + 'static) -> View {
    tool_label(path, text.to_string(), tip, id, enabled, go)
}

/// [`tool_text`] with words that change (Take bug report's percentage).
fn tool_label(path: nsh_icon::Icon, text: String, tip: String, id: &'static str, enabled: bool, go: impl Fn() + 'static) -> View {
    btn(text, id).icon(path).name(tip.clone()).tip(tip).appearance(Appearance::Subtle).size(BtnSize::Medium).disabled(!enabled).on_press(go)
}
