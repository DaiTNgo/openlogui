//! The Δt of a Line Selection (the status bar) and of a Bookmark's card:
//! how long between the earliest and the latest timestamp of some rows.
//! Timestamps are read from the Line Index (`Space::own_time`); a
//! Continuation Line goes by its Parent Line's. The length itself is
//! `log_core::duration_fmt::Span`.

use crate::spaces::timeline::Space;
use log_core::duration_fmt::Span;

/// A Line Selection up to this many rows is read on the spot; a bigger one
/// is read from its ends when that is enough (`selection_span_quick`), else
/// in the background.
pub const SCAN_NOW: usize = 20_000;

/// Row `n`'s timestamp as it goes by (its Parent Line's for a Continuation Line).
pub fn time_of(space: &Space, n: usize) -> Option<i64> {
    space.own_time(space.timed_row(n)?)
}

/// Between the earliest and the latest timestamp of `rows` (min and max, so
/// rows far apart or files with clocks apart never give a negative); None
/// when none of them has a timestamp. Reads every row.
pub fn selection_span(space: &Space, rows: &[usize]) -> Option<Span> {
    let (mut lo, mut hi) = (i64::MAX, i64::MIN);
    for &r in rows {
        if let Some(t) = time_of(space, r) {
            lo = lo.min(t);
            hi = hi.max(t);
        }
    }
    (lo <= hi).then(|| Span::between(lo, hi))
}

/// The Δt of a Bookmark's card: between the earliest and the latest
/// timestamp of `rows`, when two lines of them or more have one (a
/// Continuation Line goes by its Parent Line's, so a Parent Line and its
/// Continuation Lines count once). None otherwise.
pub fn card_span(space: &Space, rows: &[usize]) -> Option<Span> {
    let mut timed: Vec<(usize, i64)> = rows.iter().filter_map(|&r| space.timed_row(r).and_then(|t| Some((t, space.own_time(t)?)))).collect();
    timed.sort_unstable();
    timed.dedup_by_key(|(t, _)| *t);
    if timed.len() < 2 {
        return None;
    }
    let lo = timed.iter().map(|(_, t)| *t).min()?;
    let hi = timed.iter().map(|(_, t)| *t).max()?;
    Some(Span::between(lo, hi))
}

/// `selection_span` without reading every row, when its ends are enough:
/// the rows are one run in a one-file view, so the first and the last timed
/// rows of the run stand for it. None when that is not so (read it all, in
/// the background); Some(None) when the run has no timestamp.
pub fn selection_span_quick(space: &Space, rows: &[usize]) -> Option<Option<Span>> {
    let (&first, &last) = (rows.first()?, rows.last()?);
    if space.is_merged() || last - first + 1 != rows.len() {
        return None;
    }
    let lo = (first..=last).find_map(|r| time_of(space, r));
    let hi = (first..=last).rev().find_map(|r| time_of(space, r));
    Some(match (lo, hi) {
        (Some(a), Some(b)) => Some(Span::between(a.min(b), a.max(b))),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spaces::timeline::SpaceFile;
    use log_core::space_view::ParsedFile;

    fn space(files: &[(&str, &str)]) -> Space {
        let files = files.iter().map(|(name, text)| SpaceFile::read(name.to_string(), name.into(), ParsedFile::from_text(text))).collect();
        Space::of_read("s".into(), files, crate::spaces::timeline::Reading::default(), 4, 2)
    }

    const ONE: &str = "2026-12-08 10:00:00.000 INFO [DB] open\n\
2026-12-08 10:00:01.000 INFO [API] request\n\
2026-12-08 10:00:01.240 INFO [DB] query\n\
    at db.Pool.run\n\
2026-12-08 10:00:01.252 WARN [API] slow\n\
2026-12-08 10:14:32.100 INFO [DB] close\n";

    #[test]
    fn selection_span_runs_far_apart_continuations_and_none() {
        let s = space(&[("api.log", ONE)]);
        assert_eq!(selection_span(&s, &[1, 2]).map(Span::text), Some("240 ms".into()));
        assert_eq!(selection_span(&s, &[0, 5]).map(Span::text), Some("14 m 32 s".into()));
        // A Continuation Line counts as its Parent Line's time.
        assert_eq!(selection_span(&s, &[3, 4]).map(Span::text), Some("12 ms".into()));
        assert_eq!(selection_span_quick(&s, &[1, 2, 3, 4]), Some(selection_span(&s, &[1, 2, 3, 4])));
        assert_eq!(selection_span_quick(&s, &[1, 4]), None, "not one run");
        let plain = space(&[("plain.log", "just text\nmore text\n")]);
        assert_eq!(selection_span(&plain, &[0, 1]), None);
        assert_eq!(selection_span_quick(&plain, &[0, 1]), Some(None));
    }

    #[test]
    fn card_span_needs_two_timed_lines() {
        let s = space(&[("api.log", ONE)]);
        assert_eq!(card_span(&s, &[1, 4]).map(Span::text), Some("252 ms".into()));
        assert_eq!(card_span(&s, &[0, 5]).map(Span::text), Some("14 m 32 s".into()));
        assert_eq!(card_span(&s, &[2]), None, "one line");
        // A Parent Line and its Continuation Line are one time.
        assert_eq!(card_span(&s, &[2, 3]), None);
        assert_eq!(card_span(&s, &[3, 4]).map(Span::text), Some("12 ms".into()));
        let plain = space(&[("plain.log", "just text\nmore text\n")]);
        assert_eq!(card_span(&plain, &[0, 1]), None);
        let two = space(&[("t.log", "2026-12-08 10:00:12.500 INFO a\n2026-12-08 10:00:14.900 INFO b\n")]);
        assert_eq!(card_span(&two, &[0, 1]).map(Span::text), Some("2.4 s".into()));
    }

    #[test]
    fn a_later_line_above_gives_a_minus() {
        let s = Span::between(1_300_000, 1_000_000);
        assert_eq!(s.signed(), "\u{2212}300 ms");
        assert_eq!(Span::between(0, 12_000).signed(), "+12 ms");
    }
}
