//! The Main View's row cache: the parsed lines of one space last read, a block at a time.

use crate::spaces::{Build, SharedSpace};
use crate::files::reading::ParsedRow;
use std::sync::Mutex;

/// The lines read together by their place in a list: a screen of rows is a
/// read or two, not one per row.
pub(crate) const BLOCK: usize = 64;

/// How many blocks are kept: a screen of rows lies over two of them, and
/// the rows drawn ahead of a scroll over one more at either end.
const BLOCKS: usize = 4;

/// How many lines are kept read.
pub(crate) const KEPT: usize = BLOCKS * BLOCK;

/// The parsed lines of one space last read: the one cache of the Main View's
/// rows and of a Focus Tab's (`row_list`), so a screen of rows is a read or
/// two, not one per row, and drawing the rows on screen again (another line
/// selected, a scroll back, the next Find hit) reads nothing. By line, not by
/// place in the list: the Bottom View's list changes with Search, Filter and
/// Find, its lines do not; the Main View's place is its line.
#[derive(Default)]
pub(crate) struct Cache {
    /// The build read: a Live batch that adds rows at the end keeps it (its
    /// lines are the same at the same rows), one that merged lines in above
    /// the end keeps the rows it shares, a build from scratch nothing.
    pub(crate) build: Build,
    /// Each line kept, parsed and as stored (`ParsedRow::raw`).
    pub(crate) lines: Vec<Kept>,
    /// Counts the uses: a line's `used` says how long ago it was last used.
    tick: u64,
}

pub(crate) struct Kept {
    pub(crate) line: usize,
    used: u64,
    pub(crate) row: ParsedRow,
}

impl Cache {
    pub(crate) fn find(&self, n: usize) -> Option<usize> {
        self.lines.iter().position(|k| k.line == n)
    }

    /// How many lines are held (for tests).
    #[cfg(test)]
    pub(crate) fn held(&self) -> usize {
        self.lines.len()
    }
}

/// The lines of the block of the list that holds place `at`, of a list of
/// `count` places whose line at a place is `line_at`.
pub(crate) fn block_lines(at: usize, count: usize, line_at: impl Fn(usize) -> Option<usize>) -> Vec<usize> {
    let start = at / BLOCK * BLOCK;
    (start..(start + BLOCK).min(count)).filter_map(line_at).collect()
}

/// The lines of the block of place `at` of a list whose lines are `lines`.
pub(crate) fn block_of(lines: &[usize], at: usize) -> Vec<usize> {
    let start = at / BLOCK * BLOCK;
    lines.get(start..(start + BLOCK).min(lines.len())).unwrap_or_default().to_vec()
}

/// Row `n` of `sp` (None past its end), read with the lines of its block (the
/// ones around it in the list: `near`) if it is not kept; in a list whose
/// place is its line, `with_row`.
pub(crate) fn with_row_near<T>(cache: &Mutex<Cache>, sp: &SharedSpace, n: usize, near: impl FnOnce() -> Vec<usize>, f: impl FnOnce(Option<&ParsedRow>) -> T) -> T {
    let len = sp.space.len();
    if n >= len {
        return f(None);
    }
    let mut c = cache.lock().unwrap();
    if c.build != sp.build() {
        let same = (c.build.key == sp.key()).then(|| sp.space.rows_shared_with(c.build.lineage)).flatten();
        match same {
            Some(n) => c.lines.retain(|k| k.line < n),
            None => c.lines.clear(),
        }
        c.build = sp.build();
    }
    c.tick += 1;
    let at = match c.find(n) {
        Some(at) => at,
        None => {
            // Not the ones kept; `n` last, so it is the one last used.
            let mut want: Vec<usize> = near().into_iter().filter(|&m| m != n && m < len && c.find(m).is_none()).collect();
            want.push(n);
            let mut sorted = want.clone();
            sorted.sort_unstable();
            sorted.dedup();
            // The lines side by side are one read.
            let mut read: Vec<(usize, ParsedRow)> = Vec::with_capacity(sorted.len());
            let mut k = 0;
            while k < sorted.len() {
                let mut e = k + 1;
                while e < sorted.len() && sorted[e] == sorted[e - 1] + 1 {
                    e += 1;
                }
                for (j, r) in sp.space.parsed(sorted[k], e - k).into_iter().enumerate() {
                    read.push((sorted[k] + j, r));
                }
                k = e;
            }
            for m in want {
                let r = read.iter().position(|(l, _)| *l == m).map(|p| read.swap_remove(p).1).unwrap_or_default();
                c.tick += 1;
                let used = c.tick;
                c.lines.push(Kept { line: m, used, row: r });
            }
            // The ones used longest ago go; `n`, the last, stays.
            while c.lines.len() > KEPT {
                let oldest = c.lines.iter().enumerate().min_by_key(|(_, k)| k.used).map(|(i, _)| i).expect("a line is kept");
                c.lines.swap_remove(oldest);
            }
            c.find(n).expect("line just kept")
        }
    };
    let used = c.tick;
    c.lines[at].used = used;
    f(Some(&c.lines[at].row))
}

/// Row `n` of `sp` (None past its end), read with its aligned block if it is
/// not kept (a list whose place is its line: the Main View's).
#[cfg(test)]
pub(crate) fn with_row<T>(cache: &Mutex<Cache>, sp: &SharedSpace, n: usize, f: impl FnOnce(Option<&ParsedRow>) -> T) -> T {
    with_row_near(cache, sp, n, || block_lines(n, sp.space.len(), Some), f)
}
