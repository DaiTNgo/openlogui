//! The patterns of a Log Space and the pattern of each of its lines (design
//! D7, change `line-patterns`).
//!
//! The table holds the Drain tree, a small record per pattern and, per file,
//! the pattern id of each line (a `u32` per line while Patterns is in use).
//! No line's text is kept (rule 43). Ids are kept per **file line**, not per
//! view row: a Row Order switch or a rebuild renumbers the view's rows
//! (`ViewRows::Merged` packs (file, line)), and the per-pattern `RowSet`s are
//! built again from the ids by [`PatternTable::rowsets`], reading no text.

use super::drain::{Drain, Fed, PatternId};
use super::mask::Analyzed;
use super::template::{Relation, Template};
use crate::model::LogLevel;
use crate::row_set::RowSet;
use smol_str::SmolStr;

/// The id of a line that has no pattern: not read yet, or a Continuation
/// Line.
pub const UNSET: u32 = u32::MAX;

/// Entries a pattern's tally of modules or files keeps.
const TALLY: usize = 6;

/// How bad a level is, for "the highest LEVEL of a pattern". `Unknown` is
/// the lowest: a line with no level says nothing.
pub fn level_rank(level: LogLevel) -> u8 {
    match level {
        LogLevel::Unknown => 0,
        LogLevel::Verbose => 1,
        LogLevel::Debug => 2,
        LogLevel::Info => 3,
        LogLevel::Warn => 4,
        LogLevel::Error => 5,
        LogLevel::Fatal => 6,
    }
}

/// The few most frequent values seen, at most [`TALLY`]: a value met when
/// the tally is full and not in it is not counted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tally<K> {
    top: Vec<(K, u32)>,
}

impl<K> Default for Tally<K> {
    fn default() -> Self {
        Self { top: Vec::new() }
    }
}

impl<K: PartialEq> Tally<K> {
    fn add(&mut self, key: K) {
        if let Some(e) = self.top.iter_mut().find(|(k, _)| *k == key) {
            e.1 += 1;
        } else if self.top.len() < TALLY {
            self.top.push((key, 1));
        }
    }

    /// The values and their counts, the most frequent first.
    pub fn top(&self) -> Vec<(&K, u32)> {
        let mut v: Vec<_> = self.top.iter().map(|(k, n)| (k, *n)).collect();
        v.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
        v
    }
}

/// What the table keeps of one pattern besides its template.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClusterStats {
    /// Lines fed and not forgotten.
    pub lines: u32,
    /// Of those, the lines with a timestamp of their own: only they can be
    /// hidden (rule 19: lines before the first timestamp are always shown).
    pub timed: u32,
    /// The highest LEVEL among its lines.
    pub level: Option<LogLevel>,
    /// The first line fed: (file, line).
    pub first: Option<(u32, u32)>,
    pub modules: Tally<SmolStr>,
    /// The files its lines come from, by their position in the Log Space.
    pub files: Tally<u32>,
}

impl ClusterStats {
    /// Whether a Scope condition can hide the pattern: some of its lines
    /// have a timestamp.
    pub fn hideable(&self) -> bool {
        self.timed > 0
    }
}

/// What the table needs to know of a line besides its message.
#[derive(Debug, Clone, Copy)]
pub struct LineInfo<'a> {
    pub level: LogLevel,
    /// The MODULE of the line, if it has one.
    pub module: Option<&'a str>,
    /// The line has a timestamp of its own.
    pub timed: bool,
}

/// The patterns of a Log Space.
#[derive(Debug, Default)]
pub struct PatternTable {
    drain: Drain,
    stats: Vec<ClusterStats>,
    other: ClusterStats,
    /// Per file, the pattern id of each line ([`UNSET`] for none).
    ids: Vec<Vec<u32>>,
}

