//! Bottom View drop placement and the splitters (the Bottom View's top edge,
//! a column's right edge, the docks' inner edges).
//!
//! A group is dragged by any of its tabs with Native Shell's drag and drop.
//! A long press on a tab holds the group up at once (`lift`): the app draws
//! the same preview at the pointer, the edge bands faint, until the pointer
//! moves and Native Shell's own preview takes over in the same place. Native
//! Shell ends a drag when its source is taken out of the tree, and the
//! Bottom View builds its columns again whenever the layout changes, so
//! nothing in the layout changes while dragging: `decide` (one pure solver) weighs
//! where the pointer is, `drag_over` shows its plan (the tab row's boxes
//! slid, the frame and insertion line of a join, or the overlay saying
//! "Split left" or "Split right")
//! and `drop_group` weighs the drop point again and applies that plan
//! (ADR-0034).

use super::layout::FpTab;
use super::layout::KINDS;
use super::layout::idx;
use super::layout::on_screen;
use super::layout::{BETWEEN_DOCKS_W, Layout, MAX_BOTTOM_H, MAX_COLS, MAX_LEFT_DOCK_W, MAX_RIGHT_DOCK_W, MIN_BOTTOM_H, MIN_LEFT_DOCK_W, MIN_RIGHT_DOCK_W, N_GROUPS};
use crate::bottom::cols;
use crate::bottom::focus_part;
use crate::bottom::open_in;
use crate::bottom::presence;
use crate::bottom::slot;
use crate::ws::*;
use nsh_core::prelude::*;

use crate::kit::*;
use nsh_base::{HandleEdge, ResizeHandleState, theme};
use nsh_core::geometry::Axis;
use nsh_core::{Cursor, TouchEvent, TouchPhase};

/// A frame in the window's points.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// The status bar under the Bottom View (hit geometry): the shared token.
const STATUS_H: f32 = size::SMALL_BAR_H;
/// What the Bottom View leaves the log view above it, with the bars over it.
const ABOVE_KEEP_H: f32 = 220.0;
/// The gap between two columns (`shell::bottom_view::GAP`).
const COL_GAP: f32 = sp::SM;

/// What a splitter moves.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    /// The Bottom View's top edge.
    Bottom,
    /// The right edge of this column.
    Column(usize),
    /// The inner edge of the left dock (true) or the right one.
    Dock(bool),
}

impl Part {
    fn size(self, l: &Layout) -> f32 {
        match self {
            Part::Bottom => l.bottom_h,
            Part::Column(c) => l.widths[c],
            Part::Dock(true) => l.left_w,
            Part::Dock(false) => l.right_w,
        }
    }

    fn set_size(self, l: &mut Layout, v: f32) {
        match self {
            Part::Bottom => l.bottom_h = v,
            Part::Column(c) => l.widths[c] = v,
            Part::Dock(true) => l.left_w = v,
            Part::Dock(false) => l.right_w = v,
        }
    }

    /// How much bigger it gets as the pointer goes (`dx`, `dy`) further: what
    /// lies right of or under its edge grows the other way.
    fn grows(self, dx: f32, dy: f32) -> f32 {
        match self {
            Part::Bottom => -dy,
            Part::Column(_) | Part::Dock(true) => dx,
            Part::Dock(false) => -dx,
        }
    }
}

/// A splitter held: the layout as it was kept, the sizes as they were drawn
/// (a small window shows less than is kept), and how small and how big the
/// part may get.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::bottom) struct Grab {
    part: Part,
    kept: Layout,
    drawn: Layout,
    room: (f32, f32),
}

// ----- measuring ----------------------------------------------------------------------

fn surface() -> (f32, f32) {
    let s = nsh_core::element::window();
    (s.width.0, s.height.0)
}

/// Measures a single element frame in window points.
fn measure_into(w: Ws, r: ElementRef, put: impl FnOnce(Option<Rect>) + 'static) {
    w.root.run(|| {
        spawn(async move {
            let m = r.measure().await;
            put(m.map(|m| Rect { x: m.page.x.0, y: m.page.y.0, w: m.frame.size.width.0, h: m.frame.size.height.0 }));
        })
    });
}

/// Measures a single element for `meas_gen`, updating `meas_ready` when the last
/// pending measurement of that generation completes.
fn measure_gen(w: Ws, r: ElementRef, meas_gen: u32, remaining: std::rc::Rc<std::cell::Cell<usize>>, put: impl FnOnce(Option<Rect>) + 'static) {
    w.root.run(|| {
        spawn(async move {
            let m = r.measure().await;
            if w.bottom.meas_gen.get_untracked() == meas_gen {
                put(m.map(|m| Rect { x: m.page.x.0, y: m.page.y.0, w: m.frame.size.width.0, h: m.frame.size.height.0 }));
                let rem = remaining.get().saturating_sub(1);
                remaining.set(rem);
                if rem == 0 {
                    w.bottom.meas_ready.set(meas_gen);
                }
            }
        })
    });
}

/// Measures where the Bottom View, its columns, their tab rows and the
/// group boxes are in the window, guarded by `meas_gen`.
pub(super) fn measure_view(w: Ws) {
    let b = w.bottom;
    let meas_gen = b.meas_gen.get_untracked().wrapping_add(1);
    b.meas_gen.set(meas_gen);
    measure_view_gen(w, meas_gen);
}

