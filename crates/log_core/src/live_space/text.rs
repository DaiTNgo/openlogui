//! Held: where the text of a Live file's lines is kept.

use crate::index::BytesSource;
use crate::index::ChainSource;
use crate::index::DiskSource;
use crate::index::HandleBudget;
use crate::index::source::ByteSource as Bytes;
use crate::remote::cache::Checkpoint;
use crate::remote::cache::CheckpointSave;
use crate::remote::cache::RemoteCache;
use std::sync::Arc;
use super::file::joined;
use super::file::memchr_nl;

/// Where the text of a Live file's lines is kept (live-remote-cache
/// decision 2): every change to it goes through here.
pub(super) enum Text {
    /// In memory: a Local Live File, a Browser Console, a Logcat.
    Memory(Arc<BytesSource>),
    /// On disk, in its Remote Cache: a Remote File or a Remote Command. The
    /// Line Index reads its segments end to end through `chain`, which reads
    /// `segs` of them.
    Cache { cache: RemoteCache, chain: Arc<ChainSource>, segs: usize },
}

/// A change to what is held other than lines added at its end.
pub(super) enum Change<'a> {
    /// Older lines above everything held; `earlier`: they start an earlier
    /// Generation, read from that Rotated File.
    Prepend { lines: &'a [String], lens: &'a [u32], earlier: Option<&'a str> },
    /// The oldest lines go.
    DropTop(usize),
    /// Every line goes.
    Clear,
}

pub(super) fn refs(lines: &[String]) -> Vec<&str> {
    lines.iter().map(String::as_str).collect()
}

/// The length each line had where it came from (`bytes`), or, when its
/// source does not say (a Remote Command), its length here and its line break.
pub(super) fn lens_of(lines: &[String], bytes: &[u32]) -> Vec<u32> {
    if bytes.len() == lines.len() { bytes.to_vec() } else { lines.iter().map(|l| l.len() as u32 + 1).collect() }
}

impl Text {
    /// A cache's lines read as one source: its segments end to end.
    pub(super) fn chain_of(cache: &RemoteCache) -> std::io::Result<(Arc<ChainSource>, usize)> {
        let (chain, _) = cache.chain(HandleBudget::shared())?;
        Ok((Arc::new(chain), cache.segment_paths().len()))
    }

    pub(super) fn source(&self) -> Arc<dyn Bytes> {
        match self {
            Text::Memory(b) => b.clone(),
            Text::Cache { chain, .. } => chain.clone(),
        }
    }

    /// The bytes kept in memory: none for a Remote Cache.
    pub(super) fn memory_bytes(&self) -> u64 {
        match self {
            Text::Memory(b) => b.len().unwrap_or(0),
            Text::Cache { .. } => 0,
        }
    }

    pub(super) fn line_count(&self) -> usize {
        match self {
            Text::Memory(b) => {
                let n = b.len().unwrap_or(0) as usize;
                b.read_range(0, n).unwrap_or_default().iter().filter(|&&c| c == b'\n').count()
            }
            Text::Cache { cache, .. } => cache.lines(),
        }
    }

    /// Lines at the end, each with its length on the Device.
    pub(super) fn append(&mut self, lines: &[String], lens: &[u32]) -> std::io::Result<()> {
        match self {
            Text::Memory(b) => {
                b.append(&joined(lines));
                Ok(())
            }
            Text::Cache { cache, chain, segs } => {
                cache.append_with(&refs(lines), &lens_of(lines, lens))?;
                // Segments started by these lines are read on after the others.
                let paths = cache.segment_paths();
                for (_, path) in paths.iter().skip(*segs) {
                    chain.push(Arc::new(DiskSource::on_demand(path.clone(), HandleBudget::shared())))?;
                }
                *segs = paths.len();
                Ok(())
            }
        }
    }

