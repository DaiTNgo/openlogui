//! A followed log (`open` with `follow`) and `wait`: a thread of its own pumps
//! a `LiveSpace` and publishes the rows; `wait` sleeps until a new one matches.
//! A cursor holds, for each file, the place of the next line among all the
//! lines the file held (`Space::row_key`), so it holds while rows move.

use crate::logs::{self, Log, OpenAsk, View};
use crate::query::{self, DEFAULT_COLUMNS, DEFAULT_LIMIT, MAX_LIMIT, Page, Pick};
use crate::roots::Roots;
use log_core::device::Follow;
use log_core::live::{LineSource, LocalFileSource, SourceStatus};
use log_core::live_space::{LOCAL_DEVICE, Limits, LiveFile, LiveSpace};
use log_core::log_format::{FormatChoice, LogFormat};
use log_core::row_text::{self, Options};
use log_core::space::Space;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::{JoinHandle, Thread};
use std::time::{Duration, Instant};

/// The sleep between pumps while lines come, and the longest when none do.
const BUSY_NAP: Duration = Duration::from_millis(30);
const IDLE_NAP: Duration = Duration::from_millis(250);
/// How long `wait` goes on after the first match, for lines that come together.
const GATHER: Duration = Duration::from_millis(200);
/// How often a sleeping `wait` looks whether it was cancelled.
const CANCEL_CHECK: Duration = Duration::from_millis(50);
/// The end of each file held at `open`, for `read` to have something.
const CONTEXT: u64 = 64 << 10;
/// How long `open` waits for those lines.
const CONTEXT_WAIT: Duration = Duration::from_secs(5);
pub const DEFAULT_TIMEOUT_S: u64 = 30;
/// Below the 60 s after which common MCP clients give up on a request.
pub const MAX_TIMEOUT_S: u64 = 50;
const CANCELLED: &str = "stopped";
const CLOSED: &str = "the log was closed";

/// One file of a build.
struct Held {
    uid: u64,
    /// The place of its first line held, and how many are.
    first: i64,
    held: i64,
    /// Its Breaks, each with the place of the line it is above.
    breaks: Vec<(i64, String)>,
}

impl Held {
    fn end(&self) -> i64 {
        self.first + self.held
    }
}

/// What the thread published last.
struct Snap {
    generation: u64,
    space: Arc<Space>,
    files: Vec<Held>,
    /// The notes given at start, and what is wrong with a source now.
    notes: Vec<String>,
}

impl Snap {
    fn view(&self) -> View {
        View { space: self.space.clone(), fields: logs::detected_fields(&self.space), notes: self.notes.clone() }
    }
}

struct Shared {
    snap: Mutex<Arc<Snap>>,
    news: Condvar,
    stop: AtomicBool,
}

impl Shared {
    fn snap(&self) -> Arc<Snap> {
        self.snap.lock().unwrap().clone()
    }
}

/// The thread holds [`Shared`] only, so dropping the Follower ends it.
pub struct Follower {
    shared: Arc<Shared>,
    thread: Thread,
    /// Which followed log of this run: a cursor of another is refused.
    id: u64,
}

/// Builds `live` if it changed.
fn build(live: &mut LiveSpace) -> Option<Arc<Space>> {
    let prepared = live.plan()?.build(1, 0);
    live.commit(prepared)
}

/// The rows just built. Call before the next pump: the counts are the build's.
fn snap_of(live: &LiveSpace, space: Arc<Space>, generation: u64, given: &[String]) -> Snap {
    let mut notes = given.to_vec();
    let mut files = Vec::new();
    for (f, built) in live.files.iter().zip(&space.files) {
        let held = f.held() as i64;
        let first = f.next_seq() - held;
        let uid = built.row_key().map_or(0, |k| k.0);
        let breaks = f.breaks.iter().map(|(at, text)| (first + *at as i64, text.clone())).collect();
        files.push(Held { uid, first, held, breaks });
        if !matches!(f.status, SourceStatus::Live | SourceStatus::Connecting) {
            let why = f.lost.as_ref().and_then(|l| l.why.as_ref()).map(|w| format!(" ({w})")).unwrap_or_default();
            notes.push(format!("note: {}: {}{why}", f.name, f.status_label()));
        }
    }
    Snap { generation, space, files, notes }
}

