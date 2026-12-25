//! One file of a Log Space or a File View as it was read: its Line Index and
//! what goes with it. The rows of a view point into these (`view_data`,
//! `space_view`).

use crate::archive::{FileSource, read_source};
use crate::breaks::BreakMark;
use crate::column::FieldMaxChars;
use crate::index::file::IndexedFile;
use crate::index::line_test::LineTest;
use crate::model::LogEntry;
use crate::rows::RowRef;
use crate::text::Text;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

/// One file, cached by `file_id`: read through its Line Index, so its text
/// stays where it is (on disk, in a Remote Cache, or the bytes it was made
/// from) and its rows are read again when shown.
#[derive(Debug, Clone)]
pub struct ParsedFile {
    pub max_chars: FieldMaxChars,
    /// Breaks of a live file, by position of the line they are drawn above.
    pub raw_breaks: Arc<BTreeMap<usize, Arc<BreakMark>>>,
    /// Why the file could not be read; it then counts as empty.
    pub load_error: Option<String>,
    /// Id of the Log Format the entries were read with (`None`: Auto-detect).
    pub format_id: Option<String>,
    /// The file's Line Index.
    pub indexed: Option<Arc<IndexedFile>>,
}

impl ParsedFile {
    /// The lines of `bytes`, kept in memory, read through a Line Index.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let source = Arc::new(crate::index::BytesSource::new(bytes.to_vec()));
        let file = IndexedFile::index_now(source, Default::default())
            .expect("bytes in memory are always read");
        Self::from_indexed(file)
    }

    /// A file read through its Line Index.
    pub fn from_indexed(file: IndexedFile) -> Self {
        let max_chars = file.indexed.data.read().max_chars.clone();
        Self { max_chars, indexed: Some(Arc::new(file)), ..Self::empty() }
    }

    /// Where the file's entries are.
    pub fn file_entries(&self) -> FileEntries<'_> {
        match &self.indexed {
            Some(file) => FileEntries::Indexed(file),
            None => FileEntries::Empty,
        }
    }

    /// The number of lines.
    pub fn len(&self) -> usize {
        self.indexed.as_ref().map_or(0, |f| f.len())
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Entry `n` (0-based), read through the Line Index.
    pub fn entry(&self, n: usize) -> Option<Arc<LogEntry>> {
        self.indexed.as_ref()?.entry(n)
    }

    /// The entries of lines `lines` (0-based), read in one go where the
    /// cache lacks them (`IndexedFile::entries_in`); `None` past the end.
    pub fn entries_in(&self, lines: std::ops::Range<usize>) -> Vec<Option<Arc<LogEntry>>> {
        match &self.indexed {
            Some(file) => file.entries_in(lines),
            None => lines.map(|_| None).collect(),
        }
    }

    /// The text of line `n` (0-based).
    pub fn line(&self, n: usize) -> Option<Text> {
        self.indexed.as_ref()?.line(n)
    }

    /// The entries of lines `lines`, parsed now without the Row Cache
    /// (`IndexedFile::parse_uncached`).
    pub fn parse_uncached(&self, lines: std::ops::Range<usize>) -> Vec<LogEntry> {
        match &self.indexed {
            Some(file) => file.parse_uncached(lines),
            None => Vec::new(),
        }
    }

    /// The bytes of lines `lines` as one block (`IndexedFile::raw_block`).
    pub fn raw_block(&self, lines: std::ops::Range<usize>, buf: &mut Vec<u8>, lens: &mut Vec<u32>) -> usize {
        match &self.indexed {
            Some(file) => file.raw_block(lines, buf, lens),
            None => {
                buf.clear();
                lens.clear();
                0
            }
        }
    }

    /// The text of lines `lines` and whether each is a Continuation Line,
    /// read with no parsing and no Row Cache (`IndexedFile::raw_lines`).
    pub fn raw_lines(&self, lines: std::ops::Range<usize>, each: &mut dyn FnMut(usize, &str, bool)) {
        if let Some(file) = &self.indexed {
            file.raw_lines(lines, each);
        }
    }

    /// Scans `range` directly from the underlying source without touching the
    /// Row Cache or full entry parser. Returns `None` if `cancel` is set.
    pub(crate) fn scan_raw(
        &self,
        range: std::ops::Range<usize>,
        cancel: &std::sync::atomic::AtomicBool,
        on_lines: &(dyn Fn(usize) + Sync),
        test: &LineTest,
    ) -> Option<Vec<usize>> {
        match &self.indexed {
            Some(file) => file.scan_raw(range, cancel, on_lines, test),
            None => Some(Vec::new()),
        }
    }

    /// Scans sorted line numbers `lines` directly from the underlying source
    /// without touching the Row Cache or full entry parser. Returns `None` if
    /// `cancel` is set.
    pub(crate) fn scan_selected_raw(
        &self,
        lines: &[usize],
        cancel: &std::sync::atomic::AtomicBool,
        on_lines: &(dyn Fn(usize) + Sync),
        test: &LineTest,
    ) -> Option<Vec<usize>> {
        match &self.indexed {
            Some(file) => file.scan_selected_raw(lines, cancel, on_lines, test),
            None => Some(Vec::new()),
        }
    }

    /// Every entry, read now and copied: for tests and small files only.
    pub fn entries(&self) -> Vec<LogEntry> {
        (0..self.len()).filter_map(|n| self.entry(n)).map(|e| (*e).clone()).collect()
    }

    /// Every line's text, read now: for tests and small files only.
    pub fn lines(&self) -> Vec<Text> {
        (0..self.len()).filter_map(|n| self.line(n)).collect()
    }

    /// Move the Breaks at line positions `from` and below by `by` lines;
    /// Breaks that move below position 0 are dropped.
    pub fn shift_breaks_from(&mut self, from: usize, by: isize) {
        let moved: Vec<(usize, Arc<BreakMark>)> = std::mem::take(Arc::make_mut(&mut self.raw_breaks))
            .into_iter()
            .collect();
        for (pos, mark) in moved {
            let pos = if pos >= from { pos as isize + by } else { pos as isize };
            if pos >= 0 {
                Arc::make_mut(&mut self.raw_breaks).insert(pos as usize, mark);
            }
        }
    }

    pub fn from_text(text: &str) -> Self {
        Self::from_bytes(text.as_bytes())
    }

    /// The file at `path`, read through its Line Index where it is.
    pub fn from_path(path: &Path) -> std::io::Result<Self> {
        let source = Arc::new(crate::index::DiskSource::on_demand(path, crate::index::HandleBudget::shared()));
        let file = IndexedFile::index_now(source, Default::default()).map_err(std::io::Error::other)?;
        Ok(Self::from_indexed(file))
    }

    pub fn from_source(source: FileSource) -> std::io::Result<Self> {
        match source {
            FileSource::Disk(path) => Self::from_path(path),
            other => Ok(Self::from_bytes(&read_source(other)?)),
        }
    }

    /// A file with no lines.
    pub fn empty() -> Self {
        Self {
            max_chars: FieldMaxChars::default(),
            raw_breaks: Arc::default(),
            load_error: None,
            format_id: None,
            indexed: None,
        }
    }

    /// An empty file that could not be read, and why.
    pub fn failed(error: String) -> Self {
        Self { load_error: Some(error), ..Self::empty() }
    }
}

