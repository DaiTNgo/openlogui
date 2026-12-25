//! Keeping the current line when the rows are read again: the line by its place in its file
//! (kept across a read under a new Scope, a rename, a new order), and the row it has after.

use crate::spaces::timeline::Space;
use crate::ws::Ws;

/// A line by its place in its file: the file (its place in the Log Space) and
/// its number there (1-based, the lines the Scope dropped counted), which
/// does not change when the Scope does; with it the record of the line (1-based;
/// 0: the row is the whole line), for the rows of one line share its number.
pub type Place = (usize, (usize, u32));

/// How many rows [`nearest_row`] looks through one by one (about a tenth of a
/// second); a longer list of rows is bisected.
const SCAN_CAP: usize = 1_000_000;

/// Row `n` of `space` as a [`Place`] (None: its file is not read as a whole).
pub fn place_of(space: &Space, n: usize) -> Option<Place> {
    let (file, _) = space.place(n)?;
    let (number, _) = space.numbering(n)?;
    let record = space.record_number(n).map_or(0, |(r, _)| r);
    Some((file, (number, record)))
}

/// The row of `space` for `want`, or for the nearest kept line after it in
/// the same file (the line itself if it is kept). With none after it, the
/// nearest kept line before it. A record the new rows lack gives the next record
/// of its line, else the first one left of it.
pub fn row_for(space: &Space, want: Place) -> Option<usize> {
    row_among(space.len(), |n| place_of(space, n), want, SCAN_CAP)
}

/// [`row_for`] among `len` rows whose [`Place`] `at` gives.
fn row_among(len: usize, at: impl Fn(usize) -> Option<Place>, want: Place, scan_cap: usize) -> Option<usize> {
    let (file, (line, _)) = want;
    let found = nearest_row(len, &at, want, scan_cap)?;
    let of_line = |n: usize| at(n).is_some_and(|p| p.1.0 == line);
    if of_line(found) {
        return Some(found);
    }
    nearest_row(len, &at, (file, (line, 0)), scan_cap).filter(|&n| of_line(n)).or(Some(found))
}

/// The row of the line `want` among `len` rows whose [`Place`] `at` gives:
/// the row with that number, else the row of the smallest number above it,
/// else the one of the largest number below it. Rows of other files are
/// passed over. Up to `scan_cap` rows are looked through one by one (the
/// rows of a Log Space may not be in line order: merged by time); more are
/// taken to be one file in line order, either way round, and bisected.
pub fn nearest_row<N: Ord + Copy>(len: usize, at: impl Fn(usize) -> Option<(usize, N)>, want: (usize, N), scan_cap: usize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let num = |n: usize| at(n).filter(|p| p.0 == want.0).map(|p| p.1);
    if len > scan_cap {
        let (first, last) = (num(0)?, num(len - 1)?);
        return bisect(len, &num, want.1, first <= last);
    }
    // (number, row) of the smallest number at or after `want`, and of the largest below it.
    let (mut after, mut before): (Option<(N, usize)>, Option<(N, usize)>) = (None, None);
    for n in 0..len {
        let Some(x) = num(n) else { continue };
        if x >= want.1 {
            if after.is_none_or(|(m, _)| x < m) {
                after = Some((x, n));
            }
        } else if before.is_none_or(|(m, _)| x > m) {
            before = Some((x, n));
        }
    }
    after.or(before).map(|(_, n)| n)
}