fn run(mut live: LiveSpace, shared: Arc<Shared>, notes: Vec<String>) {
    let mut nap = BUSY_NAP;
    while !shared.stop.load(Ordering::Relaxed) {
        let changed = live.pump();
        let built = build(&mut live);
        if changed || built.is_some() {
            let last = shared.snap();
            let space = built.unwrap_or_else(|| last.space.clone());
            let next = Arc::new(snap_of(&live, space, last.generation + 1, &notes));
            *shared.snap.lock().unwrap() = next;
            shared.news.notify_all();
            nap = BUSY_NAP;
        } else {
            nap = (nap * 2).min(IDLE_NAP);
        }
        std::thread::park_timeout(nap);
    }
    live.close();
}

impl Follower {
    /// Pumps `live` on a thread of its own until dropped or `stop`ped.
    pub fn start(mut live: LiveSpace, notes: Vec<String>) -> Arc<Follower> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        // A new LiveSpace always builds, if only no rows.
        let space = build(&mut live).expect("the first build of a followed log");
        let snap = Arc::new(snap_of(&live, space, 0, &notes));
        let shared = Arc::new(Shared { snap: Mutex::new(snap), news: Condvar::new(), stop: AtomicBool::new(false) });
        let theirs = shared.clone();
        let handle: JoinHandle<()> = std::thread::Builder::new()
            .name("follow".into())
            .spawn(move || run(live, theirs, notes))
            .expect("spawn the follow thread");
        Arc::new(Follower { shared, thread: handle.thread().clone(), id: NEXT.fetch_add(1, Ordering::Relaxed) })
    }

    /// The rows held now; `notes` given at start are in it, and a lost connection.
    pub fn view(&self) -> View {
        self.shared.snap().view()
    }

    /// The cursor after the newest line held now.
    pub fn cursor(&self) -> String {
        let snap = self.shared.snap();
        let at: Vec<At> = snap.files.iter().map(|f| At::after(f, f.end())).collect();
        self.cursor_of(&at)
    }

    pub fn stop(&self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        self.thread.unpark();
        // Under the lock, so no `wait` is between its check and its sleep.
        let _snap = self.shared.snap.lock().unwrap();
        self.shared.news.notify_all();
    }

    /// The rows once each file holds `lines` of them, or after [`CONTEXT_WAIT`].
    fn holding(&self, lines: &[i64], stop: &AtomicBool) -> Arc<Snap> {
        let deadline = Instant::now() + CONTEXT_WAIT;
        loop {
            let snap = self.shared.snap();
            let there = snap.files.iter().zip(lines).all(|(f, n)| f.end() >= *n);
            if there || stop.load(Ordering::Relaxed) || Instant::now() >= deadline {
                return snap;
            }
            self.sleep(snap.generation, CANCEL_CHECK);
        }
    }

    /// Sleeps until rows newer than `seen` are published, or `most` passes.
    fn sleep(&self, seen: u64, most: Duration) {
        let snap = self.shared.snap.lock().unwrap();
        if snap.generation == seen && !self.shared.stop.load(Ordering::Relaxed) {
            drop(self.shared.news.wait_timeout(snap, most).unwrap());
        }
    }

    fn cursor_of(&self, at: &[At]) -> String {
        let files: Vec<String> = at.iter().map(|a| format!("{}.{}.{:x}", a.uid, a.seq, a.told)).collect();
        format!("{:x}-{}-{}", run_id(), self.id, files.join(","))
    }

    fn parse(&self, cursor: &str) -> Result<Vec<At>, String> {
        let refused = || "this cursor is not of this log (another log, or an earlier run of the server): use the cursor open or the last wait of this log gave".to_string();
        let mut parts = cursor.trim().splitn(3, '-');
        let run = parts.next().and_then(|p| u64::from_str_radix(p, 16).ok());
        let log = parts.next().and_then(|p| p.parse::<u64>().ok());
        if run != Some(run_id()) || log != Some(self.id) {
            return Err(refused());
        }
        let snap = self.shared.snap();
        let at: Option<Vec<At>> = parts
            .next()
            .ok_or_else(refused)?
            .split(',')
            .map(|one| {
                let mut p = one.split('.');
                Some(At { uid: p.next()?.parse().ok()?, seq: p.next()?.parse().ok()?, told: u64::from_str_radix(p.next()?, 16).ok()? })
            })
            .collect();
        let at = at.ok_or_else(refused)?;
        if at.len() != snap.files.len() || at.iter().zip(&snap.files).any(|(a, f)| a.uid != f.uid) {
            return Err(refused());
        }
        Ok(at)
    }
}

