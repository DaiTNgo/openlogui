//! The Focus Tab's body: the Find bar, the column headers and the lines, drawn with the Main View's row list
//! and frame (`grid`), and Search's field (`bar`). It composes Focus with the grid, so it is the View's, not
//! Focus's (Focus sits below the View; ticket 18).

use crate::focus::tabs::{count_now, empty_text, find_step, search_highlight_def};
use crate::view::grid::{FrameIds, Gutter, ListKind};
use crate::kit::*;
use crate::ws::*;
use nsh_base::theme;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use nsh_icon_lucide::Lucide;

/// The pane's gutter: its list is `fp.shown`, with its own anchor, drag and hover.
pub(crate) fn pane_gutter(w: Ws) -> Gutter {
    let fp = w.fp;
    let g = fp.gutter();
    Gutter { shown: Some(g.shown), anchor: g.anchor, drag: g.drag, hover: g.hover, pane: true }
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
        // The rows and, over them, why there are none.
        // The Main View's frame: the header and the rows scroll sideways together,
        // as wide as its (the same columns, as wide); the bar shows while scrolling.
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
/// The Find field's narrowest: one of a kind. It holds the count and the same
/// buttons as Search's (↑ ↓, the clock, Regex), so its least leaves the text
/// some room beside them.
const FIND_FIELD_MIN_W: f32 = 240.0;
/// The Find History list's width.
const FIND_HISTORY_W: f32 = 360.0;
/// Where the empty tab's notice sits below the top of the rows (under the column header): one of a kind.
const NOTICE_TOP: f32 = 34.0;
/// The Find bar: the field, as wide as the bar leaves it (the count and ↑ ↓
/// inside it, as in Search), then Find Filter and Search Highlight. In a narrow
/// column the buttons go to a second line.
fn find_bar(w: Ws) -> View {
    let fp = w.fp;
    view()
        .min_h(px(size::text_h(FIND_BAR_H)))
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
                .command(w.palette.keymap(), log_core::keymap::Command::ToggleFindFilter)
                .on_press(move || fp.set_find_filter(!fp.find_filter().get()))
                .flex_shrink_0(),
        )
        // Search Highlight (Settings › Log view): whether Search's Matches are painted in the Bottom View.
        .child(crate::settings::setting_control(w, search_highlight_def(), log_core::keymap::Command::ToggleSearchHighlight, Lucide::Highlighter, "fp-search-highlight"))
}

/// The Find field: Search's field (`view_bar::query_field`) bound to the open
/// tab's Find. It takes the bar's spare width; narrower, the field gives way, not the buttons after it.
fn find_field(w: Ws) -> View {
    use crate::search::history::{self, Which};
    let fp = w.fp;
    let find_box = element_ref();
    let step: std::rc::Rc<dyn Fn(bool)> = std::rc::Rc::new(move |forward: bool| find_step(w, forward));
    let on_enter = step.clone();
    let tip = move || {
        SharedString::from(match fp.find_error().get() {
            Some(b) => b.message,
            None => {
                let said = if fp.find_regex().get() {
                    "Find — one regex over the lines of this tab. ↑↓ or Enter for the next / previous find"
                } else {
                    "Find — && and || combine, ( ) group, \"quotes\" keep a phrase. ↑↓ or Enter for the next / previous find"
                };
                crate::kit::keyed(said, &w.palette.shortcut(log_core::keymap::Command::FocusFind))
            }
        })
    };
    // Not a kit field: its text lies over `query_field`'s paint, as Search's.
    let field_input = crate::kit::text_input()
        .font_family(crate::kit::mono_family())
        .text_sm()
        .placeholder(move || if fp.find_regex().get() { "Find (regex) in these lines".to_string() } else { "Find — && || \" \"".to_string() })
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
        paint_id: "fp-find-paint",
        tip: std::rc::Rc::new(tip),
        step,
        keymap: w.palette.keymap(),
        prev_label: "Previous find",
        next_label: "Next find",
        prev_id: "fp-find-prev",
        next_id: "fp-find-next",
        regex_label: "Regex: the whole find is one regex",
        regex_command: None,
        regex_id: "fp-find-regex",
        loading: fp.find_progress(),
        loading_id: "fp-find-loading",
    };
    let count = mono(move || SharedString::from(count_now(w))).text_xs().text_color(theme().muted_foreground).test_id("fp-count");
    // ↑ ↓ only while there is a Find to step through.
    let finding = computed(move || !fp.find_binding().get().is_empty());
    let history_btn = view().flex_none().child(history::control(w, Which::Find, find_box, FIND_HISTORY_W, || false));
    super::bar::query_field(q, field_input, Some(count), history_btn, finding)
        .flex_1()
        .min_w(px(FIND_FIELD_MIN_W))
        .element_ref(&find_box)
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
        .top(px(size::text_h(NOTICE_TOP)))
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