impl PatternTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// Patterns so far, not counting "Other messages".
    pub fn len(&self) -> usize {
        self.drain.len()
    }

    pub fn is_empty(&self) -> bool {
        self.drain.is_empty()
    }

    /// Lines have gone to "Other messages".
    pub fn has_other(&self) -> bool {
        self.other.lines > 0
    }

    /// Whether the cap was reached: a new message now goes to "Other
    /// messages".
    pub fn is_full(&self) -> bool {
        self.drain.is_full()
    }

    pub fn template(&self, id: PatternId) -> Option<&Template> {
        self.drain.template(id)
    }

    pub fn templates(&self) -> &[Template] {
        self.drain.templates()
    }

    pub fn stats(&self, id: PatternId) -> Option<&ClusterStats> {
        if id.is_other() { Some(&self.other) } else { self.stats.get(id.index()) }
    }

    /// Every pattern id, not "Other messages".
    pub fn ids(&self) -> impl Iterator<Item = PatternId> + use<> {
        (0..self.drain.len() as u32).map(PatternId)
    }

    /// The pattern of line `line` of file `file`.
    pub fn id_of(&self, file: usize, line: usize) -> Option<PatternId> {
        match self.ids.get(file)?.get(line).copied()? {
            UNSET => None,
            id => Some(PatternId(id)),
        }
    }

    /// Give the Parent Line `line` of file `file` its pattern. A line fed
    /// again takes its new pattern.
    pub fn feed(&mut self, file: usize, line: usize, analyzed: &Analyzed, info: LineInfo<'_>) -> Fed {
        self.forget(file, line);
        let fed = self.drain.add(analyzed);
        if fed.created {
            self.stats.resize(self.drain.len(), ClusterStats::default());
        }
        let stats = if fed.id.is_other() { &mut self.other } else { &mut self.stats[fed.id.index()] };
        stats.lines += 1;
        stats.timed += u32::from(info.timed);
        if stats.level.is_none_or(|l| level_rank(info.level) > level_rank(l)) {
            stats.level = Some(info.level);
        }
        if stats.first.is_none() {
            stats.first = Some((file as u32, line as u32));
        }
        if let Some(m) = info.module.filter(|m| !m.is_empty()) {
            stats.modules.add(SmolStr::new(m));
        }
        stats.files.add(file as u32);
        if self.ids.len() <= file {
            self.ids.resize_with(file + 1, Vec::new);
        }
        let ids = &mut self.ids[file];
        if ids.len() <= line {
            ids.resize(line + 1, UNSET);
        }
        ids[line] = fed.id.0;
        fed
    }

    /// The line has left (a Live Window trim): it is no longer in its
    /// pattern's count. The pattern's template stays as it grew.
    pub fn forget(&mut self, file: usize, line: usize) {
        let Some(slot) = self.ids.get_mut(file).and_then(|v| v.get_mut(line)) else { return };
        let id = std::mem::replace(slot, UNSET);
        if id == UNSET {
            return;
        }
        let stats = if PatternId(id).is_other() { &mut self.other } else { &mut self.stats[id as usize] };
        stats.lines = stats.lines.saturating_sub(1);
    }

    /// Lines of `file` before `keep` have gone (the Live Window dropped its
    /// head): later lines are numbered from 0 again.
    pub fn drop_head(&mut self, file: usize, keep_from: usize) {
        for line in 0..keep_from.min(self.ids.get(file).map_or(0, Vec::len)) {
            self.forget(file, line);
        }
        if let Some(ids) = self.ids.get_mut(file) {
            ids.drain(..keep_from.min(ids.len()));
        }
    }

    /// The row sets of every pattern, for the view `rows` shows: each row as
    /// its (file, line), in row order. Reads no text.
    pub fn rowsets(&self, rows: impl Iterator<Item = (usize, usize)>) -> PatternRows {
        let mut sets = vec![RowSet::new(); self.drain.len()];
        let mut other = RowSet::new();
        for (row, (file, line)) in rows.enumerate() {
            match self.id_of(file, line) {
                Some(id) if id.is_other() => other.push(row),
                Some(id) => {
                    if let Some(set) = sets.get_mut(id.index()) {
                        set.push(row);
                    }
                }
                None => {}
            }
        }
        for s in sets.iter_mut().chain(std::iter::once(&mut other)) {
            s.optimize();
        }
        PatternRows { sets, other }
    }

    /// The memory the table holds on the heap, roughly: the ids of every
    /// line and the templates.
    pub fn heap_bytes(&self) -> usize {
        let ids: usize = self.ids.iter().map(|v| v.capacity() * 4).sum();
        let templates: usize = self
            .drain
            .templates()
            .iter()
            .map(|t| t.tokens.iter().map(|k| std::mem::size_of_val(k) + k.text().len()).sum::<usize>())
            .sum();
        ids + templates + self.stats.capacity() * std::mem::size_of::<ClusterStats>()
    }
}

