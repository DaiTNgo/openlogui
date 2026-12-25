//! Which Log Format a file is read with, and reading it: the glob match, the sniffed built-in, the parsed file.

use crate::index::indexing::IndexOptions;
use crate::log_format::{CompiledFormat, FormatChoice, FormatChoices, LogFormat, compile_template, resolve};
use crate::model::LogLevel;
use crate::parser::LineParser;
use crate::parsed_file::ParsedFile;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::formats::{OTLP_FORMAT_ID, file_choices};

/// The format the file at `path` uses, if any (else Auto-detect): the one
/// chosen for it from a Log Space's menu, else the first whose glob matches its name.
pub fn format_for(lib: &[LogFormat], path: &Path) -> Option<LogFormat> {
    format_with(lib, &file_choices(), path)
}

fn format_with(lib: &[LogFormat], choices: &FormatChoices, path: &Path) -> Option<LogFormat> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let key = path.to_string_lossy();
    let (by_name, chosen) = match choices.files.get(key.as_ref()) {
        // A chosen format that no longer exists: the file reads as if none was chosen.
        Some(FormatChoice::Format(id)) if !lib.iter().any(|f| f.id == *id) => (resolve(lib, &FormatChoices::default(), "", "", &name).cloned(), false),
        c => (resolve(lib, choices, "", &key, &name).cloned(), c.is_some()),
    };
    // Auto-detect of the logcat layouts: a file nothing was chosen for, and no name but `logcat*` points at a format, reads with
    // the layout its first lines are in. `logcat*` is threadtime's glob, so a file named `logcat-brief.txt` is still told apart.
    if !chosen && by_name.as_ref().is_none_or(|f| f.id == "builtin-logcat") {
        if let Some(found) = sniffed_id(path).and_then(|id| lib.iter().find(|f| f.id == id)) {
            return Some(found.clone());
        }
    }
    by_name
}

/// Whether a Log Format of `lib` other than `current` (the id applied; None: Auto-detect, which is then
/// not tried again) would read a time (with `time`) or a level (with `level`) from most of the lines of
/// `sample`, read as the app reads them: a line the format does not match is read by Auto-detect.
/// A format with a telemetry reader is not one to offer. Reads nothing: run it off the UI thread.
pub fn other_format_reads(lib: &[LogFormat], current: Option<&str>, sample: &[String], time: bool, level: bool) -> bool {
    let lines: Vec<&str> = sample.iter().map(String::as_str).filter(|l| !l.trim().is_empty()).collect();
    if lines.is_empty() || !(time || level) {
        return false;
    }
    let most = |format: Option<&LogFormat>| {
        let compiled = match format.map(|f| compile_template(&f.template)) {
            Some(Ok(c)) => Some(Arc::new(c)),
            Some(Err(_)) => return false,
            None => None,
        };
        let (mut timed, mut levelled) = (0, 0);
        for (n, line) in lines.iter().enumerate() {
            // A parser of its own for each line: no line is read as another's continuation.
            let mut parser = LineParser::new();
            parser.set_format(compiled.clone());
            let entry = parser.parse(n, line);
            timed += usize::from(entry.has_time);
            levelled += usize::from(entry.level != LogLevel::Unknown);
        }
        (time && timed * 2 > lines.len()) || (level && levelled * 2 > lines.len())
    };
    (current.is_some() && most(None)) || lib.iter().filter(|f| f.reader.is_none() && current != Some(f.id.as_str())).any(|f| most(Some(f)))
}

/// What the first lines of a file said it is, by the file's size and time of change.
type Sniffed = ((u64, Option<std::time::SystemTime>), Option<&'static str>);
static SNIFFED: std::sync::LazyLock<Mutex<HashMap<PathBuf, Sniffed>>> = std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

/// The id of the built-in logcat format the file at `path` is in, from its first 64 KiB
/// (`crate::parser::text::detect_logcat_format_in`); `None` when it is none of them, is not
/// a file or cannot be read. Kept until the file changes.
fn sniffed_id(path: &Path) -> Option<&'static str> {
    const HEAD: u64 = 64 << 10;
    let meta = std::fs::metadata(path).ok().filter(|m| m.is_file())?;
    let key = (meta.len(), meta.modified().ok());
    if let Some((seen, id)) = SNIFFED.lock().unwrap().get(path) {
        if *seen == key {
            return *id;
        }
    }
    let mut head = Vec::new();
    std::fs::File::open(path).ok()?.take(HEAD).read_to_end(&mut head).ok()?;
    let id = crate::parser::text::detect_logcat_format_in(&head, meta.len() > HEAD);
    let mut seen = SNIFFED.lock().unwrap();
    if seen.len() > 512 {
        seen.clear();
    }
    seen.insert(path.to_path_buf(), (key, id));
    id
}

