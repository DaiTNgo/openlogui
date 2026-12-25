//! Held: one file followed on a Device (`LiveFile`) and what it keeps.

use crate::space::Space;
use crate::device::Follow;
use crate::index::BytesSource;
use crate::index::file::Extended;
use crate::index::file::IndexedFile;
use crate::index::indexing::IndexOptions;
use crate::index::kept_records::KeptRecords;
use crate::index::source::ByteSource as Bytes;
use crate::live::BreakKind;
use crate::live::SourceCommand;
use crate::live::SourceEvent;
use crate::live::SourceHandle;
use crate::live::SourceStatus;
use crate::live::source::EarlierFile;
use crate::remote::cache::Checkpoint;
use crate::remote::cache::RemoteCache;
use crate::scope::LineKeeper;
use crate::scope::ScopeTest;
use crate::scope::SourceKind;
use crate::space_view::ParsedFile;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use super::device_words::LOCAL_DEVICE;
use super::device_words::shown_device_here;
use super::device_words::shown_source_here;
use super::limits::BROWSER_KEY;
use super::limits::LOGCAT_KEY;
use super::limits::Limits;
use super::limits::Lost;
use super::limits::TERMINAL_KEY;
use super::limits::Top;
use super::limits::backoff;
use super::limits::key_of_path;
use super::limits::now;
use super::pending::Pending;
use super::reread::{REREAD_AT_ONCE, Stale};
use super::text::Change;
use super::text::Text;

/// One file (or Remote Command) followed on a Device.
pub struct LiveFile {
    /// Its name in the Log Space (`app.log`, `app 2.log`).
    pub name: String,
    /// The Device it is on.
    pub device: String,
    pub what: Follow,
    pub(super) handle: SourceHandle,
    pub status: SourceStatus,
    pub(super) text: Text,
    /// Its Remote Cache could not be written: it reads no further, and the
    /// lines it has stay shown (decision 8). The notice said once.
    pub(super) cache_error: Option<String>,
    pub(super) notice: Option<String>,
    /// Lines taken in after the last Checkpoint: a source that reads on
    /// from it sends them again, so they go when the file sleeps.
    pub(super) since_checkpoint: usize,
    /// Its Log Space is Dormant (decision 4): no source, no Line Index; the
    /// lines stay in its Remote Cache.
    pub(super) asleep: bool,
    pub(super) options: IndexOptions,
    /// Which of its lines are kept (the Scope): the others are dropped as
    /// they arrive, before they are held anywhere. Its Line Index reads what
    /// is held, so `options` keeps every line.
    pub(super) keeper: LineKeeper,
    /// Bytes of lines dropped after the last line held, which the next line
    /// kept takes into its length (the lines held then add up to the bytes
    /// read from the Device).
    pub(super) carry: u64,
    /// Lines the Scope dropped since it was followed.
    pub(super) dropped: u64,
    /// The Arrival Times of its lines, when it is a Local Live File whose
    /// lines have no time of their own (read by `options`, so a Line Index
    /// built again keeps them).
    pub(super) arrival: Arc<crate::index::arrival::ArrivalTable>,
    /// Its own Log Format (by its name's glob; None: Auto-detect), and the
    /// id of the one its lines are read with now (its own, or its Log
    /// Space's when that has several files).
    pub(super) own: Option<crate::log_format::LogFormat>,
    pub(super) reads: Option<String>,
    /// Its Log Format changed and its lines are not indexed again yet
    /// (`reread`): their text reads with the new one already, their time,
    /// level and Filter values are those of the one before.
    pub(super) stale: Option<Stale>,
    /// Counts the changes of its Log Format.
    pub(super) readings: u64,
    pub parsed: ParsedFile,
    /// Breaks drawn above lines (by position in the file), with their text.
    pub breaks: BTreeMap<usize, String>,
    /// Lines asked of the source: the Live Window, or more after Load more.
    /// Counted in rows, as what is held is: a line may be several (`index::records`).
    pub window: usize,
    /// The lines its source was asked to read, which counts lines: `window`,
    /// but for a file with lines of several rows.
    pub(super) source_window: usize,
    /// The records kept of its lines that the Scope kept only in part (read by `options`).
    pub(super) kept_records: Arc<KeptRecords>,
    /// Those of the batch `keep` judged last, by place in it, until its lines are added.
    pub(super) partly: Partly,
    /// The rows held when it went to sleep, whose Line Index is let go.
    pub(super) rows_asleep: usize,
    /// Its lines are other rows since its Log Format changed (a line of
    /// several records is one row with a template): what was the first row's
    /// place, and the Line Index then (`LiveSpace::follow_reshaped`).
    pub(super) reshaped: Option<(i64, Arc<IndexedFile>)>,
    /// Older lines are on the Device and not held.
    pub(super) older_left: bool,
    pub(super) earlier: Option<EarlierFile>,
    /// Where the lines of each earlier Generation held, read from a Rotated
    /// File, end (by position in the file), with the name of that file: the
    /// lines above the position, up to the one before it, came from it.
    pub(super) generations: BTreeMap<usize, String>,
    pub(super) cleared: Option<(String, usize)>,
    /// Load more: the lines held when it started, and how many it reads.
    pub(super) loading: Option<(usize, usize)>,
    pub lost: Option<Lost>,
    /// What came while Paused, applied on Resume: at most a Live Window of lines.
    pub(super) pending: Pending,
    /// New lines in `pending`.
    pub waiting: usize,
    /// The place ([`Self::next_seq`]) of the last Break that counts lines that
    /// left the Live Window before they were taken in: one drawn at the same
    /// place joins it.
    pub(super) counted_at: Option<i64>,
    /// The lines of the Append and Tail events in `pending` were judged by the Scope
    /// when they came, so only the kept ones wait and are counted in `waiting`: set
    /// while one of them is applied, so the Scope does not judge it again.
    pub(super) pre_kept: bool,
    /// The place of the first line held among every line this file ever
    /// held: it only grows, so lines that come later can be told apart
    /// after older ones were dropped, read back or cleared.
    pub(super) first: i64,
    /// The user was asked to sign in to its Device (password, host key) and
    /// the file waits for the answer; cleared when it reconnects.
    pub asked: bool,
    /// Sign-ins asked since it last read: it stops asking after a few.
    pub(super) asks: u8,
    /// The new lines (each `Append`, not the last lines read when it
    /// opened, nor older ones read back) whose LEVEL is ERROR or above
    /// (ERROR, FATAL and what reads as them: CRITICAL, syslog `crit`), since
    /// it was followed. Only grows: a tab counts from where it was last
    /// shown (the app's `live::new_errors`).
    pub errors: u64,
    /// Edit… made it another file (another path or Device) since the last
    /// build: the rows of that build at its place are the other file's lines.
    pub(super) swapped: bool,
    /// Who it is, for as long as it is followed here: never the same for two
    /// files (a file Edit… swaps in gets its own). With [`Self::first`] it
    /// makes each row's key in the Main View ([`crate::space::Space::row_key`]).
    pub(super) uid: u64,
    /// A Browser Console tab: where its source says the tab's latest URL, and
    /// the one the Log Space kept as `last_url` ([`BrowserLink`]).
    pub browser: Option<BrowserLink>,
    /// A Logcat of apps: the running processes of those apps as its source
    /// last said them (`SourceEvent::Processes`: pid and full process name,
    /// sorted by pid). Kept for Sources and the `pid` cell's tooltip, never
    /// written into a line (ADR-0007). Empty for any other source, and while
    /// the source is lost or ended.
    pub processes: Vec<(u32, String)>,
    /// A Log Terminal: where to type into it and read its state for the
    /// panel (the app's `live::terminal`). None for any other source.
    pub terminal: Option<crate::terminal::TerminalLink>,
}

