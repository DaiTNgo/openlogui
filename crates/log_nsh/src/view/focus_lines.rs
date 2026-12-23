//! The Focus Tab's body: the Find bar, the column headers and the lines, drawn with the Main View's row list
//! and frame (`grid`), and Search's field (`bar`). It composes Focus with the grid, so it is the View's, not
//! Focus's (Focus sits below the View; ticket 18).

use crate::focus::tabs::{count_now, empty_text, find_step, search_highlight_def};
use crate::view::grid::{FrameIds, Gutter, ListKind};
use crate::kit::*;
use crate::ws::*;
use nsh_base::theme;
use nsh_core::element::input;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use nsh_icon_lucide::Lucide;

/// The pane's gutter: its list is `fp.shown`, with its own anchor, drag and hover.
pub(crate) fn pane_gutter(w: Ws, row_h: f32) -> Gutter {
    let fp = w.fp;
    let g = fp.gutter();
    Gutter { shown: Some(g.shown), anchor: g.anchor, drag: g.drag, hover: g.hover, row_h, pane: true }
}

// ----- drawing -------------------------------------------------------------------

/// The open Focus Tab: the Find bar, the column headers and its lines.
pub(crate) fn focus_tab(w: Ws) -> View {
    let find_bar = find_bar(w);
    let hscroll = element_ref();
    let hscroll_w = signal(0.0_f32);
    // The sideways scroll is kept inside the content when a column gets narrower.
    super::columns::track_scroll(super::columns::Pane::Bottom, hscroll, hscroll_w);
    let look = super::grid::look_key(w);
    // Density, Syntax Color and Value Colors draw the rows anew, as the Main View's.
    let list = dynamic(move || {
        look.get();
        super::grid::row_list(w, ListKind::Bottom, hscroll_w)
    });
    view()
        .flex_1()
        .min_h(px(0.0))
        .relative()
        .child(crate::marks::bookmarks::target_strip(w, "fp-target-strip"))
        .child(find_bar)
        // The Main View's frame: the header and the rows scroll sideways together,
        // as wide as its (the same columns, as wide); the bar shows while scrolling.
        // The rows and, over them, why there are none.
        .child(
            view().flex_1().min_h(px(0.0)).relative().child(
            super::grid::frame(
                w,
                FrameIds { hscroll: "fp-hscroll", columns: "fp-columns", hbar: "fp-hbar", hbar_label: "Scroll the pane sideways", rows: None, pane: super::columns::Pane::Bottom },
                hscroll,
                hscroll_w,
                move || w.fp.shown().with(|v| v.len()) as f32 * w.set.prefs().with(|p| super::grid::row_h(p)),
                list,
            )
            // The vertical bar of the Main View's look (no ruler beside the rows here).
            .child(super::grid::vbar_over(w.fp.list(), "fp-vbar", "Scroll lines")),
            )
            .child(when(move || empty_text(w).is_some(), move || empty_notice(w))),
        )
}

/// The Find bar's height: one of a kind (the field, `size::FIELD_H` like
/// Search's, and its inset above and below).
const FIND_BAR_H: f32 = 36.0;
/// The Find field's widest (when there is room) and narrowest: one of a kind.
/// It holds the same buttons as Search's (↑ ↓, the clock, Regex), so its least
/// leaves the text some room beside them.
const FIND_FIELD_MAX_W: f32 = 360.0;
const FIND_FIELD_MIN_W: f32 = 180.0;
/// Where the empty tab's notice sits below the top of the rows (under the column header): one of a kind.
const NOTICE_TOP: f32 = 34.0;
/// Room the count keeps: it never wraps to a line of its own as it ticks (one of a kind).
const COUNT_MIN_W: f32 = 80.0;

/// The Find bar: the field (↑ ↓ inside it, as in Search), Find Filter, then
/// the count. The count is last, outside the field: it changes width as it
/// ticks ("41 finds", "1 of 41", "10 of 41"), so inside, before the arrows,
/// it would move them under the pointer. In a narrow column Search Highlight,
/// with its words, and the count go to a second line.
fn find_bar(w: Ws) -> View {
    let fp = w.fp;
    view()
        .min_h(px(FIND_BAR_H))
        .flex_none()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_1()
        .px_2p5()
        .py_1()
        .border_b(px(1.0))
        .border_color(theme().line_soft())
        .child(find_field(w))
        .child(
            ibtn(Lucide::Funnel, "Show only lines with a find (Find Filter)", "fp-find-filter")
                .size(BtnSize::Medium)
                .checked(move || fp.find_filter().get())
                .no_tip()
                .on_press(move || fp.set_find_filter(!fp.find_filter().get()))
                .flex_shrink_0(),
        )
        // Search Highlight (Settings › Log view): whether Search's Matches are painted in the Bottom View.
        .child(crate::settings::setting_control(w, search_highlight_def(), Lucide::Highlighter, "fp-search-highlight"))
        .child(mono(move || SharedString::from(count_now(w))).ml_1p5().flex_1().min_w(px(COUNT_MIN_W)).truncate().text_xs().text_color(theme().muted_foreground).test_id("fp-count"))
}

