//! Held: every file of one Live Log Space, the plan of a build and the build itself.

use crate::space::Space;
use crate::space::SpaceFile;
use crate::device::Follow;
use crate::index::view_rows::ViewRows;
use crate::index::view_rows::pack;
use crate::live::SourceCommand;
use crate::live::SourceEvent;
use crate::live::SourceHandle;
use crate::live::SourceStatus;
use crate::remote::cache::CheckpointSave;
use crate::row_order::RowOrder;
use crate::scope::ScopeTest;
use crate::scope::SourceKind;
use std::collections::BTreeMap;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use super::file::ClearedText;
use super::file::LiveFile;
use super::file::Note;
use super::limits::Limits;
use super::limits::now;
use super::text::Change;
use crate::terminal::TerminalLink;

/// Every file of one Live Log Space, and the space last built from them.
pub struct LiveSpace {
    pub name: String,
    pub files: Vec<LiveFile>,
    /// Paused since this time: what arrives waits, the newest Live Window of each file.
    pub paused: Option<String>,
    pub limits: Limits,
    pub(super) built: Option<Arc<Space>>,
    /// The rows of `built` found for Breaks ([`Self::break_rows`]).
    pub(super) break_cache: std::sync::Mutex<super::found_rows::BreakRows>,
    /// Each file's line count when `built` was made.
    pub(super) had: Vec<usize>,
    /// Each file's `first` when `built` was made.
    pub(super) built_first: Vec<i64>,
    /// The files removed since `built` was made (their place then), in order.
    pub(super) removed: Vec<usize>,
    /// The rows must be built from scratch next time.
    pub(super) rebuild: bool,
    /// Its own Log Format, kept (None: not set yet), and what it reads with
    /// now (ADR-0022): the file's own with one file, its own with several.
    pub format: Option<crate::log_format::FormatChoice>,
    /// Each file's own Log Format in this Log Space, by `format_key()` (ADR-0029,
    /// Source File's Log Format): what the file reads with when Shown Alone.
    /// Kept with the Log Space (`SpaceEntry::live_file_formats`) and across
    /// reconnects. `apply_format` never reads it: the whole Log Space is read
    /// with `format` whatever it holds.
    pub source_formats: BTreeMap<String, crate::log_format::FormatChoice>,
    pub(super) reading: crate::space::Reading,
    /// Counts the changes made to it from outside a pump (and each build
    /// taken in): a build prepared before one of them is not taken in.
    pub version: u64,
    /// No tab reads it now (rule 44): its sources are Paused, so they read
    /// nothing, and read on from where they stopped when it reads again
    /// ([`Self::set_hidden`]). Not the user's Pause (`paused`).
    pub hidden: bool,
    /// The Clock Offset of each place, in milliseconds, by [`LiveFile::place`]
    /// (a Device's name, or [`LOCAL_DEVICE`](super::LOCAL_DEVICE) for the files on this computer).
    /// A place with no entry has 0. Set by the user in Sources, never by the
    /// app; kept with the Log Space (`SpaceEntry::clock_offsets`). Change it
    /// with [`Self::set_clock_offset`], which orders the rows again.
    pub clock_offsets: BTreeMap<String, i64>,
    /// "Giờ như trong file": the rows show and are ordered by the time in the
    /// file, whatever `clock_offsets` holds (which is kept, not cleared).
    pub raw_time: bool,
    /// How its rows are ordered (openspec `row-order`): Received (the
    /// default of a Live Log Space), Time or File. Read by every build
    /// ([`Plan`]); change it with [`Self::set_row_order`].
    pub order: RowOrder,
    /// The order the user listed the files in (their places in `files`, as
    /// `SpaceEntry::file_order` keeps it; empty or not each place once: as the
    /// files are held). File order follows it.
    pub(super) listed: Vec<usize>,
    /// The order the lines came in, `(LiveFile::uid, place among every line
    /// the file held)` (the key of `Space::row_key`), whatever `order` is,
    /// so a switch back to Received finds it. Each pump that took lines adds
    /// them at the end, sorted by their own time ([`Space::sort_tick`]); the
    /// Live Window trim drops a file's lines that left; older lines read
    /// (Load more, an earlier Generation) go in front as one block. Kept for
    /// as long as the space is kept (a Dormant tab keeps it, closing the last
    /// tab drops it with the space).
    pub(super) arrived: VecDeque<(u64, i64)>,
    /// The pumps that took new lines since the last build taken in. More
    /// than one and a build in Received is made from `arrived`, not by
    /// sorting all of those lines together.
    pub(super) ticks: u32,
    /// A Dormant Tab's (decision 4): its files read nothing and hold no Line
    /// Index, their lines in their Remote Caches; chosen again, it wakes.
    pub dormant: bool,
    /// `hidden` and `dormant` again, to read without the space's lock.
    pub flags: Arc<SpaceFlags>,
}

/// What the UI asks of a Live Log Space at each tick, readable while a worker
/// holds the space's lock. Set only by the space itself.
#[derive(Debug, Default)]
pub struct SpaceFlags {
    hidden: AtomicBool,
    dormant: AtomicBool,
}

impl SpaceFlags {
    /// [`LiveSpace::hidden`].
    pub fn hidden(&self) -> bool {
        self.hidden.load(Ordering::Acquire)
    }

    /// [`LiveSpace::dormant`].
    pub fn dormant(&self) -> bool {
        self.dormant.load(Ordering::Acquire)
    }
}

/// The largest Clock Offset of a place, in milliseconds (±1 hour).
pub const CLOCK_OFFSET_MAX_MS: i64 = 3_600_000;
/// A Clock Offset is a multiple of this, in milliseconds.
pub const CLOCK_OFFSET_STEP_MS: i64 = 100;

/// A build of a Live Log Space made off the UI thread ([`LiveSpace::prepare`]),
/// to take in on it ([`LiveSpace::commit`]).
pub struct Prepared {
    pub space: Arc<Space>,
    pub(super) had: Vec<usize>,
    pub(super) first: Vec<i64>,
    pub(super) version: u64,
    pub(super) ticks: u32,
}

/// What a build of a Live Log Space is made from ([`LiveSpace::plan`]): cheap
/// to take while the space is locked; [`Plan::build`] makes the build with
/// the lock let go, so the UI thread does not wait on it.
pub struct Plan {
    /// The last build, to add the new lines to (None: built from scratch).
    pub(super) base: Option<(Arc<Space>, Vec<usize>)>,
    pub(super) name: String,
    pub(super) files: Vec<SpaceFile>,
    pub(super) reading: crate::space::Reading,
    /// What each file reads with when Shown Alone (Source File's Log Format, else its own).
    pub(super) alone: Vec<Option<crate::log_format::LogFormat>>,
    pub(super) had: Vec<usize>,
    pub(super) first: Vec<i64>,
    pub(super) version: u64,
    /// How the rows are ordered ([`LiveSpace::order`]).
    pub(super) order: RowOrder,
    /// The files as the user listed them ([`LiveSpace::listed`]), each place once.
    pub(super) listed: Vec<usize>,
    /// The order the lines came in ([`LiveSpace::arrived`]) and each file's
    /// `uid`, to build in Received from scratch (taken only when there is no
    /// `base` to add to).
    pub(super) arrived: Option<Vec<(u64, i64)>>,
    pub(super) uids: Vec<u64>,
    pub(super) ticks: u32,
    /// The rows to add after those of `base` when the order is not one that
    /// `Space::appended_in` places by itself (File and Auto, Received over
    /// several ticks), each as (file, line in it): worked out in
    /// [`LiveSpace::plan`] from the batch only. None: `base` adds by its own rule.
    pub(super) extra: Option<Vec<(usize, usize)>>,
}