/// Measures the Bottom View again one render frame (`16ms`) after a layout
/// change, once the newly mounted elements are laid out.
pub(crate) fn measure_soon(w: Ws) {
    let b = w.bottom;
    let meas_gen = b.meas_gen.get_untracked().wrapping_add(1);
    b.meas_gen.set(meas_gen);
    set_timeout(std::time::Duration::from_millis(16), move || {
        if b.meas_gen.get_untracked() == meas_gen {
            measure_view_gen(w, meas_gen);
        }
    });
}

fn measure_view_gen(w: Ws, meas_gen: u32) {
    let b = w.bottom;
    if !w.focus_open.get_untracked() {
        b.col_at.set([None; MAX_COLS]);
        b.bar_at.set([None; MAX_COLS]);
        b.group_at.set([None; N_GROUPS]);
        b.shown_at.set(None);
        b.meas_ready.set(meas_gen);
        return;
    }
    let drawn = untracked(|| cols(w));
    let shown_cols: Vec<usize> = drawn.iter().map(|d| d.0).collect();
    let shown_groups: Vec<FpTab> = drawn.iter().flat_map(|d| d.1.iter().copied()).collect();
    for c in 0..MAX_COLS {
        if !shown_cols.contains(&c) {
            b.col_at.update(|a| a[c] = None);
            b.bar_at.update(|a| a[c] = None);
        }
    }
    for k in KINDS {
        if !shown_groups.contains(&k) {
            b.group_at.update(|a| a[idx(k)] = None);
        }
    }
    let total = 1 + 2 * shown_cols.len() + shown_groups.len();
    let remaining = std::rc::Rc::new(std::cell::Cell::new(total));
    measure_gen(w, b.view_ref, meas_gen, remaining.clone(), move |r| b.shown_at.set(r));
    for c in shown_cols {
        measure_gen(w, b.col_refs[c], meas_gen, remaining.clone(), move |r| b.col_at.update(|a| a[c] = r));
        measure_gen(w, b.bar_refs[c], meas_gen, remaining.clone(), move |r| b.bar_at.update(|a| a[c] = r));
    }
    for k in shown_groups {
        measure_gen(w, b.group_refs[idx(k)], meas_gen, remaining.clone(), move |r| b.group_at.update(|a| a[idx(k)] = r));
    }
}

/// The Bottom View in the window: where it was measured, if it shows; else
/// where it would open (above the status bar, left of the right dock).
fn view_rect(w: Ws) -> Rect {
    match w.bottom.shown_at.get().filter(|_| w.focus_open.get()) {
        Some(b) => b,
        None => {
            let (ww, wh) = surface();
            let h = bottom_h(w);
            let right = ww - if docks_shown(w).1 { dock_w(w, false) } else { 0.0 };
            Rect { x: 0.0, y: wh - size::text_h(STATUS_H) - h, w: right, h }
        }
    }
}

/// Every column gets an equal share of the Bottom View's width (a new
/// column; a double click on a splitter). Measured, else where it would open.
pub fn share_widths(w: Ws) {
    let guess = untracked(|| view_rect(w)).w;
    measure_into(w, w.bottom.view_ref, move |r| {
        let total = r.map_or(guess, |r| r.w);
        let present = untracked(|| presence(w));
        w.bottom.layout.update(|l| *l = l.shared(total, present));
        measure_soon(w);
    });
}

fn bump_meas_gen_and_share(w: Ws) {
    let meas_gen = w.bottom.meas_gen.get_untracked().wrapping_add(1);
    w.bottom.meas_gen.set(meas_gen);
    share_widths(w);
}

// ----- dropping a group ---------------------------------------------------------------

/// How far into a column's body, from its left or right edge, a group is
/// dropped to make a new column on that side: the rest of the body is a
/// dead zone (a drop there changes nothing, nothing is shown).
pub fn edge_band(column_w: f32) -> f32 {
    EDGE_MIN.max(column_w * EDGE_SHARE)
}
const EDGE_MIN: f32 = 80.0;
const EDGE_SHARE: f32 = 0.25;
/// The gap between two boxes of a tab row (`strip`'s).
const RAIL_GAP: f32 = sp::MD;
/// How far under a tab row the pointer still counts as on it.
const BAR_SLACK: f32 = 8.0;
/// The insertion line on a tab row: its width.
const LINE_W: f32 = 2.0;

/// The bands along the left and right edges of each column's body (under
/// its tab row), in window points: where a drop makes a new column, shown
/// faint while a group is held or dragged.
#[cfg(test)]
pub fn edge_bands(cols: &[Option<Rect>; MAX_COLS], bars: &[Option<Rect>; MAX_COLS]) -> Vec<Rect> {
    edge_bands_but(cols, bars, &[false; MAX_COLS]).into_iter().flat_map(|(_, l, r)| [l, r]).collect()
}

