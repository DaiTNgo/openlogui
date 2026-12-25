//! Which reader a file goes through, and reading its lines (OTLP or a Reader Plugin) into light records.

use crate::spaces::timeline::Space;
use log_core::log_format::LogFormat;
use log_core::parsed_file::ParsedFile;
use log_core::plugin::{Batch as PluginBatch, LoadedPlugin, Session as PluginSession, to_model};
use log_core::telemetry::convert::Reason;
use log_core::telemetry::model::{Lines, ReadDiag};
use log_core::telemetry::{FullOut, PluginRef, ReadOut, ReadOutBuilder, ReaderRef, Src, otlp};
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, mpsc};
use super::{FileRead, Shared, ToAsm};
use crate::formats::plugins_page::{LastRead, note_last, reader_plugin};
use crate::ws::Ws;

/// Lines looked at for a file's first non-blank line.
const FIRST_LINES: usize = 64;
/// Rows of OTLP read between two hand-overs to the Assembler (more when the last line has several):
/// each line is a whole request, often long.
const OTLP_BATCH: usize = 1024;
/// The most lines of one record read again with it.
const CONT_MAX: usize = 1024;

/// How a file's lines become records.
#[derive(Clone)]
pub(super) enum Way {
    Otlp,
    /// The Reader Plugin the Log Format names, with the settings JSON it is given.
    Plugin(Arc<LoadedPlugin>, Arc<str>),
    /// The Log Format names a plugin that cannot be used: why (one diagnostic of the file).
    Missing(Arc<str>),
}

/// How a file is read by the plugin `p` names: loaded, or why it cannot be.
fn plugin_way(p: &PluginRef) -> Way {
    match crate::formats::plugins::load(&p.name) {
        Ok(l) => {
            let settings = l.manifest.settings_json(Some(&p.settings));
            Way::Plugin(l, Arc::from(settings))
        }
        Err(why) => Way::Missing(Arc::from(why)),
    }
}

/// The Log Format file `i` is read with for its telemetry: its own (the one it
/// reads with alone), else the Log Space's.
fn file_format(space: &Space, i: usize) -> Option<&LogFormat> {
    space.alone_reading(i).or(space.reading.format.as_ref())
}

/// The name of the Log Format whose reader reads the Log Space (the first
/// file whose Log Format names one), else that of its first file: the one
/// whose Telemetry part the OpenTelemetry group opens.
/// The Reader Plugin file `i` of `space` is read with.
pub fn file_plugin(space: &Space, i: usize) -> Option<String> {
    file_format(space, i).and_then(reader_plugin).map(str::to_string)
}

/// The Traces tab read `space` to the end: for each plugin its files read with, how many
/// lines that was and how many errors, kept for Settings › Plugins.
pub fn note_read(w: Ws, space: &Space, diags: &[log_core::telemetry::diag::DiagGroup]) {
    use log_core::telemetry::diag::Level;
    let mut by: Vec<(String, LastRead)> = Vec::new();
    for i in 0..space.files.len() {
        let Some(name) = file_plugin(space, i) else { continue };
        let lines = space.file_parsed(i).map_or(0, |p| p.len() as u64);
        let errors: u64 = diags.iter().filter(|g| g.level == Level::Error && g.first.file as usize == i).map(|g| g.count).sum();
        match by.iter_mut().find(|(n, _)| *n == name) {
            Some((_, l)) => {
                l.lines += lines;
                l.errors += errors;
            }
            None => by.push((name, LastRead { lines, errors })),
        }
    }
    note_last(w, by);
}

pub fn reader_format(space: &Space) -> Option<String> {
    let n = space.files.len();
    (0..n)
        .find_map(|i| file_format(space, i).filter(|f| f.reader.is_some()))
        .or_else(|| (n > 0).then(|| file_format(space, 0)).flatten())
        .map(|f| f.name.clone())
}

/// The old name of [`reader_format`], kept for its callers.
pub fn mapping_format(space: &Space) -> Option<String> {
    reader_format(space)
}

