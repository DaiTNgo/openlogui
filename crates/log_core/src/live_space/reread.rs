//! A Live file's lines indexed again after its Log Format changed, off the UI
//! thread and with the Log Space's lock let go: what to index is taken under
//! the lock (`LiveSpace::rereads`), indexed (`Reread::run`), and given back
//! under it (`LiveSpace::take_rereads`). Meanwhile its text reads with the new
//! format already (`ParsedFile::read_as`).

use super::file::LiveFile;
use super::space::LiveSpace;
use crate::index::file::Extended;
use crate::index::indexing::IndexOptions;
use crate::index::source::ByteSource as Bytes;
use crate::parsed_file::ParsedFile;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Up to this many lines held are indexed at once, on the caller's thread (a few milliseconds).
pub(super) const REREAD_AT_ONCE: usize = 2_000;

/// How many times a file whose lines moved while it was indexed (the Live
/// Window let some go) is tried again before it is indexed under the lock.
const TRIES: usize = 3;

/// How far a file marked to be indexed again is.
#[derive(Clone)]
pub(super) struct Stale {
    done: Arc<AtomicU64>,
    total: u64,
}

impl Stale {
    pub(super) fn new(total: u64) -> Self {
        Self { done: Arc::default(), total }
    }
}

/// One file to index again, as it was when it was taken.
pub struct Reread {
    uid: u64,
    readings: u64,
    first: i64,
    source: Arc<dyn Bytes>,
    options: IndexOptions,
}

/// A [`Reread`] indexed.
pub struct RereadDone {
    of: Reread,
    parsed: ParsedFile,
}

impl Reread {
    /// Indexes its lines (blocking).
    pub fn run(self) -> RereadDone {
        let parsed = LiveFile::index(self.source.clone(), &self.options);
        RereadDone { of: self, parsed }
    }
}

impl LiveFile {
    /// Takes `done` if the file still holds the lines it was made of, from the
    /// same first line and with the same Log Format: those added since are read on.
    fn take_reread(&mut self, done: RereadDone) -> bool {
        let same_source = std::ptr::addr_eq(Arc::as_ptr(&done.of.source), Arc::as_ptr(&self.text.source()));
        if self.stale.is_none() || self.readings != done.of.readings || self.first != done.of.first || !same_source {
            return false;
        }
        if let Some(indexed) = done.parsed.indexed.as_ref() {
            loop {
                match indexed.extend() {
                    Ok(Extended::Appended { more: true, .. }) => continue,
                    Ok(Extended::Appended { .. } | Extended::Same) => break,
                    _ => return false,
                }
            }
        }
        self.reshape(done.parsed);
        true
    }
}

impl LiveSpace {
    /// The files to index again since their Log Format changed.
    pub fn rereads(&self) -> Vec<Reread> {
        self.files
            .iter()
            .filter_map(|f| {
                let stale = f.stale.as_ref()?;
                stale.done.store(0, Ordering::Relaxed);
                let options = IndexOptions { progress: Some(stale.done.clone()), ..f.options.clone() };
                Some(Reread { uid: f.uid, readings: f.readings, first: f.first, source: f.text.source(), options })
            })
            .collect()
    }

    /// Takes the files indexed again; one that changed meanwhile stays to be indexed.
    pub fn take_rereads(&mut self, done: Vec<RereadDone>) {
        for d in done {
            if let Some(f) = self.files.iter_mut().find(|f| f.uid == d.of.uid) {
                if f.take_reread(d) {
                    self.rebuild = true;
                    self.version += 1;
                }
            }
        }
        self.follow_reshaped();
    }

    /// The order the lines came in follows the files whose lines are other rows
    /// since their Log Format changed: a line's rows stand where its first stood.
    pub(super) fn follow_reshaped(&mut self) {
        for f in &mut self.files {
            let (Some((first, was)), Some(now)) = (f.reshaped.take(), f.parsed.indexed.as_ref()) else { continue };
            let arrived = std::mem::take(&mut self.arrived);
            for (uid, seq) in arrived {
                if uid != f.uid {
                    self.arrived.push_back((uid, seq));
                    continue;
                }
                let Some(row) = usize::try_from(seq - first).ok().filter(|&row| row < was.len()) else { continue };
                let line = was.held_line_of(row);
                if was.row_of_held_line(line) == row {
                    self.arrived.extend((now.row_of_held_line(line)..now.row_of_held_line(line + 1)).map(|row| (uid, f.first + row as i64)));
                }
            }
        }
    }

    /// Indexes here every file still to be indexed again.
    pub fn reread_here(&mut self) {
        for f in self.files.iter_mut().filter(|f| f.stale.is_some()) {
            let parsed = LiveFile::index(f.text.source(), &f.options);
            f.reshape(parsed);
            self.rebuild = true;
            self.version += 1;
        }
        self.follow_reshaped();
    }

    /// How much of the files to index again is read, in percent (None: there is none).
    pub fn reread_percent(&self) -> Option<u8> {
        let (mut done, mut total, mut any) = (0u64, 0u64, false);
        for s in self.files.iter().filter_map(|f| f.stale.as_ref()) {
            any = true;
            done += s.done.load(Ordering::Relaxed).min(s.total);
            total += s.total;
        }
        any.then(|| (done * 100 / total.max(1)).min(99) as u8)
    }
}

/// Indexes again the files of a Live Log Space whose Log Format changed
/// (blocking: on a worker). `with` runs what it is given under the space's
/// lock, which is not held while the lines are indexed.
pub fn reread(mut with: impl FnMut(&mut dyn FnMut(&mut LiveSpace))) {
    for _ in 0..TRIES {
        let mut jobs = Vec::new();
        with(&mut |ls| jobs = ls.rereads());
        if jobs.is_empty() {
            return;
        }
        let mut done: Vec<RereadDone> = jobs.into_iter().map(Reread::run).collect();
        with(&mut |ls| ls.take_rereads(std::mem::take(&mut done)));
    }
    with(&mut |ls| ls.reread_here());
}
