//! Reading files through a Line Index (openspec change `line-offset-index`):
//! the app keeps where each line is and a few bytes of metadata per line,
//! and reads a line's text again from its `ByteSource` when it is shown.

pub mod arrival;
pub mod cache;
pub mod encoding;
pub mod fast;
pub mod file;
pub mod handles;
pub mod indexing;
pub mod line_index;
pub(crate) mod line_test;
pub mod meta;
pub mod kept_records;
pub mod records;
#[cfg(test)]
mod records_tests;
pub mod scan;
#[cfg(test)]
mod scoped_tests;
pub mod source;
pub mod tail;
pub mod view_rows;

pub use handles::HandleBudget;
pub(crate) use line_index::LineIndex;
pub(crate) use meta::{MetaTable, RawMeta};
pub(crate) use indexing::Indexed;
pub use source::{BytesSource, ChainSource, DiskSource, ByteSource};

use crate::log_format::CompiledFormat;
use crate::model::LogEntry;
use crate::parser::otlp_line::{Record, RecordKind};
use crate::parser::text::{LineParser, otlp_event, parse_line_with, record_event};
use std::borrow::Cow;
use std::io;
use std::ops::Range;

/// Bytes read from a source at a time while indexing it.
const READ_BLOCK: usize = 4 << 20;

/// Where lines the Scope did not keep were: for each run of dropped lines,
/// the row of the kept line after it and how many were dropped up to there,
/// so a row's number in its file is `row + 1 + before(row)`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SkipTable {
    /// (row, lines dropped before it, all runs up to it), rows ascending.
    runs: Vec<(usize, u64)>,
}

impl SkipTable {
    /// `lines` lines were dropped just before row `row`.
    pub(crate) fn add(&mut self, row: usize, lines: u64) {
        if lines == 0 {
            return;
        }
        let total = self.total() + lines;
        match self.runs.last_mut() {
            Some(last) if last.0 == row => last.1 = total,
            _ => self.runs.push((row, total)),
        }
    }

    /// Forget the runs after row `row` (rows from it on were taken back).
    pub(crate) fn retain_through(&mut self, row: usize) {
        self.runs.retain(|&(r, _)| r <= row);
    }

    /// Lines dropped before row `row` and above it.
    pub fn before(&self, row: usize) -> u64 {
        let at = self.runs.partition_point(|&(r, _)| r <= row);
        at.checked_sub(1).map_or(0, |i| self.runs[i].1)
    }

    /// Lines dropped in all.
    pub fn total(&self) -> u64 {
        self.runs.last().map_or(0, |&(_, t)| t)
    }

    /// The lines dropped between row `row - 1` and row `row`.
    pub fn gap_before(&self, row: usize) -> u64 {
        self.before(row) - row.checked_sub(1).map_or(0, |r| self.before(r))
    }

    pub fn is_empty(&self) -> bool {
        self.runs.is_empty()
    }

    fn heap_bytes(&self) -> usize {
        self.runs.capacity() * std::mem::size_of::<(usize, u64)>()
    }

    pub(crate) fn save(&self, w: &mut cache::bin::Writer) {
        let rows: Vec<u64> = self.runs.iter().map(|&(r, _)| r as u64).collect();
        let totals: Vec<u64> = self.runs.iter().map(|&(_, t)| t).collect();
        w.u64s(&rows);
        w.u64s(&totals);
    }

    pub(crate) fn load(r: &mut cache::bin::Reader) -> cache::bin::Read<Self> {
        let (rows, totals) = (r.u64s()?, r.u64s()?);
        let ordered = rows.windows(2).all(|w| w[0] < w[1]) && totals.windows(2).all(|w| w[0] < w[1]);
        if rows.len() != totals.len() || !ordered {
            return Err(cache::bin::Bad("skipped lines do not hold together".into()));
        }
        Ok(Self { runs: rows.into_iter().map(|r| r as usize).zip(totals).collect() })
    }
}

