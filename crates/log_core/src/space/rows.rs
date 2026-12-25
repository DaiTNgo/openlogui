//! Reading the rows of a Space: place, time, level and text of a row.

use crate::space::reading::ParsedRow;
use crate::space::reading::clock_ms;
use crate::filter_index::ViewIndexRead;
use crate::view_data::BoundRows;
use super::space::Space;
use super::space::SpaceFile;

/// How a newer build of a Live Log Space numbers the rows of an older one ([`Space::rows_moved`]):
/// the first lines of its files left, new lines came in among or after the rest, which keep their order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    /// The older build's rows that left, ascending.
    gone: Vec<usize>,
    /// For each new row, ascending, how many of the rows that stayed are above it.
    came: Vec<usize>,
}

impl Moved {
    /// Where row `n` of the older build is now; `None`: it left.
    pub fn now_at(&self, n: usize) -> Option<usize> {
        let stayed = n - self.gone.binary_search(&n).err()?;
        Some(stayed + self.came.partition_point(|&above| above <= stayed))
    }

    /// `rows` (ascending) as they are numbered now, without those that left.
    pub fn now_of(&self, rows: &[usize]) -> Vec<usize> {
        let (mut gone, mut came) = (0, 0);
        let mut out = Vec::with_capacity(rows.len());
        for &n in rows {
            while self.gone.get(gone).is_some_and(|&g| g < n) {
                gone += 1;
            }
            if self.gone.get(gone) == Some(&n) {
                continue;
            }
            let stayed = n - gone;
            while self.came.get(came).is_some_and(|&above| above <= stayed) {
                came += 1;
            }
            out.push(stayed + came);
        }
        out
    }

    /// Whether lines left (a trim of the Live Window).
    pub fn trimmed(&self) -> bool {
        !self.gone.is_empty()
    }
}

impl Space {
    pub fn len(&self) -> usize {
        self.view.len()
    }

    /// The level of row `row`: 0 other, 1 warn, 2 error.
    pub fn level_at(&self, row: usize) -> u8 {
        self.levels.at(row)
    }

    /// (errors, warns) of the rows before row `n`.
    pub fn level_prefix(&self, n: usize) -> [u32; 2] {
        self.levels.prefix(n)
    }

    /// The rows in `stretches` equal stretches, with the errors and warns of each (the overview ruler's Level lane).
    /// Counted from the levels kept, not by reading rows, so any number of stretches costs the same.
    pub fn level_stretches(&self, stretches: usize) -> Vec<crate::space::reading::Bucket> {
        self.levels.buckets(stretches.max(1))
    }

    /// The same for this build and every build `appended` made from it by
    /// adding rows at the end: their rows are the same at the same places, a
    /// later one has more at the end. Another build (from scratch, another
    /// space, or one that merged lines in above the last row) has another.
    /// A reader that keeps something by row and sees another lineage works
    /// from scratch, or asks [`Space::rows_shared_with`].
    pub fn lineage(&self) -> u64 {
        self.lineage
    }

    /// How many of the first rows of a build of lineage `lineage` are this
    /// build's first rows: rows `..n` of the two hold the same lines. Every
    /// row kept by number below `n` stands; from `n` on they are to be worked
    /// out again. `n` may be past the rows that older build had (this build's
    /// length, for its own lineage), so take the lesser of `n` and the rows
    /// covered. `None`: nothing is known to be the same.
    pub fn rows_shared_with(&self, lineage: u64) -> Option<usize> {
        if lineage == self.lineage {
            return Some(self.len());
        }
        self.ancestors.iter().find(|(l, _)| *l == lineage).map(|&(_, n)| n)
    }

    pub fn is_empty(&self) -> bool {
        self.view.is_empty()
    }

    /// Whether the rows come from more than one file (the SOURCE column shows).
    pub fn is_merged(&self) -> bool {
        self.files.len() > 1 || self.files.iter().any(SpaceFile::has_row_sources)
    }

    /// Row `n`'s file (by place) and line in it.
    pub fn at(&self, n: usize) -> Option<(usize, usize)> {
        self.view.get(n)
    }