/// The clusters a pattern condition reaches (design D6, fast path).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reach {
    /// Every line of these clusters meets the condition: take their rows
    /// whole.
    pub whole: Vec<PatternId>,
    /// Some lines may meet it (the cluster grew more general than the
    /// condition, or the condition fixes a value): check them line by line,
    /// in the background.
    pub check: Vec<PatternId>,
}

impl PatternTable {
    /// Which clusters `condition` reaches. A cluster none of whose lines can
    /// meet it is left out.
    pub fn reach(&self, condition: &Template) -> Reach {
        let mut out = Reach::default();
        for (i, t) in self.drain.templates().iter().enumerate() {
            match condition.relation(t) {
                Relation::All => out.whole.push(PatternId(i as u32)),
                Relation::Some => out.check.push(PatternId(i as u32)),
                Relation::None => {}
            }
        }
        // "Other messages" holds anything: its lines are always checked.
        if self.other.lines > 0 {
            out.check.push(PatternId::OTHER);
        }
        out
    }
}

/// The rows of each pattern in the view.
#[derive(Debug, Clone, Default)]
pub struct PatternRows {
    sets: Vec<RowSet>,
    other: RowSet,
}

impl PatternRows {
    /// The rows of a pattern; empty for one with none in the view.
    pub fn rows(&self, id: PatternId) -> &RowSet {
        if id.is_other() { &self.other } else { self.sets.get(id.index()).unwrap_or(&EMPTY) }
    }
}

static EMPTY: std::sync::LazyLock<RowSet> = std::sync::LazyLock::new(RowSet::new);

#[cfg(test)]
mod tests {
    use super::*;