/// The rows of the lines in `arrived`, each as (file, line in it): a line
/// whose file is no longer here, or that is not held, is left out.
pub(super) fn arrival_rows(arrived: &[(u64, i64)], uids: &[u64], first: &[i64], held: &[usize]) -> Vec<u64> {
    let mut out = Vec::with_capacity(arrived.len());
    // Lines come in runs of one file: the last one found is tried first.
    let mut last = 0;
    for &(uid, seq) in arrived {
        let f = if uids.get(last) == Some(&uid) {
            last
        } else {
            match uids.iter().position(|u| *u == uid) {
                Some(f) => f,
                None => continue,
            }
        };
        last = f;
        let line = seq - first[f];
        if line >= 0 && (line as usize) < held[f] {
            out.push(pack(f, line as usize));
        }
    }
    out
}

impl Plan {
    /// The slow part of a build: new lines added to the last build, else the
    /// space built again from its files, in the order of `order`.
    pub fn build(self, buckets: usize, labels: usize) -> Prepared {
        let Plan { base, name, files, reading, alone, had, first, version, order, listed, arrived, uids, ticks, extra } = self;
        let probe_t = super::probe::build_started();
        let grown = base.as_ref().and_then(|(b, h)| match (order, &extra) {
            // The rows the plan placed (File, Auto, several ticks of Received): only those are added.
            (RowOrder::Received | RowOrder::File | RowOrder::Auto, Some(rows)) => b.extended(h, rows.clone()),
            (RowOrder::Time, _) => b.appended(h),
            // A tick is sorted by its own time and goes after every row there is.
            (RowOrder::Received, None) => b.appended_in(h, RowOrder::Received),
            // Lines of a file go in the middle of the rows: built again.
            (RowOrder::File | RowOrder::Auto, None) => None,
        });
        let added = grown.is_some();
        let space = match (grown, order) {
            (Some(s), _) => s,
            (None, RowOrder::Time) => Space::of_read_with(name, files, reading, alone, buckets, labels),
            (None, RowOrder::Received) => {
                let rows: Vec<u64> = match (&base, arrived) {
                    (_, Some(a)) => arrival_rows(&a, &uids, &first, &had),
                    // Added to the last build, which could not take them: its rows, then this tick's.
                    (Some((b, _)), None) if extra.is_some() => (0..b.len()).filter_map(|n| b.place(n)).chain(extra.iter().flatten().copied()).map(|(f, l)| pack(f, l)).collect(),
                    (Some((b, h)), None) => (0..b.len()).filter_map(|n| b.place(n)).chain(Space::sort_tick(&files, h)).map(|(f, l)| pack(f, l)).collect(),
                    (None, None) => Vec::new(),
                };
                Space::of_arrival_with(name, files, ViewRows::Merged(rows.into()), reading, alone, buckets, labels)
            }
            (None, RowOrder::File | RowOrder::Auto) => {
                // One file after another, each in its own line order.
                let rows: Vec<u64> = listed.iter().flat_map(|&f| (0..had[f]).map(move |l| pack(f, l))).collect();
                Space::of_arrival_with(name, files, ViewRows::Merged(rows.into()), reading, alone, buckets, labels)
            }
        };
        super::probe::build_done(added, probe_t);
        Prepared { space: Arc::new(space), had, first, version, ticks }
    }
}

/// The most lines one pump takes from one file.
pub const LINES_PER_PUMP: usize = 20_000;

impl LiveSpace {
    pub fn new(name: String, limits: Limits) -> Self {
        LiveSpace { name, files: Vec::new(), paused: None, limits, built: None, break_cache: Default::default(), had: Vec::new(), built_first: Vec::new(), removed: Vec::new(), rebuild: true, format: None, source_formats: BTreeMap::new(), reading: Default::default(), version: 0, hidden: false, clock_offsets: BTreeMap::new(), raw_time: false, order: RowOrder::Received, listed: Vec::new(), arrived: VecDeque::new(), ticks: 0, dormant: false, flags: Default::default() }
    }

    /// Works out the Log Format its files are read with, from how many it
    /// has (ADR-0022), and reads again those whose format changed.
    pub fn apply_format(&mut self) {
        self.apply_format_as(false);
    }

    /// [`Self::apply_format`], many lines held being indexed again later, off
    /// the UI thread ([`Self::rereads`]): their text reads with the format at once.
    pub fn apply_format_soon(&mut self) {
        self.apply_format_as(true);
    }

    fn apply_format_as(&mut self, later: bool) {
        let lib = crate::formats::library();
        // Each file as it is Shown Alone (its Source File's Log Format, else its own): a Log Space
        // of one file reads it so, and one of several that has no Log Format yet takes the first
        // file's, so the columns it had stay. Once it has one, only that reads (a Source File's
        // Log Format is never used while the whole Log Space shows).
        let own: Vec<Option<&crate::log_format::LogFormat>> = self.files.iter().map(|f| crate::log_format::alone_format(&lib, self.source_formats.get(&f.format_key()), f.own.as_ref())).collect();
        let (applied, kept) = crate::log_format::space_format(&lib, self.format.as_ref(), &own);
        let applied = applied.cloned();
        let mut changed = false;
        for f in &mut self.files {
            changed |= f.read_with(applied.as_ref(), later);
        }
        self.follow_reshaped();
        self.format = kept.clone();
        let reading = crate::space::Reading::of(applied, kept);
        if changed || reading != self.reading {
            self.rebuild = true;
        }
        self.reading = reading;
    }

    /// The Source File's Log Format of the file `key` (its `format_key()`)
    /// is now `choice`. Returns whether that changed anything; the next
    /// build is made again then (what Shown Alone reads comes from it).
    pub fn set_source_format(&mut self, key: &str, choice: crate::log_format::FormatChoice) -> bool {
        if self.source_formats.get(key) == Some(&choice) {
            return false;
        }
        self.source_formats.insert(key.to_string(), choice);
        self.rebuild = true;
        // A Log Space of one file reads it with this.
        self.apply_format_soon();
        true
    }

