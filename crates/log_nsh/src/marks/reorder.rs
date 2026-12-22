//! Bookmarks moved by keyboard (ticket ui-behaviors/01): Alt+↑ / Alt+↓ (Option
//! on macOS) on a focused ⋮⋮ moves the card one place in the list shown, as
//! Highlight Rules do (`highlight/reorder.rs`). The same change and Undo as the
//! drag (`move_bookmark`), the ⋮⋮ keeps focus, the new place is announced.

use crate::ws::*;
use nsh_core::prelude::*;
use std::time::Duration;

/// Which way a key press moves a card: -1 up, +1 down; None for any other key.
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

/// "Bookmark 3 of 7": place `index` (0-based) of `len`.
pub(crate) fn place_text(index: usize, len: usize) -> String {
    format!("Bookmark {} of {}", index + 1, len)
}

/// The place a card at `from` goes to by `step` among `len`, if it can.
pub(crate) fn target(len: usize, from: usize, step: isize) -> Option<usize> {
    let to = from.checked_add_signed(step)?;
    (to < len).then_some(to)
}

/// Moves Bookmark `id` one place by `step` among the Bookmarks of the Log
/// Space and list shown (the cards on screen), then focus back on its ⋮⋮ and
/// the new place said aloud. At the first or last place it only says so.
pub fn move_bookmark_by(w: Ws, id: u64, step: isize) {
    let Some(space) = crate::marks::actions::space_id(w) else { return };
    let list = w.marks.list().get_untracked();
    let ids: Vec<u64> = w.marks.kept().with_untracked(|k| k.bookmarks.iter().filter(|b| b.space == space && b.list == list).map(|b| b.id).collect());
    let Some(from) = ids.iter().position(|&b| b == id) else { return };
    let Some(to) = target(ids.len(), from, step) else {
        nsh_core::element::announce_for_accessibility(format!("{}, can't go further", place_text(from, ids.len())));
        return;
    };
    w.marks.moved.set(Some(id));
    crate::marks::actions::move_bookmark(w, id, ids[to]);
    let r = w.marks.moved_ref;
    set_timeout(Duration::from_millis(30), move || {
        if let Some(r) = r.get_untracked() {
            r.focus();
        }
    });
    nsh_core::element::announce_for_accessibility(place_text(to, ids.len()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alt_arrows_only() {
        assert_eq!(step_of("ArrowUp", true, false, false, false), Some(-1));
        assert_eq!(step_of("ArrowDown", true, false, false, false), Some(1));
        assert_eq!(step_of("ArrowUp", false, false, false, false), None);
        assert_eq!(step_of("ArrowUp", true, true, false, false), None);
    }

    #[test]
    fn places() {
        assert_eq!(target(3, 0, 1), Some(1));
        assert_eq!(target(3, 0, -1), None);
        assert_eq!(target(3, 2, 1), None);
        assert_eq!(place_text(0, 3), "Bookmark 1 of 3");
    }
}