/// What a Live file that follows a tab of a Device Browser keeps beside its
/// source: the latest URL of the tab, to keep as `last_url` of its
/// `SourceSpec::BrowserTab` (it finds its tab again by it).
#[derive(Clone, Debug)]
pub struct BrowserLink {
    pub latest: crate::live::LatestUrl,
    /// The `last_url` the Log Space has kept for it now.
    pub saved: String,
}

pub(super) fn joined(lines: &[String]) -> Vec<u8> {
    let mut b = Vec::with_capacity(lines.iter().map(|l| l.len() + 1).sum());
    for l in lines {
        b.extend_from_slice(l.as_bytes());
        b.push(b'\n');
    }
    b
}

/// The lines of a batch the Scope kept only in part (`Kept::partly`).
pub(super) type Partly = Vec<(usize, Vec<u32>)>;

/// The next [`LiveFile::uid`]. Far above the places a Static Log Space's
/// `Space::row_key` uses for its files, so a key is never both.
pub(super) static NEXT_UID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1 << 40);

/// The lines each Live file holds outside the Scope now in force (after a
/// narrowing; they stay until "Drop them now"), by [`LiveFile::uid`]: the
/// places among every line the file held (`Space::row_key`'s second half),
/// sorted. Lines that come later are read under the Scope, so they are never
/// in it. Shared, so the Main View asks it per row (`OutsideScope::outside_scope`)
/// with no build of the rows when the Scope changes.
pub(super) static OUTSIDE: std::sync::RwLock<BTreeMap<u64, Vec<i64>>> = std::sync::RwLock::new(BTreeMap::new());
/// Whether `OUTSIDE` holds anything: the common case answers without the lock.
pub(super) static ANY_OUTSIDE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets the lines of file `uid` outside the Scope (`seqs` sorted; empty: none).
pub(super) fn publish_outside(uid: u64, seqs: Vec<i64>) {
    use std::sync::atomic::Ordering;
    if seqs.is_empty() && !ANY_OUTSIDE.load(Ordering::Relaxed) {
        return;
    }
    let mut map = OUTSIDE.write().unwrap_or_else(|e| e.into_inner());
    if seqs.is_empty() {
        map.remove(&uid);
    } else {
        map.insert(uid, seqs);
    }
    ANY_OUTSIDE.store(!map.is_empty(), Ordering::Relaxed);
}

/// Whether the line at place `seq` of file `uid` is held outside the Scope.
pub(super) fn is_outside(uid: u64, seq: i64) -> bool {
    if !ANY_OUTSIDE.load(std::sync::atomic::Ordering::Relaxed) {
        return false;
    }
    let map = OUTSIDE.read().unwrap_or_else(|e| e.into_inner());
    map.get(&uid).is_some_and(|seqs| seqs.binary_search(&seq).is_ok())
}

/// Which rows of a Space are lines held outside the Scope.
pub trait OutsideScope {
    /// Whether row `n` is a line held outside the Scope now in force (a
    /// narrowing keeps what is held until "Drop them now"): the Main View
    /// draws it muted. O(log) and false for any row of a Static Log Space.
    fn outside_scope(&self, n: usize) -> bool;
}

impl OutsideScope for Space {
    fn outside_scope(&self, n: usize) -> bool {
        self.row_key(n).is_some_and(|(uid, seq)| is_outside(uid, seq))
    }
}

impl LiveFile {
    pub fn new(name: String, device: String, what: Follow, handle: SourceHandle, options: IndexOptions, window: usize) -> Self {
        let arrival = Arc::new(crate::index::arrival::ArrivalTable::new());
        let scope = options.scope.clone();
        let kept_records = Arc::new(KeptRecords::default());
        let options = IndexOptions { arrival: Some(arrival.clone()), kept_records: Some(kept_records.clone()), scope: Arc::default(), ..options };
        let keeper = LineKeeper::new(scope, options.format.clone(), options.config.clone(), options.splits());
        let text = Text::Memory(Arc::new(BytesSource::new(Vec::new())));
        let parsed = Self::index(text.source(), &options);
        LiveFile {
            name,
            device,
            what,
            handle,
            status: SourceStatus::Connecting,
            text,
            cache_error: None,
            notice: None,
            since_checkpoint: 0,
            asleep: false,
            options,
            keeper,
            carry: 0,
            dropped: 0,
            arrival,
            own: None,
            reads: None,
            stale: None,
            readings: 0,
            parsed,
            breaks: BTreeMap::new(),
            window,
            source_window: window,
            kept_records,
            partly: Partly::new(),
            rows_asleep: 0,
            reshaped: None,
            older_left: false,
            earlier: None,
            generations: BTreeMap::new(),
            cleared: None,
            loading: None,
            lost: None,
            pending: Pending::default(),
            waiting: 0,
            counted_at: None,
            pre_kept: false,
            first: 0,
            asked: false,
            asks: 0,
            errors: 0,
            swapped: false,
            uid: NEXT_UID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            browser: None,
            processes: Vec::new(),
            terminal: None,
        }
    }

    /// It is a Log Terminal's output, typed into through `link`.
    pub fn with_terminal(mut self, link: crate::terminal::TerminalLink) -> Self {
        self.terminal = Some(link);
        self
    }

    /// Keeps its lines on disk in the Remote Cache in `dir` (a Remote File or
    /// a Remote Command), a segment every `segment_lines` lines. A cache that
    /// cannot be opened stops it reading, with a notice (decision 8).
    pub fn with_cache(mut self, dir: &std::path::Path, target: crate::remote::cache::CacheTarget, server_id: &str, segment_lines: usize) -> Self {
        let opened = RemoteCache::open(dir, server_id, target, segment_lines.max(1)).and_then(|mut cache| {
            // Nothing of an earlier read is shown again: what it held goes.
            if cache.lines() > 0 {
                cache.clear()?;
            }
            let (chain, segs) = Text::chain_of(&cache)?;
            Ok(Text::Cache { cache, chain, segs })
        });
        match opened {
            Ok(text) => {
                self.text = text;
                self.reindex();
            }
            Err(e) => self.cache_failed(&e),
        }
        self
    }

    /// Whether its lines are kept in a Remote Cache on disk.
    pub fn cached(&self) -> bool {
        matches!(self.text, Text::Cache { .. })
    }

    /// The folder of its Remote Cache.
    pub fn cache_dir(&self) -> Option<PathBuf> {
        match &self.text {
            Text::Cache { cache, .. } => Some(cache.dir().to_path_buf()),
            Text::Memory(_) => None,
        }
    }

