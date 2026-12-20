//! The start page: what the center shows while no Log Space is open. One
//! quiet page in the style of an editor's welcome: a title, then short
//! sections of plain rows (icon, name, key), each under a heading and a thin
//! line. No boxes, no Recent, no tips, no tour. The whole window takes dropped
//! files (see `lib.rs`); the page only says so.

use nsh_base::theme;
use nsh_icon_lucide::Lucide;
use crate::kit::*;
use crate::palette_ui::key_label;
use crate::state::*;
use nsh_core::prelude::*;
use crate::tokens::AppTheme;

/// The title's icon: larger than any `size::ICON*`, it leads the page.
const HERO_ICON_SIZE: f32 = 36.0;
/// The start page's column: a reading width, not a shared box.
const PAGE_W: f32 = 560.0;
/// The column's room above and below, and between its blocks: the page's own
/// rhythm, wider than any `sp` step between controls.
const PAGE_PY: f32 = 32.0;
const PAGE_GAP: f32 = 26.0;
/// A row's room above and below its one line of text.
const ROW_PY: f32 = 7.0;

/// A key hint (`⌘O`): plain faint text, no box.
fn kbd(k: String) -> View {
    view().child(mono(k).text_xs().text_color(theme().faint()))
}

/// A section: its heading in capitals, a thin line to the edge, then its rows.
fn section(title: &'static str, rows: Vec<View>) -> View {
    let heading = view()
        .flex_row()
        .items_center()
        .gap_3()
        .px_3()
        .pb_1p5()
        .child(ui(title).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(theme().faint()))
        .child(view().flex_1().h(px(1.0)).bg(theme().border));
    rows.into_iter().fold(view().child(heading), |v, r| v.child(r))
}

/// A row: icon, name, what it does (faint), a key; a press does it.
fn entry(glyph: nsh_icon::Icon, name: &'static str, hint: Option<&'static str>, key: Option<String>, id: &'static str, press: impl Fn() + 'static) -> View {
    let mut row = row_btn()
        .w_full()
        .gap_3()
        .px_3()
        .py(px(ROW_PY))
        .rounded_lg()
        .label(name)
        .test_id(id)
        .on_press(press)
        .child(icon(glyph, size::ICON_LG).text_color(theme().fg_2()))
        .child(ui(name).text_sm().text_color(theme().foreground));
    row = match hint {
        Some(h) => row.child(view().flex_1().min_w(px(0.0)).child(ui(h).truncate().text_xs().text_color(theme().faint()))),
        None => row.child(view().flex_1()),
    };
    if let Some(k) = key {
        row = row.child(kbd(k));
    }
    row
}

/// The bubble of every tooltip: an `nsh_base::Tooltip` (grace period, shown for keyboard focus too)
/// with the app's dark look. Give it children; `tip` and `tip_live` are one-line versions.
pub(crate) fn tip_bubble() -> nsh_base::TooltipElement {
    nsh_base::tooltip().px_2().py_1().rounded_md().bg(theme().foreground)
}

/// A dark tooltip of one line.
pub(crate) fn tip(t: impl Into<SharedString>) -> nsh_base::TooltipElement {
    tip_bubble().child(ui(t.into()).text_xs().text_color(theme().background))
}

/// A dark tooltip of one line whose text follows a signal.
pub(crate) fn tip_live(t: impl IntoReactive<SharedString>) -> nsh_base::TooltipElement {
    tip_bubble().child(ui(t).text_xs().text_color(theme().background))
}

pub fn start_page(w: Ws) -> View {
    let title = view()
        .flex_row()
        .items_center()
        .gap_4()
        .px_3()
        .child(icon(Lucide::FileDown, HERO_ICON_SIZE).text_color(theme().primary))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .child(text("Open a log to begin").font_family(sans()).text_lg().font_weight(FontWeight::SEMIBOLD).text_color(theme().foreground))
                .child(ui("Files on this computer or on a server. Each open becomes a Log Space on the left.").mt_1().text_sm().text_color(theme().muted_foreground)),
        );
    let open = section(
        "OPEN",
        vec![
            entry(Lucide::File, "Open Files…", None, Some(key_label("mod+o")), "start-open-files", move || w.open_picker()),
            entry(Lucide::Folder, "Open Folder…", None, None, "start-open-folder", move || w.open_folder()),
            view()
                .px_3()
                .pt_1p5()
                .child(ui("Drop log files or a folder anywhere in this window").text_xs().text_color(theme().muted_foreground))
                .child(ui(".log, .txt, .gz and .zip · files are read where they are, never changed").text_xs().text_color(theme().faint())),
        ],
    );
    let servers = section(
        "ON A SERVER",
        vec![
            entry(Lucide::Terminal, "Quick Connect…", Some("user@host:/var/log/app.log — in the Open picker"), Some(key_label("mod+shift+o")), "start-quick-connect", move || crate::more_cmds::quick_connect(w)),
            entry(Lucide::Server, "Import hosts from ~/.ssh/config", Some("every Host that is not a Device yet"), None, "start-import-ssh", move || {
                w.left.set(Some(LeftPanel::Devices));
                crate::devices::import_ssh_config(w)
            }),
            entry(Lucide::Plus, "Add Device…", Some("SSH, ADB or Browser"), None, "start-add-device", move || crate::devices::add_device(w)),
        ],
    );
    let more = section(
        "MORE",
        vec![
            entry(Lucide::TextSearch, "Command Palette", None, Some(key_label("mod+k")), "start-palette", move || crate::palette_ui::open(w)),
            entry(Lucide::Settings, "Settings", None, Some(key_label("mod+,")), "start-settings", move || w.show_page(Page::Settings)),
        ],
    );
    view()
        .flex_1()
        .min_h(px(0.0))
        .items_center()
        .justify_center()
        .bg(theme().background)
        .test_id("start-page")
        .child(view().w(px(PAGE_W)).gap(px(PAGE_GAP)).py(px(PAGE_PY)).child(title).child(open).child(servers).child(more))
}
