//! The Settings page: the list of pages with Search settings, and the rows of the page shown.

use nsh_icon_lucide::Lucide;
use crate::kit::*;
use nsh_base::theme;
use log_core::prefs::{Def, SetPage};
use crate::ws::*;
use nsh_core::prelude::*;
use nsh_icon::Icon;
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
/// A Settings tab narrower than this has the page list and the page's margins
/// in their compact form.
const COMPACT_W: f32 = size::PAGE_COMPACT_BELOW;
const NAV_COMPACT_W: f32 = 150.0;
const PAGE_COMPACT_PX: f32 = 16.0;
/// A page whose column is narrower than this puts every row's control under
/// its text: under it, a name and the widest control (a path, "Choose…", ↺)
/// no longer fit side by side.
const STACK_BELOW: f32 = size::ROWS_STACK_BELOW;
/// A row's room above and below; the room above a group's caption.
pub(crate) const ROW_PY: f32 = 13.0;
const GROUP_PT: f32 = 18.0;
/// The title and what the page is for (two lines at most, or nothing): one
/// height, so the rows start at the same place on every page (ticket 11).
const TITLE_H: f32 = size::LINE_LG;
const ABOUT_LINE_H: f32 = 18.0; // token-ok: a line of the about text
const HEAD_H: f32 = TITLE_H + sp::SM + 2.0 * ABOUT_LINE_H;
/// A number field, and the unit after it (wide enough for "lines").
pub(crate) const NUMBER_W: f32 = 110.0;
pub(crate) const UNIT_W: f32 = 38.0;
/// The Keymap table's Shortcut and Source columns; the Source has ↺ and ⋯ at its end.
pub(crate) const KEYS_W: f32 = 200.0;
/// The Shortcuts under the name: they and the Source fit one line of the narrowest page.
pub(crate) const KEYS_STACKED_W: f32 = 150.0;
pub(crate) const SOURCE_W: f32 = 112.0;

fn compact_at(width: f32) -> bool {
    width < COMPACT_W
}

/// Whether the controls go under the text, in a Settings tab `width` wide.
fn stacked_at(width: f32) -> bool {
    let (nav, px) = if compact_at(width) { (NAV_COMPACT_W, PAGE_COMPACT_PX) } else { (NAV_W, PAGE_PX) };
    (width - nav).min(PAGE_MAX_W) - 2.0 * px < STACK_BELOW
}

/// [`stacked_at`] the tab's width: one answer for every row of the page, made
/// again only when it changes.
pub(crate) fn stacked(w: Ws) -> Memo<bool> {
    let s = w.set;
    computed(move || stacked_at(s.width.get()))
}

/// The Settings page. `server_note` is drawn under the MCP Server row (its
/// address, which the shell takes from `mcp`: Settings sits below it).
pub fn settings_page(w: Ws, server_note: fn(Ws) -> View) -> View {
    let s = w.set;
    effect(move || {
        if let Some(to) = w.palette.take_jump() {
            untracked(|| crate::settings::follow_jump(w, to));
        }
    });
    // A memo, so a keystroke while already searching does not run the body
    // again (the scroll, the title and `rows` keep their place; `rows` reads
    // the text itself).
    let compact = computed(move || compact_at(s.width.get()));
    let searching_now = computed(move || s.q.with(|q| !q.trim().is_empty()));
    view()
        .flex_1()
        .min_h(px(0.0))
        .min_w(px(0.0))
        .flex_row()
        // The tab's own width decides the compact and the stacked forms.
        .on_layout(move |b: &Bounds<Points>| s.width.set(b.size.width.0))
        .bg(theme().background)
        .test_id("page")
        .child(nav(w, compact))
        .child(dynamic(move || {
            // Typing a search shows every match; else the page picked on the left.
            let searching = searching_now.get();
            let page = s.page.get();
            let (title, about) = if searching { ("Search", "") } else { (page.label(), copy::about(page)) };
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
                    .px(move || px(if compact.get() { PAGE_COMPACT_PX } else { PAGE_PX }))
                    .pt(px(PAGE_PT))
                    .pb(px(PAGE_PB))
                    .child(
                        view()
                            .h(px(size::text_h(HEAD_H)))
                            .flex_none()
                            .mb_3p5()
                            .test_id("settings-head")
                            .child(text(title).font_family(sans()).text_lg().line_height(px(TITLE_H)).font_weight(FontWeight::SEMIBOLD).truncate().test_id("settings-title"))
                            .child(note(about, NoteTone::Hint).mt_1().line_height(px(ABOUT_LINE_H)).number_of_lines(2u32).text_overflow(nsh_core::EllipsizeMode::Tail)), // style-ok: two lines of this height fill the head's kept one
                    )
                    .child(body),
            )
        }))
}