    /// It leaves its Log Space (removed, or Edit… made it another file): its
    /// Remote Cache is closed and its folder removed (decision 3).
    pub fn forget_cache(self) {
        let Some(dir) = self.cache_dir() else { return };
        // Closed first: its lock goes with it.
        drop(self);
        if let Err(e) = crate::remote::cache::remove(&dir) {
            log::warn!("Remote Cache not removed: {} ({e})", dir.display());
        }
    }

    /// Its Remote Cache could not be written: it stops reading for good, its
    /// lines stay shown, and the notice is said once (decision 8).
    pub(super) fn cache_failed(&mut self, e: &std::io::Error) {
        if self.cache_error.is_some() {
            return;
        }
        let text = format!("{} is not read any further: could not write its Remote Cache ({e})", self.name);
        log::warn!("live file {} on {}: {text}", self.name, self.device);
        self.send(SourceCommand::Close);
        self.status = SourceStatus::Error(text.clone());
        self.pending.clear();
        self.waiting = 0;
        self.loading = None;
        self.notice = Some(text.clone());
        self.cache_error = Some(text);
    }

    /// A tab of a Device Browser: `latest` says its URL as the source sees it, `saved` is its `last_url` kept now.
    pub fn with_browser(mut self, latest: crate::live::LatestUrl, saved: String) -> Self {
        self.browser = Some(BrowserLink { latest, saved });
        self
    }

    /// The Device wants the user (a password, a key's passphrase, a host key
    /// to trust, a one-time code) before this file can read.
    pub fn needs_sign_in(&self) -> bool {
        match &self.status {
            SourceStatus::NeedsSecret | SourceStatus::AuthFailed | SourceStatus::SignInRequired(_) => true,
            SourceStatus::Error(e) => e.contains("Host key not trusted"),
            _ => false,
        }
    }

    /// Its Device is signed in: try again now, and ask again if that fails.
    pub fn reconnect(&mut self) {
        // The last boot's log is read once: it is never run again (decision 16).
        if matches!(self.what, Follow::LastBoot(_)) {
            return;
        }
        self.asked = false;
        self.send(SourceCommand::Reconnect);
    }

    /// Its own Log Format, which `options` reads with.
    pub fn with_own(mut self, own: Option<crate::log_format::LogFormat>) -> Self {
        self.reads = own.as_ref().map(|f| f.id.clone());
        self.own = own;
        self
    }

    /// What its own Log Format is looked up by: the file's name (or a
    /// command's), the way `with_own` was given it.
    pub fn format_key(&self) -> String {
        match &self.what {
            Follow::File(p) => key_of_path(p),
            Follow::Command(c) => crate::live::command_name(c),
            // One key for every browser source: a Log Format chosen for one is for all.
            Follow::Tab(_) | Follow::UrlPattern(_) => BROWSER_KEY.to_string(),
            Follow::Logcat(_) | Follow::LastBoot(_) => LOGCAT_KEY.to_string(),
            Follow::Terminal => TERMINAL_KEY.to_string(),
        }
    }

    /// Its own Log Format is now `own`; the Log Space's `apply_format` reads it again with it when that applies.
    pub fn set_own(&mut self, own: Option<crate::log_format::LogFormat>) {
        self.own = own;
    }

    /// Reads its lines with `format` from now on (those held are read
    /// again). `later`: many lines held are only marked, for `reread` to index
    /// off this thread; their text reads with `format` at once. Returns whether
    /// that changed anything.
    pub(super) fn read_with(&mut self, format: Option<&crate::log_format::LogFormat>, later: bool) -> bool {
        let id = format.map(|f| f.id.clone());
        if id == self.reads {
            return false;
        }
        self.reads = id;
        self.options = IndexOptions { arrival: Some(self.arrival.clone()), kept_records: Some(self.kept_records.clone()), ..crate::formats::options_of(format) };
        self.keeper.read_with(self.options.format.clone(), self.options.config.clone(), self.options.splits());
        self.readings += 1;
        if later && self.parsed.len() > REREAD_AT_ONCE {
            self.parsed = self.parsed.read_as(self.options.clone());
            self.stale = Some(Stale::new(self.text.source().len().unwrap_or(0)));
        } else {
            let parsed = Self::index(self.text.source(), &self.options);
            self.reshape(parsed);
        }
        true
    }

    /// Takes the same lines read with another Log Format. When a line is other
    /// rows with it, what is kept by row goes to the line's first row now,
    /// and every row gets a new place among all the file ever held, so that a
    /// place never means another row.
    pub(super) fn reshape(&mut self, parsed: ParsedFile) {
        let end = self.next_seq();
        let was = std::mem::replace(&mut self.parsed, parsed);
        self.stale = None;
        let rows = self.parsed.len();
        if self.asleep {
            // No Line Index was there to tell the rows by: a Break stays at the end at most.
            if rows != std::mem::replace(&mut self.rows_asleep, rows) {
                self.breaks = std::mem::take(&mut self.breaks).into_iter().map(|(at, t)| (at.min(rows), t)).collect();
                self.first = end;
            }
            return;
        }
        let (Some(was), Some(now)) = (was.indexed, self.parsed.indexed.clone()) else { return };
        if !was.has_records() && !now.has_records() {
            return;
        }
        let moved = |row: usize| now.row_of_held_line(was.held_line_of(row.min(was.len())));
        self.breaks = std::mem::take(&mut self.breaks).into_iter().map(|(at, t)| (moved(at), t)).collect();
        self.generations = std::mem::take(&mut self.generations).into_iter().map(|(at, name)| (moved(at), name)).collect();
        self.reshaped = Some((self.first, was));
        self.first = end;
        self.publish_held_outside();
    }

    /// Its lines indexed again from what it holds, here.
    pub(super) fn reindex(&mut self) {
        self.parsed = Self::index(self.text.source(), &self.options);
        self.rows_asleep = self.parsed.len();
        self.stale = None;
    }

    pub(super) fn index(source: Arc<dyn Bytes>, options: &IndexOptions) -> ParsedFile {
        match IndexedFile::index_now(source, options.clone()) {
            Ok(f) => ParsedFile::from_indexed(f),
            Err(e) => ParsedFile::failed(e.to_string()),
        }
    }

    /// `prod-2:/var/log/api/app.log`, or `prod-2$ kubectl logs -f worker`.
    pub fn label(&self) -> String {
        match &self.what {
            Follow::File(p) => format!("{}:{p}", self.device),
            Follow::Command(c) => format!("{}$ {c}", self.device),
            Follow::Tab(url) => format!("{} › {}", self.device, crate::device::browser_url::host_path(url)),
            Follow::UrlPattern(p) => format!("{} › {}", self.device, crate::device::browser_url::pattern_text(p)),
            Follow::Logcat(spec) => spec.name(&self.device),
            Follow::LastBoot(spec) => spec.last_boot_name(&self.device),
            Follow::Terminal => "Terminal".to_string(),
        }
    }

