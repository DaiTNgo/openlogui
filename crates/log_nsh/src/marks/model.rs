//! The data Undo restores: Bookmarks, Markers, Text Highlights and the `Kept` value. They live in `log_core::bookmarks`.
//! And the rules of the Bookmarks lists that need no window: their names, which are unused, which opens next.

pub use log_core::bookmarks::{Bookmark, Kept, RowMarks};
#[cfg(test)]
pub use log_core::bookmarks::Gone; // layout shim: ticket 20

/// The longest name of a Bookmarks list.
pub const LIST_NAME_MAX: usize = 40;

pub(super) fn default_list_name(n: u32) -> String {
    if n == 1 { "Bookmarks".to_string() } else { format!("Bookmarks {n}") }
}

/// A name as typed, kept: trimmed, at most [`LIST_NAME_MAX`] characters;
/// None when empty (the default name comes back).
pub(super) fn clean_list_name(typed: &str) -> Option<String> {
    let t: String = typed.trim().chars().take(LIST_NAME_MAX).collect();
    let t = t.trim_end().to_string();
    (!t.is_empty()).then_some(t)
}

/// The `lists` that are not among the `used` ones.
pub(super) fn unused(lists: &[u32], used: &[u32]) -> Vec<u32> {
    lists.iter().copied().filter(|n| !used.contains(n)).collect()
}

/// The lists "Close unused lists" closes: every unused one, but for the `open` one when no list is used.
pub(super) fn to_tidy(lists: &[u32], used: &[u32], open: u32) -> Vec<u32> {
    let mut gone = unused(lists, used);
    if gone.len() == lists.len() {
        gone.retain(|&n| n != open);
    }
    gone
}

/// The list open once the lists `gone` of `lists` are closed: `open` itself if it stays; else the one its Bookmarks
/// went `to`; with none to follow, the list after it, or before. None: no list is left.
pub(super) fn open_after(lists: &[u32], gone: &[u32], open: u32, to: Option<u32>) -> Option<u32> {
    if !gone.contains(&open) {
        return Some(open);
    }
    let left = |n: &&u32| !gone.contains(n);
    let at = lists.iter().position(|&n| n == open).unwrap_or(0);
    to.or_else(|| lists[at..].iter().find(left).or_else(|| lists[..at].iter().rev().find(left)).copied())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_name_is_trimmed_cut_at_40_and_empty_is_the_default() {
        assert_eq!(clean_list_name("  db timeout "), Some("db timeout".to_string()));
        assert_eq!(clean_list_name("   "), None);
        assert_eq!(clean_list_name(&"x".repeat(60)).map(|s| s.chars().count()), Some(LIST_NAME_MAX));
        assert_eq!(default_list_name(1), "Bookmarks");
        assert_eq!(default_list_name(3), "Bookmarks 3");
    }

    #[test]
    fn a_list_is_unused_when_nothing_uses_it() {
        assert_eq!(unused(&[1, 2, 4], &[2, 2, 9]), [1, 4]);
        assert!(unused(&[1, 2], &[2, 1]).is_empty());
    }

    #[test]
    fn tidying_leaves_a_list() {
        // One is used: every other goes, the open one too.
        assert_eq!(to_tidy(&[1, 2, 3], &[2], 3), [1, 3]);
        // None is: the open one stays.
        assert_eq!(to_tidy(&[1, 2, 3], &[], 2), [1, 3]);
        assert!(to_tidy(&[5], &[], 5).is_empty());
    }

    #[test]
    fn the_list_that_opens_next() {
        let lists = [1, 2, 3, 4];
        assert_eq!(open_after(&lists, &[1], 3, Some(2)), Some(3), "the open one stays open");
        assert_eq!(open_after(&lists, &[3], 3, Some(1)), Some(1), "after its Bookmarks");
        assert_eq!(open_after(&lists, &[2, 3], 2, None), Some(4), "the next one left");
        assert_eq!(open_after(&lists, &[3, 4], 4, None), Some(2), "at the end, the one before");
        assert_eq!(open_after(&lists, &lists, 4, None), None);
    }
}
