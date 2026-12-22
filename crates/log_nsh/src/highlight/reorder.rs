//! Highlight Rules moved by keyboard (ticket ui-behaviors/01): Alt+↑ / Alt+↓
//! (Option on macOS) on a focused grip moves the rule one place, like VS Code's
//! Move Line and WAI-ARIA's rearrangeable listbox. One change with an Undo
//! (the drag's `move_rule`), the grip keeps focus, the new place is announced.

use crate::highlight::Highlights;
use crate::highlight::of_view::Put;
use crate::ws::*;
use nsh_core::prelude::*;
use std::time::Duration;

/// Which way a key press moves a rule: -1 up (toward the top, where a rule
/// wins), +1 down; None for any other key.
pub(crate) fn step_of(key: &str, alt: bool, ctrl: bool, shift: bool, cmd: bool) -> Option<isize> {
    if !alt || ctrl || shift || cmd {
        return None;
    }
    match key {
        "ArrowUp" => Some(-1),
        "ArrowDown" => Some(1),
        _ => None,
    }
}

/// "Rule 3 of 7": place `index` (0-based) of `len`.
pub(crate) fn place_text(index: usize, len: usize) -> String {
    format!("Rule {} of {}", index + 1, len)
}

/// The place a rule at `from` goes to by `step` in a list of `len`, if it can.
pub(crate) fn target(len: usize, from: usize, step: isize) -> Option<usize> {
    let to = from.checked_add_signed(step)?;
    (to < len).then_some(to)
}

impl Highlights {
    /// Moves rule `id` one place by `step` (-1 up, +1 down): the same change as
    /// a drag, then focus back on its grip and the new place said aloud. At the
    /// first or last place nothing moves and it says so.
    pub fn move_rule_by(self, w: Ws, put: Put, id: u64, step: isize) {
        let Some((from, len)) = self.rules.with_untracked(|v| v.iter().position(|r| r.id == id).map(|p| (p, v.len()))) else { return };
        let Some(to) = target(len, from, step) else {
            nsh_core::element::announce_for_accessibility(format!("{}, can't go further", place_text(from, len)));
            return;
        };
        // The rebuilt row carries the ref; focus it once it is mounted.
        self.moved.set(Some(id));
        self.move_rule(w, put, id, to);
        let r = self.moved_ref;
        set_timeout(Duration::from_millis(30), move || r.focus());
        nsh_core::element::announce_for_accessibility(place_text(to, len));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alt_arrows_only() {
        assert_eq!(step_of("ArrowUp", true, false, false, false), Some(-1));
        assert_eq!(step_of("ArrowDown", true, false, false, false), Some(1));
        assert_eq!(step_of("ArrowDown", false, false, false, false), None);
        assert_eq!(step_of("ArrowDown", true, false, true, false), None);
        assert_eq!(step_of("a", true, false, false, false), None);
    }

    #[test]
    fn first_row_down_twice_is_third_place() {
        assert_eq!(target(7, 0, 1), Some(1));
        assert_eq!(target(7, 1, 1), Some(2));
        assert_eq!(target(7, 0, -1), None);
        assert_eq!(target(7, 6, 1), None);
        assert_eq!(place_text(2, 7), "Rule 3 of 7");
    }
}