impl Drop for Follower {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run_id() -> u64 {
    static RUN: OnceLock<u64> = OnceLock::new();
    *RUN.get_or_init(|| {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
        now ^ (u64::from(std::process::id()) << 32)
    })
}

/// Where a cursor stands in one file.
#[derive(Clone, Copy)]
struct At {
    uid: u64,
    /// The place of the next line.
    seq: i64,
    /// The Break above that line that was said already (0: none), so it is
    /// not said again while no line comes.
    told: u64,
}

fn mark(text: &str) -> u64 {
    let mut h = DefaultHasher::new();
    text.hash(&mut h);
    h.finish().max(1)
}

impl At {
    fn after(f: &Held, seq: i64) -> At {
        At { uid: f.uid, seq, told: f.breaks.iter().find(|b| b.0 == seq).map_or(0, |b| mark(&b.1)) }
    }
}

/// Moves `at` to `upto`, adding the Breaks passed to `said`.
fn advance(at: &mut [At], files: &[Held], upto: &[i64], said: &mut Vec<String>) {
    for ((at, f), &upto) in at.iter_mut().zip(files).zip(upto) {
        for (seq, text) in &f.breaks {
            if *seq >= at.seq && *seq <= upto && !(*seq == at.seq && mark(text) == at.told) {
                let note = format!("note: {text}");
                if !said.contains(&note) {
                    said.push(note);
                }
            }
        }
        *at = At::after(f, upto);
    }
}

/// What is new in one build since a cursor.
struct Look {
    view: View,
    /// Lines that left the Live Window before they were looked at.
    missed: i64,
    /// The matching rows, as (row, file, place), each file's in its order.
    found: Vec<(usize, usize, i64)>,
    /// Continuation Lines left out under a Parent Line that is in `found`.
    hidden: Vec<(usize, i64)>,
}

/// `always`: the pick is checked even when no line is new (the first look).
fn look(snap: &Snap, at: &[At], pick: &Pick, always: bool, stop: &AtomicBool) -> Result<Look, String> {
    let view = snap.view();
    let mut missed = 0;
    let from: Vec<i64> = at
        .iter()
        .zip(&snap.files)
        .map(|(a, f)| {
            missed += (f.first - a.seq).max(0);
            a.seq.max(f.first)
        })
        .collect();
    let mut queues: Vec<Vec<(i64, usize)>> = vec![Vec::new(); snap.files.len()];
    let mut hidden = Vec::new();
    if always || snap.files.iter().zip(&from).any(|(f, from)| f.end() > *from) {
        let (set, _) = query::selected_in(&view, pick, stop, true)?;
        let space = &*view.space;
        let place = |row: usize| -> Option<(usize, i64)> {
            let (uid, seq) = space.row_key(row)?;
            let file = snap.files.iter().position(|f| f.uid == uid)?;
            Some((file, seq))
        };
        for row in &set {
            let Some((file, seq)) = place(row) else { continue };
            if seq < from[file] {
                continue;
            }
            // Without a query a new entry is one row, as in `read`. A line that
            // came after its Parent Line was given stays: it would be lost.
            let under_new = pick.query.is_none()
                && space.row_time(row).is_some_and(|(_, continuation)| continuation)
                && space.timed_row(row).is_some_and(|p| p != row && set.binary_search(&p).is_ok() && place(p).is_some_and(|(f, s)| s >= from[f]));
            if under_new {
                hidden.push((file, seq));
            } else {
                queues[file].push((seq, row));
            }
        }
    }
    // The files' matches merged in row order, never out of a file's own order:
    // the first n are then a prefix of each file, which a cursor can say.
    for q in &mut queues {
        q.sort_unstable();
    }
    let mut next = vec![0; queues.len()];
    let mut found = Vec::new();
    while let Some(file) = (0..queues.len()).filter(|&f| next[f] < queues[f].len()).min_by_key(|&f| queues[f][next[f]].1) {
        let (seq, row) = queues[file][next[file]];
        found.push((row, file, seq));
        next[file] += 1;
    }
    Ok(Look { view, missed, found, hidden })
}

/// Blocking, off the async threads. `stop` is set when the call is cancelled.
pub fn wait(f: &Follower, cursor: &str, pick: &Pick, page: &Page, timeout: Duration, stop: &AtomicBool) -> Result<String, String> {
    let mut at = f.parse(cursor)?;
    let started = Instant::now();
    let deadline = started + timeout;
    let limit = page.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let asked: Vec<String> = match &page.columns {
        Some(c) if !c.is_empty() => c.clone(),
        _ => DEFAULT_COLUMNS.iter().map(|s| s.to_string()).collect(),
    };
    let first = f.view();
    // With no rows yet, the columns found in lines are not known: any may come.
    let (columns, options) = query::options(&first.fields, &asked, page, first.space.is_empty())?;

    let mut missed = 0;
    let mut said = Vec::new();
    let mut matched: Option<Instant> = None;
    let mut seen = None;
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err(CANCELLED.into());
        }
        if f.shared.stop.load(Ordering::Relaxed) {
            return Err(CLOSED.into());
        }
        let snap = f.shared.snap();
        let over = Instant::now() >= deadline || matched.is_some_and(|t| t.elapsed() >= GATHER);
        if over || seen != Some(snap.generation) {
            let new = look(&snap, &at, pick, seen.is_none(), stop)?;
            seen = Some(snap.generation);
            if over {
                missed += new.missed;
                return Ok(answer(f, &snap, at, new, &columns, &options, limit, missed, said, started));
            }
            if new.found.is_empty() {
                missed += new.missed;
                let ends: Vec<i64> = snap.files.iter().map(Held::end).collect();
                advance(&mut at, &snap.files, &ends, &mut said);
            } else {
                matched.get_or_insert_with(Instant::now);
            }
        }
        let until = matched.map_or(deadline, |t| deadline.min(t + GATHER));
        f.sleep(snap.generation, until.saturating_duration_since(Instant::now()).min(CANCEL_CHECK));
    }
}