    /// [`Self::label`] as shown: files of this computer say its word ("This PC:…").
    pub(super) fn shown_label(&self) -> String {
        shown_source_here(&self.label())
    }

    /// Where it is, as Clock Offsets are kept: its Device's name, or
    /// [`LOCAL_DEVICE`] for a file on this computer (its `device` already).
    pub fn place(&self) -> &str {
        &self.device
    }

    /// It has no file to read older lines from: a Remote Command or a Browser
    /// Console source (no Load more, nothing to Download).
    pub fn is_command(&self) -> bool {
        self.what.is_stream()
    }

    /// What its status says: "Waiting for a tab" for a Browser Console with
    /// no tab to read, "Waiting for ~/app/logs/flutter.log" for a file of this
    /// computer that is not there yet, "This file is UTF-16" with how to write
    /// it as UTF-8 for a UTF-16 file, else [`SourceStatus::label`].
    pub fn status_label(&self) -> String {
        match (&self.status, &self.what) {
            (SourceStatus::WaitingForFile, what) if what.is_browser() => "Waiting for a tab".to_string(),
            (SourceStatus::WaitingForFile, Follow::File(path)) if self.device == LOCAL_DEVICE => crate::space_text::waiting_text(&crate::files::picker::tilde(std::path::Path::new(path))),
            (SourceStatus::Utf16, _) => crate::index::encoding::utf16_message(),
            (s, _) => s.label(),
        }
    }

    /// The rows held: its lines, or their records where a line has several.
    pub fn held(&self) -> usize {
        // Asleep, its Line Index is let go.
        if self.asleep { self.rows_asleep } else { self.parsed.len() }
    }

    /// The lines held, as its source and its text count them.
    pub(super) fn held_lines(&self) -> usize {
        match &self.parsed.indexed {
            _ if self.asleep => self.text.line_count(),
            Some(f) => f.held_lines(),
            None => self.parsed.len(),
        }
    }

    /// The first row of line `line` of those held.
    fn row_of_line(&self, line: usize) -> usize {
        self.parsed.indexed.as_ref().map_or(line, |f| f.row_of_held_line(line))
    }

    /// Its lines have no time of their own, so each shows the time the app
    /// read it (Arrival Time).
    pub fn arrival_time(&self) -> bool {
        self.arrival.is_arrival()
    }

    /// The bytes of the lines held in memory: none when they are in its
    /// Remote Cache on disk (rule 43), only a Local Live File's.
    pub fn held_bytes(&self) -> u64 {
        self.text.memory_bytes()
    }

    /// How many of the lines `from..` held have a LEVEL of ERROR or above.
    pub(super) fn errors_from(&self, from: usize) -> u64 {
        let Some(indexed) = self.parsed.indexed.as_ref() else { return 0 };
        (from..indexed.len()).filter(|&n| indexed.meta(n).is_some_and(|m| matches!(m.level(), crate::model::LogLevel::Error | crate::model::LogLevel::Fatal))).count() as u64
    }

    /// The place the next line will have among every line this file held.
    pub fn next_seq(&self) -> i64 {
        self.first + self.held() as i64
    }

    /// The lines held, as they were written.
    pub fn bytes(&self) -> Vec<u8> {
        let source = self.text.source();
        let n = source.len().unwrap_or(0) as usize;
        source.read_range(0, n).unwrap_or_default()
    }

    /// [`Self::bytes`], to read later on another thread: the lines held now
    /// (the length is taken here), read when it is called.
    pub fn bytes_later(&self) -> impl FnOnce() -> Vec<u8> + Send + use<> {
        let source = self.text.source();
        let n = source.len().unwrap_or(0) as usize;
        move || source.read_range(0, n).unwrap_or_default()
    }

    /// Writes the lines held now to a file, later on another thread (Save
    /// output, decision 9): a Remote Cache's segments are copied from disk
    /// as they stand now, a segment from after the lines that left the Live
    /// Window; text in memory is written as it is.
    pub fn write_later(&self) -> impl FnOnce(&std::path::Path) -> std::io::Result<()> + Send + use<> {
        let segments: Option<Vec<(PathBuf, u64, u64)>> = match &self.text {
            Text::Cache { cache, .. } => Some(
                cache
                    .meta()
                    .generations
                    .iter()
                    .flat_map(|g| g.segments.iter().map(|s| (s.skip_bytes, s.bytes)))
                    .zip(cache.segment_paths())
                    .map(|((skip, bytes), (_, path))| (path, skip, bytes))
                    .collect(),
            ),
            Text::Memory(_) => None,
        };
        let read = self.bytes_later();
        move |to| match segments {
            Some(segments) => {
                use std::io::{Read as _, Seek as _};
                let mut out = std::io::BufWriter::new(std::fs::File::create(to)?);
                for (path, skip, bytes) in segments {
                    let mut seg = std::fs::File::open(&path)?;
                    seg.seek(std::io::SeekFrom::Start(skip))?;
                    std::io::copy(&mut seg.take(bytes.saturating_sub(skip)), &mut out)?;
                }
                std::io::Write::flush(&mut out)
            }
            None => std::fs::write(to, read()),
        }
    }

    pub fn send(&self, c: SourceCommand) {
        self.handle.send(c);
    }

    /// The name of the file the oldest line held came from: the Rotated File
    /// of the earliest Generation read above, else the file followed.
    pub fn top_file(&self) -> &str {
        self.generations.values().next().map_or(self.name.as_str(), String::as_str)
    }

    /// Load more can read older lines of it: of the file followed, or of
    /// its Rotated Files.
    pub(super) fn more_on_device(&self) -> bool {
        self.older_left || self.earlier.is_some()
    }

    /// What the Break above the oldest line says.
    pub fn top(&self, limits: &Limits) -> Top {
        if let Some((at, freed)) = &self.cleared {
            return Top::Cleared { at: at.clone(), freed: *freed, left: self.older_left };
        }
        if let Some((from, want)) = self.loading {
            return Top::Loading { want, got: self.held().saturating_sub(from) };
        }
        if self.held() >= limits.full {
            return Top::Limit;
        }
        if !self.older_left {
            return match &self.earlier {
                Some(e) => Top::Generation { top: self.top_file().to_string(), next: e.clone() },
                None => Top::Start,
            };
        }
        if self.window > limits.window { Top::Extended } else { Top::Left }
    }

    /// Which kind of source it is, for what widening the Scope can give back.
    pub fn source_kind(&self) -> SourceKind {
        match &self.what {
            Follow::File(_) if self.device == LOCAL_DEVICE => SourceKind::LocalLiveFile,
            Follow::File(_) => SourceKind::RemoteFile,
            Follow::Command(_) => SourceKind::RemoteCommand,
            Follow::Tab(_) | Follow::UrlPattern(_) => SourceKind::BrowserConsole,
            Follow::Logcat(_) | Follow::LastBoot(_) => SourceKind::Logcat,
            Follow::Terminal => SourceKind::TerminalLogSpace,
        }
    }

    /// Whether widening the Scope can give back lines it dropped: the
    /// source can be read again (a file), not a one-way stream.
    pub fn is_rereadable(&self) -> bool {
        self.source_kind().is_rereadable()
    }

