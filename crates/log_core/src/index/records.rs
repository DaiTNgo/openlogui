//! Lines that are several rows: an OTLP line of at least two records is a row for each of them (`otlp-records`).
//!
//! A row is a stretch of the file, as a line is. A record's row goes from its first byte to where the next record
//! of the line starts, the last one's to the end of the line; what comes before the first record (`{"resourceLogs":
//! [{"resource":…`) counts to the row above, as lines the Scope dropped do (`LineIndex::skip`). So the rows follow
//! each other in `LineIndex`, and a row's text ends where its JSON does ([`row_text`]). `LineMeta::record` says
//! which rows are records; the [`RecordTable`] says which line they are of.

use super::cache::bin::{Bad, Read, Reader, Writer};
use super::file::IndexedFile;
use super::line_index::line_text;
use crate::log_format::CompiledFormat;
use crate::parser::otlp_line::{self, Record};
use std::borrow::Cow;
use std::ops::Range;

/// The text of a row whose bytes are `bytes`: a record's JSON, or a line without its line break.
pub(crate) fn row_text(bytes: &[u8], record: bool) -> &[u8] {
    if record { &bytes[..crate::parser::text::container_end(bytes, 0)] } else { line_text(bytes) }
}

/// The records of the OTLP line `text`, however many; with at least two each is a row of its own. A line that is not
/// UTF-8 (its `text` was made up) is no JSON; one the template of `format` reads is that format's. One the template
/// does not match is read by Auto-detect, so it is split: a `*.jsonl` file opens with the JSON Lines format.
pub(crate) fn read<'a>(text: &'a Cow<'_, str>, format: Option<&CompiledFormat>) -> Option<Vec<Record<'a>>> {
    let Cow::Borrowed(line) = text else { return None };
    read_line(line, format)
}

/// The records of a line known to be UTF-8, when each is a row of its own.
pub(crate) fn split_line<'a>(line: &'a str, format: Option<&CompiledFormat>) -> Option<Vec<Record<'a>>> {
    read_line(line, format).filter(|r| r.len() > 1)
}

fn read_line<'a>(line: &'a str, format: Option<&CompiledFormat>) -> Option<Vec<Record<'a>>> {
    if !crate::telemetry::otlp::is_otlp_first_line(line) || format.is_some_and(|f| f.read(line).is_some()) {
        return None;
    }
    otlp_line::records(line.trim())
}

/// Where the parts of a split line start in it: `text` is the line, `len` its bytes with its line break. The bytes
/// before the first record, and the bytes of each record's row.
pub(crate) fn stretches(text: &str, records: &[Record], len: u64) -> (u64, Vec<u64>) {
    let starts: Vec<u64> = records.iter().map(|r| (r.text.as_ptr() as usize - text.as_ptr() as usize) as u64).collect();
    let ends = starts.iter().skip(1).copied().chain([len]);
    (starts.first().copied().unwrap_or(len), starts.iter().zip(ends).map(|(start, end)| end - start).collect())
}

/// What a Record Row is called, in its Gutter's label and in the Inspector: "Line 4, record 2 of 7". `record` and
/// `of` are those of [`IndexedFile::record_number`].
pub fn record_said(line: usize, record: u32, of: u32) -> String {
    format!("Line {line}, record {record} of {of}")
}

/// Records of a line, one after the other, under one resource and scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RecordRun {
    /// Their places in the line (0-based): `first..end`.
    first: u32,
    end: u32,
    /// Where the JSON of the resource and of the scope is, `(start, end)` from the line's start; empty for none.
    texts: [(u32, u32); 2],
}

/// The runs of the records of the line `text`; those under no resource and no scope are in none.
pub(crate) fn runs(text: &str, records: &[Record]) -> Vec<RecordRun> {
    let at = |part: Option<&str>| {
        part.map_or((0, 0), |p| {
            let start = p.as_ptr() as usize - text.as_ptr() as usize;
            (start as u32, (start + p.len()) as u32)
        })
    };
    let mut out: Vec<RecordRun> = Vec::new();
    for (place, r) in (0u32..).zip(records) {
        let texts = [at(r.resource), at(r.scope)];
        if texts == [(0, 0); 2] {
            continue;
        }
        match out.last_mut() {
            Some(run) if run.texts == texts && run.end == place => run.end += 1,
            _ => out.push(RecordRun { first: place, end: place + 1, texts }),
        }
    }
    out.shrink_to_fit();
    out
}

/// Rows of a block under one resource and scope, and where the texts of those are in the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Under {
    /// Counted from the block's first row.
    pub(crate) rows: Range<usize>,
    pub(crate) texts: [Option<Range<u64>>; 2],
}

/// A line that is several rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitLine {
    /// Its first row.
    pub row: usize,
    /// Its rows: fewer than its records when the Scope dropped some.
    pub rows: usize,
    /// Where the line starts in the file, and its bytes with its line break.
    pub start: u64,
    pub len: u64,
    /// The records it holds.
    pub records: u32,
    /// The place in the line (0-based) of each row's record; empty when every record is a row.
    pub(crate) kept: Vec<u32>,
    /// Its records by the resource and scope they are under, in order.
    pub(crate) runs: Vec<RecordRun>,
    /// Rows above it beyond one for each line.
    pub(super) extra: usize,
}

