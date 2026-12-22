//! The level of each row of a Space as its ruler counts it (errors and warns), kept in chunks.

/// How many rows a mark of [`Levels`] stands for.
const LEVEL_MARK: usize = 64;

/// The level of each row as the ruler counts it (0 other, 1 warn, 2 error),
/// shared in chunks with the copies it was made from, and the errors and
/// warns before every `LEVEL_MARK`-th row: the ruler's stretches are
/// counted from those, not over every row.
#[derive(Clone, Default)]
pub(crate) struct Levels {
    pub(super) levels: crate::chunked::Chunked<u8>,
    /// (errors, warns) before row `k * LEVEL_MARK`.
    pub(super) marks: crate::chunked::Chunked<[u32; 2]>,
    /// (errors, warns) of every row.
    pub(super) total: [u32; 2],
}

impl Levels {
    pub(super) fn len(&self) -> usize {
        self.levels.len()
    }

    pub(super) fn push(&mut self, level: u8) {
        if self.levels.len() % LEVEL_MARK == 0 {
            self.marks.push(self.total);
        }
        self.levels.push(level);
        match level {
            2 => self.total[0] += 1,
            1 => self.total[1] += 1,
            _ => {}
        }
    }

    /// (errors, warns) of the rows before row `n`.
    pub(super) fn before(&self, n: usize) -> [u32; 2] {
        if n >= self.len() {
            return self.total;
        }
        let k = n / LEVEL_MARK;
        let mut c = self.marks.get(k).copied().unwrap_or_default();
        for row in k * LEVEL_MARK..n {
            match self.levels.get(row) {
                Some(2) => c[0] += 1,
                Some(1) => c[1] += 1,
                _ => {}
            }
        }
        c
    }

    /// Keeps the first `n` rows.
    pub(super) fn truncate(&mut self, n: usize) {
        if n >= self.len() {
            return;
        }
        self.total = self.before(n);
        self.levels.truncate(n);
        self.marks.truncate(n.div_ceil(LEVEL_MARK));
    }

    /// The level of row `row` (0 other, 1 warn, 2 error).
    pub(super) fn at(&self, row: usize) -> u8 {
        self.levels.get(row).copied().unwrap_or(0)
    }

    /// (errors, warns) of the rows before row `n`.
    pub(super) fn prefix(&self, n: usize) -> [u32; 2] {
        self.before(n)
    }

    /// The rows in `buckets` equal stretches: row `r` of `n` is in stretch
    /// `r * buckets / n`.
    pub(super) fn buckets(&self, buckets: usize) -> Vec<crate::space::reading::Bucket> {
        let n = self.len();
        // The first row of stretch `b`: the least `r` with `r * buckets >= b * n`.
        let start = |b: usize| (b * n).div_ceil(buckets);
        (0..buckets)
            .map(|b| {
                let (lo, hi) = (start(b), start(b + 1).min(n));
                let (a, z) = (self.before(lo), self.before(hi));
                let (errors, warns) = ((z[0] - a[0]) as usize, (z[1] - a[1]) as usize);
                crate::space::reading::Bucket { errors, warns, others: hi.saturating_sub(lo) - errors - warns }
            })
            .collect()
    }
}
