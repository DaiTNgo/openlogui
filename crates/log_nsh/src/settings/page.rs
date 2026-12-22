//! The Settings page: the list of pages with Search settings, and the rows of the page shown.

use nsh_icon_lucide::Lucide;
use crate::kit::*;
use nsh_base::theme;
use log_core::prefs::{Def, SetPage};
use crate::ws::*;
use nsh_core::element::input;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use crate::settings::copy;
use crate::settings::formats_page;
use crate::settings::keymap_page;
use crate::settings::row;
use crate::settings::search_links;
use log_core::prefs;

/// The page's column: a reading width for rows of name, help and control.
const PAGE_MAX_W: f32 = 780.0;
/// The page's margins: left and right, above the title, below the last row.
/// A page, not a panel: wider than any `sp` step.
const PAGE_PX: f32 = 40.0;
const PAGE_PT: f32 = 26.0;
const PAGE_PB: f32 = 48.0;
/// The left list of pages.
const NAV_W: f32 = 216.0;
/// The fields and buttons of these pages: as tall as a small bar, a size up
/// from `size::BTN`.
pub(crate) const CTRL_H: f32 = size::SMALL_BAR_H;
/// The blue dot of a changed value (a page in the list, a row), and its gap
/// to the row's name. The lines under the name start where the name does.
pub(crate) const CHANGED_DOT: f32 = 6.0;
pub(crate) const DOT_GAP: f32 = sp::SM;
pub(crate) const UNDER_NAME: f32 = CHANGED_DOT + DOT_GAP;
/// A row's room above and below; the room above a group's caption.
pub(crate) const ROW_PY: f32 = 13.0;
const GROUP_PT: f32 = 18.0;
/// The title and what the page is for (two lines at most): one height, so the
/// rows start at the same place on every page (ticket 11).
const TITLE_H: f32 = 28.0; // token-ok: the line of `text_lg`
const ABOUT_LINE_H: f32 = 18.0; // token-ok: a line of the about text
const HEAD_H: f32 = TITLE_H + sp::SM + 2.0 * ABOUT_LINE_H;
/// The Settings switch is a size up from `kit::switch`'s track.
pub(crate) const SWITCH_W: f32 = 28.0;
pub(crate) const SWITCH_H: f32 = 16.0;
/// A number field, and the unit after it (wide enough for "lines").
pub(crate) const NUMBER_W: f32 = 110.0;
/// Points of a touchpad that count as one step of a number (a notch of a mouse wheel is one).
pub(crate) const WHEEL_STEP: f32 = 20.0; // token-ok: touchpad distance of one step
pub(crate) const UNIT_W: f32 = 38.0;
/// The Keymap table's Shortcut and Source columns.
pub(crate) const KEYS_W: f32 = 150.0;
pub(crate) const SOURCE_W: f32 = 70.0;

/// The Settings page. `server_note` is drawn under the MCP Server row (its
/// address, which the shell takes from `mcp`: Settings sits below it).
pub fn settings_page(w: Ws, server_note: fn(Ws) -> View) -> View {
    let s = w.set;
    // A memo, so a keystroke while already searching does not run the body
    // again (the scroll, the title and `rows` keep their place; `rows` reads
    // the text itself).
    let searching_now = computed(move || s.q.with(|q| !q.trim().is_empty()));
    view()
        .flex_1()
        .min_h(px(0.0))
        .flex_row()
        .bg(theme().background)
        .test_id("page")
        .child(nav(w))
        .child(dynamic(move || {
            // Typing a search shows every match; else the page picked on the left.
            let searching = searching_now.get();
            let page = s.page.get();
            let (title, about) = if searching { ("Search".to_string(), "Settings of every page that match.".to_string()) } else { (page.label().to_string(), copy::about(page)) };
            let body = if searching {
                rows(w, None, server_note)
            } else {
                match page {
                    SetPage::Keymap => keymap_page(w),
                    SetPage::Formats => formats_page(w),
                    SetPage::Plugins => crate::formats::plugins_page::page(w),
                    SetPage::Appearance => view().child(rows(w, Some(SetPage::Appearance), server_note)).child(dynamic(move || crate::settings::appearance::notes(w))),
                    p => rows(w, Some(p), server_note),
                }
            };
            scroll().flex_1().min_w(px(0.0)).child(
                view()
                    .w_full()
                    .max_w(px(PAGE_MAX_W))
                    .px(px(PAGE_PX))
                    .pt(px(PAGE_PT))
                    .pb(px(PAGE_PB))
                    .child(
                        view()
                            .h(px(HEAD_H))
                            .flex_none()
                            .mb_3p5()
                            .test_id("settings-head")
                            .child(text(title).font_family(sans()).text_lg().line_height(px(TITLE_H)).font_weight(FontWeight::SEMIBOLD).truncate().test_id("settings-title"))
                            .child(ui(about).mt_1().line_height(px(ABOUT_LINE_H)).number_of_lines(2u32).text_overflow(nsh_core::EllipsizeMode::Tail).text_color(theme().hint()).whitespace_normal()),
                    )
                    .child(body),
            )
        }))
}