#[cfg(test)]
mod other_format_tests {
    use super::*;
    use crate::formats::{BUILT_IN, RAW_FORMAT_ID, built_in};

    fn lib() -> Vec<LogFormat> {
        BUILT_IN.iter().filter_map(|b| built_in(b.0)).collect()
    }

    fn lines(all: &[&str]) -> Vec<String> {
        all.iter().map(|l| l.to_string()).collect()
    }

    #[test]
    fn auto_detect_reads_what_the_raw_format_does_not() {
        let sample = lines(&["2026-12-08 10:00:01.000 INFO api up", "2026-12-08 10:00:02.000 WARN api slow"]);
        assert!(other_format_reads(&lib(), Some(RAW_FORMAT_ID), &sample, true, true));
    }

    #[test]
    fn lines_with_no_time_or_level_have_no_format_to_offer() {
        let sample = lines(&["starting up", "ready", ""]);
        assert!(!other_format_reads(&lib(), None, &sample, true, true));
        assert!(!other_format_reads(&lib(), None, &[], true, true));
    }
}

#[cfg(test)]
fn parsed_with(lib: &[LogFormat], path: &Path) -> std::io::Result<ParsedFile> {
    parsed_as(path, format_for(lib, path).as_ref())
}

/// `path` indexed with `format` (None: Auto-detect), whatever its own is:
/// a file of a Log Space of several files is read with the Log Space's (blocking).
#[cfg(test)]
pub fn parsed_as(path: &Path, format: Option<&LogFormat>) -> std::io::Result<ParsedFile> {
    parsed_along(path, format, &[])
}

/// `parsed_as`, through the Index Cache (`index_cache`); `along` are the
/// other files of the Log Space it is read for, whose caches stay.
pub fn parsed_along(path: &Path, format: Option<&LogFormat>, along: &[PathBuf]) -> std::io::Result<ParsedFile> {
    parsed_along_with_progress(path, format, along, None)
}

/// [`parsed_along`], reporting indexed byte count into `progress` when provided.
pub fn parsed_along_with_progress(
    path: &Path,
    format: Option<&LogFormat>,
    along: &[PathBuf],
    progress: Option<Arc<std::sync::atomic::AtomicU64>>,
) -> std::io::Result<ParsedFile> {
    parsed_under_scope(path, format, &Arc::default(), along, progress, &Arc::default())
}

/// [`parsed_along_with_progress`], keeping only the lines `scope` keeps (the
/// Scope of the Log Space; widening it reads the file again with the new one,
/// from the Index Cache when that holds the file for this Scope). Setting
/// `cancel` stops it: it then fails with `ErrorKind::Interrupted`.
pub fn parsed_under_scope(
    path: &Path,
    format: Option<&LogFormat>,
    scope: &Arc<crate::scope::ScopeTest>,
    along: &[PathBuf],
    progress: Option<Arc<std::sync::atomic::AtomicU64>>,
    cancel: &Arc<std::sync::atomic::AtomicBool>,
) -> std::io::Result<ParsedFile> {
    let mut opts = options_of(format);
    opts.cancel = cancel.clone();
    opts.scope = scope.clone();
    opts.progress = progress;
    let file = crate::index_cache::indexed(path, opts, along)?;
    Ok(ParsedFile::from_indexed(file))
}