/// The Find field: Search's field (`view_bar::query_field`) bound to the open
/// tab's Find. As wide as 360 when there is room; narrower, the field gives way, not the buttons after it.
fn find_field(w: Ws) -> View {
    use crate::search::history::{self, Which};
    let fp = w.fp;
    let find_box = element_ref();
    let step: std::rc::Rc<dyn Fn(bool)> = std::rc::Rc::new(move |forward: bool| find_step(w, forward));
    let on_enter = step.clone();
    let tip = move || {
        SharedString::from(match fp.find_error().get() {
            Some(b) => b.message,
            None if fp.find_regex().get() => "Find — one regex over the lines of this tab. ↑↓ or Enter for the next / previous find".to_string(),
            None => "Find — && and || combine, ( ) group, \"quotes\" keep a phrase. ↑↓ or Enter for the next / previous find".to_string(),
        })
    };
    // Not a kit field: its text lies over `query_field`'s paint, as Search's.
    let field_input = input()
        .font_family(crate::kit::mono_family())
        .text_sm()
        .placeholder(move || if fp.find_regex().get() { "Find (regex) in these lines".to_string() } else { "Find in these lines — && || \" \"".to_string() })
        .label("Find in Focus Tab")
        .value(fp.find_binding())
        .on_change(move |s: &str| fp.type_find(s.to_string()))
        .submit_behavior(nsh_core::SubmitBehavior::Submit)
        // Enter (and the focus leaving) writes the Focus Find History entry.
        .on_submit(move |_: &str| {
            on_enter(true);
            history::note(w, Which::Find);
        })
        // ↑↓ and ⇧Enter in the field are bound as Search's are (`search::install`).
        .on_focus(move || {
            history::set_find_focused(w, true);
            fp.set_find_focused(true);
            fp.set_keys_here(true);
        })
        .on_blur(move || {
            history::set_find_focused(w, false);
            fp.set_find_focused(false);
            history::note(w, Which::Find);
        })
        .element_ref(&fp.find_field())
        .test_id("fp-find");
    let q = super::bar::QueryField {
        text: fp.find_binding(),
        regex: fp.regex_binding(),
        error: fp.find_error(),
        compiled: std::rc::Rc::new(move || fp.hits().with(|h| h.compiled.clone())),
        tip: std::rc::Rc::new(tip),
        step,
        prev_label: "Previous find  ↑".to_string(),
        next_label: "Next find  ↓".to_string(),
        prev_id: "fp-find-prev",
        next_id: "fp-find-next",
        regex_label: "Regex: the whole find is one regex",
        regex_id: "fp-find-regex",
        loading: fp.find_progress(),
        loading_id: "fp-find-loading",
    };
    super::bar::query_field(q, field_input, None, history::button(w, Which::Find))
        .flex_1()
        .max_w(px(FIND_FIELD_MAX_W))
        .min_w(px(FIND_FIELD_MIN_W))
        .element_ref(&find_box)
        .child(history::list(w, Which::Find, find_box, FIND_FIELD_MAX_W))
}

/// Why the tab is empty; when only the Find Filter emptied it, the button that turns it off.
fn empty_notice(w: Ws) -> View {
    let fp = w.fp;
    // Only the Find Filter emptied the tab: turning it off lists them again.
    let off = view().child(when(move || fp.listed().with(|l| l.notice.is_none()), move || {
        btn("Turn off Find Filter", "fp-find-filter-off").on_press(move || fp.set_find_filter(false))
    }));
    view()
        .absolute()
        .top(px(NOTICE_TOP))
        .left(px(0.0))
        .right(px(0.0))
        .child(empty_state(move || SharedString::from(empty_text(w).unwrap_or_default()), NoteTone::Hint, "fp-notice", vec![off]))
}

