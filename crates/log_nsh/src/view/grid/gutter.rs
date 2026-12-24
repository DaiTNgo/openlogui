//! The gutter of a row: line number, Bookmark button, mark, and the selection it takes.

use nsh_icon_lucide::Lucide;
use crate::kit::*;
use crate::kit::tokens::{Palette, AppTheme};
use nsh_base::theme;
use nsh_core::{TouchEvent, TouchPhase};
use crate::ws::*;
use nsh_core::prelude::*;
use std::sync::Arc;
use crate::view::grid::list::RowId;
use super::list::ROW_H;

/// The + in the gutter's 16 pt Bookmark button: between the `size::ICON_*`
/// steps, so it keeps a 2.5 pt edge inside the button.
const PLUS_ICON: f32 = 11.0;
/// The mark triangle in the gutter: smaller than any `font` step, so it stays a glyph beside the number.
const TRI_SIZE: f32 = 7.0;

/// What a row's gutter shows besides its number (the lines selected in the
/// gutter it reads itself, so a drag does not build the rows again).
#[derive(Clone, Copy, Default)]
pub(crate) struct GutterState {
    /// The line is shown in the Inspector.
    pub current: bool,
    /// The line is in a Bookmark (a blue bar).
    pub kept: bool,
}

/// A view's gutter: how a place in its list maps to a row, and its own
/// signals. The grid's list is the rows; the Focus Pane's is `fp.shown`.
#[derive(Clone, Copy)]
pub(crate) struct Gutter {
    /// The rows of the list, in its order (none: place `i` is row `i`).
    pub shown: Option<Signal<Arc<Vec<usize>>>>,
    /// Where a Shift-click range starts, and a drag (place in the list, y in the window).
    pub anchor: Signal<Option<usize>>,
    pub drag: Signal<Option<(usize, f32)>>,
    /// The row whose gutter the mouse is over (it shows +).
    pub hover: Signal<Option<usize>>,
    pub row_h: f32,
    /// The Focus Pane's: ids `fp-gutter-N` / `fp-add-N`, the keyboard goes
    /// there, the pane keeps its own selection and the Main View follows.
    pub pane: bool,
}

impl Gutter {
    pub fn grid(w: Ws) -> Self {
        let m = w.marks;
        Gutter { shown: None, anchor: m.gutter().anchor, drag: m.gutter().drag, hover: m.gutter().hover, row_h: ROW_H, pane: false }
    }

    pub(crate) fn len(self, w: Ws) -> usize {
        match self.shown {
            Some(s) => s.with_untracked(|v| v.len()),
            None => crate::view::actions::line_count(w),
        }
    }

    /// The rows at places `lo..=hi` of the list.
    pub(crate) fn rows(self, lo: usize, hi: usize) -> Vec<usize> {
        match self.shown {
            Some(s) => s.with_untracked(|v| v[lo.min(v.len())..=hi.min(v.len().saturating_sub(1))].to_vec()),
            None => (lo..=hi).collect(),
        }
    }

    /// A click on the gutter of the line at `at` in the list (row `n`): one
    /// line; with Shift the lines of the list from the last click; with ⌘
    /// (Ctrl elsewhere) that line added or taken out.
    pub(crate) fn press(self, w: Ws, at: usize, n: usize, shift: bool, add: bool) {
        let lines = w.marks.lines();
        if !self.pane {
            // The keyboard is in the Main View: ⌘F goes to Search.
            w.fp.set_keys_here(false);
        }
        if shift {
            let from = self.anchor.get_untracked().unwrap_or(at);
            w.marks.select_lines(self.rows(from.min(at), from.max(at)));
        } else if add {
            let mut v = lines.get_untracked();
            match v.binary_search(&n) {
                Ok(i) => {
                    v.remove(i);
                }
                Err(i) => v.insert(i, n),
            }
            w.marks.select_lines(v);
            self.anchor.set(Some(at));
        } else {
            w.marks.select_lines(vec![n]);
            self.anchor.set(Some(at));
        }
        if self.pane {
            w.fp.select_from_pane(lines.get_untracked());
        }
        w.selected.set(Some(n));
        if self.pane {
            w.list.scroll_to_index(n as u32, percentage(0.3), px(0.0), false);
        }
    }