#[allow(clippy::too_many_arguments)]
fn answer(f: &Follower, snap: &Snap, mut at: Vec<At>, new: Look, columns: &[String], options: &Options, limit: usize, missed: i64, mut said: Vec<String>, started: Instant) -> String {
    let mut picked: Vec<usize> = new.found.iter().take(limit).map(|m| m.0).collect();
    let mut out = row_text::render(columns, &new.view.space.out_rows(&picked, columns, false), options);
    if out.left > 0 {
        // Cut by max_chars: written again, without the note about rows left.
        picked.truncate(out.shown);
        let whole = Options { max_chars: None, ..*options };
        out = row_text::render(columns, &new.view.space.out_rows(&picked, columns, false), &whole);
    }
    let rest = &new.found[picked.len()..];
    let upto: Vec<i64> = snap.files.iter().enumerate().map(|(i, file)| rest.iter().find(|m| m.1 == i).map_or(file.end(), |m| m.2)).collect();
    advance(&mut at, &snap.files, &upto, &mut said);

    let mut head = if picked.is_empty() {
        format!("no new matching line in {} s", started.elapsed().as_secs())
    } else {
        format!("{} new rows", picked.len())
    };
    if out.folded > 0 {
        head.push_str(&format!(" ({} folded)", out.folded));
    }
    if !rest.is_empty() {
        head.push_str(&format!("; {} more are there: call wait with this cursor", rest.len()));
    }
    let hidden = new.hidden.iter().filter(|(file, seq)| *seq < upto[*file]).count();
    if hidden > 0 {
        head.push_str(&format!("; {hidden} Continuation Lines not shown (read with with_block)"));
    }
    let mut lines = vec![head];
    if missed > 0 {
        lines.push(format!("missed: {missed} lines left the Live Window unread"));
    }
    lines.extend(new.view.notes);
    lines.extend(said);
    lines.push(format!("cursor: {}", f.cursor_of(&at)));
    if !picked.is_empty() {
        lines.push(out.text);
    }
    lines.join("\n")
}