/// Whether the first non-blank line of `parsed` is OTLP; `None` while it has
/// no non-blank line among its first [`FIRST_LINES`].
fn first_line_is_otlp(parsed: &ParsedFile) -> Option<bool> {
    let mut found = None;
    parsed.raw_lines(0..FIRST_LINES, &mut |n, text, _| {
        if found.is_none() && !text.trim().trim_start_matches('\u{feff}').trim().is_empty() {
            // A Record Row's text is its record alone; only an OTLP line is split into them.
            let record = parsed.indexed.as_ref().is_some_and(|f| f.record_number(n).is_some());
            found = Some(record || otlp::is_otlp_first_line(text));
        }
    });
    found
}

/// [`first_line_is_otlp`] of file `i`, read once per build of the Log Space
/// (its lineage: the files of a lineage stay the same) once it has a line.
fn first_line_is_otlp_of(space: &Space, i: usize) -> Option<bool> {
    static SEEN: Mutex<Option<HashMap<(u64, usize), bool>>> = Mutex::new(None);
    let key = (space.lineage(), i);
    if let Some(&b) = SEEN.lock().unwrap().get_or_insert_with(HashMap::new).get(&key) {
        return Some(b);
    }
    let found = first_line_is_otlp(space.file_parsed(i)?)?;
    let mut seen = SEEN.lock().unwrap();
    let seen = seen.get_or_insert_with(HashMap::new);
    if seen.len() > 4096 {
        seen.clear();
    }
    seen.insert(key, found);
    Some(found)
}

/// How file `i` is read: `Some(None)` it has no telemetry, `None` not known
/// yet (a Live file with no non-blank line, and a Log Format that names no
/// reader). The reader its Log Format names wins; only a Log Format that
/// names none lets an OTLP first line choose the OTLP reader (change
/// `reader-plugins`, task 7.6).
fn decide(space: &Space, i: usize) -> Option<Option<Way>> {
    match file_format(space, i).and_then(|f| f.reader.as_ref()) {
        Some(ReaderRef::Plugin(p)) => Some(Some(plugin_way(p))),
        Some(ReaderRef::Otlp) => Some(Some(Way::Otlp)),
        None => Some(first_line_is_otlp_of(space, i)?.then_some(Way::Otlp)),
    }
}

/// Whether the Log Space has telemetry, so the OpenTelemetry group of the
/// Bottom View is there (task 5.1): a Source File whose Log Format names a
/// reader (OTLP or a Reader Plugin), or whose first non-blank line is OTLP.
/// Cheap: nothing is read; a file's first lines are read once per build of
/// the Log Space. Says nothing of whether a line gives a span: the tab then
/// shows its empty state with the diagnostics.
pub fn has_telemetry(space: &Space) -> bool {
    (0..space.files.len()).any(|i| {
        let reader = file_format(space, i).and_then(|f| f.reader.as_ref());
        reader.is_some() || first_line_is_otlp_of(space, i) == Some(true)
    })
}

pub(super) fn src(file: usize, line: usize) -> Src {
    Src { file: file as u32, line: line as u64 }
}

/// The record at line `at` of `parsed`, read again whole: an OTLP line
/// through the Row Cache (as the Inspector reads it); a Reader Plugin reads
/// again the lines of the record (`lines`, as the model has them; else that
/// line alone), at most [`CONT_MAX`].
pub(super) fn read_line(way: &Way, parsed: &ParsedFile, at: Src, lines: Option<Lines>) -> FullOut {
    match way {
        Way::Plugin(p, settings) => reread_plugin(p, settings, parsed, at, lines),
        Way::Missing(_) => FullOut::default(),
        Way::Otlp => {
            let line = at.line as usize;
            if let Some(file) = parsed.indexed.as_ref().filter(|f| f.record_number(line).is_some()) {
                // A Record Row: its line is read, and of it this record only, with its resource and scope.
                let Ok(Some(whole)) = file.record_line(line) else { return FullOut::default() };
                let mut rows = vec![None; whole.records as usize];
                rows[whole.place as usize] = Some(at.line);
                return otlp::read_rows(&whole.text, at.file, &rows);
            }
            match parsed.entries_in(line..line + 1).into_iter().next().flatten() {
                Some(first) => otlp::read(&first.raw_line, at),
                None => FullOut::default(),
            }
        }
    }
}