/// A file's Line Index and the metadata of its lines.
#[derive(Debug, Clone, Default)]
pub struct FileIndex {
    pub lines: LineIndex,
    pub meta: MetaTable,
    /// The lines the Scope dropped; empty when it keeps every line.
    pub skips: SkipTable,
    /// The lines that are several rows; empty for a file with none.
    pub records: records::RecordTable,
}

/// Rows of a file as bytes: where they are, and what ends the text of each.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RowSpans {
    /// Where the first row starts in the file.
    pub(crate) offset: u64,
    /// The bytes of each row, its line break included.
    pub(crate) lens: Vec<u64>,
    /// Whether each row is a record (`LineMeta::record`); empty when none is.
    pub(crate) records: Vec<bool>,
}

impl RowSpans {
    /// The bytes of all the rows.
    pub(crate) fn bytes(&self) -> io::Result<usize> {
        usize::try_from(self.lens.iter().sum::<u64>()).map_err(io::Error::other)
    }

    /// The text of row `i` of them, whose bytes are `bytes`.
    pub(crate) fn text<'a>(&self, i: usize, bytes: &'a [u8]) -> &'a [u8] {
        records::row_text(bytes, self.records.get(i).copied().unwrap_or(false))
    }

    /// The text of each row in `data`, the bytes read of all of them; ends early where `data` does.
    pub(crate) fn texts<'a>(&'a self, data: &'a [u8]) -> impl Iterator<Item = Cow<'a, str>> {
        let mut at = 0;
        self.lens.iter().enumerate().map_while(move |(i, &len)| {
            let bytes = data.get(at..at + len as usize)?;
            at += len as usize;
            Some(String::from_utf8_lossy(self.text(i, bytes)))
        })
    }
}

impl FileIndex {
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Add the next line, its bytes with its line break: a row, or one for each of its records.
    fn push_line(&mut self, bytes: &[u8], format: Option<&CompiledFormat>) {
        let text = String::from_utf8_lossy(line_index::line_text(bytes));
        let read = records::read(&text, format);
        let Some(records) = read.as_ref().filter(|r| r.len() > 1) else {
            self.lines.push(bytes.len() as u64);
            self.meta.push(raw_meta(&text, read.as_deref(), format));
            return;
        };
        let (head, lens) = records::stretches(&text, records, bytes.len() as u64);
        let count = records.len() as u32;
        let runs = records::runs(&text, records);
        self.records.push(records::SplitLine::new(self.len(), self.lines.end(), bytes.len() as u64, count, (0..count).collect(), runs));
        self.lines.skip(head);
        for (record, len) in records.iter().zip(lens) {
            self.lines.push(len);
            self.meta.push(RawMeta { record: Some(record.kind), ..RawMeta::of_entry(&record_event(0, record).into_entry()) });
        }
    }

    /// Where rows `from..to` are, for their bytes to be read. `None` when there is no such row.
    pub(crate) fn row_spans(&self, from: usize, to: usize) -> Option<RowSpans> {
        let (offset, lens) = self.lines.spans(from, to)?;
        let records = if self.records.is_empty() {
            Vec::new()
        } else {
            (from..from + lens.len()).map(|n| self.meta.get(n).is_some_and(|m| m.record().is_some())).collect()
        };
        Some(RowSpans { offset, lens, records })
    }

    /// `lines` lines, `bytes` bytes of the file, were not kept: they come
    /// before the next row.
    pub(crate) fn skip(&mut self, bytes: u64, lines: u64) {
        self.lines.skip(bytes);
        self.skips.add(self.len(), lines);
    }

    /// The number of row `row`'s line in its file (1-based): the records of a line share it.
    pub fn file_line(&self, row: usize) -> u64 {
        (row as i64 + 1 + self.shift(row)) as u64
    }

    /// How far row `row`'s line is from its place in the rows: the lines the Scope dropped above it, less the rows
    /// that are not the first of their line.
    pub(crate) fn shift(&self, row: usize) -> i64 {
        self.skips.before(row) as i64 - self.records.extra(row) as i64
    }

