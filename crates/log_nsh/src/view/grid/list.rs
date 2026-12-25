//! The list of rows: which list it is (Main View or a Focus Tab), its memos and the virtual list.

use crate::spaces::{Build};
use log_core::view_cols::{ViewCol};
use crate::kit::colors;
use crate::ws::*;
use nsh_core::prelude::*;
use std::sync::{Arc, Mutex};
use crate::view::grid::Cache;
use crate::view::grid::{Gutter, GutterState};
use crate::view::grid::Look;
use crate::view::grid::PaneRow;
use crate::view::grid::block_lines;
use crate::view::grid::block_of;
use crate::view::grid::hbar_room;
use crate::view::grid::parsed_row;
use crate::view::grid::with_row_near;

/// A row of the Main View at Density Comfortable: the 12 pt mono line with
/// room above and below (one of a kind; [`row_h`] picks it or `ROW_H_COMPACT`).
pub const ROW_H: f32 = 22.0;

/// A row of the Parsed View at Density Compact (Comfortable is [`ROW_H`]).
pub const ROW_H_COMPACT: f32 = 18.0;

/// The row height of the Parsed View at this Density, grown with the
/// text size (Data Font Size times the text size of the system and of Settings)
/// above the default so larger text keeps its room. Tracked through `data_font::scale`.
pub fn row_h(p: &log_core::prefs::Prefs) -> f32 {
    let base = if p.choice("density") == "compact" { ROW_H_COMPACT } else { ROW_H };
    (base * crate::kit::data_font::row_scale(p.data_font_size() * crate::kit::data_font::scale())).round()
}

/// The test ids of a row's parts (`row-N`, `gutter-N`, `cell-time-N`,
/// `msg-N`, and the Focus Pane's `fp-row-N`, `fp-msg-N`, ...): only in
/// builds for tests (`testing`). They change with the row a recycled cell
/// shows, so each is a mount item every bind sends to the platform (6 of a
/// Main View row's 12); the app as shipped has none, and makes no string
/// for them. The frame probe switches them off
/// ([`crate::diagnostics::probe::without_row_ids`]) to measure the app as shipped.
pub(crate) trait RowId: Interactive {
    fn row_id(self, id: impl FnOnce() -> String) -> Self {
        if crate::diagnostics::probe::row_ids() { self.test_id(&id()) } else { self }
    }
}

impl<T: Interactive> RowId for T {}

/// What every row of a list reads that a Live batch sets again (a new
/// build, the Search compiled again) but does not change: memos made once
/// for the list, so the batch draws only the rows it changes.
#[derive(Clone, Copy)]
pub(crate) struct ListMemos {
    /// The columns shown, in order.
    pub layout: Memo<Vec<ViewCol>>,
    /// The Search whose Matches the rows paint.
    pub hl: Memo<crate::search::SameSearch>,
    /// The build of the shown space: none yet, nothing to draw.
    pub(crate) build: Memo<Option<Build>>,
}

impl ListMemos {
    /// `search_on`: whether Search's Matches are painted in this list (the
    /// Bottom View: the Setting Search Highlight); read by the memo, so a
    /// change draws again.
    pub(crate) fn new(w: Ws, search_on: fn(Ws) -> bool) -> Self {
        let Ws { build, search, .. } = w;
        ListMemos {
            layout: computed(move || crate::view::actions::view_cols(w)),
            hl: computed(move || crate::search::SameSearch(if search_on(w) { search.found().with(|f| f.compiled.clone()) } else { None })),
            build,
        }
    }
}

/// What a row reads, as memos: whether it is the current line and in a
/// Bookmark, so another line chosen (a click, ↑↓ held down) draws again the
/// two rows it changes, not every row on screen; and the color a Highlight
/// Rule gives it. The list's (`ListMemos`) are at hand. Made once per list
/// item; `line` is the row's line (None: it shows none).
#[derive(Clone, Copy)]
pub(crate) struct RowMemos {
    /// The line is the current line (the one the Inspector shows).
    pub current: Memo<bool>,
    /// The line is in a Bookmark.
    pub kept: Memo<bool>,
    /// The color a Highlight Rule that matches the line paints its background in.
    pub paint: Memo<Option<u32>>,
    pub layout: Memo<Vec<ViewCol>>,
    pub hl: Memo<crate::search::SameSearch>,
    pub(crate) build: Memo<Option<Build>>,
}

