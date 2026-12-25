//! The open logs: opening them (formats, a template given in the call), their
//! ids, and noticing that a file changed since.

use crate::follow::Follower;
use crate::patterns::Kept;
use crate::roots::Roots;
use log_core::log_format::{FormatChoice, LogFormat, compile_template, preview_format};
use log_core::remote::Gate;
use log_core::row_order::{RotationNumbering, RowOrder};
use log_core::space::Space;
use std::collections::BTreeMap;
use std::fs::Metadata;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

/// The most logs open at once.
pub const MAX_OPEN: usize = 8;
/// How much of each end of a file is kept to tell that it was replaced.
const EDGE: u64 = 4096;
pub(crate) const TEMPLATE_ID: &str = "log_mcp-template";
const EXAMPLE: &str = "%{TIMESTAMP:timestamp} %{LEVEL:level} [%{DATA:module}] %{GREEDY:message}";

/// Common layouts, tried on the sampled lines when no Log Format fits. Of two
/// that read as many lines the first is taken, so the ones that ask for more
/// come first, and a bare word taken for the module last.
const LAYOUTS: [&str; 14] = [
    // Spring Boot, then logback and log4j: a thread before the logger.
    "%{TIMESTAMP:timestamp} %{LEVEL:level} %{INT:pid} --- [%{DATA:thread}] %{NOTSPACE:module} : %{GREEDY:message}",
    "%{TIMESTAMP:timestamp} [%{DATA:thread}] %{LEVEL:level} %{NOTSPACE:module} - %{GREEDY:message}",
    "%{TIMESTAMP:timestamp} %{LEVEL:level} [%{DATA:thread}] %{NOTSPACE:module} - %{GREEDY:message}",
    // Python logging, then Monolog.
    "%{TIMESTAMP:timestamp} - %{DATA:module} - %{LEVEL:level} - %{GREEDY:message}",
    "[%{TIMESTAMP:timestamp}] %{WORD:module}.%{LEVEL:level}: %{GREEDY:message}",
    EXAMPLE,
    "%{TIMESTAMP:timestamp} [%{LEVEL:level}] [%{DATA:module}] %{GREEDY:message}",
    "[%{TIMESTAMP:timestamp}] [%{LEVEL:level}] [%{DATA:module}] %{GREEDY:message}",
    "%{TIMESTAMP:timestamp} [%{DATA:module}] %{LEVEL:level} %{GREEDY:message}",
    "%{TIMESTAMP:timestamp} %{LEVEL:level} %{NOTSPACE:module}: %{GREEDY:message}",
    "%{TIMESTAMP:timestamp} [%{LEVEL:level}] %{NOTSPACE:module}: %{GREEDY:message}",
    "%{TIMESTAMP:timestamp} %{LEVEL:level} %{NOTSPACE:module} - %{GREEDY:message}",
    "%{TIMESTAMP:timestamp} %{LEVEL:level} %{NOTSPACE:module} %{GREEDY:message}",
    "%{TIMESTAMP:timestamp} [%{LEVEL:level}] %{NOTSPACE:module} %{GREEDY:message}",
];

/// The columns every log has; the others of a log are its Detected Fields.
const FIXED: [&str; 7] = ["timestamp", "level", "module", "message", "source", "log_name", "stream"];

/// What a file was when it was opened.
struct Stamp {
    path: PathBuf,
    name: String,
    len: u64,
    modified: Option<SystemTime>,
    identity: Option<(u64, u64)>,
    head: Vec<u8>,
    tail: Vec<u8>,
}

#[cfg(unix)]
fn identity(m: &Metadata) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    Some((m.dev(), m.ino()))
}

#[cfg(not(unix))]
fn identity(_: &Metadata) -> Option<(u64, u64)> {
    None
}

/// The bytes of `path` from `at`, at most [`EDGE`].
fn bytes_at(path: &Path, at: u64, len: u64) -> std::io::Result<Vec<u8>> {
    let mut file = std::fs::File::open(path)?;
    file.seek(SeekFrom::Start(at))?;
    let mut out = Vec::new();
    file.take(len.min(EDGE)).read_to_end(&mut out)?;
    Ok(out)
}