#[cfg(test)]
mod tests {
    use super::super::grid::{Cache, KEPT, block_of, with_row_near};
    use crate::files::reading::ParsedRowColors;
    use crate::spaces::SharedSpace;
    use std::sync::Mutex;

    /// Line `n`, at place `i` of `shown`, read as a Focus Tab's row reads it.
    fn with_line<T>(cache: &Mutex<Cache>, sp: &crate::spaces::SharedSpace, shown: &[usize], i: usize, n: usize, f: impl FnOnce(&crate::files::reading::ParsedRow, &str) -> T) -> T {
        with_row_near(cache, sp, n, || block_of(shown, i), |r| {
            let r = r.expect("a line of the space");
            f(r, &r.raw)
        })
    }

    /// Draws the rows at places `places` of the list `shown`; how many
    /// times the space was read.
    fn screen(cache: &Mutex<Cache>, sp: &SharedSpace, shown: &[usize], places: std::ops::Range<usize>) -> usize {
        crate::diagnostics::probe::take();
        for i in places {
            let n = shown[i];
            let (msg, raw) = with_line(cache, sp, shown, i, n, |r, raw| (r.message().to_string(), raw.to_string()));
            assert_eq!(msg, format!("api line {n}"));
            assert!(raw.ends_with(&msg), "{raw}");
        }
        crate::diagnostics::probe::take().parsed
    }

    #[test]
    fn a_redraw_of_the_pane_reads_nothing() {
        let sp = crate::spaces::test_support::space_of("fp", 3000);
        let cache = Mutex::new(Cache::default());
        // A Search keeps every third line, and a run of lines side by side.
        let mut shown: Vec<usize> = (0..600).map(|k| k * 3).collect();
        shown.extend(2000..2300);
        // A screen of 40 rows: its block of the list read, a line at a time
        // (none side by side).
        assert_eq!(screen(&cache, &sp, &shown, 10..50), 64);
        // Drawn again (another line chosen, the next Find hit): no read.
        assert_eq!(screen(&cache, &sp, &shown, 10..50), 0);
        // Scrolled a little and back: only the block below, then nothing.
        assert_eq!(screen(&cache, &sp, &shown, 40..80), 64);
        assert_eq!(screen(&cache, &sp, &shown, 10..50), 0);
        // A Search typed that keeps the lines on screen: none read again.
        let narrower: Vec<usize> = shown.iter().copied().filter(|n| n % 2 == 0).collect();
        assert_eq!(screen(&cache, &sp, &narrower, 5..25), 0);
        // Lines side by side: a block of the list is one read.
        let at = shown.iter().position(|&n| n == 2000).unwrap();
        assert_eq!(screen(&cache, &sp, &shown, at + 64 - at % 64..at + 64 - at % 64 + 40), 1);
        // The whole list: never more lines kept than 4 blocks of 64.
        for start in (0..shown.len()).step_by(40) {
            screen(&cache, &sp, &shown, start..(start + 40).min(shown.len()));
            assert!(cache.lock().unwrap().held() <= KEPT);
        }
    }

    #[test]
    fn syntax_color_is_worked_out_once_per_line_kept() {
        let sp = crate::spaces::test_support::space_of("fp_syn", 3000);
        let cache = Mutex::new(Cache::default());
        let shown: Vec<usize> = (0..600).map(|k| k * 3).collect();
        let colored = |shown: &[usize], places: std::ops::Range<usize>| {
            crate::diagnostics::probe::take();
            for i in places {
                let n = shown[i];
                with_line(&cache, &sp, shown, i, n, |r, _| assert!(!r.message_syntax(&crate::kit::tokens::Palette::of(&log_core::zed_theme::LOG_NSH_LIGHT)).is_empty()));
            }
            crate::diagnostics::probe::take().row_syntax
        };
        assert_eq!(colored(&shown, 10..50), 40);
        // Drawn again (another line chosen, the next Find hit): none tokenized.
        assert_eq!(colored(&shown, 10..50), 0);
        // A Search typed that keeps the lines on screen: none tokenized again.
        let narrower: Vec<usize> = shown.iter().copied().filter(|n| n % 2 == 0).collect();
        assert_eq!(colored(&narrower, 5..25), 0);
        // Scrolled and back: only the lines not drawn yet.
        assert_eq!(colored(&shown, 30..70), 20);
        assert_eq!(colored(&shown, 10..70), 0);
    }
}