    /// Lines the Scope dropped since it was followed.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// The lines of a batch of new ones that the Scope keeps, with their
    /// lengths on the Device (a dropped line's bytes go to the line before it).
    pub(super) fn keep(&mut self, lines: Vec<String>, bytes: Vec<u32>) -> (Vec<String>, Vec<u32>) {
        if self.keeper.keeps_all() {
            return (lines, bytes);
        }
        let kept = self.keeper.filter(lines, &bytes);
        self.partly = kept.partly;
        self.dropped += kept.dropped;
        self.carry += kept.lead_bytes;
        let mut lens = kept.lens;
        if self.carry > 0 {
            if let Some(first) = lens.first_mut() {
                *first = first.saturating_add(u32::try_from(self.carry).unwrap_or(u32::MAX));
                self.carry = 0;
            }
        }
        (kept.lines, lens)
    }

    /// [`Self::keep`] for lines older than everything held: their group is
    /// settled in a batch of its own, and the bytes dropped above the first
    /// line kept go to it (nothing older is held to take them).
    pub(super) fn keep_older(&mut self, lines: Vec<String>, bytes: Vec<u32>) -> (Vec<String>, Vec<u32>) {
        if self.keeper.keeps_all() {
            return (lines, bytes);
        }
        let kept = self.keeper.restarted().filter(lines, &bytes);
        self.partly = kept.partly;
        self.dropped += kept.dropped;
        let mut lens = kept.lens;
        if let Some(first) = lens.first_mut() {
            *first = first.saturating_add(u32::try_from(kept.lead_bytes).unwrap_or(u32::MAX));
        }
        (kept.lines, lens)
    }

    /// The Scope is now `scope`: the lines that come are read under it. The
    /// lines held stay as they are, outside it or not, until they leave the
    /// Live Window or [`Self::drop_outside`] drops them.
    pub fn set_scope(&mut self, scope: Arc<ScopeTest>) {
        if self.keeper.scope_key() != scope.key() {
            self.keeper.set_test(scope);
            self.carry = 0;
            self.publish_held_outside();
        }
    }

    /// Tells [`OutsideScope::outside_scope`] which of the lines held the Scope now
    /// in force does not keep (worked out once per Scope change).
    pub(super) fn publish_held_outside(&self) {
        let seqs = match self.held_under_scope() {
            Some((_, rows)) if rows.len() < self.held() => {
                let mut kept_at = rows.into_iter().peekable();
                (0..self.held())
                    .filter(|&i| {
                        while kept_at.next_if(|&k| k < i).is_some() {}
                        kept_at.next_if(|&k| k == i).is_none()
                    })
                    .map(|i| self.first + i as i64)
                    .collect()
            }
            _ => Vec::new(),
        };
        publish_outside(self.uid, seqs);
    }

    /// The lines held read again under the Scope now in force: those it
    /// keeps, and the rows held of them, sorted. `None` when there is nothing to tell
    /// (the Scope keeps everything, the file is asleep or cannot be written,
    /// or its lines have an Arrival Time and no time of their own).
    pub(super) fn held_under_scope(&self) -> Option<(crate::scope::Kept, Vec<usize>)> {
        if self.keeper.keeps_all() || self.asleep || self.cache_error.is_some() || self.arrival.is_arrival() {
            return None;
        }
        let source = self.text.source();
        let n = source.len().unwrap_or(0) as usize;
        let bytes = source.read_range(0, n).unwrap_or_default();
        let held: Vec<String> = bytes
            .split(|&b| b == b'\n')
            .take(self.held_lines())
            .map(|l| String::from_utf8_lossy(l.strip_suffix(b"\r").unwrap_or(l)).into_owned())
            .collect();
        let kept = self.keeper.restarted().filter_of(held, &[], |line| self.kept_records.of(line));
        let mut partly = kept.partly.iter().peekable();
        let mut rows = Vec::with_capacity(kept.lines.len());
        for (i, &line) in kept.from.iter().enumerate() {
            let records = partly.next_if(|(at, _)| *at == i).map(|(_, records)| records);
            let place = |row| self.parsed.indexed.as_ref().and_then(|f| f.record_place(row));
            rows.extend((self.row_of_line(line)..self.row_of_line(line + 1)).filter(|&row| records.is_none_or(|r| place(row).is_none_or(|p| r.contains(&p)))));
        }
        Some((kept, rows))
    }

    /// How many of the rows held the Scope now in force does not keep.
    pub fn held_outside(&self) -> u64 {
        self.held_under_scope().map_or(0, |(_, rows)| (self.held() - rows.len()) as u64)
    }

    /// Drops the lines held that the Scope does not keep, at once, whatever
    /// the kind of source (the user asked: "Drop them now"). Returns how many
    /// went.
    pub fn drop_outside(&mut self) -> u64 {
        let Some((kept, rows)) = self.held_under_scope() else { return 0 };
        let gone = (self.held() - rows.len()) as u64;
        if gone == 0 {
            return 0;
        }
        let end = self.next_seq();
        let old = match self.text.change(Change::Clear) {
            Ok(old) => old,
            Err(e) => {
                self.cache_failed(&e);
                return 0;
            }
        };
        if let Err(e) = self.text.begin_generation().and_then(|()| self.text.append(&kept.lines, &kept.lens)) {
            self.cache_failed(&e);
            return 0;
        }
        self.kept_records.reframe(0, 0);
        self.kept_records.add(0, kept.partly);
        self.reindex();
        if let Some(old) = old {
            old.release();
        }
        self.text.retry_removals();
        // Breaks and Generations stay above the lines they were above.
        let moved = |at: usize| rows.partition_point(|&row| row < at);
        self.breaks = std::mem::take(&mut self.breaks).into_iter().map(|(at, t)| (moved(at), t)).collect();
        self.generations = std::mem::take(&mut self.generations)
            .into_iter()
            .filter_map(|(at, name)| Some(moved(at)).filter(|&p| p > 0).map(|p| (p, name)))
            .collect();
        self.since_checkpoint = self.since_checkpoint.min(kept.lines.len());
        if self.held() == 0 {
            self.first = end;
        }
        self.dropped += kept.dropped;
        publish_outside(self.uid, Vec::new());
        gone
    }

    /// Lines at the end. Returns whether the rows before them changed too
    /// (the last line was cut without its line break and read again).
    pub(super) fn push(&mut self, lines: &[String], lens: &[u32]) -> bool {
        let partly = std::mem::take(&mut self.partly);
        if lines.is_empty() {
            return false;
        }
        if let Err(e) = self.text.append(lines, lens) {
            self.cache_failed(&e);
            return false;
        }
        // Before the lines are indexed, which read it.
        self.kept_records.add(self.held_lines(), partly);
        let Some(indexed) = self.parsed.indexed.clone() else { return true };
        loop {
            match indexed.extend() {
                Ok(Extended::Appended { more: true, .. }) => continue,
                Ok(Extended::Appended { replaced_last, .. }) => return replaced_last,
                Ok(Extended::Same) => return false,
                _ => {
                    self.reindex();
                    return true;
                }
            }
        }
    }