    /// Every file's Source File's Log Format at once (an Undo puts back the
    /// map it replaced). Returns whether that changed anything.
    pub fn replace_source_formats(&mut self, formats: BTreeMap<String, crate::log_format::FormatChoice>) -> bool {
        if self.source_formats == formats {
            return false;
        }
        self.source_formats = formats;
        self.rebuild = true;
        self.apply_format_soon();
        true
    }

    /// What each file reads with when Shown Alone (ADR-0029): its Source File's
    /// Log Format, else its own (None: Auto-detect). Never what the whole Log
    /// Space reads with, which is `reading`.
    pub fn alone_formats(&self) -> Vec<Option<crate::log_format::LogFormat>> {
        let lib = crate::formats::library();
        self.files.iter().map(|f| crate::log_format::alone_format(&lib, self.source_formats.get(&f.format_key()), f.own.as_ref()).cloned()).collect()
    }

    /// The Source File's Log Format of the file at place `i` (None: it has none).
    #[cfg(test)]
    pub fn source_format_of(&self, i: usize) -> Option<&crate::log_format::FormatChoice> {
        self.files.get(i).and_then(|f| self.source_formats.get(&f.format_key()))
    }

    /// What its files are read with now.
    pub fn reading(&self) -> &crate::space::Reading {
        &self.reading
    }

    /// The id of the Log Format its files are read with now (None: Auto-detect).
    pub fn reading_format_id(&self) -> Option<String> {
        self.reading.format.as_ref().map(|f| f.id.clone())
    }

    /// Renames the space (`file` None) or one of its files; the next build shows it.
    pub fn rename(&mut self, file: Option<usize>, new: String) -> bool {
        match file {
            None => self.name = new,
            Some(i) => match self.files.get_mut(i) {
                Some(f) => f.name = new,
                None => return false,
            },
        }
        self.rebuild = true;
        true
    }

    /// The Clock Offset of `device` (a Device's name, or [`LOCAL_DEVICE`](super::LOCAL_DEVICE) for
    /// this computer's files) in milliseconds: 0 when none was set. What the
    /// user set, whether or not `raw_time` is on.
    pub fn clock_offset(&self, device: &str) -> i64 {
        self.clock_offsets.get(device).copied().unwrap_or(0)
    }

    /// Sets the Clock Offset of `device` to `ms` milliseconds, rounded to
    /// 100 ms and kept within ±1 hour; 0 takes the entry away. Rows are
    /// ordered by the adjusted time, so the next build is made from scratch
    /// (like a file added or removed) and one under way is not taken in
    /// ([`Self::version`]). Returns whether the offset changed.
    pub fn set_clock_offset(&mut self, device: &str, ms: i64) -> bool {
        let step = CLOCK_OFFSET_STEP_MS;
        let ms = ((ms as f64 / step as f64).round() as i64 * step).clamp(-CLOCK_OFFSET_MAX_MS, CLOCK_OFFSET_MAX_MS);
        if self.clock_offset(device) == ms {
            return false;
        }
        if ms == 0 {
            self.clock_offsets.remove(device);
        } else {
            self.clock_offsets.insert(device.to_string(), ms);
        }
        self.version += 1;
        // The offset orders the rows in Time only: elsewhere it is kept, not applied.
        self.rebuild |= self.order.is_time();
        true
    }

    /// Turns "Giờ như trong file" on or off: while on, rows show and are
    /// ordered by the time in the file and the offsets stay as set. Returns
    /// whether it changed.
    pub fn set_raw_time(&mut self, raw: bool) -> bool {
        if self.raw_time == raw {
            return false;
        }
        self.raw_time = raw;
        self.version += 1;
        self.rebuild |= self.order.is_time();
        true
    }

    /// Takes the offsets and the switch as kept with the Log Space (opening
    /// it again); no build is asked for, it has none yet.
    pub fn load_clock(&mut self, offsets: BTreeMap<String, i64>, raw: bool) {
        self.clock_offsets = offsets.into_iter().filter(|(_, ms)| *ms != 0).collect();
        self.raw_time = raw;
    }

    /// The Clock Offset in force for the rows of file `file` (its place in
    /// `files`), in milliseconds: its place's offset, or 0 while `raw_time`
    /// is on, or whatever the offset is when the Row Order is not Time (the
    /// offsets are kept, and apply again in Time). The TIMESTAMP cell of such
    /// a row shows the time in the file plus this, and `+1.20s` beside it
    /// when it is not 0. 0 for no such file.
    pub fn offset_for_row(&self, file: usize) -> i64 {
        match self.files.get(file) {
            Some(f) if self.order.is_time() && !self.raw_time => self.clock_offset(f.place()),
            _ => 0,
        }
    }

    /// The Row Order a Log Space opens with, as kept with it: a value that
    /// does not fit a Live Log Space (Auto) is the default, Received. Asks
    /// for no build: it has none yet.
    pub fn load_order(&mut self, order: RowOrder) {
        self.order = if order.allowed(true) { order } else { RowOrder::default_for(true) };
    }

    /// The same space with Row Order `order` (see [`Self::load_order`]).
    #[cfg(test)]
    #[must_use]
    pub fn with_order(mut self, order: RowOrder) -> Self {
        self.load_order(order);
        self
    }

    /// Orders the rows by `order` from now on: built from scratch next time
    /// (from the order the lines came in for Received), and a build under
    /// way is not taken in. Returns whether it changed: false for the same
    /// order, or one a Live Log Space cannot have (Auto).
    pub fn set_row_order(&mut self, order: RowOrder) -> bool {
        if self.order == order || !order.allowed(true) {
            return false;
        }
        self.order = order;
        self.version += 1;
        self.rebuild = true;
        true
    }

    /// The files are listed in the order `listed` (the places in `files` the user
    /// dragged them to; see [`LiveSpace::listed`]). Returns whether that changed
    /// how the rows are ordered: it asks for a build then, in File order.
    pub fn set_listed(&mut self, listed: Vec<usize>) -> bool {
        if self.listed == listed {
            return false;
        }
        self.listed = listed;
        if self.order == RowOrder::File {
            self.version += 1;
            self.rebuild = true;
        }
        true
    }

    /// Lines the Scope dropped in every file since they were followed.
    pub fn dropped(&self) -> u64 {
        self.files.iter().map(LiveFile::dropped).sum()
    }

    /// The kinds of source the files are, once each: what the Scope's hint names.
    pub fn source_kinds(&self) -> Vec<SourceKind> {
        let mut kinds = Vec::new();
        for f in &self.files {
            let kind = f.source_kind();
            if !kinds.contains(&kind) {
                kinds.push(kind);
            }
        }
        kinds
    }

    /// The Scope is now `scope`: the lines that come are read under it, and
    /// the lines held stay. Returns how many of them it does not keep (for
    /// the toast and the chip's "held outside").
    pub fn set_scope(&mut self, scope: Arc<ScopeTest>) -> u64 {
        for f in &mut self.files {
            f.set_scope(scope.clone());
        }
        self.held_outside()
    }