    /// Makes `change`. A cache gives the source its Line Index read until
    /// now, to let go of once a Line Index of the new one is built.
    pub(super) fn change(&mut self, change: Change<'_>) -> std::io::Result<Option<Arc<ChainSource>>> {
        match self {
            Text::Memory(b) => {
                let n = b.len().unwrap_or(0) as usize;
                let all = b.read_range(0, n).unwrap_or_default();
                let bytes = match change {
                    Change::Prepend { lines, .. } => {
                        let mut out = joined(lines);
                        out.extend(all);
                        out
                    }
                    Change::DropTop(k) => {
                        let mut off = 0;
                        for _ in 0..k {
                            match memchr_nl(&all[off..]) {
                                Some(at) => off += at + 1,
                                None => {
                                    off = all.len();
                                    break;
                                }
                            }
                        }
                        all[off..].to_vec()
                    }
                    Change::Clear => Vec::new(),
                };
                *b = Arc::new(BytesSource::new(bytes));
                Ok(None)
            }
            Text::Cache { cache, chain, segs } => {
                match change {
                    Change::Prepend { lines, lens, earlier } => {
                        let lens = lens_of(lines, lens);
                        match earlier {
                            Some(name) => cache.add_earlier_generation_with(name, 1, &refs(lines), &lens)?,
                            None => {
                                if cache.meta().generations.is_empty() {
                                    cache.begin_generation(1)?;
                                }
                                cache.prepend_with(0, &refs(lines), &lens)?
                            }
                        }
                    }
                    Change::DropTop(k) => cache.drop_top_later(k)?,
                    Change::Clear => cache.clear()?,
                }
                let (new, n) = Self::chain_of(cache)?;
                *segs = n;
                Ok(Some(std::mem::replace(chain, new)))
            }
        }
    }

    /// The lines after this start a new Generation (the file was rotated,
    /// cut or written over, or a command ran again).
    pub(super) fn begin_generation(&mut self) -> std::io::Result<()> {
        match self {
            Text::Cache { cache, .. } if cache.meta().generations.last().is_none_or(|g| g.lines() > 0) => cache.begin_generation(1),
            _ => Ok(()),
        }
    }

    pub(super) fn set_checkpoint(&mut self, checkpoint: Checkpoint) -> std::io::Result<()> {
        match self {
            Text::Cache { cache, .. } => cache.set_checkpoint(checkpoint),
            Text::Memory(_) => Ok(()),
        }
    }

    /// Writes a moved Checkpoint now.
    pub(super) fn save_checkpoint(&mut self) -> std::io::Result<()> {
        match self {
            Text::Cache { cache, .. } => cache.save_checkpoint(),
            Text::Memory(_) => Ok(()),
        }
    }

    /// A moved Checkpoint due to be written, to write out of the lock.
    pub(super) fn take_due_save(&mut self) -> Option<CheckpointSave> {
        match self {
            Text::Cache { cache, .. } => cache.take_due_save(),
            Text::Memory(_) => None,
        }
    }

    /// Drops the newest `k` lines (those after the last Checkpoint), and
    /// reads the rest through a new source; the old one is let go.
    pub(super) fn drop_bottom(&mut self, k: usize) -> std::io::Result<()> {
        let Text::Cache { cache, chain, segs } = self else { return Ok(()) };
        cache.drop_bottom(k)?;
        let (new, n) = Self::chain_of(cache)?;
        *segs = n;
        std::mem::replace(chain, new).release();
        cache.retry_removals();
        Ok(())
    }

    /// Where a new source reads on from the lines kept (decision 6): the
    /// last Checkpoint, and where the oldest line kept starts on the Device
    /// when it is of the newest Generation. None: no Checkpoint to tell the
    /// file is the same.
    pub(super) fn resume_point(&self) -> Option<crate::device::ResumeFrom> {
        let Text::Cache { cache, .. } = self else { return None };
        let checkpoint = cache.checkpoint()?;
        let generations = &cache.meta().generations;
        let lens = cache.lens_of(generations.len().checked_sub(1)?);
        let held: u64 = lens.iter().map(|&l| u64::from(l)).sum();
        let held_start = (generations.len() == 1).then(|| checkpoint.server_end.saturating_sub(held));
        crate::device::ResumeFrom::from_checkpoint(checkpoint, held_start).map(|r| r.with_held_lines(lens.len()))
    }

    /// Files a reader held open when they were dropped go now.
    pub(super) fn retry_removals(&mut self) {
        if let Text::Cache { cache, .. } = self {
            cache.retry_removals();
        }
    }
}