impl Stamp {
    fn of(path: &Path, name: &str) -> std::io::Result<Stamp> {
        let m = std::fs::metadata(path)?;
        let len = m.len();
        Ok(Stamp {
            path: path.to_path_buf(),
            name: name.to_string(),
            len,
            modified: m.modified().ok(),
            identity: identity(&m),
            head: bytes_at(path, 0, len)?,
            tail: bytes_at(path, len.saturating_sub(EDGE), len)?,
        })
    }

    /// `Ok(Some)`: changed, the rows are still those of the file's start.
    /// `Err`: the rows cannot be trusted any more.
    fn check(&self) -> Result<Option<String>, String> {
        let gone = || format!("{}: was removed, replaced or truncated since open: call open again", self.name);
        let m = std::fs::metadata(&self.path).map_err(|_| gone())?;
        if m.len() < self.len || identity(&m) != self.identity {
            return Err(gone());
        }
        let head = bytes_at(&self.path, 0, self.len).map_err(|_| gone())?;
        let tail = bytes_at(&self.path, self.len.saturating_sub(EDGE), self.len.min(EDGE)).map_err(|_| gone())?;
        if head != self.head || tail != self.tail {
            return Err(gone());
        }
        Ok((m.len() != self.len || m.modified().ok() != self.modified)
            .then(|| format!("note: {} changed since open: rows are as of open; call open again for what is new", self.name)))
    }
}

/// The rows of a log at one moment: what `read`, `search`, `count` and
/// `patterns` work on.
pub struct View {
    pub space: Arc<Space>,
    /// The Detected Fields.
    pub fields: Vec<String>,
    /// What every answer about these rows says, one line each.
    pub notes: Vec<String>,
}

/// An open log. Its rows are taken with [`Log::view`], never held apart: those
/// of a followed log grow.
pub struct Log {
    space: Arc<Space>,
    fields: Vec<String>,
    stamps: Vec<Stamp>,
    /// A followed log: its rows come from here, the three above are not used.
    follower: Option<Arc<Follower>>,
    /// The Scan of `patterns`, kept so its ids hold.
    pub(crate) patterns: Kept,
}

impl Log {
    /// The rows now. An error when they cannot be trusted any more.
    pub fn view(&self) -> Result<View, String> {
        if let Some(follower) = &self.follower {
            return Ok(follower.view());
        }
        let mut notes = Vec::new();
        for stamp in &self.stamps {
            notes.extend(stamp.check()?);
        }
        Ok(View { space: self.space.clone(), fields: self.fields.clone(), notes })
    }

    pub fn followed(follower: Arc<Follower>) -> Log {
        let view = follower.view();
        Log { space: view.space, fields: view.fields, stamps: Vec::new(), follower: Some(follower), patterns: Kept::default() }
    }

    pub fn follower(&self) -> Option<&Follower> {
        self.follower.as_deref()
    }

    /// Ends its thread and any `wait` on it.
    fn stop_following(&self) {
        if let Some(follower) = &self.follower {
            follower.stop();
        }
    }
}

#[derive(Default)]
pub struct Logs {
    open: Mutex<(u64, BTreeMap<u64, Arc<Log>>)>,
    /// Logs of a Device, by id: answered only while this lets them.
    gates: Mutex<BTreeMap<u64, Gate>>,
}

fn full() -> String {
    format!("{MAX_OPEN} logs are open already: close one first (close)")
}

impl Logs {
    pub fn room(&self) -> Result<(), String> {
        if self.open.lock().unwrap().1.len() >= MAX_OPEN { Err(full()) } else { Ok(()) }
    }

    pub fn add(&self, log: Log) -> Result<u64, String> {
        let mut open = self.open.lock().unwrap();
        if open.1.len() >= MAX_OPEN {
            return Err(full());
        }
        open.0 += 1;
        let id = open.0;
        open.1.insert(id, Arc::new(log));
        Ok(id)
    }