/// Where a file's entries are: read again from the file through its Line
/// Index, or none (a file not read).
#[derive(Clone, Copy)]
pub enum FileEntries<'a> {
    Empty,
    Indexed(&'a IndexedFile),
}

impl<'a> FileEntries<'a> {
    /// The entry at `pos`.
    pub(crate) fn get(&self, pos: usize) -> Option<RowRef<'a>> {
        match self {
            FileEntries::Empty => None,
            FileEntries::Indexed(file) => file.entry(pos).map(RowRef::Shared),
        }
    }

    /// The entry at `pos` if nothing has to be read for it.
    pub(crate) fn cached(&self, pos: usize) -> Option<RowRef<'a>> {
        match self {
            FileEntries::Empty => None,
            FileEntries::Indexed(file) => file.cached_entry(pos).map(RowRef::Shared),
        }
    }

    // What the view asks of a line without reading it: from its `LineMeta`.

    /// The line's number in its file and its Generation.
    pub(crate) fn line_number(&self, pos: usize) -> Option<(usize, u32)> {
        match self {
            FileEntries::Empty => None,
            FileEntries::Indexed(file) => file.line_number(pos),
        }
    }

    /// Whether the line is a Continuation Line.
    pub(crate) fn continues(&self, pos: usize) -> bool {
        match self {
            FileEntries::Empty => false,
            FileEntries::Indexed(file) => file.meta(pos).is_some_and(|m| m.parent_dist > 0),
        }
    }
}