/// The template of `format`; None: Auto-detect reads its lines. So it does for "OTLP JSON Lines" as it ships: no
/// template can say which of a line's records gives its time and level (`parser::otlp_line`).
fn compiled(format: Option<&LogFormat>) -> Option<CompiledFormat> {
    let f = format?;
    let ships = f.id == OTLP_FORMAT_ID && crate::formats::built_in(OTLP_FORMAT_ID).is_some_and(|b| b.template == f.template);
    if ships { None } else { compile_template(&f.template).ok() }
}

/// How lines are indexed with `format` (None: Auto-detect).
pub fn options_of(format: Option<&LogFormat>) -> IndexOptions {
    let whole_lines = format.is_some_and(|f| matches!(f.reader, Some(crate::log_format::ReaderRef::Plugin(_))));
    IndexOptions { format: compiled(format).map(Arc::new), whole_lines, ..IndexOptions::default() }
}

/// The columns of `format` as the views show them, by field name in its
/// order (`timestamp`, `pid`, `level`, …); Auto-detect's (None) are
/// TIMESTAMP, LEVEL, MODULE, MESSAGE. A format that cannot be compiled
/// reads by Auto-detect, so it has Auto-detect's.
pub fn fields_of(format: Option<&LogFormat>) -> Vec<String> {
    match compiled(format) {
        Some(c) => c.fields,
        None => ["timestamp", "level", "module", "message"].iter().map(|s| s.to_string()).collect(),
    }
}