    /// Makes `change` to what is held, read again; the Breaks move by `by`
    /// lines (their rows are counted here). A Remote Cache that cannot be written leaves what is held as
    /// it was, and the file reads no further.
    pub(super) fn set(&mut self, change: Change<'_>, by: isize) {
        let (end, held) = (self.next_seq(), self.held());
        let partly = std::mem::take(&mut self.partly);
        let clears = matches!(change, Change::Clear);
        // The Live Window: the lines that go are read first, so the Line Index can lose them alone.
        let leaving = match change {
            // (While its index is of another Log Format it is read again whole.)
            Change::DropTop(k) if self.stale.is_none() => self.parsed.indexed.clone().and_then(|f| f.leaving(f.row_of_held_line(k)).map(|removed| (f, removed))),
            _ => None,
        };
        let old = match self.text.change(change) {
            Ok(old) => old,
            Err(e) => {
                self.cache_failed(&e);
                return;
            }
        };
        // The Arrival Times follow their lines before the Line Index is built again.
        let lines = self.text.line_count();
        self.arrival.reframe(by, lines);
        self.kept_records.reframe(by, lines);
        self.kept_records.add(0, partly);
        match leaving.and_then(|(f, removed)| f.without_first(&removed, self.text.source())) {
            Some(f) => self.parsed = ParsedFile::from_indexed(f),
            None => self.reindex(),
        }
        // The old Line Index's files are let go before the dropped ones are
        // removed (Windows does not remove a file held open).
        if let Some(old) = old {
            old.release();
        }
        self.text.retry_removals();
        let by = if clears { 0 } else { self.held() as isize - held as isize };
        // Nothing held (cleared, read again from scratch): the next line comes after every earlier one.
        self.first = if self.held() == 0 { end } else { self.first - by as i64 };
        self.breaks = std::mem::take(&mut self.breaks)
            .into_iter()
            .filter_map(|(pos, t)| {
                let p = pos as isize + by;
                (p >= 0).then_some((p as usize, t))
            })
            .collect();
        // A Generation none of whose lines is held any more is gone.
        self.generations = std::mem::take(&mut self.generations)
            .into_iter()
            .filter_map(|(pos, name)| {
                let p = pos as isize + by;
                (p > 0).then_some((p as usize, name))
            })
            .collect();
    }

    /// Older lines above everything held (`earlier`: they start an earlier
    /// Generation, from that Rotated File).
    pub(super) fn prepend(&mut self, lines: &[String], lens: &[u32], earlier: Option<&str>) {
        self.set(Change::Prepend { lines, lens, earlier }, lines.len() as isize);
    }

    /// Lets the oldest `rows` rows go, and the rest of the line they end in;
    /// never the newest line, however many rows it is. Returns whether any went.
    pub(super) fn drop_oldest(&mut self, rows: usize) -> bool {
        let through = self.parsed.indexed.as_ref().map_or(rows, |f| rows.checked_sub(1).map_or(0, |last| f.held_line_of(last) + 1));
        let k = through.min(self.held_lines().saturating_sub(1));
        if k == 0 {
            return false;
        }
        self.set(Change::DropTop(k), -(k as isize));
        self.older_left = true;
        true
    }

    /// Asks its source for `lines` lines in all.
    pub(super) fn ask(&mut self, lines: usize) {
        self.source_window = lines;
        self.send(SourceCommand::SetWindow(lines));
    }

    /// After older lines came: Load more ends once it has the rows it was to
    /// read. Lines of several rows reach that before the source read the lines
    /// it was asked for: then it is told to read no more.
    fn loaded_enough(&mut self) {
        let enough = self.loading.map_or(self.held() >= self.window, |(from, want)| self.held() >= from + want);
        if enough {
            self.loading = None;
        }
        if enough && self.held() > self.held_lines() && self.held_lines() < self.source_window {
            self.ask(self.held_lines());
        }
    }

    /// Reads on a new source from scratch: what is held goes.
    pub(super) fn restart(&mut self, handle: SourceHandle, window: usize) {
        self.send(SourceCommand::Close);
        self.handle = handle;
        self.set(Change::Clear, 0);
        self.arrival.new_generation();
        self.breaks.clear();
        self.generations.clear();
        self.window = window;
        self.source_window = window;
        self.older_left = false;
        self.loading = None;
        self.cleared = None;
        self.earlier = None;
        self.lost = None;
        self.processes.clear();
        self.pending.clear();
        self.waiting = 0;
        // Read again from the first line: no group is open, nothing is dropped yet.
        self.keeper = self.keeper.restarted();
        self.carry = 0;
        self.dropped = 0;
        publish_outside(self.uid, Vec::new());
    }