    /// The mouse, held down since the gutter at `from` in the list (at `y0`),
    /// is at `y`: the lines from there to the row it is over are selected.
    fn drag_to(self, w: Ws, y: f32) {
        let Some((from, y0)) = self.drag.get_untracked() else { return };
        let len = self.len(w);
        if len == 0 {
            return;
        }
        let to = (from as i64 + ((y - y0) / self.row_h).round() as i64).clamp(0, len as i64 - 1) as usize;
        if to == from && w.marks.lines().with_untracked(|v| v.len() <= 1) {
            return;
        }
        let rows = self.rows(from.min(to), from.max(to));
        if self.pane {
            w.fp.select(rows.clone());
        }
        w.marks.select_lines(rows);
        self.anchor.set(Some(from));
    }

    /// The +: bookmarks the line, or the lines selected when it is one of them.
    fn bookmark(self, w: Ws, n: usize) {
        if !self.pane {
            return crate::marks::actions::bookmark_lines(w, Some(n));
        }
        let lines = w.marks.lines().get_untracked();
        let rows = if lines.contains(&n) { lines } else { vec![n] };
        w.marks.select_lines(rows.clone());
        w.fp.select(rows);
        crate::marks::actions::bookmark_lines(w, None);
    }
}

/// What row `n`'s gutter shows as its number, and how many lines the Scope did
/// not keep just above it (the notch). A file read as a whole keeps its own
/// line numbers, gaps where lines were dropped (they match `grep -n` and a
/// stack trace); any other row is numbered by its place: in the list (Main
/// View), in its file (Focus Pane), which for a stream is over kept lines.
pub(crate) fn gutter_number(w: Ws, n: usize, in_pane: bool) -> (usize, u64) {
    w.file.with_untracked(|f| {
        let Some(f) = f.as_ref() else { return (n + 1, 0) };
        let s = &f.space;
        if s.file_numbered() {
            if let Some(x) = s.numbering(n) {
                return x;
            }
        }
        match (in_pane, s.place(n)) {
            (true, Some((_, l))) => (l + 1, 0),
            _ => (n + 1, 0),
        }
    })
}

