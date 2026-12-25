//! A Provisional Reading: a space already read, shown with another Log Format
//! at once. The cells of a row are parsed when it is drawn, so its columns are
//! right from the first frame; what Indexing works out of every line (the rows'
//! order, counts, ruler, Filter values) stays that of the format before, until
//! the space read again takes its place.

use super::space::{LINEAGE, Reading, Space};
use crate::column::FieldMaxChars;
use crate::index::indexing::IndexOptions;
use crate::log_format::LogFormat;
use crate::parsed_file::ParsedFile;
use crate::workspace::log_space::LogFile;
use std::sync::{Arc, OnceLock};

/// How many rows are read to find how wide the columns are.
const SAMPLE: usize = 128;

impl ParsedFile {
    /// The same lines read with `options`, with nothing indexed ([`IndexedFile::read_as`](crate::index::file::IndexedFile::read_as)).
    pub(crate) fn read_as(&self, options: IndexOptions) -> Self {
        let mut out = self.clone();
        out.indexed = self.indexed.as_ref().map(|f| Arc::new(f.read_as(options)));
        out
    }
}

impl Space {
    /// This space read as `reading` says, its files reading alone with
    /// `alone_formats`, at once (nothing is indexed: call it on the UI
    /// thread). `near`: a row in view, around which the widths of the columns
    /// are found. With the Log Format it has already it is the same rows, whole
    /// (only what its files read alone with changed); with another it is a
    /// Provisional Reading, to be replaced by the space read again.
    pub fn read_as(&self, reading: Reading, alone_formats: Vec<Option<LogFormat>>, near: usize) -> Self {
        let same = reading.format == self.reading.format;
        let mut files: Vec<_> = self.files.iter().map(|f| f.again()).collect();
        if !same {
            for f in &mut files {
                let mut options = crate::formats::options_of(reading.format.as_ref());
                options.arrival = f.parsed.indexed.as_ref().and_then(|ix| ix.arrival());
                f.parsed = f.parsed.read_as(options);
            }
        }
        let parsed = files.iter().map(|f| (LogFile::from_path(&f.path.to_string_lossy()).file_id, f.parsed.clone())).collect();
        // A file read alone with the format it had keeps what was made of it.
        let alone = (0..files.len())
            .map(|i| match self.alone.get(i).and_then(OnceLock::get) {
                Some(made) if !self.is_provisional() && self.alone_formats.get(i) == alone_formats.get(i) => OnceLock::from(made.clone()),
                _ => OnceLock::new(),
            })
            .collect();
        let mut out = Self {
            name: self.name.clone(),
            files,
            view: self.view.clone(),
            parsed,
            index: self.index.clone(),
            stats: self.stats.clone(),
            buckets: self.buckets,
            labels: self.labels,
            alone,
            alone_formats,
            levels: self.levels.clone(),
            lineage: if same { self.lineage } else { LINEAGE.fetch_add(1, std::sync::atomic::Ordering::Relaxed) },
            ancestors: if same { self.ancestors.clone() } else { Arc::default() },
            peaks: self.peaks.clone(),
            widest: self.widest,
            sampled: self.sampled.clone(),
            reading,
            order: self.order,
            skew: self.skew.clone(),
        };
        if !same {
            out.sampled = Some(out.sample(near));
        }
        out
    }

    /// The longest value of each column in the rows around row `near`.
    fn sample(&self, near: usize) -> FieldMaxChars {
        let from = near.saturating_sub(SAMPLE / 4);
        let mut max = FieldMaxChars::new();
        let to_fit = |n: &mut usize, t: &str| *n = (*n).max(t.chars().count());
        for r in self.parsed(from, SAMPLE) {
            to_fit(&mut max.source, &r.source);
            if r.cont {
                continue;
            }
            to_fit(&mut max.timestamp, r.time());
            to_fit(&mut max.level, r.level());
            to_fit(&mut max.module, r.tag());
            for (k, c) in &r.fields {
                to_fit(max.fields.entry(crate::model::FieldKey::new(k)).or_default(), c.text(&r.raw));
            }
        }
        max
    }

    /// Whether the space is a Provisional Reading: another is being made.
    pub fn is_provisional(&self) -> bool {
        self.sampled.is_some()
    }
}