impl SplitLine {
    /// `kept`: the place in the line of the records that are rows, ascending, at least one.
    pub(crate) fn new(row: usize, start: u64, len: u64, records: u32, kept: Vec<u32>, runs: Vec<RecordRun>) -> Self {
        let rows = kept.len();
        Self { row, rows, start, len, records, kept: if rows == records as usize { Vec::new() } else { kept }, runs, extra: 0 }
    }

    /// The place in the line (1-based) of the record that is row `row`.
    pub fn record_of(&self, row: usize) -> u32 {
        let at = row - self.row;
        self.kept.get(at).copied().unwrap_or(at as u32) + 1
    }
}

/// The lines of a file that are several rows, in order; empty for a file with none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordTable {
    lines: Vec<SplitLine>,
}

impl RecordTable {
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Whether every record of every split line is a row: the Scope dropped none.
    pub(super) fn all_kept(&self) -> bool {
        self.lines.iter().all(|l| l.rows == l.records as usize)
    }

    /// Add a line after those there are.
    pub(crate) fn push(&mut self, mut line: SplitLine) {
        line.extra = self.total();
        self.lines.push(line);
    }

    /// Rows beyond one for each line, in the whole file.
    pub(crate) fn total(&self) -> usize {
        self.lines.last().map_or(0, |l| l.extra + l.rows - 1)
    }

    /// The line row `row` is a record of.
    pub fn of_row(&self, row: usize) -> Option<&SplitLine> {
        self.above(row).filter(|l| row < l.row + l.rows)
    }

    /// The runs of rows `from..to` that are under a resource or a scope, in order.
    pub(crate) fn under(&self, from: usize, to: usize) -> Vec<Under> {
        let mut out = Vec::new();
        let first = self.lines.partition_point(|l| l.row + l.rows <= from);
        for l in self.lines[first..].iter().take_while(|l| l.row < to) {
            // The first row of the records from place `place` on.
            let row = |place: u32| l.row + if l.kept.is_empty() { place as usize } else { l.kept.partition_point(|&k| k < place) };
            for run in &l.runs {
                let (a, b) = (row(run.first).max(from), row(run.end).min(to));
                if a < b {
                    let texts = run.texts.map(|(start, end)| (end > start).then(|| l.start + u64::from(start)..l.start + u64::from(end)));
                    out.push(Under { rows: a - from..b - from, texts });
                }
            }
        }
        out
    }

    /// The last split line that starts at row `row` or above.
    fn above(&self, row: usize) -> Option<&SplitLine> {
        self.lines[..self.lines.partition_point(|l| l.row <= row)].last()
    }

    /// Rows up to row `row` beyond one for each line: a row's line is that many above its place in the rows.
    pub(crate) fn extra(&self, row: usize) -> usize {
        self.above(row).map_or(0, |l| l.extra + (row - l.row).min(l.rows - 1))
    }

    /// The first row of line `line` (0-based, of the lines that have rows).
    pub(crate) fn row_of_line(&self, line: usize) -> usize {
        match self.lines[..self.lines.partition_point(|l| l.row - l.extra <= line)].last() {
            Some(l) if l.row - l.extra == line => l.row,
            Some(l) => line + l.extra + l.rows - 1,
            None => line,
        }
    }

    /// Take the last split line back.
    pub(super) fn pop(&mut self) {
        self.lines.pop();
    }

    /// The table without the first `rows` rows, which are whole lines, `bytes` bytes of the file.
    pub(super) fn without_first(&self, rows: usize, bytes: u64) -> Self {
        let mut out = Self::default();
        for l in &self.lines[self.lines.partition_point(|l| l.row < rows)..] {
            out.push(SplitLine { row: l.row - rows, start: l.start - bytes, ..l.clone() });
        }
        out
    }

    pub(super) fn shrink_to_fit(&mut self) {
        self.lines.shrink_to_fit();
    }

    pub(super) fn heap_bytes(&self) -> usize {
        self.lines.capacity() * std::mem::size_of::<SplitLine>() + self.lines.iter().map(|l| l.kept.capacity() * 4 + l.runs.capacity() * std::mem::size_of::<RecordRun>()).sum::<usize>()
    }

    pub(crate) fn save(&self, w: &mut Writer) {
        w.seq(self.lines.iter(), |w, l| {
            w.usize(l.row);
            w.usize(l.rows);
            w.u64(l.start);
            w.u64(l.len);
            w.u32(l.records);
            w.u32s(&l.kept);
            w.seq(l.runs.iter(), |w, run| {
                for n in [run.first, run.end, run.texts[0].0, run.texts[0].1, run.texts[1].0, run.texts[1].1] {
                    w.u32(n);
                }
            });
        });
    }