/// The gutter of the line at `at` in the list (row `n`, shown as `number`):
/// the Error / Warn triangle, then the number, right-aligned (none while line
/// numbers are off: its label says it). A click or a
/// drag selects whole lines (Shift-click a range, ⌘-click one more);
/// hovering shows a + that bookmarks the line.
#[allow(clippy::too_many_arguments)]
pub(crate) fn gutter(w: Ws, g: Gutter, at: usize, n: usize, number: usize, gap: u64, marker: Option<u32>, s: GutterState) -> View {
    let lines = w.marks.lines();
    let hover = g.hover;
    let picked = move || lines.with(|v| v.binary_search(&n).is_ok());
    let pre = if g.pane { "fp-" } else { "" };
    // The row reads the widths too, so it is built again when either changes.
    let (wide, numbers) = w.widths.with(|wd| (wd.gutter, wd.numbers));
    let g_view = view()
        .w(px(wide))
        .h_full()
        .flex_none()
        .flex_row()
        .items_center()
        .gap_1()
        // Without numbers the triangle is right of the +, not under it.
        .when(marker.is_some(), |v| if numbers { v.pl_1p5() } else { v.pl_5() })
        .when(marker.is_none(), |v| v.pl_4())
        .when(numbers, |v| v.pr_2())
        .relative()
        // Clear unless the line is picked: the row's ground (hover, current, a Highlight Rule) shows through.
        .bg(move || if picked() { theme().primary_soft() } else { AdaptiveColor::TRANSPARENT })
        // The gutter's right edge: the line is the gutter's own border (no view of its own), an accent
        // edge on the current line, which hovering does not take away. An overlay would cover the accent.
        .border_r_1()
        .border_color(if s.current { theme().primary } else { theme().line_faint() })
        .cursor_pointer()
        .label(if numbers { "Click, drag or Shift-click to select lines".to_string() } else { format!("Line {number}. Click, drag or Shift-click to select lines") })
        .row_id(|| format!("{pre}gutter-{}", n + 1))
        .on_press(move |e: &PressEvent| {
            let (m, p) = (e.modifiers, crate::files::paths::Platform::current());
            // ⌃-click on a Mac opens the lines' menu: the selection stays as it is.
            if p.is_secondary_click(m.cmd, m.ctrl) {
                return;
            }
            g.press(w, at, n, m.shift, p.adds_to_selection(m.cmd, m.ctrl))
        })
        // A drag: the moves come to the gutter it started on; the rows passed are the distance over the row height.
        .on_touch(move |e: &TouchEvent| {
            let Some(p) = e.points.iter().find(|p| p.changed).or(e.points.first()) else { return };
            let plain = !(e.modifiers.shift || e.modifiers.cmd || e.modifiers.ctrl);
            match e.phase {
                TouchPhase::Start if plain => g.drag.set(Some((at, p.page.y.0))),
                TouchPhase::Move => g.drag_to(w, p.page.y.0),
                TouchPhase::End | TouchPhase::Cancel => g.drag.set(None),
                _ => {}
            }
        })
        .on_mouse_enter(move |_: &MouseEvent| hover.set(Some(n)))
        .on_mouse_leave(move |_: &MouseEvent| {
            if hover.get() == Some(n) {
                hover.set(None);
            }
        });
    // Lines the Scope did not keep above this row: a faint dashed edge across the gutter, said on hover.
    let g_view = if gap > 0 {
        let said = format!("{} not kept (outside the Scope)", if gap == 1 { "1 line".to_string() } else { format!("{gap} lines") });
        g_view.child(view().absolute().left(px(0.0)).right(px(0.0)).top(px(0.0)).h_0p5().bg(theme().primary).label(said).test_id(&format!("{pre}notch-{}", n + 1)))
    } else {
        g_view
    };
    // In a Bookmark: a blue bar at its left edge (`s` is the row's, made again when it changes).
    let g_view = if s.kept { g_view.child(view().absolute().left(px(0.0)).top(px(0.0)).bottom(px(0.0)).w_1().bg(theme().kept())) } else { g_view };
    // The triangle's room, 8 wide: one view, only on a row with a Marker. Without one its room is
    // added to the left padding, so the number's box (and the + over it) is where it was.
    let g_view = match marker {
        Some(c) => g_view.child(text("▲").w_2().text_center().text_size(px(TRI_SIZE)).text_color(rgb(crate::files::reading::mark_color(&Palette::now(), c)))),
        None => g_view,
    };
    g_view
        .child(when(move || hover.get() == Some(n) && (!s.kept || crate::marks::actions::target(w).is_some()), move || {
            let key = |name: &str| w.palette.named(name, log_core::keymap::Command::AddBookmark);
            let tip = if g.pane { key("Bookmark this line") } else { match crate::marks::actions::target(w).and_then(|t| crate::marks::actions::bookmark_number(w, t)) {
                Some(k) => key(&format!("Add to bookmark {k}")),
                None if picked() && lines.with(|v| v.len() > 1) => key("Bookmark the selected lines"),
                None => key("Bookmark this line"),
            } };
            view()
                .absolute()
                .left_0p5()
                .top_0p5()
                .w(px(size::ICON_LG))
                .h(px(size::ICON_LG))
                .rounded_md()
                .items_center()
                .justify_center()
                .bg(theme().primary)
                .cursor_pointer()
                .label(tip)
                .test_id(&format!("{}-{}", if g.pane { "fp-add" } else { "bm-add" }, n + 1))
                .on_press(move || g.bookmark(w, n))
                .child(icon(Lucide::Plus, PLUS_ICON).text_color(theme().background))
        }))
        .when(numbers, move |v| v.child(mono(format!("{number}")).flex_1().text_right().text_xs().text_color(move || if s.current || picked() { theme().primary } else { theme().faint() })))
}