impl RowMemos {
    /// `line`: the row's line (tracked through what it reads).
    pub(crate) fn new(w: Ws, line: impl Fn() -> Option<usize> + Copy + 'static, list: ListMemos) -> Self {
        let Ws { build, selected, marks, filter, .. } = w;
        RowMemos {
            current: computed(move || line().is_some_and(|n| selected.get() == Some(n))),
            kept: computed(move || line().is_some_and(|n| marks.kept().with(|_| crate::marks::actions::in_bookmark(w, n)))),
            paint: computed(move || line().and_then(|n| filter.paints().with(|p| p.as_ref().and_then(|p| build.with(|b| b.and_then(|b| p.color(b.key, n))))))),
            layout: list.layout,
            hl: list.hl,
            build: list.build,
        }
    }

    /// The space is built (tracked through `build`: a Live batch that only
    /// adds rows does not draw the row again). Before, a row draws nothing.
    pub(crate) fn built(&self) -> bool {
        self.build.get().is_some()
    }
}

/// `row` on the ground a Highlight Rule gives its line (`paint`), hovering
/// lightening it; the current line keeps its own ground.
pub(crate) fn with_ground(row: View, paint: Option<u32>, current: bool) -> View {
    match paint {
        Some(c) if !current => {
            let c = crate::filter::compute::row_ground(c);
            row.bg(rgb(c)).hover(move |s| s.bg(colors::hovered(rgb(c).into())))
        }
        _ => row,
    }
}

/// Which of the two lists of lines `row_list` makes: the Main View's, or the
/// open Focus Tab's in the Bottom View. They are one list: every row, its
/// cache, its look and its redraws are the same code, so a fix to one is a fix
/// to both. What tells them apart is here (a few lines each), and in
/// `row_list` where it says `main`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ListKind {
    Main,
    Bottom,
}

impl ListKind {
    /// How many places the list has (tracked).
    pub(crate) fn count(self, w: Ws) -> usize {
        match self {
            ListKind::Main => w.file.with(|f| f.as_ref().map_or(0, |f| w.live.list_rows(f.space.lineage(), f.space.len()))),
            ListKind::Bottom => w.fp.shown().with(|v| v.len()),
        }
    }

    /// The line at place `at` of the list (tracked): the Main View's is its
    /// place; the Bottom View's are the lines that pass Search and Filter.
    pub(crate) fn line(self, w: Ws, at: usize) -> Option<usize> {
        match self {
            ListKind::Main => Some(at),
            ListKind::Bottom => w.fp.shown().with(|v| v.get(at).copied()),
        }
    }

    /// Whether Search's Matches are painted in this list (the Bottom View's:
    /// the Setting Search Highlight).
    fn search_on(self) -> fn(Ws) -> bool {
        match self {
            ListKind::Main => |_| true,
            ListKind::Bottom => crate::focus::tabs::search_highlight,
        }
    }

    /// The lines of the block of place `at`, read with line `n` (not tracked).
    pub(crate) fn near(self, w: Ws, at: usize, n: usize, len: usize) -> Vec<usize> {
        match self {
            ListKind::Main => block_lines(n, len, Some),
            ListKind::Bottom => w.fp.shown().with_untracked(|v| block_of(v, at)),
        }
    }

    /// A click on the text of line `n`. In the Main View it only changes the
    /// line the Inspector shows (the lines selected in the gutter stay) and
    /// the keyboard is there (⌘F goes to Search); in a Focus Tab the Main
    /// View goes to the line too.
    pub(crate) fn press(self, w: Ws, n: usize) {
        match self {
            ListKind::Main => {
                w.fp.set_keys_here(false);
                w.selected.set(Some(n));
            }
            ListKind::Bottom => {
                w.fp.press_in_pane();
                crate::spaces::show::show_line(w, n);
            }
        }
    }

    pub(crate) fn menu(self, w: Ws, n: usize, e: &ContextMenuEvent) {
        if self == ListKind::Bottom && !w.marks.lines().with_untracked(|v| v.contains(&n)) {
            w.fp.select(vec![n]);
        }
        crate::marks::selection::lines_menu(w, n, e.page_position)
    }

    pub(crate) fn row_id(self, n: usize) -> String {
        match self {
            ListKind::Main => format!("row-{n}"),
            ListKind::Bottom => format!("fp-row-{}", n + 1),
        }
    }

    /// The gutter of its rows.
    pub(crate) fn gutter(self, w: Ws) -> Gutter {
        match self {
            ListKind::Main => Gutter::grid(w),
            ListKind::Bottom => crate::view::focus_lines::pane_gutter(w),
        }
    }