/// The record at `at` read again whole by the plugin (task 7.5).
fn reread_plugin(p: &LoadedPlugin, settings: &str, parsed: &ParsedFile, at: Src, lines: Option<Lines>) -> FullOut {
    let l = lines.unwrap_or(Lines::one(at.line));
    let first = l.first as usize;
    let n = (l.len() as usize).min(CONT_MAX);
    let (mut bytes, mut lens) = (Vec::new(), Vec::new());
    if parsed.raw_block(first..first + n, &mut bytes, &mut lens) == 0 {
        return FullOut::default();
    }
    match log_core::plugin::reread(p, &PluginBatch { first_line: first as u64, bytes, lens }, settings) {
        Ok(full) => to_model::full_out(full, at.file),
        Err(e) => FullOut { records: Vec::new(), hits: vec![ReadDiag::error("plugin", Reason::Said(e.0), first as u64).hit(at.file)] },
    }
}

/// The model's reading thread: each build sent is read in turn; builds sent
/// while one is read are taken together (the latest has every line of the
/// others). Its batches go to the Assembler thread over `to_asm`.
pub(super) fn run(sh: &Shared, rx: mpsc::Receiver<Arc<Space>>, to_asm: &mpsc::SyncSender<ToAsm>) {
    while let Ok(mut space) = rx.recv() {
        let mut taken = 1;
        while let Ok(newer) = rx.try_recv() {
            space = newer;
            taken += 1;
        }
        if sh.stop.load(Ordering::Relaxed) {
            return;
        }
        let t = std::time::Instant::now();
        read_space(sh, &space, to_asm);
        if sh.pending.load(Ordering::Relaxed) == taken {
            log::info!("telemetry model of {}: {} lines read in {:.2?}", space.name, sh.read.load(Ordering::Relaxed), t.elapsed());
        }
        // The Assembler thread publishes what it has, then counts the builds done.
        if to_asm.send(ToAsm::BuildDone(taken)).is_err() {
            sh.pending.fetch_sub(taken, Ordering::Relaxed);
        }
    }
}

/// Hands a batch of file `file` over to the Assembler thread (waiting while
/// it has [`QUEUE`] batches to take already).
fn deliver(to_asm: &mpsc::SyncSender<ToAsm>, file: usize, out: ReadOut) {
    if out.is_empty() {
        return;
    }
    let _ = to_asm.send(ToAsm::Batch { file: file as u32, out });
}

/// Notes that file `i` is read up to row `done`; what is counted is its lines.
fn advance(sh: &Shared, i: usize, done: usize) {
    let mut files = sh.files.lock().unwrap();
    if let Some(f) = files.get_mut(i) {
        if done > f.done {
            let lines = |row: usize| f.parsed.as_ref().and_then(|p| p.indexed.as_ref()).map_or(row, |x| x.held_line_of(row));
            let more = lines(done).saturating_sub(lines(f.done));
            sh.read.fetch_add(more as u64, Ordering::Relaxed);
            f.done = done;
        }
    }
}