    /// Reads the rows and their Filter columns (blocking: the files' locks are
    /// held while `f` runs).
    pub fn with_rows<T>(&self, f: impl FnOnce(&BoundRows<'_>, &ViewIndexRead<'_>) -> T) -> T {
        let rows = self.view.bind(&self.parsed);
        let index = self.index.read(&self.view.rows);
        f(&rows, &index)
    }

    /// The name of row `n`'s file, from the view's rows: nothing is read.
    pub fn file_name(&self, n: usize) -> Option<&str> {
        let (f, line) = self.at(n)?;
        self.files.get(f).map(|f| f.source_name(line))
    }

    /// Row `n`'s file (its place in `files`) and line in that file (0-based).
    pub fn place(&self, n: usize) -> Option<(usize, usize)> {
        self.at(n)
    }

    /// The Gutter shows the lines' own numbers in their files: the Scope
    /// dropped lines of a file read as a whole, or a line is several rows, so
    /// a row is not its place in the list. Live files number the lines they hold (they are not).
    pub fn file_numbered(&self) -> bool {
        self.files.iter().any(|f| f.parsed.indexed.as_ref().is_some_and(|i| i.numbers_apart()))
    }

    /// Row `n`'s number in its file (1-based, the dropped lines counted) and
    /// how many lines the Scope dropped between it and the row above it of
    /// that file (the notch in the Gutter). `None` when its file is not read
    /// as a whole or the row is not there.
    pub fn numbering(&self, n: usize) -> Option<(usize, u64)> {
        let (f, pos) = self.at(n)?;
        let (number, gap) = self.files.get(f)?.parsed.indexed.as_ref()?.numbering(pos)?;
        // Between two rows of one file that follow each other there; above the
        // first row of a file, or after a row of another file, there is no notch.
        let follows = n > 0 && pos > 0 && self.at(n - 1) == Some((f, pos - 1));
        Some((number, if follows { gap } else { 0 }))
    }

    /// Which record of its line row `n` is, and of how many (1-based): "record 3 of 8". None for a
    /// row that is a whole line. With `numbering`, two rows of one file with one number are of one line.
    pub fn record_number(&self, n: usize) -> Option<(u32, u32)> {
        let (f, pos) = self.at(n)?;
        self.files.get(f)?.parsed.indexed.as_ref()?.record_number(pos)
    }

    /// Which resource and scope row `n` is under ([`crate::index::file::IndexedFile::record_under`]).
    pub fn record_under(&self, n: usize) -> Option<[Option<std::ops::Range<u64>>; 2]> {
        let (f, pos) = self.at(n)?;
        self.files.get(f)?.parsed.indexed.as_ref()?.record_under(pos)
    }

    /// The number of row `n`'s line in its file (1-based), as the Gutter and the agents give it.
    pub fn line_in_file(&self, n: usize) -> Option<usize> {
        self.numbering(n).map(|(number, _)| number).or_else(|| self.at(n).map(|(_, pos)| pos + 1))
    }

    /// "12", or "12, record 3 of 8" for a row that is a record of a line.
    pub fn line_label(&self, n: usize) -> Option<String> {
        let number = self.line_in_file(n)?;
        Some(match self.record_number(n) {
            Some((record, of)) => format!("{number}, record {record} of {of}"),
            None => number.to_string(),
        })
    }

    /// The row of line `line` of file `file` (1-based) that is record `record` of it
    /// ([`crate::index::file::IndexedFile::row_of_file_line`]).
    pub fn row_of_file_line(&self, file: usize, line: usize, record: Option<u32>) -> Option<usize> {
        let pos = match &self.files.get(file)?.parsed.indexed {
            Some(indexed) => indexed.row_of_file_line(line, record)?,
            None => line.checked_sub(1)?,
        };
        self.row_of(file, pos)
    }

    /// The place among its file's rows of the line that was at `pos` while each line was one row
    /// ([`crate::index::file::IndexedFile::row_of_unsplit`]); None when that cannot be told.
    pub fn row_of_unsplit(&self, file: usize, pos: usize) -> Option<usize> {
        match &self.files.get(file)?.parsed.indexed {
            Some(indexed) => indexed.row_of_unsplit(pos),
            None => Some(pos),
        }
    }