    /// [`Logs::add`] of a Device's log.
    pub fn add_gated(&self, log: Log, gate: Gate) -> Result<u64, String> {
        let id = self.add(log)?;
        self.gates.lock().unwrap().insert(id, gate);
        Ok(id)
    }

    pub fn get(&self, id: u64) -> Result<Arc<Log>, String> {
        let gate = self.gates.lock().unwrap().get(&id).cloned();
        if let Some(gate) = gate {
            gate.check().map_err(|why| format!("log {id}: no longer followed or read: {why}"))?;
        }
        self.open.lock().unwrap().1.get(&id).cloned().ok_or_else(|| format!("there is no open log {id}: call open"))
    }

    pub fn close(&self, id: u64) -> Result<(), String> {
        self.gates.lock().unwrap().remove(&id);
        self.open.lock().unwrap().1.remove(&id).map(|log| log.stop_following()).ok_or_else(|| format!("there is no open log {id}"))
    }

    /// The client has gone: a `wait` still running would hold the server up.
    pub fn stop_following(&self) {
        self.open.lock().unwrap().1.values().for_each(|log| log.stop_following());
    }
}

/// What `open` was asked for.
pub struct OpenAsk {
    pub paths: Vec<String>,
    pub log_format: Option<String>,
    pub template: Option<String>,
    pub order: Option<String>,
}

/// Text from a log or a file name, with nothing that could make a line of its own.
pub(crate) fn clean(s: &str, max: usize) -> String {
    let mut out: String = s.chars().take(max).map(|c| if c.is_control() { ' ' } else { c }).collect();
    if s.chars().nth(max).is_some() {
        out.push('…');
    }
    out
}

/// The first lines of each file that are neither empty nor indented.
fn sample(paths: &[PathBuf]) -> Vec<String> {
    let mut out = Vec::new();
    for path in paths {
        let mut head = Vec::new();
        let Ok(file) = std::fs::File::open(path) else { continue };
        if file.take(64 << 10).read_to_end(&mut head).is_err() {
            continue;
        }
        let cut = head.len() == 64 << 10;
        let text = String::from_utf8_lossy(&head);
        let mut lines: Vec<&str> = text.trim_start_matches('\u{feff}').lines().collect();
        if cut {
            lines.pop();
        }
        out.extend(lines.into_iter().filter(|l| !l.trim().is_empty() && !l.starts_with([' ', '\t'])).take(100).map(str::to_string));
        if out.len() >= 200 {
            out.truncate(200);
            break;
        }
    }
    out
}

/// What `open` says about a template: how many sampled lines it reads and up
/// to 3 it does not. A template that does not compile or reads none is an error.
pub(crate) fn check_template(template: &str, paths: &[PathBuf]) -> Result<String, String> {
    let compiled = compile_template(template).map_err(|e| {
        let part = template.get(e.span.clone()).unwrap_or_default();
        format!("template: {} (bytes {}..{}: `{part}`)", e.message, e.span.start, e.span.end)
    })?;
    let lines = sample(paths);
    let shown: Vec<(usize, &str)> = lines.iter().enumerate().map(|(i, l)| (i, l.as_str())).collect();
    let preview = preview_format(&compiled, &shown, std::iter::empty::<(usize, &str)>());
    let unread: Vec<String> = preview
        .lines
        .iter()
        .zip(&lines)
        .filter(|(p, _)| !p.matched)
        .take(3)
        .map(|(_, l)| format!("  {}", clean(l, 300)))
        .collect();
    let read = preview.matched();
    if read == 0 && !lines.is_empty() {
        return Err(format!("template reads none of {} sampled lines, such as:\n{}", lines.len(), unread.join("\n")));
    }
    let mut out = format!("template reads {read} of {} sampled lines", lines.len());
    if !unread.is_empty() {
        out.push_str(&format!("; not read:\n{}", unread.join("\n")));
    }
    Ok(out)
}