/// Reads the lines of `space`'s files the model does not have yet.
fn read_space(sh: &Shared, space: &Space, to_asm: &mpsc::SyncSender<ToAsm>) {
    let n = space.files.len();
    // How each file is read: decided once (a Live file with no line yet: when it has one).
    let undecided: Vec<usize> = {
        let mut files = sh.files.lock().unwrap();
        if files.len() < n {
            files.resize_with(n, FileRead::default);
        }
        (0..n).filter(|&i| files[i].way.is_none()).collect()
    };
    let decided: Vec<(usize, Option<Way>)> = undecided.into_iter().filter_map(|i| decide(space, i).map(|w| (i, w))).collect();
    let mut plan = Vec::new();
    {
        let mut files = sh.files.lock().unwrap();
        for (i, way) in decided {
            files[i].way = Some(way);
            files[i].name = Arc::from(space.files[i].name.as_str());
        }
        for (i, f) in files.iter().enumerate().take(n) {
            if let Some(Some(way)) = &f.way {
                plan.push((i, way.clone(), f.name.clone(), f.done));
            }
        }
    }
    // The lines to read from, worked out off the lock (a file read alone is read now).
    let plan: Vec<(usize, Way, Arc<str>, usize, ParsedFile)> = plan.into_iter().filter_map(|(i, way, name, done)| space.file_parsed(i).cloned().map(|p| (i, way, name, done, p))).collect();
    {
        let mut files = sh.files.lock().unwrap();
        for (i, _, _, _, p) in &plan {
            files[*i].parsed = Some(p.clone());
        }
    }
    sh.total.store(plan.iter().map(|(.., p)| p.indexed.as_ref().map_or(0, |f| f.held_lines()) as u64).sum(), Ordering::Relaxed);
    let mut by_plugin = Vec::new();
    for (i, way, name, done, parsed) in plan {
        if sh.stop.load(Ordering::Relaxed) {
            return;
        }
        match way {
            Way::Otlp => read_otlp(sh, to_asm, i, &parsed, done),
            Way::Missing(why) => read_missing(sh, to_asm, i, &why, &parsed, done),
            Way::Plugin(p, settings) => by_plugin.push(PluginJob { i, plugin: p, settings, name, parsed }),
        }
    }
    read_plugins(sh, to_asm, by_plugin);
}

/// A file whose Log Format names a plugin that cannot be used: one diagnostic,
/// at its first line, and its lines counted as read.
fn read_missing(sh: &Shared, to_asm: &mpsc::SyncSender<ToAsm>, i: usize, why: &str, parsed: &ParsedFile, done: usize) {
    if done == 0 {
        let out = ReadOut { diags: vec![ReadDiag::error("plugin", Reason::Said(why.to_string()), 0)], ..ReadOut::default() };
        deliver(to_asm, i, out);
    }
    advance(sh, i, parsed.len());
}

/// A file to read with a Reader Plugin.
struct PluginJob {
    pub(super) i: usize,
    pub(super) plugin: Arc<LoadedPlugin>,
    settings: Arc<str>,
    pub(super) name: Arc<str>,
    pub(super) parsed: ParsedFile,
}

/// Reads the files of `jobs`, several at once (task 7.2): at most one worker
/// per core but one, each file in its own session.
fn read_plugins(sh: &Shared, to_asm: &mpsc::SyncSender<ToAsm>, jobs: Vec<PluginJob>) {
    if jobs.is_empty() {
        return;
    }
    let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
    let workers = cores.saturating_sub(1).clamp(1, jobs.len());
    let queue = Mutex::new(jobs);
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                while let Some(job) = queue.lock().unwrap().pop() {
                    if sh.stop.load(Ordering::Relaxed) {
                        return;
                    }
                    read_plugin(sh, to_asm, &job);
                }
            });
        }
    });
}

/// Cuts a block of lines to at most [`log_core::plugin::BATCH_BYTES`] (one
/// longer line stays a batch alone); returns how many lines are left.
fn cut_to_bytes(bytes: &mut Vec<u8>, lens: &mut Vec<u32>) -> usize {
    let mut sum = 0usize;
    let mut keep = 0usize;
    for &l in lens.iter() {
        if keep > 0 && sum + l as usize > log_core::plugin::BATCH_BYTES {
            break;
        }
        sum += l as usize;
        keep += 1;
    }
    lens.truncate(keep);
    bytes.truncate(sum);
    keep
}

