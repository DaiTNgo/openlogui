//! The drag that selects lines in a gutter: it starts in a row, and the list follows it until the
//! button is up. The range ends at the row under the pointer, wherever the list has scrolled
//! meanwhile (the wheel, or by itself with the pointer near or past its top or bottom edge).

use super::gutter::Gutter;
use super::held_mouse::held_y;
use super::list::ListKind;
use crate::kit::*;
use crate::marks::GutterDrag;
use crate::ws::*;
use nsh_core::input::PRESS_SLOP;
use nsh_core::prelude::*;
use nsh_core::selection::autoscroll_step;
use nsh_core::{TouchEvent, TouchPhase};
use std::time::Duration;

/// How often a drag looks where the list is: the tick `autoscroll_step` is per.
const TICK: Duration = Duration::from_millis(16);

/// The button went down in the gutter at place `at`, `y` in the window. With a
/// modifier (not `plain`) no drag starts: the press is a range or one line more.
pub(super) fn start(g: Gutter, at: usize, y: f32, plain: bool) {
    let id = g.drag.get_untracked().map_or(0, |d| d.id + 1);
    g.drag.set(plain.then_some(GutterDrag { id, y0: y, y, held: true, moved: false, asks: false }));
    if plain {
        g.anchor.set(Some(at));
    }
}

/// A touch in the list `kind` (after the row's own `on_touch`): follows the drag `start` began.
pub(super) fn touch(w: Ws, kind: ListKind, row_h: f32, e: &TouchEvent) {
    let g = kind.gutter(w);
    let Some(d) = g.drag.get_untracked().filter(|d| d.held) else { return };
    let y = e.points.iter().find(|p| p.changed).or(e.points.first()).map_or(d.y, |p| p.page.y.0);
    match e.phase {
        TouchPhase::Start => {
            spawn(follow(w, kind, row_h, d.id));
        }
        TouchPhase::Move => g.drag.set(Some(GutterDrag { y, ..d })),
        TouchPhase::End => g.drag.set(Some(GutterDrag { y, held: false, ..d })),
        // The row it began in may only have scrolled away (`held_mouse`): then it goes on.
        TouchPhase::Cancel => {
            let still = held_y();
            g.drag.set(Some(GutterDrag { y: still.unwrap_or(y), held: still.is_some(), asks: still.is_some(), ..d }));
        }
    }
}

/// Selects up to the row under the pointer, tick by tick, until drag `id` is over.
async fn follow(w: Ws, kind: ListKind, row_h: f32, id: u64) {
    let g = kind.gutter(w);
    let list = kind.element(w);
    // As the drag began: whether the pointer was over its row (a press by the keyboard or a test may
    // not be), and whether the list showed its last row (it follows new Live lines).
    let mut began = None;
    let mut last = None;
    loop {
        let (Some(frame), Some(top)) = (list.measure().await, list.measure_scroll_position().await) else { break };
        // No touch says where the pointer is any more, nor that the button is up.
        if let Some(d) = g.drag.get_untracked().filter(|d| d.id == id && d.held && d.asks) {
            let still = held_y();
            g.drag.set(Some(GutterDrag { y: still.unwrap_or(d.y), held: still.is_some(), ..d }));
        }
        // Read after the measures: the newest place of the pointer.
        let Some(d) = g.drag.get_untracked().filter(|d| d.id == id) else { return };
        let (len, Some(from)) = (g.len(w), g.anchor.get_untracked()) else { break };
        if len == 0 {
            break;
        }
        let height = frame.frame.size.height.0;
        let place = |y: f32| {
            let into = (y - frame.page.y.0).clamp(0.0, (height - 1.0).max(0.0)) + top.offset.0;
            place_at(top.index as usize, into, len, |n| row_h + if kind == ListKind::Main && crate::live::ui::has_break(w, n) { size::text_h(size::SMALL_BAR_H) } else { 0.0 })
        };
        let (on_row, at_end) = *began.get_or_insert_with(|| (place(d.y0) == from, place(frame.page.y.0 + height) + 1 >= len));
        let past_slop = (d.y - d.y0).abs() > PRESS_SLOP.0;
        let to = place(d.y);
        // A still pointer selects once the user scrolls: not when the list, at its end, went on to new lines.
        let scrolled = on_row && (to < from || (to > from && !at_end));
        if (d.moved || past_slop || scrolled) && last != Some((from, to)) && (to != from || d.moved) {
            last = Some((from, to));
            g.drag.set(Some(GutterDrag { moved: true, ..d }));
            let rows = g.rows(from.min(to), from.max(to));
            if g.pane {
                w.fp.select(rows.clone());
            }
            w.marks.pick_lines(rows);
        }
        if !d.held {
            break;
        }
        // Toward the edge only: a drag that starts in the row at an edge stays put until it goes there.
        let step = autoscroll_step(px(d.y - frame.page.y.0), px(height)).0;
        if past_slop && step * (d.y - d.y0) > 0.0 {
            list.scroll_to_index(top.index, percentage(0.0), px(-(top.offset.0 + step)), false);
        }
        timer(TICK).await;
    }
    // Over (or its list is gone), unless another began.
    if g.drag.get_untracked().is_some_and(|d| d.id == id) {
        g.drag.set(None);
    }
}

/// The place of the row `into` points below the start of row `first`, of `len` rows as tall as `height` says.
fn place_at(first: usize, mut into: f32, len: usize, height: impl Fn(usize) -> f32) -> usize {
    let mut n = first.min(len - 1);
    while n + 1 < len {
        let h = height(n);
        if into < h {
            break;
        }
        into -= h;
        n += 1;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::place_at;

    #[test]
    fn a_break_makes_its_row_taller_and_the_last_row_takes_the_rest() {
        let h = |n: usize| if n == 5 { 50.0 } else { 20.0 };
        assert_eq!(place_at(4, 19.0, 10, h), 4);
        assert_eq!(place_at(4, 20.0, 10, h), 5);
        assert_eq!(place_at(4, 69.0, 10, h), 5);
        assert_eq!(place_at(4, 70.0, 10, h), 6);
        assert_eq!(place_at(4, 9000.0, 10, h), 9);
        // In the header, above the first row.
        assert_eq!(place_at(0, -12.0, 10, h), 0);
    }
}