/// Where to read `path` from so that its last lines are held, and how many
/// whole lines there are from there. A last line without its line break is
/// after them: the source gives it when it is whole.
fn tail_of(path: &Path) -> std::io::Result<(u64, i64)> {
    let mut file = std::fs::File::open(path)?;
    let mut end = file.metadata()?.len();
    let mut buf = Vec::new();
    let mut read = |from: u64, to: u64, buf: &mut Vec<u8>| -> std::io::Result<()> {
        buf.clear();
        file.seek(SeekFrom::Start(from))?;
        (&mut file).take(to - from).read_to_end(buf)?;
        Ok(())
    };
    // Back to the last line break.
    while end > 0 {
        let from = end.saturating_sub(CONTEXT);
        read(from, end, &mut buf)?;
        if let Some(i) = buf.iter().rposition(|&b| b == b'\n') {
            end = from + i as u64 + 1;
            break;
        }
        end = from;
    }
    let from = end.saturating_sub(CONTEXT);
    read(from, end, &mut buf)?;
    let skip = match buf.iter().position(|&b| b == b'\n') {
        Some(i) if from > 0 => i + 1,
        _ => 0,
    };
    let lines = buf.get(skip..).unwrap_or_default().iter().filter(|&&b| b == b'\n').count();
    Ok((from + skip as u64, lines as i64))
}