/// Reads the lines of `job`'s file the plugin has not had, a batch at a time
/// (tasks 7.2–7.4): the next batch is read from the file while the plugin
/// reads this one, and the two buffers go back and forth. In a Live Log Space
/// the session stays open for the next build; the lines the plugin holds (a
/// Chunked Record not finished) are not counted as read.
fn read_plugin(sh: &Shared, to_asm: &mpsc::SyncSender<ToAsm>, job: &PluginJob) {
    let i = job.i;
    let (session, from) = {
        let mut files = sh.files.lock().unwrap();
        let f = &mut files[i];
        (f.session.take(), f.fed)
    };
    let mut session = match session {
        Some(s) => s,
        None => match PluginSession::new(&job.plugin, &job.name, &job.settings) {
            Ok(s) => s,
            Err(e) => {
                deliver(to_asm, i, ReadOut { diags: vec![ReadDiag::error("plugin", Reason::Said(e.0), 0)], ..ReadOut::default() });
                advance(sh, i, job.parsed.len());
                return;
            }
        },
    };
    let to = job.parsed.len();
    if session.stopped() || from >= to {
        sh.files.lock().unwrap()[i].session = Some(session);
        if session_stopped_now(sh, i) {
            advance(sh, i, to);
        }
        return;
    }
    let (block_tx, block_rx) = mpsc::sync_channel::<(u64, Vec<u8>, Vec<u32>)>(1);
    let (back_tx, back_rx) = mpsc::channel::<(Vec<u8>, Vec<u32>)>();
    std::thread::scope(|s| {
        let parsed = &job.parsed;
        s.spawn(move || {
            let mut at = from;
            while at < to && !sh.stop.load(Ordering::Relaxed) {
                let (mut bytes, mut lens) = back_rx.try_recv().unwrap_or_default();
                if parsed.raw_block(at..(at + log_core::plugin::BATCH_LINES).min(to), &mut bytes, &mut lens) == 0 {
                    // The file no longer has these lines (it shrank).
                    return;
                }
                let n = cut_to_bytes(&mut bytes, &mut lens);
                if block_tx.send((at as u64, bytes, lens)).is_err() {
                    return;
                }
                at += n;
            }
        });
        while let Ok((first, bytes, lens)) = block_rx.recv() {
            let end = first as usize + lens.len();
            let last = !sh.live && end >= to;
            let batch = PluginBatch { first_line: first, bytes, lens };
            let out = session.feed(&batch, last);
            let _ = back_tx.send((batch.bytes, batch.lens));
            let stopped = out.stopped;
            let progress = out.held_from.map_or(end, |h| h as usize);
            deliver(to_asm, i, to_model::read_out(out));
            sh.files.lock().unwrap()[i].fed = end;
            advance(sh, i, if stopped { to } else { progress });
            if stopped || sh.stop.load(Ordering::Relaxed) {
                break;
            }
        }
    });
    sh.files.lock().unwrap()[i].session = Some(session);
}

/// Whether file `i`'s session has stopped (its lines then count as read).
fn session_stopped_now(sh: &Shared, i: usize) -> bool {
    sh.files.lock().unwrap()[i].session.as_ref().is_some_and(|s| s.stopped())
}

/// Reads the OTLP lines of file `i` from row `from` on, each line once and
/// whole, whatever rows it is (`IndexedFile::whole_lines`). In a Live Log Space
/// the last line waits for the next: it may still be being written.
fn read_otlp(sh: &Shared, to_asm: &mpsc::SyncSender<ToAsm>, i: usize, parsed: &ParsedFile, from: usize) {
    let Some(file) = &parsed.indexed else { return };
    let to = if sh.live { file.row_of_held_line(file.held_lines().saturating_sub(1)) } else { file.len() };
    let mut at = from;
    while at < to {
        if sh.stop.load(Ordering::Relaxed) {
            return;
        }
        let end = (at + OTLP_BATCH).min(to);
        let mut out = ReadOutBuilder::new();
        let next = file.whole_lines(at..end, &mut |line| {
            if line.records.is_empty() {
                otlp::read_into(&mut out, line.row as u64, line.text);
            } else {
                out.push_full(&otlp::read_rows(line.text, 0, line.records), 1);
            }
        });
        deliver(to_asm, i, out.finish());
        if next == at {
            // The file no longer has these lines (it shrank).
            return;
        }
        advance(sh, i, next);
        at = next;
    }
}