/// Whether `s` can be the name of a module, not a piece of the message or of
/// another layout (`[db]`, `db:`, `user=7`, `{"a":`, `1234`).
fn is_module(s: &str) -> bool {
    s.chars().any(char::is_alphabetic) && !s.starts_with(['[', '{', '(', '"', '\'']) && !s.ends_with([':', ',']) && !s.contains('=')
}

/// The one of [`LAYOUTS`] that finds a module in the most `lines`, how many it
/// reads, and the most frequent modules. `None` when each finds one in less
/// than half of them, or a different one on nearly every line: those are words
/// of the messages.
fn suggest(lines: &[String]) -> Option<(&'static str, usize, Vec<&str>)> {
    let mut best = None;
    let mut most = 0;
    for template in LAYOUTS {
        let Ok(compiled) = compile_template(template) else { continue };
        let (mut read, mut named) = (0, 0);
        let mut modules: BTreeMap<&str, usize> = BTreeMap::new();
        for line in lines {
            let Some(spans) = compiled.read(line) else { continue };
            read += 1;
            let module = spans.get("module").map_or("", |r| line[r.clone()].trim());
            if is_module(module) {
                named += 1;
                *modules.entry(module).or_default() += 1;
            }
        }
        if named > most && named * 2 >= lines.len() && modules.len() * 10 <= named * 8 {
            most = named;
            let mut top: Vec<(&str, usize)> = modules.into_iter().collect();
            top.sort_by(|a, b| b.1.cmp(&a.1));
            best = Some((template, read, top.into_iter().take(3).map(|(m, _)| m).collect()));
        }
    }
    best
}

/// What `open` says when no Log Format fits: a template to open the files with
/// again, and their first lines. Only said, never applied: the first word of a
/// message can look like a module.
pub(crate) fn no_format(paths: &[PathBuf]) -> Vec<String> {
    let lines = sample(paths);
    let mut out = Vec::new();
    match suggest(&lines) {
        Some((template, read, modules)) => {
            let modules: Vec<String> = modules.iter().map(|m| clean(m, 40)).collect();
            out.push(format!(
                "No Log Format fits: read by Auto-detect. This template reads {read} of {} sampled lines; if {} are modules, open again with it:",
                lines.len(),
                modules.join(", ")
            ));
            out.push(format!("  {template}"));
        }
        None => {
            out.push("No Log Format fits: read by Auto-detect. To name columns, open again with template, such as".into());
            out.push(format!("  {EXAMPLE}"));
        }
    }
    out.push("first lines:".into());
    out.extend(lines.iter().take(3).map(|l| format!("  {}", clean(l, 300))));
    out
}

/// The Detected Fields of `space`: the Log Format's and those found in the lines.
pub(crate) fn detected_fields(space: &Space) -> Vec<String> {
    let mut out = space.reading.fields.clone();
    space.with_rows(|_, index| out.extend(index.columns_in_use().map(|c| c.key.clone())));
    let mut seen = std::collections::HashSet::new();
    out.retain(|f| !FIXED.contains(&f.as_str()) && seen.insert(f.clone()));
    out
}

/// The first and the last time of the rows, as written.
fn span_of(space: &Space) -> Option<(String, String)> {
    if let Some(hint) = space.with_rows(|_, index| index.time_hint()) {
        return Some(hint);
    }
    let timed = |n: usize| space.own_time(n).map(|t| (t, n));
    let first = (0..space.len()).filter_map(timed).min()?;
    let last = (0..space.len()).filter_map(timed).max()?;
    let text = |n: usize| space.parsed(n, 1).first().map(|r| r.time().to_string()).unwrap_or_default();
    Some((text(first.1), text(last.1)))
}