/// `edge_bands`, as (column, left band, right band), without the columns
/// marked in `skip` (where a drop makes no new column, so no band is shown).
pub fn edge_bands_but(cols: &[Option<Rect>; MAX_COLS], bars: &[Option<Rect>; MAX_COLS], skip: &[bool; MAX_COLS]) -> Vec<(usize, Rect, Rect)> {
    let mut v = Vec::new();
    for c in 0..MAX_COLS {
        let Some(col) = cols[c] else { continue };
        if skip[c] {
            continue;
        }
        let top = bars[c].map_or(col.y + size::text_h(size::BOTTOM_ROW_H), |b| b.y + b.h);
        let h = (col.y + col.h - top).max(0.0);
        let band = edge_band(col.w).min(col.w * 0.5);
        v.push((c, Rect { x: col.x, y: top, w: band, h }, Rect { x: col.x + col.w - band, y: top, w: band, h }));
    }
    v
}

/// The columns where splitting group `k` off changes nothing: the one where
/// it is alone (it would only be moved into a column of its own, as shown),
/// so its edge bands are not drawn.
pub(crate) fn no_split_cols(w: Ws, k: FpTab) -> [bool; MAX_COLS] {
    let l = w.bottom.layout.get();
    let present = untracked(|| presence(w));
    let mut skip = [false; MAX_COLS];
    if let Some(c) = l.col(k) {
        skip[c] = !l.column(c).into_iter().any(|o| o != k && present[idx(o)]);
    }
    skip
}

/// What a drop is weighed against: the Bottom View's measured frames (in
/// window points) and its layout, taken when the drag moves or drops.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct DropGeom {
    pub shown: Rect,
    /// Each column, and its tab row (by column).
    pub cols: [Option<Rect>; MAX_COLS],
    pub bars: [Option<Rect>; MAX_COLS],
    /// Each group box (by `idx`).
    pub groups: [Option<Rect>; N_GROUPS],
    pub layout: Layout,
    pub present: [bool; N_GROUPS],
}

/// What a drop does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DropKind {
    /// Along its own column's tab row.
    Reorder,
    /// Into another column's tab row.
    Join,
    /// A new column left or right of the one under the pointer.
    SplitLeft,
    SplitRight,
}

impl DropKind {
    /// What the overlay says.
    pub fn label(self) -> &'static str {
        match self {
            DropKind::Reorder => "",
            // The accent frame and the insertion line on the tab row say it.
            DropKind::Join => "",
            DropKind::SplitLeft => "Split left",
            DropKind::SplitRight => "Split right",
        }
    }
}

/// What a drop at a point does: the layout it leaves, what kind of move it
/// is, whether the widths are shared again, the frame the overlay covers
/// and the insertion line on a tab row while the drag is there (None for a
/// reorder, where the boxes slide instead), and for a reorder the slot the
/// dragged group takes in its tab row.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct DropPlan {
    pub layout: Layout,
    pub kind: DropKind,
    pub share: bool,
    pub zone: Option<Rect>,
    pub line: Option<Rect>,
    pub slot: Option<usize>,
}

/// What dropping group `k` at (`x`, `y`) in the window does, or None when
/// it changes nothing: the same solver for the preview while dragging and
/// for the drop, so what is shown is what is done.
pub fn decide(k: FpTab, x: f32, y: f32, g: &DropGeom) -> Option<DropPlan> {
    // Compared as shown: a group that is not there (the Terminal on a
    // static file) moving alone is no change to the eye.
    let shown = |l: &Layout| (0..l.n_cols()).map(|c| l.column(c).into_iter().filter(|&o| g.present[idx(o)]).collect::<Vec<_>>()).filter(|v| !v.is_empty()).collect::<Vec<_>>();
    weigh(k, x, y, g).filter(|p| shown(&p.layout) != shown(&g.layout))
}

fn weigh(k: FpTab, x: f32, y: f32, g: &DropGeom) -> Option<DropPlan> {
    let bv = g.shown;
    if y < bv.y - 24.0 || y > bv.y + bv.h + 24.0 || x < bv.x - 24.0 || x > bv.x + bv.w + 24.0 {
        return None;
    }
    let l = g.layout;
    // The column under the pointer (the gap between two counts for neither).
    let c = (0..MAX_COLS).find(|&c| g.cols[c].is_some_and(|r| x >= r.x && x <= r.x + r.w))?;
    let col = g.cols[c]?;
    let bar = g.bars[c].unwrap_or(Rect { h: size::text_h(size::BOTTOM_ROW_H), ..col });
    if y <= bar.y + bar.h + BAR_SLACK {
        // On its tab row: after every other box whose middle the pointer passed.
        let others: Vec<(FpTab, Rect)> = l.column(c).into_iter().filter(|&o| o != k && g.present[idx(o)]).filter_map(|o| g.groups[idx(o)].map(|r| (o, r))).collect();
        let slot = others.iter().filter(|(_, r)| x > r.x + r.w * 0.5).count();
        if l.col(k) == Some(c) {
            let layout = match slot.checked_sub(1).and_then(|i| others.get(i)) {
                Some(&(o, _)) => l.move_in_order(k, o, true),
                None => l.move_in_order(k, others.first()?.0, false),
            };
            return Some(DropPlan { layout, kind: DropKind::Reorder, share: false, zone: None, line: None, slot: Some(slot) });
        }
        let before = others.get(slot).map(|&(o, _)| o);
        let line_x = match (others.get(slot), slot.checked_sub(1).and_then(|i| others.get(i))) {
            (Some(&(_, r)), _) => r.x - RAIL_GAP * 0.5,
            (None, Some(&(_, r))) => r.x + r.w + RAIL_GAP * 0.5,
            (None, None) => bar.x + RAIL_GAP,
        };
        let line = Rect { x: line_x - LINE_W * 0.5, y: bar.y + 4.0, w: LINE_W, h: (bar.h - 8.0).max(8.0) };
        return Some(DropPlan { layout: l.join(k, c, before), kind: DropKind::Join, share: true, zone: Some(col), line: Some(line), slot: None });
    }
    // In its body: only the bands along its edges make a new column.
    let band = edge_band(col.w);
    if x < col.x + band {
        return Some(DropPlan { layout: l.split(k, c, false), kind: DropKind::SplitLeft, share: true, zone: Some(Rect { w: col.w * 0.5, ..col }), line: None, slot: None });
    }
    if x > col.x + col.w - band {
        return Some(DropPlan { layout: l.split(k, c, true), kind: DropKind::SplitRight, share: true, zone: Some(Rect { x: col.x + col.w * 0.5, w: col.w * 0.5, ..col }), line: None, slot: None });
    }
    None
}

