//! One file of a merged Space, read alone with its own Log Format.

use crate::space::STEP_EVERY;
use crate::index::indexing::IndexOptions;
use crate::log_format::LogFormat;
use crate::row_order::RotationNumbering;
use crate::parsed_file::ParsedFile;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use super::space::Reading;
use super::space::Space;
use super::space::SpaceFile;

impl Space {
    /// The row of line `line` of file `file`, if it is shown.
    pub fn row_of(&self, file: usize, line: usize) -> Option<usize> {
        self.view.rows.row_of(file, line)
    }

    /// [`Space::row_of`] of each `(file, line)` of `wanted`, in one pass over
    /// the rows from row `from` on.
    pub fn rows_of(&self, wanted: &[(usize, usize)], from: usize) -> Vec<Option<usize>> {
        self.view.rows.rows_of(wanted, from)
    }

    /// File `i` shown alone: its rows only, counted on their own, read from
    /// the file as it was read for this space (blocking the first time: the
    /// rows are counted). A one-file space is its own view of the file.
    ///
    /// The file is shown with the Log Format it reads with alone
    /// ([`Space::alone_reading`], ADR-0029). When that is the Log Space's it
    /// is the file as this space read it; when another, the file is read
    /// again with it (blocking: Indexing, through the Index Cache that
    /// keeps a file's Line Index by Log Format). Either way it is made once
    /// and kept until this space is let go.
    pub fn alone(&self, i: usize) -> Option<Arc<Space>> {
        let f = self.files.get(i)?;
        let cell = self.alone.get(i)?;
        Some(cell.get_or_init(|| Arc::new(self.read_alone(i, f))).clone())
    }

    /// [`Space::alone`], with the rows as they are read (blocking: run it off
    /// the UI thread): a file that is read again with its own Log Format is
    /// indexed a batch at a time, and `step` gets the file's space after each
    /// batch (at most every [`STEP_EVERY`], and the first), growing at its
    /// end. The space returned is the whole one, kept as `alone` keeps it. A
    /// file made already, one read as this space reads it, a Live or a
    /// missing one come at once, with no step.
    pub fn alone_stepwise(&self, i: usize, step: &mut dyn FnMut(Arc<Space>)) -> Option<Arc<Space>> {
        use crate::index::file::Extended;
        let f = self.files.get(i)?;
        let cell = self.alone.get(i)?;
        if let Some(made) = cell.get() {
            return Some(made.clone());
        }
        if !self.alone_is_read_again(i) || f.missing || f.held {
            return self.alone(i);
        }
        let format = self.alone_formats[i].clone();
        let options = crate::formats::options_of(format.as_ref());
        let along: Vec<PathBuf> = self.files.iter().map(|x| x.path.clone()).collect();
        let started = std::time::Instant::now();
        // What the Index Cache holds of it is there at once; else it is read on.
        let (indexed, from_cache) = match crate::index_cache::cached(&f.path, &options) {
            Some(x) => (x, true),
            None => (crate::index_cache::fresh(&f.path, options.clone()), false),
        };
        let mut file = f.again();
        file.mismatch = false;
        file.parsed = ParsedFile::from_indexed(indexed);
        let Some(reading_file) = file.parsed.indexed.clone() else { return self.alone(i) };
        let reading = Reading::of(format.clone(), self.reading.kept.clone());
        let build = |file: &SpaceFile| Self::of_ordered(f.name.clone(), vec![file.again()], reading.clone(), Some(vec![format.clone()]), self.order, RotationNumbering::default(), &[], self.buckets, self.labels);
        let mut shown: Option<Arc<Space>> = None;
        let (mut had, mut last) = (0usize, std::time::Instant::now() - STEP_EVERY);
        let mut more = !from_cache;
        loop {
            if more {
                match reading_file.extend() {
                    Ok(Extended::Appended { more: m, .. }) => more = m,
                    Ok(Extended::Same) => more = false,
                    // Changed while it was read: the blocking read, from the start.
                    Ok(Extended::Shrunk | Extended::Rewritten) | Err(_) => return self.alone(i),
                }
            }
            let len = file.parsed.len();
            let due = !more || last.elapsed() >= STEP_EVERY;
            if due && (len != had || shown.is_none()) {
                let next = match shown.as_ref().and_then(|s| s.appended_in(&[had], s.order)) {
                    Some(grown) => Arc::new(grown),
                    None => Arc::new(build(&file)),
                };
                had = len;
                last = std::time::Instant::now();
                if more {
                    step(next.clone());
                }
                shown = Some(next);
            }
            if !more {
                break;
            }
        }
        if !from_cache {
            log::info!("read {} again with its own Log Format: {} lines in {:.2?}", f.path.display(), had, started.elapsed());
            crate::index_cache::keep(&f.path, &options, &reading_file, started, &along);
        }
        let whole = shown?;
        // Made once: a read of it that raced this one gives its own.
        let _ = cell.set(whole);
        cell.get().cloned()
    }

