//! Scanning rows for Matches off the UI thread, and stepping between them; shared with Focus Find.

use crate::spaces::timeline::Space;
use log_core::row_set::RowSet;
use std::sync::atomic::AtomicBool;
use super::{Compiled, SCAN_BLOCK};

/// Every row of `space` the Search matches, or `None` once `cancel` says
/// to stop (asked between blocks of rows). The user's Search cancels when a
/// newer Search was typed; other callers (MCP `search_rows`) pass their own.
/// Runs off the UI thread.
pub fn scan(space: &Space, c: &Compiled, cancel: &dyn Fn() -> bool) -> Option<RowSet> {
    let n = space.len();
    let mut out = RowSet::new();
    let mut from = 0;
    let never = AtomicBool::new(false);
    while from < n {
        if cancel() {
            return None;
        }
        let to = (from + SCAN_BLOCK).min(n);
        let part = space.scan_rows(from..to, &never, &|_, _| {}, &|line| c.is_match(line))?;
        out.union_with(&part);
        from = to;
    }
    out.optimize();
    Some(out)
}

pub(crate) use crate::ws::scanner::{ScanStep, Scanner, next_scan_step}; // layout shim: ticket 20
pub use crate::ws::scanner::{SEARCHING, position_text, wrap_step}; // layout shim: ticket 20

#[cfg(test)]
mod tests {
    use crate::kit::tokens::Palette;
    use log_core::palette::Tone;
    use std::ops::Range;
    use super::super::{field_segments, pieces_of, position_label};
    use super::*;

    #[test]
    fn a_long_message_is_cut_into_pieces_on_character_boundaries() {
        assert!(pieces_of("", 4).is_empty());
        assert_eq!(pieces_of("abcdefghij", 4), vec![0..4, 4..8, 8..10]);
        // "é" is two bytes: no piece ends inside it, and together they are the whole text.
        let s = "aaaé".repeat(3);
        let p = pieces_of(&s, 4);
        assert!(p.iter().all(|r| s.is_char_boundary(r.start) && s.is_char_boundary(r.end)));
        assert_eq!(p.iter().map(|r| &s[r.clone()]).collect::<String>(), s);
        assert_eq!(p.first().map(|r| r.start), Some(0));
        assert_eq!(p.last().map(|r| r.end), Some(s.len()));
    }

    #[test]
    fn compiles_expressions_and_regexes() {
        let c = Compiled::compile("payment && (timeout || refused)", false, Tone::Light).unwrap().unwrap();
        assert!(c.is_match("PAYMENT timeout"));
        assert!(!c.is_match("payment ok"));
        assert_eq!(c.colors.len(), 3, "one color per Phrase");
        assert!(Compiled::compile("  ", false, Tone::Light).unwrap().is_none());
        let bad = Compiled::compile("payment &&", false, Tone::Light).err().unwrap();
        assert_eq!(bad.message, "Missing term");

        let r = Compiled::compile(r"5\d\d|REFUSED", true, Tone::Light).unwrap().unwrap();
        assert!(r.is_match("code 503") && r.is_match("refused"));
        assert_eq!(r.ranges("a 503 b"), vec![(2, 5, 0)]);
        let bad = Compiled::compile("time(out", true, Tone::Light).err().unwrap();
        assert_eq!(bad.message, "Not a valid regex: unclosed group");
    }

    #[test]
    fn scan_finds_rows_and_stops_when_cancelled() {
        let sp = crate::view::grid::tests::space_of("search_scan", 30);
        let c = Compiled::compile(r"line 1\d*$", true, Tone::Light).unwrap().unwrap();
        let rows = scan(&sp.space, &c, &|| false).expect("not cancelled");
        // "line 1", "line 10".."line 19".
        assert_eq!(rows.len(), 11);
        assert!(scan(&sp.space, &c, &|| true).is_none());
    }

