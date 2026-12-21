//! Counting a build's rows: level stretches, skew and labels.

use crate::files::reading::Stats;
use crate::files::reading::clock;
use crate::files::reading::clock_ms;
use crate::spaces::timeline::CLOCK_TRIES;
use crate::spaces::timeline::Skew;
use crate::spaces::timeline::own_time_of;
use super::levels::Levels;
use super::space::Space;

impl Space {
    /// Takes the rows after those `skew` has (a build's before it was added
    /// to, or none): the greatest own time above each, whether the rows are in
    /// time order, and the rows with the earliest and the latest own time.
    pub(super) fn track(&self, skew: &mut Skew) {
        use log_core::index::meta::NO_TIME;
        let n = self.len();
        if skew.above.len() > n {
            *skew = Skew::default();
        }
        // Each file's index is locked once, not once a row.
        let data: Vec<_> = self.files.iter().map(|f| f.parsed.indexed.as_ref().map(|ix| ix.indexed.data.read())).collect();
        for row in skew.above.len()..n {
            let meta = self.at(row).and_then(|(f, line)| data.get(f)?.as_ref()?.file.meta.get(line).copied());
            skew.above.push(skew.max_own);
            let Some(m) = meta else { continue };
            if m.ts_us == NO_TIME {
                skew.untimed = true;
            } else if skew.untimed || m.ts_us < skew.max_ts {
                skew.ordered = false;
            } else {
                skew.max_ts = m.ts_us;
            }
            if let Some(t) = own_time_of(&m) {
                skew.max_own = skew.max_own.max(t);
                if skew.min.is_none_or(|(least, _)| t < least) {
                    skew.min = Some((t, row));
                }
                if skew.max.is_none_or(|(most, _)| t >= most) {
                    skew.max = Some((t, row));
                }
            }
        }
    }

    /// Error / Warn counts in `buckets` stretches, `labels` clock labels, the
    /// first and last clock. The rows from `from` on are counted (and their
    /// levels added to `levels`); `st` holds the counts of the rows before.
    /// The levels come from the Line Index: no line is read for them. The
    /// clocks are those of the first and the last row that has one, looked
    /// for among the `CLOCK_TRIES` rows with a time at either end; when the
    /// rows are not in time order, those of the rows with the earliest and
    /// the latest time (`skew`, which holds what the rows before `from` were).
    pub(super) fn count(&self, from: usize, mut st: Stats, levels: &mut Levels, skew: &mut Skew) -> Stats {
        use std::collections::VecDeque;
        let (buckets, labels) = (self.buckets, self.labels);
        let n = self.len();
        levels.truncate(from);
        // Rows with a time of their own: the first ones and the last ones.
        let mut head: Vec<usize> = Vec::new();
        let mut tail: VecDeque<usize> = VecDeque::with_capacity(CLOCK_TRIES);
        {
            // Each file's index is locked once, not once a row.
            let data: Vec<_> = self.files.iter().map(|f| f.parsed.indexed.as_ref().map(|ix| ix.indexed.data.read())).collect();
            for row in from..n {
                let meta = self.at(row).and_then(|(f, line)| data.get(f)?.as_ref()?.file.meta.get(line).copied());
                levels.push(match meta.and_then(|m| crate::files::reading::level_marker(m.level())) {
                    Some(crate::files::reading::ERROR_MARK) => {
                        st.errors += 1;
                        2
                    }
                    Some(_) => {
                        st.warns += 1;
                        1
                    }
                    None => 0,
                });
                if meta.is_some_and(|m| m.has_time()) {
                    if head.len() < CLOCK_TRIES {
                        head.push(row);
                    }
                    if tail.len() == CLOCK_TRIES {
                        tail.pop_front();
                    }
                    tail.push_back(row);
                }
            }
        }
        let clock_of = |row: &usize| self.parsed(*row, 1).first().and_then(|r| clock_ms(r.time()));
        if st.first_ms.is_none() {
            st.first_ms = head.iter().find_map(clock_of);
        }
        if let Some(t) = tail.iter().rev().find_map(clock_of) {
            st.last_ms = Some(t);
        }
        if self.skewed() {
            // The first and the last row are not the earliest and the latest.
            self.track(skew);
            if let Some(t) = skew.min.and_then(|(_, row)| clock_of(&row)) {
                st.first_ms = Some(t);
            }
            if let Some(t) = skew.max.and_then(|(_, row)| clock_of(&row)) {
                st.last_ms = Some(t);
            }
        }
        // The stretches and the clock labels are over every row, counted from the levels kept.
        st.buckets = levels.buckets(buckets.max(1));
        st.labels = (0..labels)
            .map(|i| {
                let row = if labels > 1 { i * n.saturating_sub(1) / (labels - 1) } else { 0 };
                self.parsed(row, 1).first().map(|r| clock(r.time())).unwrap_or_default()
            })
            .collect();
        if n == 0 {
            st.labels = vec![String::new(); labels];
        }
        st
    }
}
