//! Keeps the line read in place where a list cannot. A list finds its place again by a line in view
//! that still has one of its neighbors beside it. By time, two files' lines may come in one between
//! each two in view: then no line has, and the list would stay at its row number and show others. So
//! the place the user reads at is measured as they scroll, and the list is put back there in the same
//! commit as its rows.

use nsh_core::element::ScrollEvent;
use nsh_core::prelude::*;

/// Where a list is read: its first row in view with more than half of it showing, and how far below
/// the top of the view that starts (above it: less than 0). `None`: the list is at its end, which it follows, or was not scrolled yet.
#[derive(Clone, Copy)]
pub(crate) struct ReadAt {
    at: Signal<Option<(usize, f32)>>,
    /// Counts the scrolls: a measure is of the last one only.
    scrolls: Signal<u64>,
}

impl ReadAt {
    pub(crate) fn new() -> Self {
        ReadAt { at: signal(None), scrolls: signal(0) }
    }

    /// `list`, whose rows are `row_h` tall or more (`height` of a place), moved. `rows`: which rows it
    /// has; measured while they changed, the place says nothing.
    pub(crate) fn scrolled<R: PartialEq + 'static>(self, list: ElementRef, e: &ScrollEvent, row_h: f32, height: impl Fn(usize) -> f32 + 'static, rows: impl Fn() -> R + 'static) {
        let scroll = self.scrolls.get_untracked() + 1;
        self.scrolls.set(scroll);
        if e.offset.y.0 + e.size.height.0 >= e.content_size.height.0 - row_h {
            self.at.set(None);
            return;
        }
        let of = rows();
        spawn(async move {
            let Some(p) = list.measure_scroll_position().await else { return };
            if self.scrolls.get_untracked() != scroll || rows() != of {
                return;
            }
            let (top, into) = (p.index as usize, p.offset.0);
            let height = height(top);
            self.at.set(Some(if into * 2.0 < height { (top, -into) } else { (top + 1, height - into) }));
        });
    }

    /// `list` gets other rows in this commit: `to` says where each place is then (`None`: gone). Its
    /// row read stays where it is; the list is told to only when it cannot tell itself.
    pub(crate) fn keep(self, list: ElementRef, to: impl Fn(usize) -> Option<usize>) {
        let Some((line, y)) = self.at.get_untracked() else { return };
        let Some(now) = to(line) else { return };
        // The list goes by its first whole row: this one, or the one below it.
        let beside = y >= 0.0 && line.checked_sub(1).and_then(&to).is_some_and(|above| above + 1 == now) || to(line + 1) == Some(now + 1);
        if !beside {
            list.scroll_to_index(now as u32, percentage(0.0), px(y), false);
        }
        if now != line {
            self.at.set(Some((now, y)));
        }
    }
}