/// `open` with `follow` (blocking). Returns the log and what to say of it
/// after its id.
pub fn open(roots: &Roots, ask: OpenAsk, stop: &AtomicBool) -> Result<(Log, String), String> {
    if ask.log_format.is_some() && ask.template.is_some() {
        return Err("give log_format or template, not both".into());
    }
    if !matches!(ask.order.as_deref(), None | Some("auto")) {
        return Err("a followed log is in the order its lines come: leave order out".into());
    }
    if ask.paths.is_empty() {
        return Err("paths is empty".into());
    }
    let mut paths: Vec<PathBuf> = Vec::new();
    for asked in &ask.paths {
        for one in roots.expand(asked)? {
            let real = roots.file(&one)?;
            if paths.contains(&real) {
                continue;
            }
            let name = one.display().to_string();
            if log_core::archive::detect(&real).is_some() {
                return Err(format!("{name}: compressed or archive files are not read; unpack it first"));
            }
            let mut head = Vec::new();
            std::fs::File::open(&real)
                .and_then(|f| f.take(2).read_to_end(&mut head))
                .map_err(|e| format!("{name}: {}", e.kind()))?;
            if head == [0xFF, 0xFE] || head == [0xFE, 0xFF] {
                return Err(format!("{name}: UTF-16 files are not read"));
            }
            paths.push(real);
        }
    }

    let lib = log_core::formats::library();
    let mut said = None;
    let chosen: Option<LogFormat> = if let Some(template) = &ask.template {
        if paths.len() > 1 {
            return Err("a template with follow reads one file: open each on its own, or give log_format".into());
        }
        said = Some(logs::check_template(template, &paths)?);
        Some(LogFormat { id: logs::TEMPLATE_ID.into(), name: "the template given".into(), template: template.clone(), globs: Vec::new(), reader: None, mapping_gone: false })
    } else if let Some(wanted) = &ask.log_format {
        let found = lib.iter().find(|f| f.id == *wanted).or_else(|| lib.iter().find(|f| f.name.eq_ignore_ascii_case(wanted)));
        let Some(found) = found else {
            let names: Vec<&str> = lib.iter().map(|f| f.name.as_str()).collect();
            return Err(format!("there is no Log Format \"{}\"; there are: {}", logs::clean(wanted, 80), names.join(", ")));
        };
        Some(found.clone())
    } else {
        None
    };

    let limits = Limits::default();
    let title = paths[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut live = LiveSpace::new(title, limits);
    if ask.log_format.is_some() {
        live.format = chosen.as_ref().map(|f| FormatChoice::Format(f.id.clone()));
    }
    let mut context = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for path in &paths {
        let text = path.to_str().ok_or_else(|| format!("{}: the path is not UTF-8", path.display()))?;
        let base = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut name = base.clone();
        for n in 2.. {
            if !names.contains(&name) {
                break;
            }
            name = format!("{base} {n}");
        }
        names.push(name.clone());
        let own = chosen.clone().or_else(|| log_core::formats::format_for(&lib, path));
        let (from, lines) = tail_of(path).map_err(|e| format!("{text}: {}", e.kind()))?;
        context.push(lines);
        let handle = LocalFileSource::new(path, from).spawn();
        let options = log_core::formats::options_of(own.as_ref());
        live.add(LiveFile::new(name, LOCAL_DEVICE.to_string(), Follow::File(text.to_string()), handle, options, limits.window).with_own(own));
    }

    let follower = Follower::start(live, Vec::new());
    let snap = follower.holding(&context, stop);
    // After the lines that were there, not after what has come since.
    let at: Vec<At> = snap.files.iter().zip(&context).map(|(f, n)| At::after(f, f.end().min(*n))).collect();
    let view = snap.view();
    let space = &*view.space;
    let mut lines = vec![format!("following; {} rows held (the last lines there are)", space.len())];
    lines.push(format!("files: {}", space.files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join(", ")));
    match &space.reading.format {
        Some(f) => lines.push(format!("Log Format: {}", f.name)),
        None => {
            lines.push("No Log Format fits: read by Auto-detect. To name columns, open again with template, such as".into());
            lines.push(format!("  {}", logs::EXAMPLE));
            lines.push("first lines:".into());
            lines.extend(logs::sample(&paths).iter().take(3).map(|l| format!("  {}", logs::clean(l, 300))));
        }
    }
    lines.extend(said);
    lines.extend(view.notes.iter().cloned());
    if !space.is_empty() {
        lines.push("columns (most frequent values):".into());
        lines.extend(logs::columns_text(space, &view.fields));
    }
    lines.push(format!("cursor: {}", follower.cursor_of(&at)));
    Ok((Log::followed(follower), lines.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn lines_that_left_the_live_window_are_counted() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        std::fs::write(&path, "").unwrap();
        let limits = Limits { window: 10, step: 10, full: 1000 };
        let mut live = LiveSpace::new("app.log".into(), limits);
        let handle = LocalFileSource::new(&path, 0).spawn();
        let name = "app.log".to_string();
        live.add(LiveFile::new(name, LOCAL_DEVICE.to_string(), Follow::File(path.display().to_string()), handle, log_core::formats::options_of(None), limits.window));
        let follower = Follower::start(live, Vec::new());
        let cursor = follower.cursor();

        let text: String = (0..100).map(|i| format!("2026-12-08 10:00:00.000 INFO line {i}\n")).collect();
        std::fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(text.as_bytes()).unwrap();

        let page = Page { limit: Some(100), ..Page::default() };
        let stop = AtomicBool::new(false);
        let got = wait(&follower, &cursor, &Pick::default(), &page, Duration::from_secs(5), &stop).unwrap();
        assert!(got.contains("missed: 90 lines"), "{got}");
        assert!(got.contains("10 new rows") && got.contains("line 99") && !got.contains("line 89"), "{got}");
    }
}