    /// Applies one event. Returns whether rows other than new ones at the
    /// end changed (the space is built again). Nothing it says goes to the
    /// toast (reactive-overlay-close 04): a Problem shows in the view.
    pub(super) fn apply(&mut self, ev: SourceEvent, _limits: &Limits) -> bool {
        // Its Remote Cache could not be written: nothing more is taken in.
        if self.cache_error.is_some() {
            return false;
        }
        // A new Generation decides again whether its lines take Arrival
        // Time, and its lines go to a new Generation of the Remote Cache.
        let starts_generation = match &ev {
            SourceEvent::Break { kind } => kind.starts_generation(),
            // A command of a Log Terminal starts a Run.
            SourceEvent::Marker { starts_generation, .. } => *starts_generation,
            _ => false,
        };
        if starts_generation {
            self.arrival.new_generation();
            if let Err(e) = self.text.begin_generation() {
                self.cache_failed(&e);
                return false;
            }
        }
        match ev {
            // A Break in its own words: where a command of a Log Terminal starts or ends.
            SourceEvent::Marker { text, .. } => {
                self.breaks
                    .entry(self.held())
                    .and_modify(|t| {
                        t.push_str(" · ");
                        t.push_str(&text);
                    })
                    .or_insert(text);
                false
            }
            SourceEvent::Tail { lines, bytes, .. } => {
                let (lines, bytes) = if self.pre_kept { (lines, bytes) } else { self.keep(lines, bytes) };
                self.since_checkpoint += lines.len();
                self.push(&lines, &bytes)
            }
            SourceEvent::Append { lines, bytes, arrival_ms, .. } => {
                let (lines, bytes) = if self.pre_kept { (lines, bytes) } else { self.keep(lines, bytes) };
                let from = self.held();
                // Before the lines are indexed, which read their times from it.
                self.arrival.batch(self.held_lines(), &lines, arrival_ms, self.options.format.as_deref());
                self.since_checkpoint += lines.len();
                let structural = self.push(&lines, &bytes);
                self.errors += self.errors_from(from);
                structural
            }
            SourceEvent::Backfill { lines, bytes, .. } => {
                if self.cleared.is_some() {
                    return false;
                }
                // A batch shorter than asked for reached the file's first line,
                // whatever the Scope kept of it.
                let read = lines.len();
                let asked = self.source_window.saturating_sub(self.held_lines()).min(crate::live::remote::BACKFILL_BATCH);
                let (lines, bytes) = self.keep_older(lines, bytes);
                if !lines.is_empty() {
                    self.prepend(&lines, &bytes, None);
                }
                if read < asked {
                    self.older_left = false;
                    self.loading = None;
                } else {
                    self.loaded_enough();
                    if self.held_lines() >= self.source_window {
                        self.older_left = true;
                    }
                }
                true
            }
            SourceEvent::Earlier { start, lines, bytes, reached_start, .. } => {
                if self.cleared.is_some() {
                    return false;
                }
                let (lines, bytes) = self.keep_older(lines, bytes);
                // The lines below these came from the file of the oldest
                // line held until now, not always the file followed.
                let below = self.top_file().to_string();
                let held = self.held();
                if !lines.is_empty() {
                    self.prepend(&lines, &bytes, start.as_ref().map(|s| s.name.as_str()));
                }
                let n = self.held() - held;
                // A Rotated File the Scope kept nothing of has no Break.
                if let Some(s) = start.filter(|_| n > 0) {
                    self.breaks.insert(n, format!("{} · {} ends here; the lines below are {below}", self.shown_label(), s.name));
                    self.generations.insert(n, s.name);
                }
                // Load more reads the rest of a Rotated File read in part.
                self.older_left = !reached_start;
                if self.loading.is_some() {
                    self.loaded_enough();
                }
                true
            }
            SourceEvent::EarlierAvailable(f) => {
                self.earlier = f;
                // Told after each Rotated File read: this Load more is over.
                self.loading = None;
                false
            }
            SourceEvent::Break { kind } => match kind {
                BreakKind::LeftWindow => {
                    self.older_left = true;
                    false
                }
                BreakKind::Skipped(n) => {
                    self.lines_left(n);
                    false
                }
                BreakKind::Disconnected | BreakKind::Reconnected | BreakKind::Resumed(_) | BreakKind::Cleared => false,
                kind => {
                    let text = match kind {
                        BreakKind::Exited(Some(code)) => format!("{} · exited with code {code} at {}", self.shown_label(), now()),
                        k if k.starts_generation() => format!("{} · {} {} — this is line 1 of the new {}", self.shown_label(), k.label(), now(), self.name),
                        k => format!("{} · {} {}", self.shown_label(), k.label(), now()),
                    };
                    self.break_here(text);
                    false
                }
            },
            // Edit… changed what a Logcat reads: a Break says what it reads now, and the
            // lines after it are read with the Log Format of its (new) layout.
            SourceEvent::CommandChanged { .. } => {
                if let Follow::Logcat(spec) = &self.what {
                    let text = format!("{} · {}", self.shown_label(), spec.now_reads());
                    self.breaks.entry(self.held()).and_modify(|t| {
                        t.push_str(" · ");
                        t.push_str(&text);
                    }).or_insert(text);
                    let lib = crate::formats::library();
                    self.own = own_format(&lib, &self.what, LOGCAT_KEY);
                }
                // Its lines take Arrival Time, or not, by what the new layout carries.
                self.arrival.new_generation();
                false
            }
            SourceEvent::Navigated { url } => {
                let text = format!("{} · navigated to {url} {}", self.shown_label(), now());
                self.break_here(text);
                false
            }
            SourceEvent::Status(s) => {
                match &s {
                    SourceStatus::Reconnecting => {
                        if self.lost.is_none() {
                            log::warn!("live connection lost: {} (Device {}): reconnecting", self.name, self.device);
                        }
                        let tries = self.lost.as_ref().map_or(1, |l| l.tries + 1);
                        let at = self.lost.as_ref().map_or_else(now, |l| l.at.clone());
                        let why = self.lost.as_ref().and_then(|l| l.why.clone());
                        self.lost = Some(Lost { at, tries, next: Instant::now() + backoff(tries), why });
                    }
                    SourceStatus::Live => {
                        self.asks = 0;
                        if self.lost.is_none() && !matches!(self.status, SourceStatus::Live) {
                            log::info!("device {}: connected (live file {})", self.device, self.name);
                        }
                        if let Some(l) = self.lost.take() {
                            log::info!("live file {} on {}: reconnected after {} tries", self.name, self.device, l.tries);
                            // A Logcat whose lines have no date cannot read on from the time of its last line.
                            let went_on = match &self.what {
                                Follow::Logcat(spec) if !crate::adb::advanced::LogcatShape::of(&spec.advanced).date => "it reads from now on: lines in between may be missing",
                                _ => "it read on where it stopped",
                            };
                            self.breaks.insert(self.held(), format!("{} · connection lost {} — back {}; {went_on}", shown_device_here(&self.device), l.at, now()));
                        }
                    }
                    _ => {}
                }
                // The processes it listed are no longer known once it has ended.
                if matches!(s, SourceStatus::Disconnected | SourceStatus::Gone | SourceStatus::Exited(_) | SourceStatus::Error(_)) {
                    self.processes.clear();
                }
                self.status = s;
                false
            }
            // Not rows: Sources and the `pid` cell's tooltip read it (the Info is made again).
            SourceEvent::Processes(list) => {
                self.processes = list;
                false
            }
            SourceEvent::Problem(p) => {
                self.problem(p);
                false
            }
            // Where the file on the Device stood after the lines taken in:
            // a Dormant Tab reads on from there (decision 5).
            SourceEvent::Checkpoint { generation, inode, server_end, head_hash, tail_hash } => {
                let checkpoint = Checkpoint { generation, inode, server_end, head_hash: Some(head_hash), tail_hash: Some(tail_hash) };
                match self.text.set_checkpoint(checkpoint) {
                    Ok(()) => self.since_checkpoint = 0,
                    Err(e) => self.cache_failed(&e),
                }
                false
            }
            _ => false,
        }
    }

    /// `n` lines that came after those held left the Live Window before they
    /// were taken in (while Paused): a Break with their count, in place of one
    /// that was about them.
    fn lines_left(&mut self, n: u32) {
        // Those above and below are not next to each other on the Device, so
        // they are apart in the Remote Cache too: it tells by the lengths in
        // one Generation where the oldest line starts.
        if let Err(e) = self.text.begin_generation() {
            self.cache_failed(&e);
            return;
        }
        let at = self.held();
        if at == 0 {
            self.older_left = true;
        }
        let what = if n == 1 { "older line" } else { "older lines" };
        self.breaks.insert(at, format!("{} · {n} {what} left the Live Window", self.shown_label()));
        self.counted_at = Some(self.next_seq());
    }

    /// Draws a Break below the lines held, in place of one there but for a
    /// count of lines that left ([`Self::lines_left`]), which stays before it.
    fn break_here(&mut self, text: String) {
        let at = self.held();
        let text = match self.breaks.get(&at) {
            Some(count) if self.counted_at == Some(self.next_seq()) => format!("{count} · {text}"),
            _ => text,
        };
        self.breaks.insert(at, text);
    }

