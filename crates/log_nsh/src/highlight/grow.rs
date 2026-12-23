//! The paints of the rows grow by the batch (ticket 08 of `rebuild-on-change`): when the View's
//! memory (`filter::worked`) says "grown from N", the paints of rows `..N` stand and only the rows
//! from `N` are painted, to go after them (paints past `N`, of rows that moved, are dropped). A row's paint reads that row and its Parent Line above
//! it (a Continuation Line takes its column values from there; no rule reads across lines), never a
//! row below, so rows added at the end cannot change an old row's paint.

use super::paint::{Paints, Rule, paint_from};
use log_core::filter_index::ViewIndexRead;
use log_core::rows::Rows;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// The bytes of the paints of last time, when they are the ones rows `..from` of Log Space `space`
/// stand on: they cover those rows or more, for this Log Space, with these rules' colors and ids.
pub(crate) fn kept(prev: Option<&Paints>, space: u64, from: usize, colors: &[u32], ids: &[u64]) -> Option<Vec<u8>> {
    let p = prev?;
    (p.space == space && p.rows.len() >= from && p.colors == colors && p.ids == ids).then(|| p.rows[..from].to_vec())
}

/// The paints of all rows of `rows`: those of rows `..kept.len()` as they were, and the rows after
/// them painted now. `None` once `cancel` is set.
pub(crate) fn paint_grown<R: Rows + ?Sized>(rules: &[Rule], rows: &R, idx: Option<&ViewIndexRead>, mut kept: Vec<u8>, cancel: &AtomicBool) -> Option<Arc<Vec<u8>>> {
    // Fewer rows than were painted: these are not the rows of last time, paint them all.
    let from = if kept.len() <= rows.len() { kept.len() } else { 0 };
    if from == 0 {
        kept.clear();
    }
    kept.extend(paint_from(rules, rows, idx, from, cancel)?);
    Some(Arc::new(kept))
}

#[cfg(test)]
mod tests {
    use super::*;
    use log_core::marker::TextMarker;
    use log_core::model::{LogEntry, LogLevel};
    use log_core::rows::RowRef;
    use log_core::hl_rule::{ColInfo, parse_rule};

    /// Rows made by hand; `cont[i]` says row i is a Continuation Line (of the row above it).
    struct Lines {
        entries: Vec<LogEntry>,
        cont: Vec<bool>,
    }

    impl Lines {
        fn new(lines: &[(&str, LogLevel, bool)]) -> Self {
            let entries = lines.iter().enumerate().map(|(i, (t, l, _))| LogEntry::new(i + 1, i as f64 + 1.0, String::new(), String::new(), *l, (*t).into(), (*t).into())).collect();
            Lines { entries, cont: lines.iter().map(|l| l.2).collect() }
        }
        /// The first `n` rows only: the Log Space as it was before the later batches.
        fn first(&self, n: usize) -> Lines {
            Lines { entries: self.entries[..n].to_vec(), cont: self.cont[..n].to_vec() }
        }
    }