/// Each column with its most frequent values, and whether module is missing.
pub(crate) fn columns_text(space: &Space, fields: &[String]) -> Vec<String> {
    let mut keys = vec!["level".to_string(), "module".to_string()];
    if space.is_merged() {
        keys.push("source".to_string());
    }
    keys.extend(fields.iter().cloned());
    let empty = space.is_empty();
    space.with_rows(|_, index| {
        keys.iter()
            .filter_map(|key| {
                let column = index.column(key);
                if column.is_some_and(|c| c.overflow) {
                    return Some(format!("  {key}: over 1000 values"));
                }
                let mut values: Vec<_> = column.into_iter().flat_map(|c| &c.values).filter(|v| v.count > 0).collect();
                if values.is_empty() {
                    return (key == "module" && !empty).then(|| "  module is missing: no row has one, so where and count cannot use it".to_string());
                }
                values.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.display.cmp(&b.display)));
                let top: Vec<String> = values.iter().take(3).map(|v| format!("{} {}", clean(&v.display, 40), v.count)).collect();
                Some(format!("  {key}: {} ({} values)", top.join(", "), values.len()))
            })
            .collect()
    })
}

/// Opens and indexes the files (blocking). Returns the log and what to say of
/// it after its id.
pub fn open(roots: &Roots, ask: OpenAsk) -> Result<(Log, String), String> {
    if ask.log_format.is_some() && ask.template.is_some() {
        return Err("give log_format or template, not both".into());
    }
    let order = match ask.order.as_deref() {
        None | Some("auto") => RowOrder::Auto,
        Some("time") => RowOrder::Time,
        Some("file") => RowOrder::File,
        Some(other) => return Err(format!("unknown order \"{}\": use auto, time or file", clean(other, 40))),
    };
    if ask.paths.is_empty() {
        return Err("paths is empty".into());
    }
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut stamps = Vec::new();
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
            // Taken before indexing, so what is written meanwhile is noticed.
            stamps.push(Stamp::of(&real, &name).map_err(|e| format!("{name}: {}", e.kind()))?);
            paths.push(real);
        }
    }

    let mut lib = log_core::formats::library();
    let mut said = None;
    let choice = if let Some(template) = &ask.template {
        said = Some(check_template(template, &paths)?);
        lib.push(LogFormat { id: TEMPLATE_ID.into(), name: "the template given".into(), template: template.clone(), globs: Vec::new(), reader: None, mapping_gone: false });
        Some(FormatChoice::Format(TEMPLATE_ID.into()))
    } else if let Some(wanted) = &ask.log_format {
        let found = lib.iter().find(|f| f.id == *wanted).or_else(|| lib.iter().find(|f| f.name.eq_ignore_ascii_case(wanted)));
        let Some(found) = found else {
            let names: Vec<&str> = lib.iter().map(|f| f.name.as_str()).collect();
            return Err(format!("there is no Log Format \"{}\"; there are: {}", clean(wanted, 80), names.join(", ")));
        };
        Some(FormatChoice::Format(found.id.clone()))
    } else {
        None
    };
    // One file reads with its own choice, several with the Log Space's.
    let file_formats: BTreeMap<usize, FormatChoice> = choice.iter().flat_map(|c| (0..paths.len()).map(move |i| (i, c.clone()))).collect();
    let title = paths[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let space = Space::open_in_with_ordered(&lib, title, &paths, &[], choice, &file_formats, 1, 0, order, RotationNumbering::default())
        .map_err(|e| format!("cannot read {}: {}", ask.paths.join(", "), e.kind()))?;
    if let Some(f) = space.files.iter().find(|f| f.utf16()) {
        return Err(format!("{}: UTF-16 files are not read", f.name));
    }
    if let Some(f) = space.files.iter().find(|f| f.missing) {
        return Err(format!("{}: no such file", f.name));
    }

    let fields = detected_fields(&space);
    let mut lines = Vec::new();
    let span = span_of(&space).map(|(a, b)| format!(", {a} to {b}")).unwrap_or_default();
    lines.push(format!("{} rows{span}", space.len()));
    lines.push(format!("files: {}", space.files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join(", ")));
    match &space.reading.format {
        Some(f) => lines.push(format!("Log Format: {}", f.name)),
        None => lines.extend(no_format(&paths)),
    }
    lines.extend(said);
    lines.push("columns (most frequent values):".into());
    lines.extend(columns_text(&space, &fields));
    Ok((Log { space: Arc::new(space), fields, stamps, follower: None, patterns: Kept::default() }, lines.join("\n")))
}