/// [`nearest_row`] for rows of one file in line order (`ascending`, or
/// from the largest number down). None: the rows are not in that order.
fn bisect<N: Ord + Copy>(len: usize, num: &impl Fn(usize) -> Option<N>, want: N, ascending: bool) -> Option<usize> {
    // The first row that is "ahead": ascending, number >= want; descending, number < want.
    let (mut lo, mut hi) = (0, len);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let x = num(mid)?;
        if if ascending { x >= want } else { x < want } {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    if ascending {
        if lo == len {
            // Every line is below it: the last one.
            return (num(len - 1)? < want).then_some(len - 1);
        }
        (num(lo)? >= want && (lo == 0 || num(lo - 1)? < want)).then_some(lo)
    } else if lo == 0 {
        // Every line is below it: the largest, the first.
        (num(0)? < want).then_some(0)
    } else {
        (num(lo - 1)? >= want && (lo == len || num(lo)? < want)).then_some(lo - 1)
    }
}

/// The selected line of the view shown, if it is Log Space `id` (file `part`)
/// about to be read again: kept by its place in its file across the read.
pub fn line_before(w: Ws, id: u64, part: Option<usize>) -> Option<Place> {
    if super::show::view_key(w) != Some((id, part)) {
        return None;
    }
    let n = w.selected.get_untracked()?;
    w.file.with_untracked(|f| f.as_ref().and_then(|f| place_of(&f.space, n)))
}

/// The view shown has just been read again: its line `keep` (from
/// [`line_before`]) is selected and brought into sight if the Scope still
/// keeps it, else the nearest kept line after it.
pub fn line_after(w: Ws, keep: Option<Place>) {
    let Some(want) = keep else { return };
    if let Some(n) = w.file.with_untracked(|f| f.as_ref().and_then(|f| row_for(&f.space, want))) {
        crate::spaces::show::show_line(w, n);
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    /// The rows of one file 0 numbered `numbers` (the lines the Scope kept).
    fn rows(numbers: &[usize]) -> impl Fn(usize) -> Option<(usize, usize)> + '_ {
        move |n| numbers.get(n).map(|&x| (0, x))
    }

    #[test]
    fn the_current_line_stays_when_it_is_still_kept_else_the_next_kept_one() {
        // Lines 1, 2, 3, 7, 8, 20 are kept.
        let kept = [1, 2, 3, 7, 8, 20];
        let go = |want: usize| nearest_row(kept.len(), rows(&kept), (0, want), 1000);
        assert_eq!(go(7), Some(3), "still kept: the same line");
        assert_eq!(go(5), Some(3), "not kept: the next kept line");
        assert_eq!(go(9), Some(5));
        assert_eq!(go(1), Some(0));
        assert_eq!(go(99), Some(5), "none after it: the last kept line");
        let bisected = |want: usize| nearest_row(kept.len(), rows(&kept), (0, want), 0);
        for want in [0, 1, 4, 5, 7, 8, 9, 20, 99] {
            assert_eq!(bisected(want), go(want), "{want}: bisecting finds what scanning finds");
        }
        assert_eq!(nearest_row(0, rows(&[]), (0, 1), 1000), None);
    }

    #[test]
    fn rows_from_the_newest_line_down_are_found_too() {
        let kept = [20, 8, 7, 3, 2, 1];
        let go = |want: usize| nearest_row(kept.len(), rows(&kept), (0, want), 1000);
        let bisected = |want: usize| nearest_row(kept.len(), rows(&kept), (0, want), 0);
        for want in [0, 1, 4, 5, 7, 8, 9, 20, 99] {
            assert_eq!(bisected(want), go(want), "{want}: bisecting finds what scanning finds");
        }
        assert_eq!(go(7), Some(2));
        assert_eq!(go(5), Some(2), "the smallest kept number above it: 7");
        assert_eq!(go(99), Some(0), "none after it: the last kept line, the first row");
        assert_eq!(go(0), Some(5));
    }

    #[test]
    fn rows_in_no_order_are_scanned_and_other_files_passed_over() {
        // File 0: lines 5, 9 and 2 in time order; file 1: 6.
        let at = |n: usize| [(0, 5), (1, 6), (0, 9), (0, 2)].get(n).copied();
        assert_eq!(nearest_row(4, at, (0, 9), 1000), Some(2));
        assert_eq!(nearest_row(4, at, (0, 6), 1000), Some(2), "file 1's line 6 is not file 0's");
        assert_eq!(nearest_row(4, at, (0, 3), 1000), Some(0));
        assert_eq!(nearest_row(4, at, (0, 99), 1000), Some(2), "none after it: the largest below");
    }

    #[test]
    fn the_current_record_stays_among_the_rows_of_its_line() {
        // Line 1, records 1, 2 and 4 of line 2, line 3.
        let kept = [(1, 0), (2, 1), (2, 2), (2, 4), (3, 0)];
        let at = |n: usize| kept.get(n).map(|&p| (0, p));
        let go = |want: (usize, u32)| row_among(kept.len(), at, (0, want), 1000);
        assert_eq!(go((2, 2)), Some(2), "still kept: the same record");
        assert_eq!(go((2, 3)), Some(3), "not kept: the next record of the line");
        assert_eq!(go((2, 5)), Some(1), "none after it in the line: still that line");
        assert_eq!(go((2, 0)), Some(1), "was the whole line: its first record");
        assert_eq!(go((3, 2)), Some(4), "is the whole line now");
    }
}