/// How many of the first lines of `file` that are not empty and do not
/// start with whitespace (a stack trace's) `format` does not match, and how
/// many were looked at (blocking: they are read).
pub fn mismatches(file: &ParsedFile, format: &LogFormat) -> (usize, usize) {
    const LOOK: usize = 2000;
    let Ok(c) = compile_template(&format.template) else { return (0, 0) };
    let (mut miss, mut seen) = (0, 0);
    for i in 0..file.len().min(LOOK) {
        let Some(t) = file.line(i) else { continue };
        let line = t.to_string();
        if line.trim().is_empty() || line.starts_with([' ', '\t']) {
            continue;
        }
        seen += 1;
        if c.read(&line).is_none() {
            miss += 1;
        }
    }
    (miss, seen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::{BUILT_IN, built_in, is_built_in, merge};
    use crate::log_format::LogFormatStore;
    use crate::telemetry::ReaderRef;

    /// Widening the Scope of a file reads it again: the lines it dropped are rows again.
    #[test]
    fn a_file_read_again_under_a_wider_scope_has_its_lines_back() {
        let dir = std::env::temp_dir().join(format!("scope-reread-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("app.log");
        let text: String = (0..6).map(|i| format!("2026-12-08 10:00:0{i}.000 [INFO] [{}] m{i}\n", if i % 2 == 0 { "net" } else { "chatty" })).collect();
        std::fs::write(&path, text).unwrap();
        let mut scope = crate::scope::Scope::default();
        scope.set_value("module", "chatty", crate::filter::ValueState::Hide);
        let narrow = parsed_under_scope(&path, None, &Arc::new(scope.compile()), &[], None, &Arc::default()).unwrap();
        assert_eq!(narrow.len(), 3);
        scope.show_all();
        let wide = parsed_under_scope(&path, None, &Arc::new(scope.compile()), &[], None, &Arc::default()).unwrap();
        assert_eq!(wide.len(), 6);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn every_built_in_compiles_and_reads_its_sample() {
        let samples = [
            "2026-12-07 10:05:12.481  INFO 4121 --- [nio-8080-exec-3] c.s.api.CheckoutController : POST /checkout took 182ms",
            "12-07 10:05:12.481  1234  1250 I ActivityManager: Start proc",
            "12-07 10:05:12.481 I/ActivityManager( 1234): Start proc",
            "I/ActivityManager( 1234): Start proc",
            "I( 1234) Start proc  (ActivityManager)",
            "I/ActivityManager: Start proc",
            "I( 1234: 1250) Start proc",
            "[ 12-07 10:05:12.481  1234: 1250 I/ActivityManager ]",
            "2026-12-07 10:05:12.481  1234-1250  ActivityManager  com.example.app  I  Start proc",
            "Dec  7 10:05:12 web-1 sshd[812]: Accepted publickey",
            r#"10.20.8.4 - - [07/Dec/2026:10:05:12 +0000] "GET /health HTTP/1.1" 200 3 "-" "curl/8""#,
            r#"{"time":"2026-12-07T10:05:12Z","level":"INFO","msg":"ready","pid":1}"#,
            "2026-12-07T10:05:12.481Z\tWARN\thttp://localhost:3000/app.js:42\tcart {id: 7, items: Array(2)}",
            r#"{"resourceSpans":[]}"#,
            "any text at all, in no layout",
        ];
        assert_eq!(samples.len(), BUILT_IN.len());
        // raw keeps the whole line, its leading and trailing spaces too.
        let raw = compile_template(built_in("builtin-raw").unwrap().template.as_str()).unwrap();
        assert!(raw.fields.is_empty() && raw.read("  2026-12-07 ERROR x  ").is_some());
        for (b, s) in BUILT_IN.iter().zip(samples) {
            let c = compile_template(b.2).unwrap_or_else(|e| panic!("{}: {}", b.1, e.message));
            assert!(c.read(s).is_some(), "{} reads {s}", b.1);
        }
    }

    /// The columns of each logcat layout as the spec's table gives them, and the sample file of each (written
    /// from the documented output, `adb/testdata/README.md`) read into them.
    #[test]
    fn each_logcat_layout_opens_its_sample_with_the_columns_of_the_spec() {
        const START: &str = "Start proc 5019:com.example.app/u0a145 for service {com.example.app/com.example.app.SyncService}";
        let d = std::env::temp_dir().join(format!("log_nsh_logcat_layouts_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let tid = ["timestamp", "pid", "tid", "level", "module", "message"];
        // (id, sample, columns, pid, tid, the message of its first line)
        let layouts: [(&str, &str, &[&str], Option<&str>, Option<&str>, String); 8] = [
            ("builtin-logcat", include_str!("../adb/testdata/logcat_threadtime.txt"), &tid, Some("626"), Some("658"), START.into()),
            (
                "builtin-logcat-time",
                include_str!("../adb/testdata/logcat_time.txt"),
                &["timestamp", "level", "module", "pid", "message"],
                Some("626"),
                None,
                START.into(),
            ),
            ("builtin-logcat-brief", include_str!("../adb/testdata/logcat_brief.txt"), &["level", "module", "pid", "message"], Some("626"), None, START.into()),
            (
                "builtin-logcat-process",
                include_str!("../adb/testdata/logcat_process.txt"),
                &["level", "pid", "message"],
                Some("626"),
                None,
                format!("{START}  (ActivityManager)"),
            ),
            ("builtin-logcat-tag", include_str!("../adb/testdata/logcat_tag.txt"), &["level", "module", "message"], None, None, START.into()),
            ("builtin-logcat-thread", include_str!("../adb/testdata/logcat_thread.txt"), &["level", "pid", "tid", "message"], Some("626"), Some("658"), START.into()),
            // The header line of the first record, whose message lines are the rows under it.
            (
                "builtin-logcat-long",
                include_str!("../adb/testdata/logcat_long.txt"),
                &tid,
                Some("626"),
                Some("658"),
                "[ 12-17 08:36:07.701   626:  658 I/ActivityManager ]".into(),
            ),
            (
                "builtin-logcat-studio",
                include_str!("../adb/testdata/logcat_studio.txt"),
                &["timestamp", "pid", "tid", "module", "package", "level", "message"],
                Some("626"),
                Some("658"),
                START.into(),
            ),
        ];
        for (id, sample, columns, pid, tid, message) in layouts {
            let format = built_in(id).unwrap_or_else(|| panic!("{id} is built in"));
            assert!(is_built_in(id));
            assert_eq!(fields_of(Some(&format)), columns, "{id}");
            let path = d.join(format!("{id}.txt"));
            std::fs::write(&path, sample).unwrap();
            let file = parsed_as(&path, Some(&format)).unwrap();
            let first = file.entry(0).unwrap();
            assert_eq!(first.level_text(), "I", "{id}");
            let field = |name: &str| first.fields().find(|(k, _)| k.as_str() == name).map(|(_, v)| v.to_string());
            assert_eq!((field("pid").as_deref(), field("tid").as_deref()), (pid, tid), "{id}");
            assert_eq!(first.payload(), message, "{id}");
            assert_eq!(first.is_continuation(), false, "{id}");
            if id == "builtin-logcat-long" {
                // The three-line message of the fifth record: rows under its header.
                assert_eq!(file.entry(12).unwrap().tag(), "AndroidRuntime");
                for row in 13..16 {
                    assert!(file.entry(row).unwrap().is_continuation(), "row {row} is under the header");
                }
                assert_eq!(file.entry(14).unwrap().payload(), "Process: com.example.app, PID: 5019");
            }
            if id == "builtin-logcat-brief" {
                assert_eq!(first.time_str(), "", "brief has no dates");
            }
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Auto-detect of a file's logcat layout: nothing chosen and no glob, the first lines say it; a choice wins.
    #[test]
    fn a_file_in_a_logcat_layout_reads_with_its_format() {
        let d = std::env::temp_dir().join(format!("log_nsh_logcat_sniff_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let lib: Vec<LogFormat> = BUILT_IN.iter().map(|b| built_in(b.0).unwrap()).collect();
        let none = FormatChoices::default();
        let id_of = |choices: &FormatChoices, path: &Path| format_with(&lib, choices, path).map(|f| f.id);
        let samples = [
            ("a.txt", include_str!("../adb/testdata/logcat_threadtime.txt"), Some("builtin-logcat")),
            ("b.txt", include_str!("../adb/testdata/logcat_time.txt"), Some("builtin-logcat-time")),
            ("c.txt", include_str!("../adb/testdata/logcat_brief.txt"), Some("builtin-logcat-brief")),
            ("d.txt", include_str!("../adb/testdata/logcat_process.txt"), Some("builtin-logcat-process")),
            ("e.txt", include_str!("../adb/testdata/logcat_tag.txt"), Some("builtin-logcat-tag")),
            ("f.txt", include_str!("../adb/testdata/logcat_thread.txt"), Some("builtin-logcat-thread")),
            ("g.txt", include_str!("../adb/testdata/logcat_long.txt"), Some("builtin-logcat-long")),
            ("h.txt", include_str!("../adb/testdata/logcat_studio.txt"), Some("builtin-logcat-studio")),
            // Messages only: no layout.
            ("i.txt", include_str!("../adb/testdata/logcat_raw.txt"), None),
            // Not logcat at all.
            ("j.txt", "Sep  5 12:34:56 host sshd[812]: Accepted publickey\nSep  5 12:34:57 host sshd[812]: closed\n", None),
        ];
        for (name, text, want) in samples {
            let path = d.join(name);
            std::fs::write(&path, text).unwrap();
            assert_eq!(id_of(&none, &path).as_deref(), want, "{name}");
        }
        // `logcat*` is threadtime's glob: a file named so in another layout is read by its lines, and a threadtime one as before.
        let named = d.join("logcat-brief.txt");
        std::fs::write(&named, include_str!("../adb/testdata/logcat_brief.txt")).unwrap();
        assert_eq!(id_of(&none, &named).as_deref(), Some("builtin-logcat-brief"));
        let unread = d.join("logcat-none.txt");
        std::fs::write(&unread, "nothing to see\n").unwrap();
        assert_eq!(id_of(&none, &unread).as_deref(), Some("builtin-logcat"), "the glob still decides when the lines say nothing");
        // What was chosen wins over the lines, Auto-detect included.
        let brief = d.join("c.txt");
        let mut c = FormatChoices::default();
        c.files.insert(brief.to_string_lossy().into_owned(), FormatChoice::AutoDetect);
        assert_eq!(id_of(&c, &brief), None);
        c.files.insert(brief.to_string_lossy().into_owned(), FormatChoice::Format("builtin-syslog".into()));
        assert_eq!(id_of(&c, &brief).as_deref(), Some("builtin-syslog"));
        // A file that is not there is no logcat.
        assert_eq!(id_of(&none, &d.join("gone.txt")), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn otlp_json_lines_reads_as_telemetry_and_keeps_it() {
        assert_eq!(built_in(OTLP_FORMAT_ID).unwrap().reader, Some(ReaderRef::Otlp));
        assert_eq!(built_in("builtin-syslog").unwrap().reader, None);
        // An edited copy saved without it still reads as OTLP.
        let mut edited = built_in(OTLP_FORMAT_ID).unwrap();
        edited.reader = None;
        let lib = merge(&LogFormatStore { formats: vec![edited] });
        assert_eq!(lib.iter().find(|f| f.id == OTLP_FORMAT_ID).unwrap().reader, Some(ReaderRef::Otlp));
    }

    #[test]
    fn the_built_in_otlp_format_shows_the_time_and_level_of_a_line() {
        let otlp = built_in(OTLP_FORMAT_ID).unwrap();
        assert_eq!(fields_of(Some(&otlp)), fields_of(None));
        let d = std::env::temp_dir().join(format!("log_core_otlp_format_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let path = d.join("otel.json");
        std::fs::write(&path, "{\"resourceLogs\":[{\"scopeLogs\":[{\"logRecords\":[{\"timeUnixNano\":\"1765900000000000000\",\"severityText\":\"WARN\"}]}]}]}\n").unwrap();
        for format in [Some(&otlp), None] {
            let e = parsed_as(&path, format).unwrap().entry(0).unwrap();
            assert_eq!((e.has_time, e.timestamp, e.level), (true, 1765900000.0, LogLevel::Warn), "{format:?}");
        }
        // An edited template is the user's: it says what the columns are.
        let mine = LogFormat { template: "{%{GREEDY:message}".into(), ..otlp };
        assert_eq!(fields_of(Some(&mine)), ["message"]);
        assert!(!parsed_as(&path, Some(&mine)).unwrap().entry(0).unwrap().has_time);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_file_uses_the_format_its_name_matches() {
        let lib: Vec<LogFormat> = BUILT_IN.iter().map(|b| built_in(b.0).unwrap()).collect();
        assert_eq!(format_for(&lib, Path::new("/x/app-1.log")).map(|f| f.name), Some("Spring Boot".into()));
        assert_eq!(format_for(&lib, Path::new("/x/gateway.log")), None);
    }

    #[test]
    fn a_format_chosen_for_a_file_wins_over_its_name() {
        let lib: Vec<LogFormat> = BUILT_IN.iter().map(|b| built_in(b.0).unwrap()).collect();
        let mut c = FormatChoices::default();
        c.files.insert("/x/gateway.log".into(), FormatChoice::Format("builtin-syslog".into()));
        c.files.insert("/x/app-1.log".into(), FormatChoice::AutoDetect);
        c.files.insert("/x/app-2.log".into(), FormatChoice::Format("gone".into()));
        assert_eq!(format_with(&lib, &c, Path::new("/x/gateway.log")).map(|f| f.name), Some("Syslog".into()));
        assert_eq!(format_with(&lib, &c, Path::new("/x/app-1.log")), None);
        // A chosen format no longer there: its name decides again.
        assert_eq!(format_with(&lib, &c, Path::new("/x/app-2.log")).map(|f| f.name), Some("Spring Boot".into()));
    }

    #[test]
    fn a_file_is_read_with_its_format() {
        let d = std::env::temp_dir().join(format!("log_nsh_formats_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let path = d.join("app.log");
        std::fs::write(&path, "2026-12-07 10:05:12.481  INFO 4121 --- [main] c.s.api.HealthCheck : ok\n").unwrap();
        let lib: Vec<LogFormat> = BUILT_IN.iter().map(|b| built_in(b.0).unwrap()).collect();
        let e = parsed_with(&lib, &path).unwrap().entry(0).unwrap();
        assert_eq!((e.tag(), e.payload()), ("c.s.api.HealthCheck", "ok"));
        // A format of the user's that reads the module from elsewhere wins once saved in its place.
        let mut mine = lib.clone();
        mine[0].template = "%{TIMESTAMP:timestamp} %{LEVEL:level} %{INT:module} %{GREEDY:message}".into();
        let e = parsed_with(&mine, &path).unwrap().entry(0).unwrap();
        assert_eq!(e.tag(), "4121");
        let _ = std::fs::remove_dir_all(&d);
    }
}