    /// The Scope is now `scope`, and it keeps more lines than before (a Hide
    /// removed, a Show added, conditions cleared, Scope off): each file that
    /// can be read again starts again on a new source from `follow`, which
    /// reads its newest Live Window lines under it (what is held goes, as in
    /// [`Self::reread`]); a one-way stream (`follow` is not asked) only keeps
    /// the lines that come, and what it dropped does not come back. Returns
    /// how many files are read again.
    pub fn widen_scope(&mut self, scope: Arc<ScopeTest>, mut follow: impl FnMut(&LiveFile) -> Option<SourceHandle>) -> usize {
        let window = self.limits.window;
        let mut again = Vec::new();
        for f in &mut self.files {
            f.set_scope(scope.clone());
            if !f.is_rereadable() || f.asleep {
                continue;
            }
            if let Some(h) = follow(f) {
                f.restart(h, window);
                f.status = SourceStatus::Connecting;
                f.asked = false;
                f.asks = 0;
                again.push(f.uid);
            }
        }
        for &uid in &again {
            // Read again from scratch: its lines start again in the order they came in.
            self.forget(uid);
        }
        if !again.is_empty() {
            self.version += 1;
            self.rebuild = true;
        }
        again.len()
    }

    /// Lines held that the Scope now in force does not keep, in every file.
    pub fn held_outside(&self) -> u64 {
        self.files.iter().map(LiveFile::held_outside).sum()
    }

    /// "Drop them now": the lines held outside the Scope go at once from
    /// every file, the space is built again. Returns how many went.
    pub fn drop_outside(&mut self) -> u64 {
        let mut dropped = 0;
        for i in 0..self.files.len() {
            let n = self.files[i].drop_outside();
            if n > 0 {
                // The order the lines of this file came in is lost with the lines that went: they follow the others.
                let f = &self.files[i];
                self.arrived.retain(|&(uid, _)| uid != f.uid);
                for line in 0..f.held() {
                    self.arrived.push_back((f.uid, f.first + line as i64));
                }
            }
            dropped += n;
        }
        if dropped > 0 {
            self.version += 1;
            self.rebuild = true;
        }
        dropped
    }

    /// Builds again from what it holds, whatever the Row Order (the order of the files changed).
    pub fn force_rebuild(&mut self) {
        self.version += 1;
        self.rebuild = true;
    }

    /// Forgets the lines of the file with `uid` in the order they came in.
    pub(super) fn forget(&mut self, uid: u64) {
        self.arrived.retain(|&(u, _)| u != uid);
    }

    pub fn add(&mut self, f: LiveFile) {
        // A file joining a space no tab reads reads nothing either.
        if self.hidden {
            f.send(SourceCommand::Pause);
        }
        self.files.push(f);
        self.rebuild = true;
        self.apply_format();
    }

    /// No tab reads it any more (`hidden`), or one reads it again: its
    /// sources are Paused, or Resumed to read on from where they stopped
    /// (a Remote File from its offset on the Device, a Local Live File from
    /// the byte reached; a file rotated or cut meanwhile gives its Break).
    /// What they sent before is left in their channels for the next pump.
    /// The order the lines came in is kept meanwhile (a Dormant tab), and
    /// goes with the space when its last tab closes. Returns whether it changed.
    pub fn set_hidden(&mut self, hidden: bool) -> bool {
        if self.hidden == hidden {
            return false;
        }
        self.hidden = hidden;
        self.flags.hidden.store(hidden, Ordering::Release);
        if hidden {
            self.save_checkpoints();
        }
        let c = if hidden { SourceCommand::Pause } else { SourceCommand::Resume };
        for f in &self.files {
            f.send(c.clone());
        }
        true
    }

    /// Whether everything its sources sent was taken in by a pump (while
    /// the user has it Paused, what waits for Resume counts as taken).
    pub fn drained(&self) -> bool {
        self.files.iter().all(|f| f.handle.events.is_empty() && (self.paused.is_some() || f.pending.is_empty()))
    }

    /// Whether it can go Dormant keeping its lines (decision 4): every file
    /// keeps them in a Remote Cache. A Local Live File, a Browser Console or
    /// a Logcat keeps its text in memory: such a Log Space goes Dormant as
    /// before, its lines let go.
    pub fn can_sleep(&self) -> bool {
        !self.files.is_empty() && self.files.iter().all(LiveFile::cached)
    }

    /// Goes Dormant ([`LiveFile::sleep`]): nothing is read and no Line Index
    /// or build is held; the lines stay in the Remote Caches.
    pub fn sleep(&mut self) {
        for f in &mut self.files {
            f.sleep();
        }
        self.dormant = true;
        self.hidden = false;
        self.flags.dormant.store(true, Ordering::Release);
        self.flags.hidden.store(false, Ordering::Release);
        self.built = None;
        self.had.clear();
        self.built_first.clear();
        self.removed.clear();
        self.rebuild = true;
        self.version += 1;
    }

    /// Chosen again after [`Self::sleep`]: each file is indexed again from
    /// its Remote Cache and reads on with the source `open` makes for it,
    /// given where it stopped (None: read it again from its Starting Time,
    /// what it kept going). A file whose Remote Cache failed reads nothing.
    /// `link` is asked, after `open`, for the link of a Log Terminal's source.
    pub fn wake(&mut self, mut open: impl FnMut(&LiveFile, Option<crate::device::ResumeFrom>) -> Result<SourceHandle, String>, mut link: impl FnMut() -> Option<TerminalLink>) {
        let window = self.limits.window;
        for f in &mut self.files {
            if f.cache_error.is_some() {
                f.asleep = false;
                f.parsed = LiveFile::index(f.text.source(), &f.options);
                continue;
            }
            let resume = f.resume_point();
            // A Log Terminal's lines are never read again from scratch: what it held stays.
            let fresh = resume.is_none() && f.what != Follow::Terminal;
            let handle = open(f, resume);
            if f.what == Follow::Terminal
                && let Some(link) = link()
            {
                f.terminal = Some(link);
            }
            f.wake(handle, fresh, window);
        }
        self.dormant = false;
        self.flags.dormant.store(false, Ordering::Release);
        self.rebuild = true;
        self.version += 1;
    }

    /// What its files could not keep in their Remote Cache, each said once
    /// (decision 8).
    pub fn take_notices(&mut self) -> Vec<String> {
        self.files.iter_mut().filter_map(|f| f.notice.take()).collect()
    }

    /// The bytes of the lines its files hold in memory.
    pub fn held_bytes(&self) -> u64 {
        self.files.iter().map(LiveFile::held_bytes).sum()
    }

    /// Whether `what` on `device` is followed here already.
    pub fn follows(&self, device: &str, what: &Follow) -> bool {
        self.files.iter().any(|x| x.device == device && x.what == *what)
    }