/// The left list: Search settings, then one button per page under its section (a blue dot when a preference page has changed values).
fn nav(w: Ws) -> View {
    let s = w.set;
    let mut list = view()
        .w(px(NAV_W))
        .flex_none()
        .bg(theme().sunk())
        .border_r(px(1.0))
        .border_color(theme().line_soft())
        .px_2()
        .py_3()
        .gap_0p5()
        .child(
            view()
                .h(px(CTRL_H))
                .flex_row()
                .items_center()
                .gap_1p5()
                .px_2()
                .mb_2()
                .rounded_md()
                .border_1()
                .border_color(theme().border)
                .bg(theme().background)
                .child(icon(Lucide::Search, size::ICON_SM).text_color(theme().faint()))
                .child(
                    input()
                        .flex_1()
                        .min_w(px(0.0))
                        .font_family(sans())
                        .text_xs()
                        .placeholder("Search settings")
                        .label("Search settings")
                        .value(s.q)
                        .on_change(move |t: &str| s.q.set(t.to_string()))
                        .test_id("settings-search"),
                ),
        );
    let mut section = None;
    for p in SetPage::ALL {
        if section != Some(p.section()) {
            section = Some(p.section());
            let name = p.section().label();
            list = list.child(cap(name).px_2p5().pt_2().pb_1().test_id(&format!("set-nav-{}", name.to_lowercase())));
        }
        list = list.child(
            row_btn()
                .h(px(CTRL_H))
                .px_2p5()
                .rounded_md()
                .bg(move || if s.q.with(|q| q.trim().is_empty()) && s.page.get() == p { theme().primary_row() } else { no_ground() })
                .test_id(&format!("set-page-{}", p.id()))
                .on_press(move || {
                    s.page.set(p);
                    s.q.set(String::new());
                    // Going to a page by hand drops the format a Log Space asked to see first.
                    w.tpl.focus.set(None);
                })
                .child(dynamic(move || {
                    let on = s.q.with(|q| q.trim().is_empty()) && s.page.get() == p;
                    // One weight chosen or not (ticket 25): the color and the ground say which.
                    ui(p.label()).text_color(if on { theme().primary_text() } else { theme().fg_2() })
                }))
                .child(spacer())
                .child(dot(theme().primary, CHANGED_DOT).opacity(move || if s.prefs.with(|v| v.page_changed(p)) { 1.0_f32 } else { 0.0 })),
        );
    }
    list.child(spacer()).child(
        ui("Changes apply at once and are kept across restarts. A blue dot marks a preference you changed; ↺ beside a typed value puts its default back.")
            .whitespace_normal()
            .text_xs()
            .text_color(theme().faint())
            .px_2p5()
            .py_2(),
    )
}

/// The rows of `page`, or (None) every setting the search finds, then its link rows.
fn rows(w: Ws, page: Option<SetPage>, server_note: fn(Ws) -> View) -> View {
    let s = w.set;
    view().child(dynamic(move || {
        let q = s.q.get();
        let defs: Vec<&'static Def> = match page {
            Some(p) => prefs::DEFS.iter().filter(|d| d.page == p).collect(),
            None => prefs::search(&q),
        };
        let mut out = view().test_id("settings-rows");
        let links = if page.is_none() { search_links::links(w, &q) } else { None };
        if defs.is_empty() && links.is_none() {
            return out.child(
                ui(format!("No setting matches “{}”.", q.trim()))
                    .whitespace_normal()
                    .py_6()
                    .text_color(theme().hint())
                    .test_id("settings-empty"),
            );
        }
        for d in defs {
            if page.is_some() && !d.group.is_empty() {
                out = out.child(cap(d.group).pt(px(GROUP_PT)).pb_1p5());
            }
            // A search names each setting's page where the page shows its place.
            let place = if page.is_none() { d.page.label() } else { d.place };
            out = out.child(row(w, d, place, server_note));
        }
        if let Some(links) = links {
            out = out.child(links);
        }
        out
    }))
}