    /// The lines the rows are of.
    pub(crate) fn held_lines(&self) -> usize {
        self.len() - self.records.total()
    }

    /// The line row `row` is of, 0-based among [`Self::held_lines`].
    pub(crate) fn held_line_of(&self, row: usize) -> usize {
        row - self.records.extra(row)
    }

    /// The index without its first `k` rows, which are whole lines; the Scope dropped none.
    pub(crate) fn without_first(&self, k: usize) -> Self {
        let first = self.lines.span(k).map_or(self.lines.end(), |(start, _)| start);
        // A line of several records starts before its first row.
        let start = self.records.of_row(k).map_or(first, |l| l.start);
        Self { lines: self.lines.without_first(k, first - start), meta: self.meta.without_first(k), skips: SkipTable::default(), records: self.records.without_first(k, start) }
    }

    /// Whether a row's line is not its place in the rows, anywhere in the file.
    pub(crate) fn shifted(&self) -> bool {
        !self.skips.is_empty() || !self.records.is_empty()
    }

    fn shrink_to_fit(&mut self) {
        self.lines.shrink_to_fit();
        self.meta.shrink_to_fit();
        self.skips.runs.shrink_to_fit();
        self.records.shrink_to_fit();
    }

    pub fn heap_bytes(&self) -> usize {
        self.lines.heap_bytes() + self.meta.heap_bytes() + self.skips.heap_bytes() + self.records.heap_bytes()
    }
}

/// What a line's text says of itself, read as the app's parser reads it.
/// `records` are those of an OTLP line, when they were read.
fn raw_meta(line: &Cow<'_, str>, records: Option<&[Record]>, format: Option<&CompiledFormat>) -> RawMeta {
    let event = match records {
        Some(records) => otlp_event(0, records, line),
        None => parse_line_with(0, line, format),
    };
    let entry = event.into_entry();
    RawMeta { not_utf8: matches!(line, Cow::Owned(_)), ..RawMeta::of_entry(&entry) }
}

/// Index every line of `source`, in order, on this thread. The background
/// pipeline (Indexing) gives the same index faster; this is what it is
/// checked against.
pub fn index_source(source: &dyn ByteSource, format: Option<&CompiledFormat>) -> io::Result<FileIndex> {
    let mut index = FileIndex::default();
    let mut carry: Vec<u8> = Vec::new();
    let mut offset = 0u64;
    // As Indexing reads it: a UTF-16 file has no lines, and the first line
    // starts after a UTF-8 byte order mark.
    let head = source.read_range(0, 3)?;
    if encoding::is_utf16(&head) {
        source.release();
        return Ok(index);
    }
    let bom = encoding::utf8_bom_len(&head) as u64;
    if bom > 0 {
        index.lines.skip_start(bom);
        offset = bom;
    }
    loop {
        let mut buf = std::mem::take(&mut carry);
        let have = buf.len();
        buf.resize(have + READ_BLOCK, 0);
        let got = source.read_at(offset, &mut buf[have..])?;
        offset += got as u64;
        buf.truncate(have + got);
        let eof = got < READ_BLOCK;
        let whole = if eof {
            buf.len()
        } else {
            memchr::memrchr(b'\n', &buf).map_or(0, |at| at + 1)
        };
        carry = buf.split_off(whole);
        for line in line_index::split_lines(&buf) {
            index.push_line(line, format);
        }
        if eof {
            break;
        }
    }
    source.release();
    index.shrink_to_fit();
    Ok(index)
}

/// The text of rows `lines` (0-based), read from `source` in one read,
/// without their line breaks. Fails when the source no longer has all of
/// them (the file shrank).
pub fn read_lines(source: &dyn ByteSource, index: &FileIndex, lines: Range<usize>) -> io::Result<Vec<String>> {
    let Some(rows) = index.row_spans(lines.start, lines.end) else {
        return Ok(Vec::new());
    };
    let want = rows.bytes()?;
    let data = source.read_range(rows.offset, want)?;
    if data.len() < want {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the file no longer has these lines"));
    }
    Ok(rows.texts(&data).map(Cow::into_owned).collect())
}