    #[test]
    fn steps_wrap_around_the_matches() {
        let rows = [2usize, 5, 9];
        let before = |r: usize| rows.partition_point(|&x| x < r);
        let go = |from, forward| wrap_step(rows.len(), before, from, forward);
        assert_eq!(go(Some(5), true), Some(2));
        assert_eq!(go(Some(9), true), Some(0), "past the last: the first");
        assert_eq!(go(Some(6), true), Some(2), "from a row that is none of them");
        assert_eq!(go(Some(5), false), Some(0));
        assert_eq!(go(Some(2), false), Some(2), "before the first: the last");
        assert_eq!(go(Some(6), false), Some(1));
        assert_eq!(go(None, true), Some(0));
        assert_eq!(go(None, false), Some(2));
        assert_eq!(wrap_step(0, before, Some(1), true), None);
    }

    #[test]
    fn the_count_says_where_the_selection_is() {
        assert_eq!(position_text(Some(1), 5, "match", "matches"), "2 of 5");
        assert_eq!(position_text(None, 5, "match", "matches"), "5 matches");
        assert_eq!(position_text(None, 1, "find", "finds"), "1 find");
        assert_eq!(position_text(None, 0, "match", "matches"), "No matches");
    }

    #[test]
    fn the_ruler_counts_the_matches_of_each_stretch_from_the_rows() {
        let mut rows = RowSet::new();
        rows.extend([0usize, 1, 2, 95]);
        let counts = crate::view::ruler::count_by_prefix(0..100, 10, |r| rows.partition_point(r));
        assert_eq!(counts, vec![3, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
    }

    #[test]
    fn the_wrong_part_of_the_field_is_underlined() {
        let c = Compiled::compile("a || b", false, Tone::Light).unwrap().unwrap();
        let segs = field_segments(&Palette::of(&log_core::zed_theme::LOG_NSH_LIGHT), "a || b", false, None, Some(&c));
        assert!(segs.iter().filter(|s| s.1.is_some()).count() == 2 && segs.iter().all(|s| !s.2));
        let bad = Compiled::compile("a ||", false, Tone::Light).err().unwrap();
        let segs = field_segments(&Palette::of(&log_core::zed_theme::LOG_NSH_LIGHT), "a ||", false, Some(&bad), Some(&c));
        assert!(segs.iter().any(|s| s.2) && segs.iter().all(|s| s.1.is_none()));
    }

    #[test]
    fn searching_label_overrides_stale_matches_with_progress() {
        let mut prior = RowSet::new();
        prior.extend([2usize, 5, 9]);
        // User scan starting at 0% overrides prior match count.
        assert_eq!(position_label(true, Some(0), &prior, None), SEARCHING);
        // Live intermediate percentage updates cleanly.
        assert_eq!(position_label(true, Some(42), &prior, None), "Searching… 42%");
        // Background silent Live append keeps prior match count visible.
        assert_eq!(position_label(false, None, &prior, None), "3 matches");
        assert_eq!(position_label(true, None, &prior, Some(5)), "2 of 3");
        // Empty prior rows still show Searching….
        assert_eq!(position_label(true, None, &RowSet::new(), None), SEARCHING);
    }

    #[test]
    fn the_field_reuses_the_compiled_search_only_for_its_own_text() {
        let c = Compiled::compile("a || b", false, Tone::Light).unwrap().unwrap();
        let colored = |segs: Vec<(Range<usize>, Option<u32>, bool)>| segs.iter().filter(|s| s.1.is_some()).count();
        assert_eq!(colored(field_segments(&Palette::of(&log_core::zed_theme::LOG_NSH_LIGHT), "a || b", false, None, Some(&c))), 2);
        // Typed ahead of the Search in use, or the Regex switch flipped: no
        // colors until `install` compiles the new text.
        assert_eq!(colored(field_segments(&Palette::of(&log_core::zed_theme::LOG_NSH_LIGHT), "a || bc", false, None, Some(&c))), 0);
        assert_eq!(colored(field_segments(&Palette::of(&log_core::zed_theme::LOG_NSH_LIGHT), "a || b", true, None, Some(&c))), 0);
        assert_eq!(colored(field_segments(&Palette::of(&log_core::zed_theme::LOG_NSH_LIGHT), "a || b", false, None, None)), 0);
        let r = Compiled::compile("a || b", true, Tone::Light).unwrap().unwrap();
        let segs = field_segments(&Palette::of(&log_core::zed_theme::LOG_NSH_LIGHT), "a || b", true, None, Some(&r));
        assert_eq!(colored(segs.clone()), 1);
        assert_eq!(segs[0].0, 0..6);
    }
}