/// How far each box of `k`'s tab row slides to show `k` at `slot` among
/// the row's groups: the boxes laid out again in the new order from where
/// the first one starts, each as wide as it is now.
pub fn rail_offsets(g: &DropGeom, k: FpTab, slot: usize) -> [f32; N_GROUPS] {
    let mut dx = [0.0; N_GROUPS];
    let Some(c) = g.layout.col(k) else { return dx };
    let row: Vec<(FpTab, Rect)> = g.layout.column(c).into_iter().filter(|&o| g.present[idx(o)]).filter_map(|o| g.groups[idx(o)].map(|r| (o, r))).collect();
    let Some(&(_, kr)) = row.iter().find(|(o, _)| *o == k) else { return dx };
    let Some(mut x) = row.iter().map(|(_, r)| r.x).reduce(f32::min) else { return dx };
    let mut next: Vec<(FpTab, Rect)> = row.iter().copied().filter(|(o, _)| *o != k).collect();
    next.insert(slot.min(next.len()), (k, kr));
    for (o, r) in next {
        dx[idx(o)] = x - r.x;
        x += r.w + RAIL_GAP;
    }
    dx
}

/// The Bottom View as a drop is weighed against it, None while it is not measured.
fn geom(w: Ws) -> Option<DropGeom> {
    let b = w.bottom;
    let shown = b.shown_at.get_untracked()?;
    Some(DropGeom {
        shown,
        cols: b.col_at.get_untracked(),
        bars: b.bar_at.get_untracked(),
        groups: b.group_at.get_untracked(),
        layout: b.layout.get_untracked(),
        present: untracked(|| presence(w)),
    })
}

/// Does what `p` says with group `k`: it ends up the open one of its column, which the user works in.
fn apply(w: Ws, k: FpTab, p: DropPlan) {
    w.bottom.layout.set(p.layout.opened(k));
    focus_part(w, k);
    if p.share { bump_meas_gen_and_share(w) } else { measure_soon(w) }
}

/// Nothing previewed: no overlay, the tab row's boxes where they are, no group dimmed.
fn clear_preview(w: Ws) {
    let b = w.bottom;
    if b.plan.get_untracked().is_some() {
        b.plan.set(None);
    }
    if b.rail_dx.get_untracked() != [0.0; N_GROUPS] {
        b.rail_dx.set([0.0; N_GROUPS]);
    }
    if b.dragged.get_untracked().is_some() {
        b.dragged.set(None);
    }
    drop_lift(w);
}

/// A long press on a tab of group `k` at (`x`, `y`) in the window: the
/// group is held up there (the preview at the pointer, the edge bands faint).
pub(crate) fn lift(w: Ws, k: FpTab, x: f32, y: f32) {
    w.bottom.lifted.set(Some((k, x, y)));}

/// The held group let go, or its drag begun: the app's own preview goes.
pub(crate) fn drop_lift(w: Ws) {
    if w.bottom.lifted.get_untracked().is_some() {
        w.bottom.lifted.set(None);
    }
}

/// The drag of group `k` is over the Bottom View at (`x`, `y`), relative to
/// it: shows where a drop there would put it (the overlay, or the tab row's
/// boxes slid), and changes nothing else. Signals are set only when what
/// they hold changes, as this runs at every move and every frame's tick.
pub(crate) fn drag_over(w: Ws, k: FpTab, x: f32, y: f32) {
    let b = w.bottom;
    // Native Shell's preview follows the pointer now: the app's goes.
    drop_lift(w);
    if b.dragged.get_untracked() != Some(k) {
        b.dragged.set(Some(k));
    }
    let Some(g) = geom(w) else { return };
    let plan = decide(k, g.shown.x + x, g.shown.y + y, &g);
    if b.plan.get_untracked() == plan {
        return;
    }
    b.plan.set(plan);
    let dx = match plan {
        Some(DropPlan { slot: Some(s), .. }) => rail_offsets(&g, k, s),
        _ => [0.0; N_GROUPS],
    };
    if b.rail_dx.get_untracked() != dx {
        b.rail_dx.set(dx);
    }
}

/// The drag left the Bottom View, or ended without a drop (Escape, the
/// system cancelling it): the preview goes, the layout stays.
pub(crate) fn drag_left(w: Ws) {
    clear_preview(w);
}