    impl Rows for Lines {
        fn len(&self) -> usize {
            self.entries.len()
        }
        fn get(&self, row: usize) -> Option<RowRef<'_>> {
            self.entries.as_slice().get(row).map(RowRef::Borrowed)
        }
        fn continues(&self, row: usize) -> bool {
            self.cont.get(row).copied().unwrap_or(false)
        }
        fn file_id(&self, _: usize) -> Option<&str> {
            None
        }
        fn source(&self, _: usize) -> Option<&str> {
            None
        }
        fn markers(&self, _: usize) -> &[TextMarker] {
            &[]
        }
    }

    fn rules() -> Vec<Rule> {
        let cols = vec![ColInfo { key: "level".into(), name: "LEVEL".into(), values: vec![("ERROR".into(), "error".into(), 1)], overflow: false, lines: 1 }];
        vec![parse_rule(1, "LEVEL = ERROR", 0xff0000, &cols).unwrap(), parse_rule(2, "timeout && payment", 0x00ff00, &cols).unwrap()]
    }

    /// 12 rows: a stack trace (Continuation Lines of an ERROR row) crossing the batch edges, an
    /// expression match, and plain rows.
    fn log() -> Lines {
        use LogLevel::*;
        Lines::new(&[
            ("start", Info, false),
            ("boom", Error, false),
            ("  at a.b(A.java:1)", Info, true),
            ("  at c.d(C.java:2)", Info, true),
            ("payment timeout", Info, false),
            ("ok", Info, false),
            ("  at e.f(E.java:3)", Info, true),
            ("crash", Error, false),
            ("  at g.h(G.java:4)", Info, true),
            ("  at i.j(I.java:5)", Info, true),
            ("payment timeout again", Warn, false),
            ("  at k.l(K.java:6)", Info, true),
        ])
    }

    fn all(lines: &Lines) -> Vec<u8> {
        paint_from(&rules(), lines, None, 0, &AtomicBool::new(false)).unwrap()
    }

    /// The paints after batches ending at `ends`, each batch grown on the last one's.
    fn grown(lines: &Lines, ends: &[usize]) -> Vec<u8> {
        let (colors, ids): (Vec<u32>, Vec<u64>) = rules().iter().map(|r| (r.color, r.id)).unzip();
        let mut now: Option<Paints> = None;
        for &end in ends {
            let rows = lines.first(end);
            let from = now.as_ref().map_or(0, |p| p.rows.len());
            let bytes = match kept(now.as_ref(), 1, from, &colors, &ids) {
                Some(k) => paint_grown(&rules(), &rows, None, k, &AtomicBool::new(false)).unwrap(),
                None => Arc::new(all(&rows)),
            };
            now = Some(Paints { space: 1, seq: end as u64, base: 0, rows: bytes, colors: colors.clone(), ids: ids.clone() });
        }
        now.unwrap().rows.as_ref().clone()
    }

    #[test]
    fn the_rows_do_paint_something() {
        let bytes = all(&log());
        // ERROR row 1 and its two Continuation Lines; the expression match; the second trace.
        assert_eq!(bytes, vec![0, 1, 1, 1, 2, 0, 0, 1, 1, 1, 2, 0]);
    }

    #[test]
    fn batches_paint_what_one_full_paint_does() {
        let lines = log();
        let full = all(&lines);
        for ends in [vec![12], vec![6, 12], vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12], vec![3, 4, 9, 12], vec![2, 8, 9, 10, 12]] {
            assert_eq!(grown(&lines, &ends), full, "batches ending at {ends:?}");
        }
    }

    #[test]
    fn a_continuation_line_whose_first_line_came_in_an_earlier_batch_takes_its_paint() {
        let lines = log();
        // Batch 1 = rows 0..2 (the ERROR row last); batch 2 brings its trace (rows 2, 3).
        let bytes = grown(&lines, &[2, 5]);
        assert_eq!(&bytes[1..4], &[1, 1, 1]);
        // The trace of "crash" (row 7) is split the same way: batch edge between 8 and 9.
        assert_eq!(&grown(&lines, &[9, 12])[7..10], &[1, 1, 1]);
    }

    #[test]
    fn paints_of_last_time_stand_only_for_the_same_rows_and_rules() {
        let prev = Paints { space: 1, seq: 1, base: 1, rows: Arc::new(vec![0, 1, 0]), colors: vec![7, 8], ids: vec![1, 2] };
        assert_eq!(kept(Some(&prev), 1, 3, &[7, 8], &[1, 2]), Some(vec![0, 1, 0]));
        assert_eq!(kept(None, 1, 3, &[7, 8], &[1, 2]), None);
        assert_eq!(kept(Some(&prev), 2, 3, &[7, 8], &[1, 2]), None, "another Log Space");
        assert_eq!(kept(Some(&prev), 1, 2, &[7, 8], &[1, 2]), Some(vec![0, 1]), "the rows from 2 on moved");
        assert_eq!(kept(Some(&prev), 1, 4, &[7, 8], &[1, 2]), None, "fewer than the memory covers");
        assert_eq!(kept(Some(&prev), 1, 3, &[7, 9], &[1, 2]), None, "a rule's color changed");
        assert_eq!(kept(Some(&prev), 1, 3, &[7, 8], &[1, 3]), None, "another rule");
    }

    #[test]
    fn rows_merged_in_above_the_end_paint_what_one_full_paint_does() {
        // The rows of before: the first 8 lines without line 5 and 6, which come late.
        let lines = log();
        let before = Lines { entries: lines.entries[..5].iter().chain(&lines.entries[7..]).cloned().collect(), cont: lines.cont[..5].iter().chain(&lines.cont[7..]).copied().collect() };
        let (colors, ids): (Vec<u32>, Vec<u64>) = rules().iter().map(|r| (r.color, r.id)).unzip();
        let prev = Paints { space: 1, seq: 1, base: 1, rows: Arc::new(all(&before)), colors: colors.clone(), ids: ids.clone() };
        // Rows ..5 stand.
        let k = kept(Some(&prev), 1, 5, &colors, &ids).unwrap();
        let grown = paint_grown(&rules(), &lines, None, k, &AtomicBool::new(false)).unwrap();
        assert_eq!(*grown, all(&lines));
    }

    #[test]
    fn fewer_rows_than_painted_paint_all_rows() {
        let lines = log().first(4);
        let out = paint_grown(&rules(), &lines, None, vec![9; 10], &AtomicBool::new(false)).unwrap();
        assert_eq!(*out, all(&lines));
    }

    #[test]
    fn a_stopped_run_gives_nothing() {
        assert!(paint_grown(&rules(), &log(), None, vec![0; 3], &AtomicBool::new(true)).is_none());
    }
}
