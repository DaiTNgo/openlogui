//! What the Filter says about itself (how many conditions are on, the Filter in words) and "Clear all" / the
//! Time Range's ×. They are [`Filter`]'s fns that need the window.

use crate::filter::Filter;
use crate::filter::compute::{ViewFilter, clear_filter, clear_time_range};
use crate::ws::Ws;
use log_core::highlight::MESSAGE_COLUMN;
use nsh_core::prelude::*;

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

    /// How many conditions are on: columns with one, and the Time Range.
    pub fn active(self, w: Ws) -> usize {
        let time = !w.filter.time_from().get().trim().is_empty() || !w.filter.time_to().get().trim().is_empty();
        self.filter.with(|f| f.columns.iter().filter(|c| c.is_active()).count() + f.patterns.len()) + time as usize
    }

    /// The Filter in words: `LEVEL is error or warn · from 10:00`.
    pub fn describe(self, w: Ws) -> String {
        let cols = w.hl.columns().get();
        let mut parts: Vec<String> = self.filter.with(|f| {
            f.columns
                .iter()
                .filter(|c| c.is_active())
                .map(|c| {
                    let info = cols.iter().find(|i| i.key == c.condition.column);
                    let name = info.map_or_else(|| c.condition.column.to_uppercase(), |i| i.name.clone());
                    let (shown, hidden) = c.items(|v| info.map_or_else(|| v.to_string(), |i| i.display(v)));
                    let mut said = Vec::new();
                    if !shown.is_empty() {
                        let verb = if c.condition.column == MESSAGE_COLUMN { "contains" } else { "is" };
                        said.push(format!("{verb} {}", shown.join(" or ")));
                    }
                    if !hidden.is_empty() {
                        said.push(format!("not {}", hidden.join(", ")));
                    }
                    format!("{name} {}", said.join(", "))
                })
                .collect()
        });
        // The patterns focused on: "pattern retry ∅/∅ after ∅", one per condition.
        parts.extend(self.filter.with(|f| f.patterns.iter().map(|p| format!("pattern {}", p.text())).collect::<Vec<_>>()));
        let (from, to) = (w.filter.time_from().get(), w.filter.time_to().get());
        let (from, to) = (from.trim(), to.trim());
        if !from.is_empty() || !to.is_empty() {
            let mut t = String::new();
            if !from.is_empty() {
                t.push_str(&format!("from {from}"));
            }
            if !to.is_empty() {
                if !t.is_empty() {
                    t.push(' ');
                }
                t.push_str(&format!("to {to}"));
            }
            parts.push(t);
        }
        parts.join(" · ")
    }
}