    /// The Log Format file `i` reads with when shown alone (None: Auto-detect,
    /// or no such file): its Source File's Log Format, else its File's Own.
    pub fn alone_reading(&self, i: usize) -> Option<&LogFormat> {
        self.alone_formats.get(i).and_then(Option::as_ref)
    }

    /// File `i`'s lines as read with its own Log Format ([`Space::alone_reading`],
    /// its Source File's): this space's own read when that is the format it
    /// reads with, else the file read alone (blocking the first time: run it
    /// off the UI thread). For a pass over every line of the file by its
    /// columns (the Telemetry Model, `otel`).
    pub fn own_parsed(&self, i: usize) -> Option<ParsedFile> {
        let f = self.files.get(i)?;
        if !self.alone_is_read_again(i) {
            return Some(f.parsed.clone());
        }
        let alone = self.alone(i)?;
        alone.files.first().map(|f| f.parsed.clone())
    }

    /// File `i`'s lines as this space read them: for reading their text
    /// with no parsing (the first line, an OTLP line).
    pub fn file_parsed(&self, i: usize) -> Option<&ParsedFile> {
        self.files.get(i).map(|f| &f.parsed)
    }

    /// Whether showing file `i` alone reads it again: its Log Format differs
    /// from the one this space reads with.
    pub(super) fn alone_is_read_again(&self, i: usize) -> bool {
        let same = |a: &Option<LogFormat>, b: &Option<LogFormat>| a.as_ref().map(|f| &f.id) == b.as_ref().map(|f| &f.id);
        self.alone_formats.get(i).is_some_and(|f| !same(f, &self.reading.format))
    }

    /// Whether `alone(i)` has work to do: the file is read again with its
    /// own Log Format and that was not done yet. False once it is made (a
    /// file shown again at once) and for a file read as this space reads it.
    pub fn alone_needs_read(&self, i: usize) -> bool {
        self.alone.get(i).is_some_and(|c| c.get().is_none()) && self.alone_is_read_again(i)
    }

    /// Whether Log Format ids `formats` are what each file reads with alone
    /// here, in order: a Live build is added to only while they hold.
    pub fn alone_formats_are(&self, formats: &[Option<LogFormat>]) -> bool {
        self.alone_formats.len() == formats.len() && self.alone_formats.iter().zip(formats).all(|(a, b)| a.as_ref().map(|f| &f.id) == b.as_ref().map(|f| &f.id))
    }

    /// File `i` as a space of its own, read with `alone_formats[i]`.
    pub(super) fn read_alone(&self, i: usize, f: &SpaceFile) -> Space {
        if !self.alone_is_read_again(i) {
            // Its lines as this space read them: with this space's Log Format.
            return Self::of_ordered(f.name.clone(), vec![f.again()], self.reading.clone(), None, self.order, RotationNumbering::default(), &[], self.buckets, self.labels);
        }
        let format = self.alone_formats[i].clone();
        let reading = Reading::of(format.clone(), self.reading.kept.clone());
        let mut file = f.again();
        file.mismatch = false;
        if !f.missing {
            let t = std::time::Instant::now();
            let again = if f.held {
                // A Live file's lines are in memory: indexed again from those bytes.
                match f.parsed.indexed.as_ref() {
                    Some(held) => crate::index::file::IndexedFile::index_now(held.source.clone(), IndexOptions { kept_records: held.kept_records(), ..crate::formats::options_of(format.as_ref()) }).map(|x| {
                        let mut p = ParsedFile::from_indexed(x);
                        // A Break stays above the line it was above, whose rows may be others now.
                        if let Some(now) = p.indexed.as_ref().filter(|now| now.has_records() || held.has_records()) {
                            p.raw_breaks = Arc::new(f.parsed.raw_breaks.iter().map(|(&row, mark)| (now.row_of_held_line(held.held_line_of(row)), mark.clone())).collect());
                        } else {
                            p.raw_breaks = f.parsed.raw_breaks.clone();
                        }
                        p
                    }).map_err(io::Error::other),
                    None => Ok(f.parsed.clone()),
                }
            } else {
                let along: Vec<PathBuf> = self.files.iter().map(|x| x.path.clone()).collect();
                crate::formats::parsed_along(&f.path, format.as_ref(), &along)
            };
            file.parsed = match again {
                Ok(p) => {
                    log::info!("read {} again with its own Log Format: {} lines in {:.2?}", f.path.display(), p.len(), t.elapsed());
                    p
                }
                Err(e) => {
                    log::warn!("read file failed: {} ({}): {}", crate::fail::file_name(&f.path), f.path.display(), crate::fail::describe(&e));
                    ParsedFile::failed(format!("{}: {e}", f.path.display()))
                }
            };
        }
        Self::of_ordered(f.name.clone(), vec![file], reading, Some(vec![format]), self.order, RotationNumbering::default(), &[], self.buckets, self.labels)
    }
}
