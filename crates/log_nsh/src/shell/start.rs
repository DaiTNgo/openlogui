//! The start page: what the center shows while no Log Space is open. One
//! column in the style of Zed's welcome: the logo beside the title, then short
//! sections of plain rows (icon, name, key), each under a heading and a thin
//! line. No boxes, no tips, no tour. The whole window takes dropped files (see
//! `lib.rs`); the page only says so.

use nsh_base::theme;
use nsh_icon_lucide::Lucide;
use crate::files::paths::{Recent, ago, now};
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;

/// The logo's width: larger than any `size::ICON*`, it leads the page.
const LOGO_W: f32 = 56.0;
/// The page's column at its widest: a reading width, not a shared box.
const PAGE_W: f32 = 440.0;
/// The column's room above and below, and between its blocks: the page's own
/// rhythm, wider than any `sp` step between controls.
const PAGE_PY: f32 = 32.0;
const PAGE_GAP: f32 = 20.0;
/// Recent rows shown; the Open picker has the rest.
const RECENT_MOST: usize = 5;

/// A section: its heading in capitals, a thin line to the edge, then its rows.
fn section(title: &'static str, rows: Vec<View>) -> View {
    let heading = view()
        .flex_row()
        .items_center()
        .gap_3()
        .px_2p5()
        .pb_1p5()
        .child(ui(title).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(theme().faint()))
        .child(view().flex_1().h(px(1.0)).bg(theme().border));
    rows.into_iter().fold(view().child(heading), |v, r| v.child(r))
}

/// A row: icon, name, where it is (faint), and what ends it (key caps, an age); a press does it.
fn entry(glyph: nsh_icon::Icon, name: String, place: String, end: Option<View>, id: String, press: impl Fn() + 'static) -> View {
    let mut row = list_row(id)
        .rounded()
        .on_press(press)
        .child(icon(glyph, size::ICON).text_color(theme().fg_2()))
        .child(ui(name).text_color(theme().foreground))
        .child(view().flex_1().min_w(px(0.0)).child(ui(place).truncate().text_xs().text_color(theme().faint())));
    if let Some(end) = end {
        row = row.child(end);
    }
    row
}

/// The logo beside the title, the two centered as one.
fn title() -> View {
    view()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_4()
        .child(brand_mark(LOGO_W))
        .child(
            view()
                .min_w(px(0.0))
                .child(text(format!("Welcome to {}", crate::APP_NAME)).font_family(sans()).text_lg().font_weight(FontWeight::SEMIBOLD).text_color(theme().foreground))
                .child(note("Drop log files or a folder anywhere in this window", NoteTone::Muted)),
        )
}

/// A row with no place or age: its Command's Shortcut (`stroke`) at its end, if it has one.
fn command(glyph: nsh_icon::Icon, name: &'static str, stroke: String, id: &'static str, press: impl Fn() + 'static) -> View {
    let caps = (!stroke.is_empty()).then(|| key_caps(&stroke));
    entry(glyph, name.into(), String::new(), caps, id.into(), press)
}

/// What is read once: files here or on a server.
fn open(w: Ws) -> View {
    use log_core::keymap::Command as K;
    let key = |k: K| w.palette.stroke(k);
    section(
        "OPEN",
        vec![
            command(Lucide::File, "Open Files…", key(K::NewLogSpace), "start-open-files", move || crate::files::picker::actions::open_picker(w)),
            command(Lucide::Folder, "Open Folder…", String::new(), "start-open-folder", move || crate::spaces::actions::open_folder(w)),
            command(Lucide::Server, "Quick Connect…", key(K::QuickConnect), "start-quick-connect", move || crate::files::cmds::quick_connect(w)),
        ],
    )
}

/// What is followed as it grows.
fn live(w: Ws) -> View {
    section(
        "FOLLOW LIVE",
        vec![
            command(Lucide::Smartphone, "Android Logcat…", String::new(), "start-logcat", move || crate::files::picker::actions::open_picker_at(w, crate::files::picker::Section::Android)),
            command(Lucide::Globe, "Browser Console…", String::new(), "start-browser", move || crate::live::follow_browser::open_dialog(w)),
            command(Lucide::Terminal, "Terminal…", String::new(), "start-terminal", move || {
                crate::live::terminal::make(w);
            }),
        ],
    )
}

/// Devices, and the two ways to the rest of the app.
fn set_up(w: Ws) -> View {
    use log_core::keymap::Command as K;
    let key = |k: K| w.palette.stroke(k);
    section(
        "SET UP",
        vec![
            command(Lucide::Plus, "Add Device…", String::new(), "start-add-device", move || crate::devices::add_device(w)),
            command(Lucide::FileInput, "Import from ~/.ssh/config", String::new(), "start-import-ssh", move || {
                w.left.set(Some(LeftPanel::Devices));
                crate::devices::import_ssh_config(w)
            }),
            command(Lucide::TextSearch, "Command Palette", key(K::CommandPalette), "start-palette", move || crate::palette::open(w)),
            command(Lucide::Settings, "Settings", key(K::OpenSettings), "start-settings", move || crate::ws::show_page(w, Page::Settings)),
        ],
    )
}

/// Opened before: one press opens it again. Nothing while there is none.
fn recent(w: Ws) -> View {
    let at = now();
    let rows: Vec<View> = w
        .recent
        .get()
        .into_iter()
        .take(RECENT_MOST)
        .enumerate()
        .map(|(i, r)| {
            let glyph = if r.device.is_some() { Lucide::Server } else { Lucide::File };
            let (name, place, age) = (crate::live::open_picker::recent_name(&r), r.place(), ago(r.at, at));
            let age = view().flex_none().child(ui(age).text_xs().text_color(theme().faint()));
            entry(glyph, name, place, Some(age), format!("start-recent-{i}"), move || open_again(w, r.clone()))
        })
        .collect();
    if rows.is_empty() { view() } else { section("RECENT", rows) }
}

/// A Recent row is pressed: why it cannot open now is said, else it opens.
fn open_again(w: Ws, r: Recent) {
    match crate::live::open_picker::cannot_open(w, &r) {
        Some(why) => w.say(why),
        None => crate::live::open_picker::reopen(w, r),
    }
}

pub fn start_page(w: Ws) -> View {
    let column = view()
        .w_full()
        .max_w(px(PAGE_W))
        .gap(px(PAGE_GAP))
        .px_6()
        .py(px(PAGE_PY))
        .child(title())
        .child(open(w))
        .child(live(w))
        .child(dynamic(move || recent(w)))
        .child(set_up(w));
    // Centered while it fits; a short window scrolls it from the top.
    view()
        .flex_1()
        .min_h(px(0.0))
        .bg(theme().background)
        .test_id("start-page")
        .child(scroll().flex_1().min_h(px(0.0)).child(view().w_full().min_h(relative(1.0)).items_center().justify_center().child(column)))
}