/// Commits the drop of group `k` at (`x`, `y`), relative to the Bottom View:
/// weighed again where it is let go (never a stale preview), then the preview goes.
pub(crate) fn drop_group(w: Ws, k: FpTab, x: f32, y: f32) {
    let plan = geom(w).and_then(|g| decide(k, g.shown.x + x, g.shown.y + y, &g));
    clear_preview(w);
    if let Some(p) = plan {
        apply(w, k, p);
    }
}

fn inside(r: Rect, x: f32, y: f32) -> bool {
    x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h
}

/// Touch handler on the Bottom View: the column pressed in is the one the user works in.
pub(crate) fn bottom_touch(w: Ws, e: &TouchEvent) {
    let Some(p) = e.points.first() else { return };
    let (x, y) = (p.page.x.0, p.page.y.0);
    if e.phase != TouchPhase::Start {
        return;
    }
    // A press on a tab is a grip that may start a drag: the column takes the
    // focus when the tab is clicked (its own press), not now, or the buttons
    // of the part the user works in would go from under the drag as it starts.
    // A box scrolled out of its row takes no press of the column beside it.
    let bars = w.bottom.bar_at.get_untracked();
    let groups = w.bottom.group_at.get_untracked();
    let on_tab = |k: FpTab| groups[idx(k)].is_some_and(|r| inside(r, x, y)) && untracked(|| slot(w, k)).col().and_then(|c| bars[c]).is_some_and(|r| inside(r, x, y));
    if KINDS.into_iter().any(on_tab) {
        return;
    }
    let col_at = w.bottom.col_at.get_untracked();
    for c in 0..MAX_COLS {
        if col_at[c].is_some_and(|r| inside(r, x, y)) {
            focus_part(w, untracked(|| open_in(w, c)));
        }
    }
}

// ----- splitters ----------------------------------------------------------------------

/// The room the window has for the Bottom View.
fn bottom_room() -> f32 {
    surface().1 - size::text_h(STATUS_H) - ABOVE_KEEP_H
}

/// The Bottom View's height, as drawn in this window.
pub(crate) fn bottom_h(w: Ws) -> f32 {
    w.bottom.layout.with(|l| l.height_in(bottom_room()))
}

/// Which docks are asked for, room or not: the left one, and the right one of
/// what the center shows (a Device tab has its own; the start page and the
/// pages of `shell/right_dock.rs` have none).
fn docks_asked(w: Ws) -> (bool, bool) {
    let right = match crate::devices::shown(w) {
        Some(n) => crate::devices::right_dock_shows(w, &n),
        None => w.side.get() && !w.tabs.with(|v| v.is_empty()) && !w.page.with(|p| matches!(p, Some(Page::Settings | Page::LogFormat(_) | Page::Command(_) | Page::Compare(_)))),
    };
    (w.left.get().is_some(), right)
}

/// Which docks are on screen.
pub(crate) fn docks_shown(w: Ws) -> (bool, bool) {
    let (left, right) = docks_asked(w);
    on_screen(surface().0, left, right, w.dock_front.get())
}

/// Which docks are asked for and not on screen, (left, right): the window has
/// no room for both, and the other was opened after. Their toggles show them.
pub(crate) fn docks_hidden(w: Ws) -> (bool, bool) {
    let (asked, shown) = (docks_asked(w), docks_shown(w));
    (asked.0 && !shown.0, asked.1 && !shown.1)
}

/// The width of the left dock (`left`) or the right one, as drawn in this window.
pub fn dock_w(w: Ws, left: bool) -> f32 {
    let (l, r) = docks_shown(w);
    let (lw, rw) = w.bottom.layout.with(|lay| lay.docks_in(surface().0, l, r));
    if left { lw } else { rw }
}

/// The splitter of `part` is taken now: what it starts from and its room.
fn grab(w: Ws, part: Part) -> Grab {
    let kept = w.bottom.layout.get();
    let mut drawn = kept;
    let room = match part {
        Part::Bottom => {
            drawn.bottom_h = bottom_h(w);
            (MIN_BOTTOM_H, bottom_room().min(MAX_BOTTOM_H))
        }
        Part::Dock(left) => {
            let (l, r) = docks_shown(w);
            (drawn.left_w, drawn.right_w) = (dock_w(w, true), dock_w(w, false));
            let between = surface().0 - BETWEEN_DOCKS_W;
            if left {
                (MIN_LEFT_DOCK_W, (between - if r { drawn.right_w } else { 0.0 }).min(MAX_LEFT_DOCK_W))
            } else {
                (MIN_RIGHT_DOCK_W, (between - if l { drawn.left_w } else { 0.0 }).min(MAX_RIGHT_DOCK_W))
            }
        }
        Part::Column(c) => column_room(w, c, &mut drawn),
    };
    Grab { part, kept, drawn, room: (room.0, room.1.max(room.0)) }
}