    /// Files followed into this space (none followed here already, see
    /// [`Self::follows`]). Only when at least one joins does the space
    /// change: a build under way is not taken in, and a space of one file
    /// followed with `keep` takes that file's Log Format (ADR-0022), so its
    /// columns stay. Nothing joining (a file followed again) changes nothing.
    pub fn join(&mut self, files: Vec<LiveFile>, keep: bool) {
        if files.is_empty() {
            return;
        }
        self.version += 1;
        if keep && self.files.len() == 1 {
            self.format = None;
        }
        for f in files {
            self.add(f);
        }
    }

    /// Takes what the sources sent. Returns whether anything shown changed.
    /// The lines it takes are added, sorted by their own time, to the order
    /// the lines came in ([`Self::arrived`]).
    pub fn pump(&mut self) -> bool {
        if self.dormant {
            return false;
        }
        let mut changed = false;
        // A Logcat was edited: its own Log Format may have changed, so the files read again.
        let mut reformat = false;
        let limits = self.limits;
        // What this pump did to the order: new lines at the end of each file,
        // older lines read above, and the files whose oldest lines left.
        let mut note = Note { fresh: vec![0; self.files.len()], front: Vec::new() };
        let mut trimmed: Vec<usize> = Vec::new();
        for (i, f) in self.files.iter_mut().enumerate() {
            let mut taken = 0;
            // What waited while Paused first, in the order it came (Resume
            // leaves it to the pump, off the UI thread).
            if self.paused.is_none() {
                let counted = f.pending.left() > 0;
                while let Some((ev, partly)) = f.pending.pop_front() {
                    reformat |= matches!(ev, SourceEvent::CommandChanged { .. });
                    f.pre_kept = true;
                    f.partly = partly;
                    let structural = f.apply_noted(ev, &limits, i, &mut note);
                    f.pre_kept = false;
                    self.rebuild |= structural;
                    changed = true;
                }
                // Lines left while they waited: those held before Pause go now, before
                // more lines come, so that the Break with the count does not go with them.
                if counted && f.keep_window(&limits) {
                    self.rebuild = true;
                    changed = true;
                    trimmed.push(i);
                }
            }
            while taken < LINES_PER_PUMP {
                let Ok(mut ev) = f.handle.events.try_recv() else { break };
                taken += match &ev {
                    SourceEvent::Append { lines, .. } | SourceEvent::Tail { lines, .. } => lines.len().max(1),
                    _ => 1,
                };
                // While Paused, lines wait; how the connection is shown at once.
                let now_too = matches!(ev, SourceEvent::Status(_) | SourceEvent::Problem(_) | SourceEvent::Processes(_));
                if self.paused.is_some() && !now_too {
                    // The Scope judges the lines as they come, even while Paused: a line it does not
                    // keep is not stored and does not count as a new line waiting.
                    match &mut ev {
                        SourceEvent::Append { lines, bytes, .. } => {
                            let (kept, lens) = f.keep(std::mem::take(lines), std::mem::take(bytes));
                            (*lines, *bytes) = (kept, lens);
                            f.waiting += lines.len();
                        }
                        SourceEvent::Tail { lines, bytes, .. } => {
                            let (kept, lens) = f.keep(std::mem::take(lines), std::mem::take(bytes));
                            (*lines, *bytes) = (kept, lens);
                        }
                        _ => {}
                    }
                    let partly = std::mem::take(&mut f.partly);
                    f.pending.push(ev, partly);
                    changed = true;
                    continue;
                }
                reformat |= matches!(ev, SourceEvent::CommandChanged { .. });
                let structural = f.apply_noted(ev, &limits, i, &mut note);
                self.rebuild |= structural;
                changed = true;
            }
            // What waits is held to the Live Window too.
            if self.paused.is_some() {
                f.waiting = f.waiting.saturating_sub(f.pending.trim(limits.window));
            }
            if f.keep_window(&limits) {
                self.rebuild = true;
                changed = true;
                trimmed.push(i);
            }
        }
        self.record(note, &trimmed);
        if reformat {
            self.apply_format();
            changed = true;
        }
        changed
    }

    /// Writes what a pump took in the order the lines came in: the lines of
    /// the files in `trimmed` that left the Live Window go, older lines read
    /// go in front as one block (in file order, an older Generation above),
    /// and the new lines of every file go at the end, sorted by their own time
    /// (no Clock Offset), then by file, then by line.
    pub(super) fn record(&mut self, note: Note, trimmed: &[usize]) {
        if !trimmed.is_empty() {
            let cut: Vec<(u64, i64)> = trimmed.iter().map(|&i| (self.files[i].uid, self.files[i].first)).collect();
            self.arrived.retain(|&(uid, seq)| !cut.iter().any(|&(u, first)| u == uid && seq < first));
        }
        let mut front = note.front;
        if !front.is_empty() {
            // One block: file after file, each from its oldest line up.
            front.sort_unstable();
            let mut block: Vec<(u64, i64)> = Vec::new();
            for (i, from, to) in front {
                let f = &self.files[i];
                let (lo, hi) = (from.max(f.first), to.min(f.next_seq()));
                block.extend((lo..hi).map(|seq| (f.uid, seq)));
            }
            for e in block.into_iter().rev() {
                self.arrived.push_front(e);
            }
        }
        let fresh: Vec<usize> = self.files.iter().zip(&note.fresh).map(|(f, n)| (*n).min(f.held())).collect();
        if fresh.iter().any(|&n| n > 0) {
            let had: Vec<usize> = self.files.iter().zip(&fresh).map(|(f, n)| f.held() - n).collect();
            let files = self.space_files();
            for (i, line) in Space::sort_tick(&files, &had) {
                let f = &self.files[i];
                self.arrived.push_back((f.uid, f.first + line as i64));
            }
            self.ticks += 1;
        }
        let held: usize = self.files.iter().map(LiveFile::held).sum();
        if self.arrived.len() != held {
            self.repair_arrived();
        }
    }

    /// The files as a build reads them, but for what a row key and a Clock
    /// Offset add ([`Self::plan`]).
    pub(super) fn space_files(&self) -> Vec<SpaceFile> {
        self.files.iter().map(|f| SpaceFile::read(f.name.clone(), PathBuf::from(f.label()), f.parsed.clone())).collect()
    }

    /// Makes `arrived` say every line held once, whatever went wrong: what is
    /// right in it stays in its order, the lines it misses come at the end.
    pub(super) fn repair_arrived(&mut self) {
        log::warn!("live space {}: the order lines came in did not match the lines held ({} against {}); repaired", self.name, self.arrived.len(), self.files.iter().map(LiveFile::held).sum::<usize>());
        let mut seen: Vec<Vec<bool>> = self.files.iter().map(|f| vec![false; f.held()]).collect();
        let files = &self.files;
        self.arrived.retain(|&(uid, seq)| {
            let Some(i) = files.iter().position(|f| f.uid == uid) else { return false };
            let line = seq - files[i].first;
            if line < 0 || line as usize >= seen[i].len() || seen[i][line as usize] {
                return false;
            }
            seen[i][line as usize] = true;
            true
        });
        for (f, seen) in self.files.iter().zip(&seen) {
            for (line, _) in seen.iter().enumerate().filter(|(_, s)| !**s) {
                self.arrived.push_back((f.uid, f.first + line as i64));
            }
        }
        // Rows keep the place of a line, so the next build starts again.
        self.rebuild = true;
    }