fn page_icon(p: SetPage) -> Icon {
    match p {
        SetPage::Appearance => Lucide::Palette,
        SetPage::LogView => Lucide::Rows3,
        SetPage::Files => Lucide::HardDrive,
        SetPage::Devices => Lucide::Server,
        SetPage::Agents => Lucide::Sparkles,
        SetPage::Keymap => Lucide::Keyboard,
        SetPage::Formats => Lucide::FileType,
        SetPage::Plugins => Lucide::Puzzle,
    }
}

/// The left list: Search settings, then one row per page, the libraries under a rule.
fn nav(w: Ws, compact: Memo<bool>) -> View {
    let s = w.set;
    let mut list = view()
        .w(move || px(if compact.get() { NAV_COMPACT_W } else { NAV_W }))
        .test_id("settings-nav")
        .flex_none()
        .bg(theme().sunk())
        .border_r(px(1.0))
        .border_color(theme().line_soft())
        .px_2()
        .py_3()
        .gap_0p5()
        .child(
            field_box(FieldSize::Medium)
                .mb_2()
                .child(icon(Lucide::Search, size::ICON_SM).text_color(theme().faint()))
                .child(
                    bare_field()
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
            // A rule between the preferences and the libraries, no words.
            if section.is_some() {
                list = list.child(view().h(px(1.0)).mx_2p5().my_2().bg(theme().line_soft()).test_id("set-nav-rule"));
            }
            section = Some(p.section());
        }
        let tint = move || if s.q.with(|q| q.trim().is_empty()) && s.page.get() == p { theme().primary_text() } else { theme().fg_2() };
        list = list.child(
            list_row(format!("set-page-{}", p.id()))
                .selected(move || s.q.with(|q| q.trim().is_empty()) && s.page.get() == p)
                .rounded()
                .on_press(move || {
                    s.page.set(p);
                    s.q.set(String::new());
                    // Going to a page by hand drops the format a Log Space asked to see first.
                    w.tpl.focus.set(None);
                })
                // One weight chosen or not (ticket 25): the color and the ground say which.
                // The narrow list keeps its room for the names.
                .child(when(move || !compact.get(), move || icon(page_icon(p), size::ICON_SM).text_color(move || tint())))
                .child(ui(p.label()).text_color(move || tint()))
        );
    }
    list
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
            return out.child(empty_state(format!("No setting matches “{}”.", q.trim()), NoteTone::Hint, "settings-empty", vec![]));
        }
        for d in defs {
            if page.is_some() && !d.group.is_empty() {
                out = out.child(cap(d.group).mt(px(GROUP_PT)).mb_1p5());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tabs_width_picks_the_compact_and_the_stacked_forms() {
        // Before the first layout, and at a 1280 pt window: as it always was.
        for width in [f32::INFINITY, 1030.0] {
            assert!(!compact_at(width) && !stacked_at(width), "{width}");
        }
        // A 960 pt window: the list stays, the controls go under.
        assert!(!compact_at(710.0) && stacked_at(710.0));
        // A 720 pt window: both.
        assert!(compact_at(470.0) && stacked_at(470.0));
    }
}