/// Column `c` is taken: every column but the last starts as wide as it shows
/// (none is squeezed by the row, so the edge stays under the pointer), and `c`
/// gets the room the others and the last column leave.
fn column_room(w: Ws, c: usize, drawn: &mut Layout) -> (f32, f32) {
    let present = presence(w);
    let shown: Vec<usize> = cols(w).into_iter().map(|d| d.0).collect();
    let least = drawn.min_col_width(c, present);
    let Some((&last, before)) = shown.split_last() else { return (least, least) };
    let at = w.bottom.col_at.get();
    for &o in before {
        if let Some(r) = at[o] {
            drawn.widths[o] = r.w.max(drawn.min_col_width(o, present));
        }
    }
    let others: f32 = before.iter().filter(|&&o| o != c).map(|&o| drawn.widths[o]).sum();
    let gaps = COL_GAP * (shown.len() as f32 + 1.0);
    (least, split_max(view_rect(w).w - gaps, others, drawn.min_col_width(last, present), least))
}

/// The widest a column may be: the Bottom View less the other columns (as
/// wide as they show) and what the last column must keep.
pub fn split_max(view_w: f32, others: f32, keep: f32, min: f32) -> f32 {
    (view_w - others - keep).max(min)
}

/// The drag of the splitter of `part`: the part follows the pointer within its
/// room, and has its size back when the drag is not kept.
fn drag(w: Ws, part: Part) -> Drag {
    let b = w.bottom;
    Drag::new(
        if part == Part::Bottom { Cursor::RowResize } else { Cursor::ColResize },
        move || {
            b.grab.set(Some(untracked(|| grab(w, part))));
            true
        },
        move |dx, dy| {
            let Some(g) = b.grab.get_untracked() else { return };
            let size = (g.part.size(&g.drawn) + g.part.grows(dx, dy)).clamp(g.room.0, g.room.1);
            b.layout.update(|l| {
                *l = l.with_sizes_of(&g.drawn);
                g.part.set_size(l, size);
            });
        },
        move |kept| {
            let Some(g) = b.grab.get_untracked() else { return };
            if !kept && b.layout.with_untracked(|l| *l != l.with_sizes_of(&g.kept)) {
                b.layout.update(|l| *l = l.with_sizes_of(&g.kept));
            }
            b.grab.set(None);
        },
    )
}

/// The splitter on column `c`'s right edge; the caller places it. A double
/// click gives every column the same width. (By hand: `nsh_base::resize_handle`
/// hears no double press, ADR-0047.)
pub(crate) fn column_splitter(w: Ws, c: usize) -> View {
    drag(w, Part::Column(c))
        .strip()
        .label("Drag to resize the column; double-click to give every column the same width")
        .test_id(&format!("col-splitter-{c}"))
        .on_press(move |e: &PressEvent| {
            if e.clicks == 2 {
                share_widths(w);
            }
        })
}

/// A splitter on `nsh_base::resize_handle` (the docks' inner edges, the Bottom
/// View's top edge): the handle owns the band, the cursor and the pointer; the
/// drag is the same as every other. `edge` is the edge of its container the
/// band hugs.
fn edge_splitter(w: Ws, part: Part, edge: HandleEdge, label: &'static str, id: &str) -> impl IntoElement {
    edge_handle(drag(w, part), part == Part::Bottom, edge, label, id)
}

/// The handle of `drag` on an edge; `rows`: it is dragged up and down.
fn edge_handle(drag: Drag, rows: bool, edge: HandleEdge, label: &'static str, id: &str) -> impl IntoElement {
    let hover = signal(false);
    let (lit, on_start, on_move, on_end) = (drag.clone(), drag.clone(), drag.clone(), drag.clone());
    let line = view().bg(move || if hover.get() || lit.held() { theme().primary } else { AdaptiveColor::TRANSPARENT }).test_id(id).child(drag.esc());
    let line = if rows { line.h(px(HANDLE_LINE)) } else { line.w(px(HANDLE_LINE)) };
    nsh_base::resize_handle()
        .axis(if rows { Axis::Vertical } else { Axis::Horizontal })
        .edge(edge)
        .accessibility_label(label)
        .on_drag_start(move || on_start.begin())
        .on_drag_move(move |by: &Points| if rows { on_move.step(0.0, by.0) } else { on_move.step(by.0, 0.0) })
        .on_drag_end(move |_: &Points| on_end.finish(true))
        .on_state_change(move |s: &ResizeHandleState| hover.set(*s == ResizeHandleState::Hovered))
        .child(line)
}

/// The splitter on the Bottom View's top edge.
pub(crate) fn bottom_splitter(w: Ws) -> impl IntoElement {
    edge_splitter(w, Part::Bottom, HandleEdge::Leading, "Drag to resize the Bottom View", "bv-splitter")
}

/// The right dock of a window with a page of its own (ADR-0057), `room` wide: how wide it is drawn when `kept` is
/// the width it was given. Its sizes are the window's: the main window's layout does not change.
pub(crate) fn window_dock_w(kept: f32, room: f32) -> f32 {
    kept.min(room - BETWEEN_DOCKS_W).clamp(MIN_RIGHT_DOCK_W, MAX_RIGHT_DOCK_W)
}

/// The least a window can be for a page with a right dock: both fit.
pub(crate) const WINDOW_WITH_DOCK_MIN_W: f32 = BETWEEN_DOCKS_W + MIN_RIGHT_DOCK_W;