    pub fn pause(&mut self) {
        if self.paused.is_none() {
            self.paused = Some(now());
        }
        self.save_checkpoints();
    }

    /// Every file's last Checkpoint is written to its Remote Cache now.
    fn save_checkpoints(&mut self) {
        for f in &mut self.files {
            f.save_checkpoint();
        }
    }

    /// The Checkpoints due to be written (each about once a second), to write
    /// after this space's lock is let go.
    pub fn take_checkpoint_saves(&mut self) -> Vec<CheckpointSave> {
        self.files.iter_mut().filter_map(|f| f.text.take_due_save()).collect()
    }

    /// Resume: what waited is applied by the next pump, in the order it came.
    pub fn resume(&mut self) {
        self.paused = None;
        for f in &mut self.files {
            f.waiting = 0;
        }
    }

    /// New lines waiting while Paused, all files together.
    pub fn waiting(&self) -> usize {
        self.files.iter().map(|f| f.waiting).sum()
    }

    /// Lines that came while Paused and left the Live Window before Resume,
    /// all files together.
    pub fn left_waiting(&self) -> usize {
        self.files.iter().map(|f| f.pending.left()).sum()
    }

    /// What [`Self::clear`] is about to take from the Log Terminals of this
    /// space, for [`Self::put_back`]: their lines, Breaks and Generations.
    pub fn text_to_keep(&self) -> Vec<ClearedText> {
        self.files
            .iter()
            .enumerate()
            .filter(|(_, f)| f.what == Follow::Terminal && f.held() > 0)
            .map(|(file, f)| ClearedText { file, bytes: f.bytes(), breaks: f.breaks.clone(), generations: f.generations.clone() })
            .collect()
    }

    /// Puts back what a Clear took from the Log Terminals: their lines above
    /// those written since (a command that runs goes on), with the Breaks.
    /// Returns the lines put back. Their Arrival Times are not kept.
    pub fn put_back(&mut self, kept: &[ClearedText]) -> usize {
        let mut put = 0;
        for k in kept {
            let Some(f) = self.files.get_mut(k.file).filter(|f| f.what == Follow::Terminal) else { continue };
            let pieces: Vec<&[u8]> = k.bytes.split_inclusive(|b| *b == b'\n').collect();
            let lines: Vec<String> = pieces.iter().map(|p| String::from_utf8_lossy(p).trim_end_matches(['\n', '\r']).to_string()).collect();
            let lens: Vec<u32> = pieces.iter().map(|p| p.len() as u32).collect();
            if lines.is_empty() {
                continue;
            }
            f.prepend(&lines, &lens, None);
            // What was written since moved down with its Breaks; the old ones go above them.
            for (at, text) in &k.breaks {
                f.breaks.entry(*at).and_modify(|t| *t = format!("{text} · {t}")).or_insert_with(|| text.clone());
            }
            for (at, name) in &k.generations {
                f.generations.entry(*at).or_insert_with(|| name.clone());
            }
            f.cleared = None;
            put += lines.len();
        }
        if put > 0 {
            self.arrived.clear();
            self.rebuild = true;
        }
        put
    }

    /// Drops every line held (the files on the Device are unchanged): only
    /// new lines show from now on. Lines waiting while Paused stay. Returns
    /// the lines freed.
    pub fn clear(&mut self) -> usize {
        let at = now();
        let mut freed = 0;
        for f in &mut self.files {
            let n = f.held();
            freed += n;
            f.set(Change::Clear, 0);
            f.breaks.clear();
            f.generations.clear();
            f.cleared = Some((at.clone(), n));
            f.loading = None;
            f.older_left = false;
            // The older lines Load more read are gone: what comes now fills a Live Window again.
            f.window = self.limits.window;
            f.send(SourceCommand::Clear);
        }
        // Nothing held: the order the lines came in starts again.
        self.arrived.clear();
        self.rebuild = true;
        freed
    }

    /// Load more: each Remote File reads `n` (`LOAD_MORE_STEP` when
    /// `None`) older lines, up to the Full Read Limit. Returns the files
    /// that read, and those at the Full Read Limit.
    pub fn load_more(&mut self, n: Option<usize>) -> (usize, usize) {
        let limits = self.limits;
        let (mut reading, mut at_limit) = (0, 0);
        for f in &mut self.files {
            if f.is_command() || f.cleared.is_some() || !f.more_on_device() || f.loading.is_some() {
                continue;
            }
            let held = f.held();
            if held >= limits.full {
                at_limit += 1;
                continue;
            }
            let target = (held + n.unwrap_or(limits.step)).min(limits.full);
            f.window = target;
            f.loading = Some((held, target - held));
            f.ask(f.held_lines() + target - held);
            reading += 1;
        }
        (reading, at_limit)
    }

    /// Whether Load more can read anything now.
    pub fn can_load_more(&self) -> bool {
        self.files.iter().any(|f| !f.is_command() && f.cleared.is_none() && f.more_on_device() && f.loading.is_none() && f.held() < self.limits.full)
    }

    /// Stops Load more, keeping the lines read so far.
    pub fn cancel_load(&mut self) {
        for f in &mut self.files {
            if f.loading.take().is_some() {
                f.window = f.held().max(self.limits.window);
                // The source reads no more older lines than it has now.
                f.ask(f.held_lines());
            }
        }
    }

    /// Back to Live Window: each file read past the Live Window starts again
    /// on a new source from `follow`, which reads its newest Live Window
    /// lines. (Its old source counts the lines it read as held: dropping
    /// them here would leave Load more nothing to read.)
    pub fn back_to_window(&mut self, mut follow: impl FnMut(&LiveFile) -> Option<SourceHandle>) {
        let limits = self.limits;
        let mut restarted = Vec::new();
        for f in &mut self.files {
            if f.window <= limits.window && f.loading.is_none() {
                continue;
            }
            if let Some(h) = follow(f) {
                f.restart(h, limits.window);
                restarted.push(f.uid);
                self.rebuild = true;
            }
        }
        for uid in restarted {
            self.forget(uid);
        }
    }

    /// Retry now: every file waiting to reconnect tries at once.
    pub fn retry(&mut self) {
        self.retry_where(|_| true);
    }

    /// [`LiveSpace::retry`] for the files of `device` only.
    pub fn retry_device(&mut self, device: &str) {
        self.retry_where(|d| d == device);
    }

    fn retry_where(&mut self, on: impl Fn(&str) -> bool) {
        for f in self.files.iter_mut().filter(|f| on(&f.device)) {
            // A browser that cannot be used (not Chromium) waits for this too.
            if f.lost.is_some() || f.needs_sign_in() || (f.what.is_browser() && matches!(f.status, SourceStatus::Error(_))) {
                f.asks = 0;
                f.reconnect();
            }
        }
    }