/// Lines `lines` (0-based) parsed again into entries with `parser`, as
/// they were read when the whole file was parsed: the same line numbers,
/// and a Continuation Line at the top keeps its Parent Line above.
pub fn read_entries(
    source: &dyn ByteSource,
    index: &FileIndex,
    lines: Range<usize>,
    parser: &mut LineParser,
) -> io::Result<Vec<LogEntry>> {
    let Some(block) = Block::of(index, lines) else { return Ok(Vec::new()) };
    block.read(source, parser)
}

/// What reading a run of lines needs from a file's index, taken under its
/// lock so the bytes are read and parsed with no lock held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Block {
    /// The first line, 0-based.
    pub(crate) first: usize,
    /// Where the first line starts in the file.
    pub(crate) offset: u64,
    /// The length of each line, its line break included.
    pub(crate) lens: Vec<u64>,
    /// The Parent Line (1-based) of a Continuation Line at the top.
    parent: Option<usize>,
    /// `FileIndex::shift` of each row (empty: 0 for all), and of the Parent
    /// Line of the row at the top.
    shifts: Vec<i64>,
    parent_shift: i64,
    /// What record each row is (empty: none is one).
    records: Vec<Option<RecordKind>>,
}

impl Block {
    /// Lines `lines` of `index`, their lengths decoded in one pass.
    pub(crate) fn of(index: &FileIndex, lines: Range<usize>) -> Option<Self> {
        let (offset, lens) = index.lines.spans(lines.start, lines.end)?;
        let parent_row = index.meta.get(lines.start).and_then(|m| m.parent_of(lines.start));
        let parent = parent_row.map(|p| p + 1);
        let rows = lines.start..lines.start + lens.len();
        let (shifts, parent_shift) = if index.shifted() {
            (rows.clone().map(|r| index.shift(r)).collect(), parent_row.map_or(0, |p| index.shift(p)))
        } else {
            (Vec::new(), 0)
        };
        let records = if index.records.is_empty() { Vec::new() } else { rows.map(|r| index.meta.get(r).and_then(|m| m.record())).collect() };
        Some(Self { first: lines.start, offset, lens, parent, shifts, parent_shift, records })
    }

    /// `FileIndex::shift` of row `row` (a row of the block, or the Parent
    /// Line of its first).
    pub(crate) fn shift(&self, row: usize) -> i64 {
        if self.shifts.is_empty() {
            return 0;
        }
        match row.checked_sub(self.first) {
            Some(i) => self.shifts.get(i).copied().unwrap_or(0),
            None => self.parent_shift,
        }
    }

    /// Past the last line.
    pub(crate) fn end(&self) -> usize {
        self.first + self.lens.len()
    }

    /// Read the lines from `source` in one read and parse them with
    /// `parser`, as they were read when the whole file was parsed. Fails
    /// when the source no longer has all of them (the file shrank).
    pub(crate) fn read(&self, source: &dyn ByteSource, parser: &mut LineParser) -> io::Result<Vec<LogEntry>> {
        let want = usize::try_from(self.lens.iter().sum::<u64>()).map_err(io::Error::other)?;
        let data = source.read_range(self.offset, want)?;
        if data.len() < want {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the file no longer has these lines"));
        }
        parser.set_parent(self.parent);
        let mut at = 0;
        Ok(self
            .lens
            .iter()
            .enumerate()
            .map(|(i, &len)| {
                let line = &data[at..at + len as usize];
                at += len as usize;
                let record = self.records.get(i).copied().flatten();
                let text = String::from_utf8_lossy(records::row_text(line, record.is_some()));
                parser.parse_row(self.first + i + 1, record, &text)
            })
            .collect())
    }
}