    pub(crate) fn load(r: &mut Reader) -> Read<Self> {
        let mut out = Self::default();
        let lines = r.seq(|r| {
            Ok(SplitLine {
                row: r.usize()?,
                rows: r.usize()?,
                start: r.u64()?,
                len: r.u64()?,
                records: r.u32()?,
                kept: r.u32s()?,
                runs: r.seq(|r| Ok(RecordRun { first: r.u32()?, end: r.u32()?, texts: [(r.u32()?, r.u32()?), (r.u32()?, r.u32()?)] }))?,
                extra: 0,
            })
        })?;
        for l in lines {
            let follows = out.lines.last().is_none_or(|a| a.row + a.rows <= l.row);
            let whole = l.rows > 0 && l.rows <= l.records as usize && if l.kept.is_empty() { l.rows == l.records as usize } else { l.kept.len() == l.rows };
            if !follows || !whole {
                return Err(Bad("split lines do not hold together".into()));
            }
            out.push(l);
        }
        Ok(out)
    }
}

/// The whole line of a row that is a record: what the row's text leaves out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordLine {
    /// The line without its line break.
    pub text: String,
    /// The place of the row's record in the line (0-based), of `records`.
    pub place: u32,
    pub records: u32,
    /// The record, and the JSON of the resource and scope it is under, in `text`.
    pub record: Range<usize>,
    pub resource: Option<Range<usize>>,
    pub scope: Option<Range<usize>>,
}

impl RecordLine {
    /// Of record `place` of the line `text`; None when the line no longer holds it.
    pub(crate) fn of(text: String, place: u32) -> Option<Self> {
        let found = otlp_line::several(&text)?;
        let r = found.get(place as usize)?;
        let range = |part: &str| {
            let start = part.as_ptr() as usize - text.as_ptr() as usize;
            start..start + part.len()
        };
        let (records, record, resource, scope) = (found.len() as u32, range(r.text), r.resource.map(range), r.scope.map(range));
        Some(Self { records, place, record, resource, scope, text })
    }
}

/// A whole line of a file, for a reading that takes lines whole (the Telemetry Model).
#[derive(Debug)]
pub struct WholeLine<'a> {
    /// Its first row.
    pub row: usize,
    /// The line, without its line break.
    pub text: &'a str,
    /// For a line whose records are rows: the row of each record, by its place in the line; None for one the
    /// Scope dropped. Empty for a line that is one row.
    pub records: &'a [Option<u64>],
}

impl RecordTable {
    /// The split lines whose first row is in `rows`.
    fn among(&self, rows: Range<usize>) -> &[SplitLine] {
        let at = |row: usize| self.lines.partition_point(|l| l.row < row);
        &self.lines[at(rows.start)..at(rows.end)]
    }
}

impl IndexedFile {
    /// The lines rows `rows` are of, each once and whole, given to `each` in order: a line is not cut at either end
    /// of `rows`, and they are read from the file in one read. Returns the row after the last line given;
    /// `rows.start` when there is none (past the end, or the file no longer has them).
    pub fn whole_lines(&self, rows: Range<usize>, each: &mut dyn FnMut(WholeLine)) -> usize {
        let got = {
            let data = self.indexed.data.read();
            let file = &data.file;
            let mut end = rows.end.min(file.len());
            if rows.start >= end {
                return rows.start;
            }
            if let Some(l) = file.records.of_row(end - 1) {
                end = l.row + l.rows;
            }
            let start = file.records.of_row(rows.start).map_or(rows.start, |l| l.row);
            let got = file.row_spans(start, end).map(|spans| {
                let split = file.records.among(start..start + spans.lens.len()).to_vec();
                (start, spans, split)
            });
            got
        };
        let Some((start, spans, split)) = got else { return rows.start };
        // A split line starts before its first row: those bytes count to the row above.
        let from = split.first().map_or(spans.offset, |l| l.start.min(spans.offset));
        let Ok(len) = spans.bytes() else { return rows.start };
        let Ok(bytes) = self.source.read_range(from, (spans.offset - from) as usize + len) else { return rows.start };
        let end = start + spans.lens.len();
        let mut split = split.iter().peekable();
        let (mut row, mut at) = (start, (spans.offset - from) as usize);
        while row < end {
            if let Some(l) = split.next_if(|l| l.row == row) {
                let line_at = (l.start - from) as usize;
                let Some(line) = bytes.get(line_at..line_at + l.len as usize) else { break };
                let mut records = vec![None; l.records as usize];
                for r in l.row..l.row + l.rows {
                    if let Some(place) = records.get_mut(l.record_of(r) as usize - 1) {
                        *place = Some(r as u64);
                    }
                }
                each(WholeLine { row, text: &String::from_utf8_lossy(line_text(line)), records: &records });
                at += spans.lens[row - start..row - start + l.rows].iter().sum::<u64>() as usize;
                row += l.rows;
            } else {
                let i = row - start;
                let Some(line) = bytes.get(at..at + spans.lens[i] as usize) else { break };
                each(WholeLine { row, text: &String::from_utf8_lossy(spans.text(i, line)), records: &[] });
                at += line.len();
                row += 1;
            }
        }
        row
    }
}