/// The splitter of that dock.
pub(crate) fn window_dock_splitter(kept: Signal<f32>, room: Memo<f32>) -> impl IntoElement {
    let from = stored((0.0f32, 0.0f32));
    let drag = Drag::new(
        Cursor::ColResize,
        move || {
            let was = kept.get_untracked();
            from.replace((was, window_dock_w(was, room.get_untracked())));
            true
        },
        move |dx, _| kept.set(window_dock_w(from.get().1 - dx, room.get_untracked())),
        move |keep| {
            if !keep {
                kept.try_set(from.get().0);
            }
        },
    );
    edge_handle(drag, false, HandleEdge::Leading, "Drag to resize the right dock", "window-dock-splitter")
}

/// The width the main window's right dock is kept at: what a window's starts from.
pub(crate) fn right_dock_kept(w: Ws) -> f32 {
    w.bottom.layout.with_untracked(|l| l.right_w)
}

/// The splitter on the inner edge of the left dock (`left`) or the right one.
pub fn dock_splitter(w: Ws, left: bool) -> impl IntoElement {
    let (edge, label, id) = if left {
        (HandleEdge::Trailing, "Drag to resize the left dock", "left-dock-splitter")
    } else {
        (HandleEdge::Leading, "Drag to resize the right dock", "right-dock-splitter")
    };
    edge_splitter(w, Part::Dock(left), edge, label, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use FpTab::*;

    #[test]
    fn the_edge_bands_lie_under_each_tab_row_along_both_edges() {
        let r = |x, y, w, h| Rect { x, y, w, h };
        let cols = [Some(r(0.0, 100.0, 400.0, 300.0)), Some(r(410.0, 100.0, 200.0, 300.0)), None, None, None, None];
        let bars = [Some(r(0.0, 100.0, 400.0, 28.0)), None, None, None, None, None];
        let v = edge_bands(&cols, &bars);
        assert_eq!(v.len(), 4);
        // 400 wide: a quarter (100) on each side, under its 28 pt tab row.
        assert_eq!(v[0], r(0.0, 128.0, 100.0, 272.0));
        assert_eq!(v[1], r(300.0, 128.0, 100.0, 272.0));
        // 200 wide, not measured yet: the 80 pt least, under a row of the token's height.
        let top = 100.0 + size::BOTTOM_ROW_H;
        assert_eq!(v[2], r(410.0, top, 80.0, 400.0 - top));
        assert_eq!(v[3], r(530.0, top, 80.0, 400.0 - top));
    }

    #[test]
    fn a_skipped_column_has_no_edge_bands() {
        let r = |x, y, w, h| Rect { x, y, w, h };
        let cols = [Some(r(0.0, 100.0, 400.0, 300.0)), Some(r(410.0, 100.0, 400.0, 300.0)), None, None, None, None];
        let bars = [None; MAX_COLS];
        let v = edge_bands_but(&cols, &bars, &[true, false, false, false, false, false]);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].0, 1, "the column keeps its own number");
    }

    #[test]
    fn a_column_grows_only_into_the_room_left() {
        // 1200 wide, another column 400 wide, the last keeps 360: up to 440.
        assert_eq!(split_max(1200.0, 400.0, 360.0, 260.0), 440.0);
        // No room left: it stays at its least width.
        assert_eq!(split_max(700.0, 600.0, 360.0, 260.0), 260.0);
    }

    const fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    const VIEW: Rect = r(0.0, 500.0, 1000.0, 300.0);

    /// The default layout with OpenTelemetry and Patterns in windows of their
    /// own: these cases are of the older four groups, so they are not in a column.
    fn base() -> Layout {
        Layout::default().to_window(FpTab::Otel).to_window(FpTab::Patterns)
    }

    fn cols_of(l: &Layout) -> Vec<Vec<FpTab>> {
        (0..l.n_cols()).map(|c| l.column(c)).collect()
    }

    /// One column of every group (no Terminal on a static file), as wide as the Bottom View.
    fn one_col() -> DropGeom {
        DropGeom {
            shown: VIEW,
            cols: [Some(VIEW), None, None, None, None, None],
            bars: [Some(r(0.0, 500.0, 1000.0, 36.0)), None, None, None, None, None],
            groups: [Some(r(10.0, 505.0, 200.0, 30.0)), Some(r(218.0, 505.0, 150.0, 30.0)), None, None, Some(r(376.0, 505.0, 120.0, 30.0)), None],
            layout: base(),
            present: [true, true, false, false, true, false],
        }
    }

    /// `[Focus] [Bookmarks, Inspector]`: two columns of 496 with a gap of 8.
    fn two_cols() -> DropGeom {
        let layout = base().split(Bookmarks, 0, true).join(Inspector, 1, None);
        DropGeom {
            shown: VIEW,
            cols: [Some(r(0.0, 500.0, 496.0, 300.0)), Some(r(504.0, 500.0, 496.0, 300.0)), None, None, None, None],
            bars: [Some(r(0.0, 500.0, 496.0, 36.0)), Some(r(504.0, 500.0, 496.0, 36.0)), None, None, None, None],
            groups: [Some(r(10.0, 505.0, 200.0, 30.0)), Some(r(514.0, 505.0, 150.0, 30.0)), None, None, Some(r(672.0, 505.0, 120.0, 30.0)), None],
            layout,
            present: [true, true, false, false, true, false],
        }
    }

    #[test]
    fn the_edge_bands_grow_with_the_column() {
        assert_eq!(edge_band(1000.0), 250.0);
        assert_eq!(edge_band(200.0), 80.0);
    }

    #[test]
    fn along_its_own_tab_row_a_group_goes_before_the_box_it_passed() {
        let g = one_col();
        let p = decide(Bookmarks, 50.0, 520.0, &g).expect("a reorder");
        assert_eq!(cols_of(&p.layout), vec![vec![Bookmarks, Focus, Terminal, Inspector]]);
        assert_eq!((p.kind, p.zone, p.slot, p.share), (DropKind::Reorder, None, Some(0), false));
        // The boxes slide to the new order: Bookmarks where Focus starts, Focus after it, the Inspector stays.
        assert_eq!(rail_offsets(&g, Bookmarks, 0), [158.0, -208.0, 0.0, 0.0, 0.0, 0.0]);
        // On its own place nothing changes.
        assert_eq!(decide(Bookmarks, 290.0, 520.0, &g), None);
    }

    #[test]
    fn the_edge_bands_of_a_body_make_a_new_column() {
        let g = one_col();
        let right = decide(Inspector, 980.0, 700.0, &g).expect("split right");
        assert_eq!(cols_of(&right.layout), vec![vec![Focus, Bookmarks, Terminal], vec![Inspector]]);
        assert_eq!((right.kind, right.zone), (DropKind::SplitRight, Some(r(500.0, 500.0, 500.0, 300.0))));
        let left = decide(Inspector, 20.0, 700.0, &g).expect("split left");
        assert_eq!(cols_of(&left.layout), vec![vec![Inspector], vec![Focus, Bookmarks, Terminal]]);
        assert_eq!(left.kind, DropKind::SplitLeft);
        // The middle of the body is a dead zone, and outside the Bottom View nothing happens.
        assert_eq!(decide(Inspector, 500.0, 700.0, &g), None);
        assert_eq!(decide(Inspector, 980.0, 100.0, &g), None);
    }

    #[test]
    fn dropped_on_another_columns_tab_row_it_joins_that_column() {
        let g = two_cols();
        // Bookmarks onto the first column's tab row, right of Focus.
        let p = decide(Bookmarks, 300.0, 515.0, &g).expect("a join");
        assert_eq!(cols_of(&p.layout), vec![vec![Focus, Terminal, Bookmarks], vec![Inspector]]);
        assert_eq!((p.kind, p.zone), (DropKind::Join, g.cols[0]));
        let line = p.line.expect("an insertion line");
        assert!((line.x - (210.0 + RAIL_GAP * 0.5 - LINE_W * 0.5)).abs() < 0.01, "{line:?}");
        // Before Focus: left of its middle.
        let p = decide(Inspector, 40.0, 515.0, &g).expect("a join");
        assert_eq!(cols_of(&p.layout), vec![vec![Inspector, Focus, Terminal], vec![Bookmarks]]);
    }

    #[test]
    fn a_group_alone_dropped_beside_its_own_column_changes_nothing() {
        let mut g = two_cols();
        g.layout = base().split(Inspector, 0, true);
        g.groups = [Some(r(10.0, 505.0, 200.0, 30.0)), Some(r(218.0, 505.0, 150.0, 30.0)), None, None, Some(r(514.0, 505.0, 120.0, 30.0)), None];
        // Inspector alone on the right: the left band of its own column, or the right band of the first.
        assert_eq!(decide(Inspector, 520.0, 700.0, &g), None);
        assert_eq!(decide(Inspector, 480.0, 700.0, &g), None);
        // The left band of the first column moves it to the far left.
        let p = decide(Inspector, 20.0, 700.0, &g).expect("split left");
        assert_eq!(cols_of(&p.layout), vec![vec![Inspector], vec![Focus, Bookmarks, Terminal]]);
    }

    #[test]
    fn a_change_of_an_absent_group_only_is_no_change() {
        // [Focus, (Terminal)] [Bookmarks, Inspector]: Focus into the left band of the second column
        // leaves the Terminal alone in a column that is not drawn: no change to the eye.
        let g = two_cols();
        assert_eq!(decide(Focus, 520.0, 700.0, &g), None);
    }

    #[test]
    fn a_split_beside_a_middle_column() {
        let mut g = two_cols();
        g.layout = base().split(Bookmarks, 0, true).split(Inspector, 1, true).split(Focus, 0, false);
        // [Focus] [Bookmarks] [Inspector] (+ Terminal, absent, in the second).
        assert_eq!(cols_of(&g.layout), vec![vec![Focus], vec![Terminal], vec![Bookmarks], vec![Inspector]]);
        g.cols = [Some(r(0.0, 500.0, 330.0, 300.0)), None, Some(r(338.0, 500.0, 330.0, 300.0)), Some(r(676.0, 500.0, 324.0, 300.0)), None, None];
        g.bars = g.cols.map(|c| c.map(|c| Rect { h: 36.0, ..c }));
        // Focus into the right band of Bookmarks' column: between Bookmarks and Inspector.
        let p = decide(Focus, 660.0, 700.0, &g).expect("split right");
        assert_eq!(cols_of(&p.layout), vec![vec![Terminal], vec![Bookmarks], vec![Focus], vec![Inspector]]);
    }
}