    pub(super) fn element(self, w: Ws) -> ElementRef {
        match self {
            ListKind::Main => w.list,
            ListKind::Bottom => w.fp.list(),
        }
    }

    /// Where the list is read.
    fn read_at(self, w: Ws) -> crate::kit::read_at::ReadAt {
        match self {
            ListKind::Main => w.live.read_at(),
            ListKind::Bottom => w.fp.read_at(),
        }
    }

    pub(crate) fn test_id(self) -> &'static str {
        match self {
            ListKind::Main => "grid",
            ListKind::Bottom => "fp-list",
        }
    }
}

/// The lines of a log as a virtual list, a row per place: the Main View's
/// (`ListKind::Main`, every line of the space) and a Focus Tab's
/// (`ListKind::Bottom`, the lines that pass Search and Filter). `hscroll_w`:
/// the width of the view that scrolls sideways, for the room the horizontal bar needs.
pub(crate) fn row_list(w: Ws, kind: ListKind, hscroll_w: Signal<f32>) -> impl IntoElement {
    let Ws { file, fp, .. } = w;
    let main = kind == ListKind::Main;
    // A row keeps no color (`ParsedRow::level_rgb`, `message_syntax` take the `Palette` of the draw), so the Cache
    // holds nothing a Theme change makes stale.
    let cache = Arc::new(Mutex::new(Cache::default()));
    // The memos every row reads (`ListMemos`, `RowMemos`), and the Time Gap's setting.
    let list_memos = ListMemos::new(w, kind.search_on());
    let gap_s = computed(move || w.set.prefs().with(|p| p.number("timeGap")));
    // What the Find paints (a Focus Tab's), as a memo of what it was compiled from: a Live
    // batch that compiles it again draws only the rows it changes.
    let find = computed(move || crate::search::SameSearch(if main { None } else { fp.hits().with(|h| h.compiled.clone()) }));
    let look = Look::now(w);
    let row_h = look.row_h;
    let list = nsh_core::element::list(move || kind.count(w), move |at| {
        let cache = cache.clone();
        // The row's line (None: it shows none), and what a Focus Tab's row
        // also reads: whether it is the find ↑↓ stands on.
        let line = computed(move || kind.line(w, at.index()));
        let memos = RowMemos::new(w, move || line.get(), list_memos);
        let find_here = computed(move || !main && line.get().is_some_and(|n| fp.find_at().get() == Some(n)));
        // A Break above the row explains the quiet before it: no Time Gap then.
        let brk = main.then(|| computed(move || crate::live::ui::row_break_text(w, at.index())));
        // A row under a Break (a rotated file, a connection back) is as tall as both.
        view()
            .min_h(px(row_h))
            .on_press(move || {
                if let Some(n) = line.get_untracked() {
                    kind.press(w, n)
                }
            })
            .on_context_menu(move |e: &ContextMenuEvent| {
                if let Some(n) = line.get_untracked() {
                    kind.menu(w, n, e)
                }
            })
            .child(dynamic(move || {
                let build = || {
                    let Some(n) = line.get() else { return view().h(px(row_h)) };
                    #[cfg(any(test, feature = "testing"))]
                    {
                        if main {
                            crate::diagnostics::probe::main_row(n);
                        } else {
                            crate::diagnostics::probe::focus_row(n);
                        }
                    }
                    // The build, tracked through `build`: a Live batch that only adds rows does not draw it again.
                    if !memos.built() {
                        return view().h(px(row_h));
                    }
                    let Some(sp) = file.get_untracked() else { return view().h(px(row_h)) };
                    let place = at.index();
                    // A Scope change (or a drop of the lines held outside) draws the rows again: a line held outside it is muted at once.
                    if main {
                        w.live.scope_epoch().get();
                    }
                    let g = GutterState { current: memos.current.get(), kept: memos.kept.get() };
                    let layout = memos.layout.get();
                    let hl = memos.hl.get().0;
                    let paint = memos.paint.get();
                    let find = find.get().0;
                    let find_here = find_here.get();
                    let brk = brk.and_then(|b| crate::live::ui::break_of(n, b.get()));
                    let gap_s = main.then(|| gap_s.get());
                    let (row, gap) = with_row_near(&cache, &sp, n, || kind.near(w, place, n, sp.space.len()), |r| match r {
                        Some(r) => {
                            let gap = match gap_s {
                                Some(gap_s) if brk.is_none() => crate::view::nav::row_gap(&sp, n, r.time(), gap_s),
                                _ => None,
                            };
                            let pane = (!main).then(|| PaneRow { at: place, gutter: kind.gutter(w), find: find.as_deref(), find_here });
                            (parsed_row(w, n, r, g, &layout, hl.as_deref(), look, pane), gap)
                        }
                        None => (view().h(px(row_h)), None),
                    });
                    let row = with_ground(row, paint, g.current).row_id(|| kind.row_id(n));
                    let row = if g.current { row.element_ref(&w.current_row[usize::from(!main)]) } else { row };
                    // The Time Gap: over the row's top edge, not a row of its own.
                    let row = match gap {
                        Some(label) => row.relative().child(crate::view::nav::gap_mark(label, n, w.widths.with(|wd| wd.gutter))),
                        None => row,
                    };
                    match brk {
                        Some(b) => view().child(b).child(row),
                        None => row,
                    }
                };
                if main { crate::diagnostics::probe::row(build) } else { build() }
            }))
    })
    .estimated_item_size(px(row_h))
    // The bar beside the view (`bar`, or `vbar_over` in a Focus Tab) shows instead of the platform's indicator.
    .scrollbar(false)
    // New lines (Live): while its last row shows, the list stays at its end
    // (the newest line in sight); scrolled up, what shows stays where it is.
    // The Main View lets go of the end too when the keys move up (`live::leave_end`).
    .follow_end(crate::live::follow_within(w, main, row_h))
    .size_full()
    .element_ref(&kind.element(w))
    // A drag that started in a row's gutter: heard here, as that row may scroll away.
    .on_touch(move |e: &nsh_core::TouchEvent| super::drag::touch(w, kind, row_h, e))
    .on_scroll(move |e: &nsh_core::element::ScrollEvent| {
        // A row under a Break is as tall as both.
        let height = move |n| row_h + if main && crate::live::ui::has_break(w, n) { crate::kit::size::SMALL_BAR_H } else { 0.0 };
        kind.read_at(w).scrolled(kind.element(w), e, row_h, height, move || file.with_untracked(|f| f.as_ref().map(|f| (f.key(), f.space.lineage()))));
    })
    .test_id(kind.test_id());
    let list = super::fast_wheel::fast_wheel(list);
    if !main {
        // Its rows keyed by their lines as the Main View's (below), so the line read stays when
        // older ones leave (`Fp::rows_moved`). Room for the horizontal bar under the last row (`hbar_room`).
        return list
            .key_at(move |at| {
                let line = fp.shown().with(|v| v.get(at).copied());
                line.and_then(|n| file.with(|f| f.as_ref().and_then(|f| f.space.row_key(n)))).unwrap_or((0, line.map_or(-1 - at as i64, |n| n as i64)))
            })
            .footer(hbar_room(w, hscroll_w))
            .on_viewable_items_change(move |e: &nsh_core::element::ViewableItems| fp.set_view_rows(e.viewable));
    }
    list
        // Each row's line: in a Live Log Space, what stays the same while rows
        // are merged in above it or older lines leave (`Space::row_key`), so the
        // list keeps the line in view where it is (live-keep-place); elsewhere
        // its place, as with no keys.
        .key_at(move |n| file.with(|f| f.as_ref().and_then(|f| f.space.row_key(n))).map_or((0u64, n as i64), |(uid, seq)| (uid, seq)))
        // A Live Log Space: Breaks above and below the rows; the view stays at
        // the newest row as lines come, until the user scrolls up.
        .header(crate::live::ui::top_break(w))
        .footer(view().flex_none().child(crate::live::ui::bottom_break(w)).child(hbar_room(w, hscroll_w)))
        .on_viewable_items_change(move |e: &nsh_core::element::ViewableItems| crate::live::viewed(w, e.viewable))
}

#[cfg(test)]
mod row_h_tests {
    use super::*;
    use log_core::prefs::{DATA_FONT_SIZE, Prefs};

    #[test]
    fn a_larger_font_keeps_its_room_and_density_still_counts() {
        let mut p = Prefs::default();
        assert_eq!(row_h(&p), ROW_H);
        p.set(DATA_FONT_SIZE, "24".into());
        assert_eq!(row_h(&p), ROW_H * 2.0);
        p.set("density", "compact".into());
        assert_eq!(row_h(&p), ROW_H_COMPACT * 2.0);
        assert_eq!(crate::kit::data_font::DEFAULT_SIZE, log_core::prefs::DATA_FONT_SIZE_DEFAULT);
    }
}