    /// The whole line row `n` is a record of ([`crate::index::file::IndexedFile::record_line`]; blocking).
    pub fn record_line(&self, n: usize) -> std::io::Result<Option<crate::index::records::RecordLine>> {
        let Some(indexed) = self.at(n).and_then(|(f, pos)| Some((self.files.get(f)?.parsed.indexed.as_ref()?, pos))) else { return Ok(None) };
        indexed.0.record_line(indexed.1)
    }

    /// Whether row `n` is a record `search` finds by its resource or scope only
    /// ([`crate::index::file::IndexedFile::found_by_resource`]; blocking).
    pub fn found_by_resource(&self, n: usize, search: &crate::search::Compiled) -> bool {
        let found = self.at(n).and_then(|(f, pos)| Some(self.files.get(f)?.parsed.indexed.as_ref()?.found_by_resource(pos, search)));
        found.unwrap_or(false)
    }

    /// The largest number the Gutter can show: the row count, or, when the
    /// Scope dropped lines ([`Self::file_numbered`]), a file's last line
    /// number if that is larger. Asks each file for its last line only.
    pub fn largest_number(&self) -> usize {
        let own = self.files.iter().filter_map(|f| f.parsed.indexed.as_ref()).filter(|i| i.numbers_apart());
        let last = own.filter_map(|i| i.numbering(i.len().checked_sub(1)?).map(|(number, _)| number)).max();
        self.len().max(last.unwrap_or(0))
    }

    /// What stays the same for row `n`'s line from one build of a Live Log
    /// Space to the next, while rows are merged in above it or older lines
    /// leave: its file's id and its place among every line that file held.
    /// The Main View keys its rows by it, so the line in view keeps its
    /// place on screen. A Static Log Space's is (the file's place, its line):
    /// its rows do not change, but a switch of Row Order moves them.
    pub fn row_key(&self, n: usize) -> Option<(u64, i64)> {
        let (f, line) = self.at(n)?;
        Some(match self.files.get(f)?.row_key {
            Some((uid, first)) => (uid, first + line as i64),
            None => (f as u64, line as i64),
        })
    }

    /// Where the rows of `before`, an older build of this Live Log Space, are in this one. `None`
    /// when this is not that build with lines gone from the start of its files and new ones at their
    /// ends (other files, another Row Order, older lines loaded). Costs the rows of `before` down to
    /// the last one that left, and those of this build up to the first new one,
    /// and both up from the end to a line of each file.
    pub fn rows_moved(&self, before: &Space) -> Option<Moved> {
        if self.files.len() != before.files.len() {
            return None;
        }
        // Of each file: how many of its first lines left, and the place of its first new line.
        let mut ends = Vec::with_capacity(self.files.len());
        for (old, new) in before.files.iter().zip(&self.files) {
            let ((was, from), (is, to)) = (old.row_key?, new.row_key?);
            if was != is || to < from {
                return None;
            }
            ends.push(((to - from) as usize, 0));
        }
        // How many lines each file had then: from the rows, since builds share the file, which grew.
        let mut had: Vec<Option<usize>> = before.files.iter().map(|f| (f.line_count() == 0).then_some(0)).collect();
        for n in (0..before.len()).rev() {
            if had.iter().all(Option::is_some) {
                break;
            }
            let (f, line) = before.at(n)?;
            had[f].get_or_insert(line + 1);
        }
        for (end, had) in ends.iter_mut().zip(had) {
            let had = had.unwrap_or(0);
            *end = (end.0.min(had), had - end.0.min(had));
        }
        let left: usize = ends.iter().map(|e| e.0).sum();
        let stayed = before.len().checked_sub(left).filter(|&n| n > 0)?;
        let new = self.len().checked_sub(stayed)?;
        let mut gone = Vec::with_capacity(left);
        for n in 0..before.len() {
            if gone.len() == left {
                break;
            }
            if before.at(n).is_some_and(|(f, line)| line < ends[f].0) {
                gone.push(n);
            }
        }
        let mut came = Vec::with_capacity(new);
        for n in (0..self.len()).rev() {
            if came.len() == new {
                break;
            }
            if self.at(n).is_some_and(|(f, line)| line >= ends[f].1) {
                // The new rows above it are those not met yet.
                came.push(n.checked_sub(new - came.len() - 1)?);
            }
        }
        if gone.len() != left || came.len() != new {
            return None;
        }
        came.reverse();
        let moved = Moved { gone, came };
        // A few rows are where this says, against another order of the same lines.
        let len = before.len();
        let step = (len / 16).max(1);
        let same = |n: usize| moved.now_at(n).is_none_or(|to| before.row_key(n) == self.row_key(to));
        (same(len - 1) && (0..len).step_by(step).all(same)).then_some(moved)
    }

