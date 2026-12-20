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
pub mod meta;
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
use crate::parser::text::{LineParser, parse_line_with};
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
}

impl FileIndex {
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Add the next line, its bytes with its line break.
    fn push_line(&mut self, bytes: &[u8], format: Option<&CompiledFormat>) {
        let text = line_index::line_text(bytes);
        self.lines.push(bytes.len() as u64);
        self.meta.push(raw_meta(text, format));
    }

    /// `lines` lines, `bytes` bytes of the file, were not kept: they come
    /// before the next row.
    pub(crate) fn skip(&mut self, bytes: u64, lines: u64) {
        self.lines.skip(bytes);
        self.skips.add(self.len(), lines);
    }

    /// The number of row `row` in its file (1-based).
    pub fn file_line(&self, row: usize) -> u64 {
        row as u64 + 1 + self.skips.before(row)
    }

    fn shrink_to_fit(&mut self) {
        self.lines.shrink_to_fit();
        self.meta.shrink_to_fit();
        self.skips.runs.shrink_to_fit();
    }

    pub fn heap_bytes(&self) -> usize {
        self.lines.heap_bytes() + self.meta.heap_bytes() + self.skips.heap_bytes()
    }
}

/// What a line's text says of itself, read as the app's parser reads it.
fn raw_meta(text: &[u8], format: Option<&CompiledFormat>) -> RawMeta {
    let line = String::from_utf8_lossy(text);
    let event = parse_line_with(0, &line, format);
    let entry = LogEntry::from_event(event);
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

/// The text of lines `lines` (0-based), read from `source` in one read,
/// without their line breaks. Fails when the source no longer has all of
/// them (the file shrank).
pub fn read_lines(source: &dyn ByteSource, index: &LineIndex, lines: Range<usize>) -> io::Result<Vec<String>> {
    let Some(bytes) = index.byte_range(lines.start, lines.end.min(index.len())) else {
        return Ok(Vec::new());
    };
    let want = usize::try_from(bytes.end - bytes.start).map_err(io::Error::other)?;
    let data = source.read_range(bytes.start, want)?;
    if data.len() < want {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the file no longer has these lines"));
    }
    let mut at = 0;
    Ok(index
        .lens(lines.start, lines.end)
        .into_iter()
        .map(|len| {
            let line = &data[at..at + len as usize];
            at += len as usize;
            String::from_utf8_lossy(line_index::line_text(line)).into_owned()
        })
        .collect())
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
    /// Lines the Scope dropped above each line (empty: none were), and
    /// above the Parent Line of the line at the top.
    skips: Vec<u64>,
    parent_skip: u64,
}

impl Block {
    /// Lines `lines` of `index`, their lengths decoded in one pass.
    pub(crate) fn of(index: &FileIndex, lines: Range<usize>) -> Option<Self> {
        let (offset, lens) = index.lines.spans(lines.start, lines.end)?;
        let parent_row = index.meta.get(lines.start).and_then(|m| m.parent_of(lines.start));
        let parent = parent_row.map(|p| p + 1);
        let (skips, parent_skip) = if index.skips.is_empty() {
            (Vec::new(), 0)
        } else {
            let skips = (lines.start..lines.start + lens.len()).map(|r| index.skips.before(r)).collect();
            (skips, parent_row.map_or(0, |p| index.skips.before(p)))
        };
        Some(Self { first: lines.start, offset, lens, parent, skips, parent_skip })
    }

    /// Lines the Scope dropped above row `row` (a row of the block, or the
    /// Parent Line of its first).
    pub(crate) fn skipped_before(&self, row: usize) -> u64 {
        if self.skips.is_empty() {
            return 0;
        }
        match row.checked_sub(self.first) {
            Some(i) => self.skips.get(i).copied().unwrap_or(0),
            None => self.parent_skip,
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
                let text = String::from_utf8_lossy(line_index::line_text(line));
                parser.parse(self.first + i + 1, &text)
            })
            .collect())
    }
}