    /// Files that need the user to sign in to their Device and have not
    /// asked yet: the Devices to ask (each once).
    pub fn take_sign_ins(&mut self) -> Vec<String> {
        let mut devices = Vec::new();
        for f in &mut self.files {
            if f.needs_sign_in() && !f.asked && f.asks < 3 {
                f.asked = true;
                f.asks += 1;
                if !devices.contains(&f.device) {
                    devices.push(f.device.clone());
                }
            }
        }
        devices
    }

    /// Files that asked for a sign-in to `device`, which is connected now: read again.
    pub fn signed_in(&mut self, device: &str) {
        for f in &mut self.files {
            if f.asked && f.device == device && f.needs_sign_in() {
                f.reconnect();
            }
        }
    }

    /// Stops following file `i` and takes it out (never the last file);
    /// its name, for what the app says.
    pub fn remove(&mut self, i: usize) -> Option<String> {
        if self.files.len() < 2 || i >= self.files.len() {
            return None;
        }
        let f = self.files.remove(i);
        f.send(SourceCommand::Close);
        self.forget(f.uid);
        // Its Source File's Log Format goes, unless a file of the same name stays.
        let key = f.format_key();
        if !self.files.iter().any(|x| x.format_key() == key) {
            self.source_formats.remove(&key);
        }
        self.removed.push(i);
        self.rebuild = true;
        self.apply_format();
        let name = f.name.clone();
        // Out of the Log Space: its Remote Cache goes.
        f.forget_cache();
        Some(name)
    }

    /// Edit… changed only the Starting Time of file `i`: it is the same
    /// file, read again from scratch on `handle` (the lines it held go; a
    /// Bookmark keeps them as no longer held). `false`: no such file.
    pub fn reread(&mut self, i: usize, handle: SourceHandle) -> bool {
        let window = self.limits.window;
        let Some(f) = self.files.get_mut(i) else { return false };
        f.restart(handle, window);
        f.status = SourceStatus::Connecting;
        f.asked = false;
        f.asks = 0;
        let uid = f.uid;
        // Read again from scratch: its lines start again in the order they came in.
        self.forget(uid);
        self.rebuild = true;
        true
    }

    /// Edit… changed the path or Device of file `i`: `f` takes its place
    /// (its place in the space, so its File View stays) and the old file
    /// stops being followed. Its lines are another file's: they go, from
    /// Bookmarks too ([`Self::same_file`]). The old file's name.
    pub fn swap(&mut self, i: usize, mut f: LiveFile) -> Option<String> {
        let old = self.files.get_mut(i)?;
        old.send(SourceCommand::Close);
        // Places among every line held only grow: a line of the new file is never taken for one of the old.
        f.first = old.next_seq();
        f.swapped = true;
        let old = std::mem::replace(old, f);
        let (name, uid) = (old.name.clone(), old.uid);
        // Another file now: the old one's Remote Cache goes.
        old.forget_cache();
        // The new file has a uid of its own, so its lines start fresh; the old file's go.
        self.forget(uid);
        self.rebuild = true;
        self.apply_format();
        Some(name)
    }

    /// Edit… of a Live Glob, in one change: `files` join, and those at the
    /// places `out` (places now) are taken out, as Remove from Log Space
    /// does (never the last file). The names of those taken out.
    pub fn regroup(&mut self, files: Vec<LiveFile>, mut out: Vec<usize>) -> Vec<String> {
        self.join(files, false);
        out.sort_unstable();
        out.dedup();
        let mut gone: Vec<String> = out.into_iter().rev().filter_map(|i| self.remove(i)).collect();
        gone.reverse();
        gone
    }

    pub fn close(&self) {
        for f in &self.files {
            f.send(SourceCommand::Close);
        }
    }

    /// The Log Space as it is now, if it changed since it was last built:
    /// new lines are added to the last build; anything else builds it again.
    pub fn build(&mut self, buckets: usize, labels: usize) -> Option<Arc<Space>> {
        self.reread_here();
        let p = self.prepare(buckets, labels)?;
        self.commit(p)
    }

    /// [`Self::build`]'s new build, not taken in yet: the slow part, which
    /// runs off the UI thread (the rows of the last build stay those shown
    /// until [`Self::commit`]).
    pub fn prepare(&self, buckets: usize, labels: usize) -> Option<Prepared> {
        Some(self.plan()?.build(buckets, labels))
    }

    /// What the next build is made from, if the space changed since it was
    /// last built ([`Plan::build`] makes it, out of the lock). While Paused
    /// only a change made by the user (Clear, Rename, a file removed or
    /// added, a Log Format) builds it again: new lines a pump took in before
    /// Pause wait for Resume like those that came after.
    pub fn plan(&self) -> Option<Plan> {
        // Lines still to be indexed with their new Log Format: built once they are (`reread`).
        if self.files.iter().any(|f| f.stale.is_some()) {
            return None;
        }
        if self.dormant {
            return None;
        }
        let now: Vec<usize> = self.files.iter().map(|f| f.held()).collect();
        if !self.rebuild && self.built.is_some() && (now == self.had || self.paused.is_some()) {
            return None;
        }
        let alone = self.alone_formats();
        // The last build is added to only while each file reads the same alone, and
        // while what is added is the lines of one pump (Received): the order they
        // came in is that of the pump's own sorting; more pumps are built from it.
        // A file's lines go in the middle of the rows in File order.
        let firsts: Vec<i64> = self.files.iter().map(|f| f.first).collect();
        // Only lines were added at the end of each file since the last build.
        let grown = self.built.is_some() && !self.rebuild && self.built_first == firsts && now.len() == self.had.len() && now.iter().zip(&self.had).all(|(n, h)| n >= h);
        // What goes after the rows of the last build when the Space cannot place it itself.
        let (adds, extra) = match self.order {
            RowOrder::Time => (true, None),
            RowOrder::Received if self.ticks <= 1 => (true, None),
            RowOrder::Received => match grown.then(|| self.tail_rows(&now)).flatten() {
                Some(rows) => (true, Some(rows)),
                None => (false, None),
            },
            RowOrder::File | RowOrder::Auto => match grown.then(|| self.file_tail_rows(&now)).flatten() {
                Some(rows) => (true, Some(rows)),
                None => (false, None),
            },
        };
        let base = match (&self.built, self.rebuild) {
            (Some(b), false) if adds && b.alone_formats_are(&alone) => Some((b.clone(), self.had.clone())),
            _ => None,
        };
        let extra = extra.filter(|_| base.is_some());
        let files = self.files.iter().enumerate().map(|(i, f)| SpaceFile::read(f.name.clone(), PathBuf::from(f.label()), f.parsed.clone()).with_clock_offset_ms(self.offset_for_row(i)).with_row_key(f.uid, f.first)).collect();
        // The order the lines came in, for a build from scratch in Received.
        let arrived = (base.is_none() && self.order == RowOrder::Received).then(|| self.arrived.iter().copied().collect());
        Some(Plan { base, name: self.name.clone(), files, reading: self.reading.clone(), alone, had: now, first: self.files.iter().map(|f| f.first).collect(), version: self.version, order: self.order, listed: crate::row_order::listed_order(&self.listed, self.files.len()), arrived, uids: self.files.iter().map(|f| f.uid).collect(), ticks: self.ticks, extra })
    }