    /// What went wrong that the status does not say. While the connection is
    /// lost it is why the last try failed, said in the lost strip; else a
    /// Break where it happened, kept with the lines.
    pub(super) fn problem(&mut self, p: String) {
        if let Some(l) = &mut self.lost {
            if l.why.as_deref() != Some(p.as_str()) {
                log::warn!("live file {} on {}: {p}", self.name, self.device);
            }
            l.why = Some(p);
            return;
        }
        log::warn!("live file {} on {}: {p}", self.name, self.device);
        let text = format!("{} · {p} {}", self.shown_label(), now());
        self.breaks
            .entry(self.held())
            .and_modify(|t| {
                t.push_str(" · ");
                t.push_str(&p);
            })
            .or_insert(text);
    }

    /// Writes the last Checkpoint to its Remote Cache now, when the write of
    /// it still waits for its time.
    pub(super) fn save_checkpoint(&mut self) {
        if let Err(e) = self.text.save_checkpoint() {
            self.cache_failed(&e);
        }
    }

    /// Its Log Space goes Dormant (decision 4): its source closes and what
    /// it sent is dropped, the lines after the last Checkpoint go from the
    /// bottom of its Remote Cache (the next source sends them again), and
    /// its Line Index is let go. Its Remote Cache, Breaks and places stay.
    pub(super) fn sleep(&mut self) {
        self.send(SourceCommand::Close);
        while self.handle.events.try_recv().is_ok() {}
        self.pending.clear();
        self.waiting = 0;
        self.loading = None;
        self.lost = None;
        self.asked = false;
        let lines = self.held_lines();
        self.rows_asleep = self.held();
        // A Log Terminal sends no Checkpoint: nothing it sent is sent again.
        let k = if self.what == Follow::Terminal { 0 } else { self.since_checkpoint.min(lines) };
        if k > 0 {
            match self.text.drop_bottom(k) {
                Ok(()) => {
                    // A Break below the lines dropped stays at the end.
                    let end = self.row_of_line(lines - k);
                    self.rows_asleep = end;
                    self.breaks = std::mem::take(&mut self.breaks).into_iter().fold(BTreeMap::new(), |mut m, (pos, t)| {
                        m.entry(pos.min(end)).and_modify(|x: &mut String| {
                            x.push_str(" · ");
                            x.push_str(&t);
                        }).or_insert(t);
                        m
                    });
                    self.arrival.reframe(0, lines - k);
                    self.kept_records.reframe(0, lines - k);
                }
                Err(e) => self.cache_failed(&e),
            }
        }
        self.save_checkpoint();
        self.since_checkpoint = 0;
        self.asleep = true;
        self.parsed = ParsedFile::empty();
        self.stale = None;
    }

    /// Where its new source reads on from, when its Log Space wakes: None
    /// when the file must be read again from scratch ([`Self::restart`]).
    pub fn resume_point(&self) -> Option<crate::device::ResumeFrom> {
        self.text.resume_point()
    }

    /// Its Log Space is chosen again: its lines are indexed again from its
    /// Remote Cache, and `handle` reads on (from the resume point given to
    /// it, or from scratch when `fresh`, what is kept going). `Err`: no
    /// source could be made; the lines kept still show.
    pub(super) fn wake(&mut self, handle: Result<SourceHandle, String>, fresh: bool, window: usize) {
        match handle {
            Ok(h) if fresh => {
                // Asleep still: `restart` places the next line after every one held.
                self.restart(h, window);
                self.status = SourceStatus::Connecting;
            }
            Ok(h) => {
                self.handle = h;
                self.status = SourceStatus::Connecting;
            }
            Err(e) => self.status = SourceStatus::Error(e),
        }
        self.asleep = false;
        self.reindex();
    }

    /// The Live Window holds: the oldest lines past it go (not after Load more,
    /// until a Clear, whose new lines fill a Live Window again).
    pub(super) fn keep_window(&mut self, limits: &Limits) -> bool {
        if self.loading.is_some() || self.window > limits.window {
            return false;
        }
        // A Load more that read fewer lines than the Live Window still
        // keeps a whole Live Window.
        let (held, window) = (self.held(), self.window.max(limits.window));
        if held > window + window / 10 {
            let mut drop = held - window;
            // A Log Terminal drops its oldest Runs whole: to the next Run's
            // Break, unless the one that runs now is all that is left.
            if self.what == Follow::Terminal {
                drop = whole_runs(&self.breaks, drop, held);
            }
            return self.drop_oldest(drop);
        }
        false
    }
}

/// The Log Format a followed `what` reads with by itself: the one its name
/// (or `key`) picks, else None (Auto-detect). A Logcat with an Advanced line
/// layout reads with that layout's built-in Log Format instead, so its columns
/// are fixed from the first line, with no detection on a stream (a layout whose
/// lines are messages only, `raw`, has none); unless a Log Format was chosen
/// for Logcats, which then reads all of them.
pub fn own_format(lib: &[crate::log_format::LogFormat], what: &Follow, name: &str) -> Option<crate::log_format::LogFormat> {
    if let Follow::Logcat(spec) = what {
        let layout = spec.advanced.layout;
        if layout != crate::adb::advanced::LogcatLayout::default() && crate::formats::chosen_for(std::path::Path::new(LOGCAT_KEY)).is_none() {
            return layout.format_id().and_then(|id| lib.iter().find(|f| f.id == id).cloned());
        }
    }
    crate::formats::format_for(lib, std::path::Path::new(name))
}

/// What a Clear took out of a Log Terminal's file `file`, to put back (⌘Z):
/// its lines as they were, with the Breaks and Generations among them.
#[derive(Clone, PartialEq)]
pub struct ClearedText {
    pub file: usize,
    pub bytes: Vec<u8>,
    pub breaks: BTreeMap<usize, String>,
    pub generations: BTreeMap<usize, String>,
}

/// How many of the oldest lines go so that only whole Runs of a Log Terminal
/// do: `want` lines at least, up to the next Break (where a Run starts),
/// and `want` when there is no Break after it that leaves something held.
pub(super) fn whole_runs(breaks: &BTreeMap<usize, String>, want: usize, held: usize) -> usize {
    match breaks.range(want..held).next() {
        Some((&at, _)) if at > 0 => at,
        _ => want,
    }
}

/// What one pump did to the order the lines came in ([`LiveSpace::pump`]).
pub(super) struct Note {
    /// The lines each file took at its end.
    pub(super) fresh: Vec<usize>,
    /// Older lines a file read above what it held: `(file, from, to)`, the
    /// places among every line it held, `from..to`.
    pub(super) front: Vec<(usize, i64, i64)>,
}

impl LiveFile {
    /// [`Self::apply`], noting for file `i` the lines it added at the end
    /// and the older ones it put above.
    pub(super) fn apply_noted(&mut self, ev: SourceEvent, limits: &Limits, i: usize, note: &mut Note) -> bool {
        let (held, first) = (self.held(), self.first);
        let structural = self.apply(ev, limits);
        if self.first < first {
            // Older lines read above: their places are below the first held.
            note.front.push((i, self.first, first));
        } else if self.held() > held {
            note.fresh[i] += self.held() - held;
        }
        structural
    }
}

pub(super) fn memchr_nl(b: &[u8]) -> Option<usize> {
    b.iter().position(|c| *c == b'\n')
}
