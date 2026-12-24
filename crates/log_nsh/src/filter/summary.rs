//! What the Filter says about itself (how many conditions are on) and "Clear all" / the
//! Time Range's ×. They are [`Filter`]'s fns that need the window.

use crate::filter::Filter;
use crate::filter::compute::{ViewFilter, clear_filter, clear_time_range};
use crate::ws::Ws;

impl Filter {
    /// "Clear all": no value ticked, no Custom Value, every column back to
    /// Show only, no Time Range, not paused. The columns stay in the panel,
    /// folded. ⌘Z puts the Filter back as it was.
    pub fn clear_all(self, w: Ws, shown: ViewFilter) {
        clear_filter(w, shown);
    }

    /// The × of the Time Range: empties From and To (typed, or set from the
    /// histogram), with an Undo.
    pub fn clear_time(self, w: Ws, shown: ViewFilter) {
        clear_time_range(w, shown);
    }

    /// How many conditions are on: each value and text shown or hidden, each pattern, and the Time Range as one.
    pub fn active(self, w: Ws) -> usize {
        let time = !w.filter.time_from().get().trim().is_empty() || !w.filter.time_to().get().trim().is_empty();
        self.filter.with(|f| f.columns.iter().map(|c| c.condition_count()).sum::<usize>() + f.patterns.len()) + time as usize
    }
}