    /// Received over several pumps: the lines that came after the last build,
    /// in the order they came (the end of `arrived`, as a build from scratch
    /// reads it), each as (file, line). Costs the batch, not all lines. None
    /// when they are not exactly the lines the files took.
    fn tail_rows(&self, now: &[usize]) -> Option<Vec<(usize, usize)>> {
        let want: usize = now.iter().zip(&self.had).map(|(n, h)| n - h).sum();
        let mut out = Vec::with_capacity(want);
        for &(uid, seq) in self.arrived.iter().rev() {
            if out.len() > want {
                return None;
            }
            let Some(f) = self.files.iter().position(|f| f.uid == uid) else { continue };
            let line = seq - self.files[f].first;
            if line < 0 || (line as usize) < self.had[f] {
                // Older than the last build: so is every line before it.
                break;
            }
            if line as usize >= now[f] {
                return None;
            }
            out.push((f, line as usize));
        }
        out.reverse();
        (out.len() == want && want > 0).then_some(out)
    }

    /// File order: the new lines of the one file that took lines, when no file
    /// listed after it holds any (its block is the last), as (file, line).
    fn file_tail_rows(&self, now: &[usize]) -> Option<Vec<(usize, usize)>> {
        let mut grown = (0..now.len()).filter(|&i| now[i] > self.had[i]);
        let (Some(last), None) = (grown.next(), grown.next()) else { return None };
        let listed = crate::row_order::listed_order(&self.listed, self.files.len());
        let at = listed.iter().position(|&i| i == last)?;
        if listed[at + 1..].iter().any(|&i| now[i] > 0) {
            return None;
        }
        Some((self.had[last]..now[last]).map(|line| (last, line)).collect())
    }

    /// A file waits on a lost connection or on a sign-in: the UI keeps
    /// showing it (the next try's countdown, the sign-in dialog) on every tick.
    pub fn needs_ui(&self) -> bool {
        self.files.iter().any(|f| f.lost.is_some() || f.asked || f.needs_sign_in())
    }

    /// Takes in a build [`Self::prepare`] made: it is the last build from
    /// now on. None when the space changed since it was prepared (it is
    /// built again next time).
    pub fn commit(&mut self, p: Prepared) -> Option<Arc<Space>> {
        if p.version != self.version {
            return None;
        }
        self.built = Some(p.space.clone());
        self.had = p.had;
        self.built_first = p.first;
        self.removed.clear();
        for f in &mut self.files {
            f.swapped = false;
        }
        self.ticks = self.ticks.saturating_sub(p.ticks);
        self.rebuild = false;
        self.version += 1;
        Some(p.space)
    }

    /// The rows of the last build (or of file `part` shown alone) whose lines
    /// came after `marks` (each file's [`LiveFile::next_seq`] then; a file
    /// added since counts all its lines), sorted.
    #[cfg(test)]
    pub fn new_rows(&self, marks: &[i64], part: Option<usize>) -> Vec<usize> {
        self.rows_held(&self.lines_since(marks, part), part)
    }

    /// The lines that came after `marks` (as [`Self::new_rows`] takes them):
    /// each one's file and its place among every line that file held, which
    /// stays the same while rows move (older lines left, a clear).
    pub fn lines_since(&self, marks: &[i64], part: Option<usize>) -> Vec<(usize, i64)> {
        let mut out = Vec::new();
        for (i, f) in self.files.iter().enumerate() {
            if part.is_some_and(|p| p != i) {
                continue;
            }
            let m = marks.get(i).copied().unwrap_or(f.first).max(f.first);
            out.extend((m..f.next_seq()).map(|seq| (i, seq)));
        }
        out
    }

    /// The rows of the last build (or of file `part` alone) of those of
    /// `lines` still held, sorted: none once they all left.
    pub fn rows_held(&self, lines: &[(usize, i64)], part: Option<usize>) -> Vec<usize> {
        let found = self.rows_held_of(lines, part);
        let mut rows: Vec<usize> = lines.iter().filter_map(|l| found.get(l).copied()).collect();
        rows.sort_unstable();
        rows
    }

    /// The row of the last build (or of file `part` alone) of line `seq` of
    /// file `i`, while it is held.
    pub fn row_held(&self, i: usize, seq: i64, part: Option<usize>) -> Option<usize> {
        let space = self.built.as_ref()?;
        let line = self.line_held(i, seq)?;
        if part.is_some() { Some(line) } else { space.row_of(i, line) }
    }

    /// The line in file `i` of line `seq`, while the last build holds it.
    pub(super) fn line_held(&self, i: usize, seq: i64) -> Option<usize> {
        // As the last build holds it: a pump may have moved the file since
        // (on the worker), and its build is not taken in yet.
        let (first, had) = (*self.built_first.get(i)?, *self.had.get(i)?);
        (seq >= first && seq < first + had as i64).then(|| (seq - first) as usize)
    }

    /// Row `row` of the last build (or of file `part` alone, by its place
    /// then): its file now, its place among every line that file held, and
    /// the number it shows with (1-based). None when its file was removed
    /// since, or Edit… made it another file.
    pub fn line_at(&self, row: usize, part: Option<usize>) -> Option<(usize, i64, usize)> {
        let space = self.built.as_ref()?;
        let (i, line) = match part {
            Some(p) => (p, row),
            None => space.place(row)?,
        };
        let seq = self.built_first.get(i)? + line as i64;
        // The number it shows with: the records of a line share theirs.
        let number = space.file_parsed(i).and_then(|p| p.indexed.as_ref()?.numbering(line)).map_or(line + 1, |(n, _)| n);
        Some((self.same_file(i)?, seq, number))
    }

    /// File `i` of the last build: its place now, while it is still the same
    /// file; None when it was removed since, or Edit… gave its place another
    /// file (another path or Device).
    pub fn same_file(&self, i: usize) -> Option<usize> {
        self.file_now(i).filter(|&n| !self.files.get(n).is_some_and(|f| f.swapped))
    }

    /// File `i` of the last build: its place now; None when it was removed since.
    pub fn file_now(&self, mut i: usize) -> Option<usize> {
        for &r in &self.removed {
            if i == r {
                return None;
            }
            if i > r {
                i -= 1;
            }
        }
        Some(i)
    }

    /// The Breaks after the last row: the newest lines are still to come.
    pub fn trailing_breaks(&self) -> Vec<String> {
        self.files.iter().flat_map(|f| f.breaks.range(f.held()..).map(|(_, t)| t.clone())).collect()
    }
}