    /// Rows `from..from + count`, parsed (time, level, tag, message, source).
    pub fn parsed(&self, from: usize, count: usize) -> Vec<ParsedRow> {
        #[cfg(any(test, feature = "testing"))]
        crate::space::probe::parsed();
        let to = (from + count).min(self.len());
        let places: Vec<Option<(usize, usize)>> = (from..to).map(|n| self.at(n)).collect();
        let mut out = Vec::with_capacity(places.len());
        let mut i = 0;
        while i < places.len() {
            let Some((f, line)) = places[i] else {
                out.push(ParsedRow::default());
                i += 1;
                continue;
            };
            // The rows that follow on in the same file: read in one go
            // (`entries_in`: only these lines, not the 256 around a line).
            let run = places[i..].iter().enumerate().take_while(|(k, p)| **p == Some((f, line + k))).count();
            let file = &self.files[f];
            for (k, e) in file.parsed.entries_in(line..line + run).into_iter().enumerate() {
                let source = file.source_of(line + k);
                out.push(match e {
                    Some(e) => ParsedRow::of(&e, source),
                    None => ParsedRow { source, ..ParsedRow::default() },
                });
            }
            i += run;
        }
        out
    }

    /// Row `n`'s own time (µs, `None` when it has none of its own) and
    /// whether it is a Continuation Line, from the Line Index: nothing is read.
    /// The time is the adjusted one: the time in the file plus its file's Clock Offset.
    pub fn row_time(&self, n: usize) -> Option<(Option<i64>, bool)> {
        use crate::index::meta::flags::OWN_TS;
        let (f, line) = self.at(n)?;
        let m = self.files.get(f)?.parsed.indexed.as_ref()?.meta(line)?;
        let own = (m.has_time() && m.flags & OWN_TS != 0).then_some(m.ts_us.saturating_add(self.offset_of(f)));
        Some((own, m.parent_dist > 0))
    }

    /// Row `n`'s level as the Line Index has it: nothing is read.
    pub fn row_level(&self, n: usize) -> Option<crate::model::LogLevel> {
        let (f, line) = self.at(n)?;
        Some(self.files.get(f)?.parsed.indexed.as_ref()?.meta(line)?.level())
    }

    /// Row `n`'s text as stored, not copied (what Search matches).
    pub fn line_text(&self, n: usize) -> Option<crate::text::Text> {
        let (f, line) = self.at(n)?;
        self.files[f].parsed.line(line)
    }

    /// Row `n`'s text as stored, and the name of its file.
    pub fn raw(&self, n: usize) -> Option<(String, String)> {
        #[cfg(any(test, feature = "testing"))]
        crate::space::probe::raw();
        let (f, line) = self.at(n)?;
        let file = &self.files[f];
        Some((file.parsed.line(line).map(|t| t.to_string()).unwrap_or_default(), file.source_name(line).to_string()))
    }

    /// The first row whose clock is at or after `target` (ms since midnight),
    /// and its time cell; rows without a time are passed over (blocking).
    /// A clock has no date: in a file of several days it is the first row at
    /// or after it from the top, so in the first day that reaches it.
    ///
    /// Found by halves over the Line Index's timestamps (rows are in time
    /// order), day by day; the row found is then read and its clock checked
    /// against its timestamp. When they differ (a time with a zone, no Line
    /// Index), the rows are read from the top instead.
    ///
    /// When the rows are not in time order (`in_time_order`) there is no
    /// halving: the rows are read from the top, and the first at or after
    /// `target` is the answer, a Late Line among them.
    pub fn first_at_or_after(&self, target: u64) -> Option<(usize, String)> {
        if !self.in_time_order() {
            return self.first_at_or_after_by_reading(target);
        }
        match self.first_at_or_after_by_index(target) {
            Some(Some(found)) => Some(found),
            Some(None) => None,
            None => self.first_at_or_after_by_reading(target),
        }
    }