    fn info(level: LogLevel, timed: bool) -> LineInfo<'static> {
        LineInfo { level, module: Some("net"), timed }
    }

    fn feed(t: &mut PatternTable, file: usize, line: usize, m: &str, level: LogLevel) -> PatternId {
        t.feed(file, line, &Analyzed::new(m), info(level, true)).id
    }

    #[test]
    fn a_pattern_keeps_its_highest_level_first_line_and_tallies() {
        let mut t = PatternTable::new();
        let a = feed(&mut t, 0, 3, "cache miss for key k1", LogLevel::Info);
        let b = feed(&mut t, 1, 0, "cache miss for key k2", LogLevel::Error);
        assert_eq!(a, b);
        let s = t.stats(a).unwrap();
        assert_eq!((s.lines, s.level, s.first), (2, Some(LogLevel::Error), Some((0, 3))));
        assert_eq!(s.modules.top(), [(&SmolStr::new("net"), 2)]);
        assert_eq!(s.files.top().len(), 2);
    }

    #[test]
    fn unknown_does_not_beat_a_real_level() {
        let mut t = PatternTable::new();
        let id = feed(&mut t, 0, 0, "x y z", LogLevel::Warn);
        feed(&mut t, 0, 1, "x y z", LogLevel::Unknown);
        assert_eq!(t.stats(id).unwrap().level, Some(LogLevel::Warn));
    }

    #[test]
    fn lines_before_the_first_timestamp_cannot_be_hidden() {
        let mut t = PatternTable::new();
        let a = t.feed(0, 0, &Analyzed::new("banner line one"), info(LogLevel::Info, false)).id;
        let b = t.feed(0, 1, &Analyzed::new("heartbeat ok seq 1"), info(LogLevel::Info, true)).id;
        assert!(!t.stats(a).unwrap().hideable());
        assert!(t.stats(b).unwrap().hideable());
    }

    #[test]
    fn rowsets_follow_the_rows_of_the_view_not_the_files() {
        let mut t = PatternTable::new();
        // File 0: lines 0..3 are A, B, A; line 3 is a Continuation Line.
        let a = feed(&mut t, 0, 0, "alpha one", LogLevel::Info);
        let b = feed(&mut t, 0, 1, "beta two three", LogLevel::Info);
        feed(&mut t, 0, 2, "alpha one", LogLevel::Info);
        // File 1: line 0 is B.
        feed(&mut t, 1, 0, "beta two three", LogLevel::Info);
        let by_file = [(0, 0), (0, 1), (0, 2), (0, 3), (1, 0)];
        let rows = t.rowsets(by_file.into_iter());
        assert_eq!(rows.rows(a).to_vec(), [0, 2]);
        assert_eq!(rows.rows(b).to_vec(), [1, 4]);
        // Another Row Order renumbers the rows; the sets follow.
        let by_time = [(1, 0), (0, 2), (0, 0), (0, 1), (0, 3)];
        let rows = t.rowsets(by_time.into_iter());
        assert_eq!(rows.rows(a).to_vec(), [1, 2]);
        assert_eq!(rows.rows(b).to_vec(), [0, 3]);
    }

    #[test]
    fn forgetting_a_line_takes_it_out_of_its_count() {
        let mut t = PatternTable::new();
        let a = feed(&mut t, 0, 0, "alpha one", LogLevel::Info);
        feed(&mut t, 0, 1, "alpha one", LogLevel::Info);
        t.forget(0, 0);
        assert_eq!(t.stats(a).unwrap().lines, 1);
        assert_eq!(t.id_of(0, 0), None);
        let rows = t.rowsets([(0, 0), (0, 1)].into_iter());
        assert_eq!(rows.rows(a).to_vec(), [1]);
    }

    #[test]
    fn dropping_the_head_renumbers_the_lines() {
        let mut t = PatternTable::new();
        let a = feed(&mut t, 0, 0, "alpha one", LogLevel::Info);
        let b = feed(&mut t, 0, 1, "beta two three", LogLevel::Info);
        t.drop_head(0, 1);
        assert_eq!(t.id_of(0, 0), Some(b));
        assert_eq!(t.stats(a).unwrap().lines, 0);
    }

    #[test]
    fn a_line_fed_again_takes_its_new_pattern() {
        let mut t = PatternTable::new();
        let a = feed(&mut t, 0, 0, "alpha one", LogLevel::Info);
        let b = feed(&mut t, 0, 0, "gamma delta epsilon", LogLevel::Info);
        assert_ne!(a, b);
        assert_eq!(t.stats(a).unwrap().lines, 0);
        assert_eq!(t.stats(b).unwrap().lines, 1);
    }

    #[test]
    fn a_condition_reaches_whole_clusters_or_checks_wider_ones() {
        let mut t = PatternTable::new();
        let bob = feed(&mut t, 0, 0, "user bob logged in", LogLevel::Info);
        let other = feed(&mut t, 0, 1, "cache miss for key a", LogLevel::Info);
        let cond = Template::from_text("user bob logged in");
        let r = t.reach(&cond);
        assert_eq!((r.whole.clone(), r.check.clone()), (vec![bob], vec![]));
        // `user alice logged in` arrives: the cluster is now `user ∅ logged in`,
        // wider than the condition, so its lines are checked one by one.
        let wide = feed(&mut t, 0, 2, "user alice logged in", LogLevel::Info);
        assert_eq!(wide, bob);
        let r = t.reach(&cond);
        assert_eq!((r.whole, r.check), (vec![], vec![bob]));
        assert!(!t.reach(&cond).check.contains(&other));
    }

    #[test]
    fn continuation_lines_have_no_pattern() {
        let mut t = PatternTable::new();
        feed(&mut t, 0, 0, "boom", LogLevel::Error);
        assert_eq!(t.id_of(0, 1), None);
        assert_eq!(t.id_of(5, 0), None);
    }
}