    /// [`Self::first_at_or_after`] from the Line Index: `None` when it cannot
    /// say (a row without a Line Index, a clock that is not its timestamp's).
    pub(super) fn first_at_or_after_by_index(&self, target: u64) -> Option<Option<(usize, String)>> {
        use crate::index::meta::{NO_TIME, flags::OWN_TS};
        const DAY_US: i64 = 86_400_000_000;
        let len = self.len();
        // Row `n`'s timestamp, own or taken (None: no Line Index).
        // Adjusted by its file's Clock Offset (a row with no time stays so).
        let ts = |n: usize| -> Option<i64> {
            let (f, line) = self.at(n)?;
            let t = self.files.get(f)?.parsed.indexed.as_ref()?.meta(line)?.ts_us;
            Some(if t == NO_TIME { t } else { t.saturating_add(self.offset_of(f)) })
        };
        let own = |n: usize| -> Option<bool> {
            let (f, line) = self.at(n)?;
            let m = self.files.get(f)?.parsed.indexed.as_ref()?.meta(line)?;
            Some(m.has_time() && m.flags & OWN_TS != 0)
        };
        // The first row at or after `at` (µs) that has a time of its own.
        // A row with no time (NO_TIME) is of a file with no timestamp at all
        // (a file's lines before its first time take that time): the merge
        // puts those rows after every timed row, so they count as after
        // any time and nothing past the first of them is looked at.
        let first_from = |at: i64| -> Option<Option<usize>> {
            let (mut lo, mut hi) = (0, len);
            while lo < hi {
                let mid = lo + (hi - lo) / 2;
                let t = ts(mid)?;
                if t != NO_TIME && t < at { lo = mid + 1 } else { hi = mid }
            }
            for n in lo..len {
                if ts(n)? == NO_TIME {
                    return Some(None);
                }
                if own(n)? {
                    return Some(Some(n));
                }
            }
            Some(None)
        };
        let target_us = target as i64 * 1000;
        let mut at = i64::MIN + 1;
        loop {
            let Some(n) = first_from(at)? else { return Some(None) };
            let t = ts(n)?;
            let day = t.div_euclid(DAY_US);
            let wanted = day * DAY_US + target_us;
            if t < wanted {
                // Not yet in this row's day: look later in it (or the next day).
                at = wanted;
                continue;
            }
            // Check the row found: its clock is its timestamp's (as in the
            // file: the time the row shows is not adjusted by the Clock Offset).
            let row = self.parsed(n, 1).pop()?;
            let clock = clock_ms(row.time())?;
            let in_file = t.saturating_sub(self.offset_us(self.at(n)?.0));
            if clock as i64 != in_file.div_euclid(1000).rem_euclid(DAY_US / 1000) {
                return None;
            }
            return Some(Some((n, row.time().to_string())));
        }
    }

    /// [`Self::first_at_or_after`] by reading the rows from the top.
    pub(super) fn first_at_or_after_by_reading(&self, target: u64) -> Option<(usize, String)> {
        const CHUNK: usize = 4096;
        let mut from = 0;
        while from < self.len() {
            let rows = self.parsed(from, CHUNK);
            // The clock the row shows, moved by its file's Clock Offset.
            let clock_at = |i: usize, r: &ParsedRow| {
                let off_ms = self.offset_us(self.at(from + i)?.0).div_euclid(1000);
                let c = clock_ms(r.time())?;
                Some(if off_ms == 0 { c } else { (c as i64 + off_ms).rem_euclid(86_400_000) as u64 })
            };
            if let Some(i) = rows.iter().enumerate().position(|(i, r)| clock_at(i, r).is_some_and(|t| t >= target)) {
                return Some((from + i, rows[i].time().to_string()));
            }
            from += rows.len().max(1);
        }
        None
    }
}
