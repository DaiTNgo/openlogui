//! The built-in Log Formats as they ship: the table, their ids, and the telemetry reader a built-in carries.

use crate::browser_console;
use crate::log_format::LogFormat;
use crate::telemetry::ReaderRef;

/// The built-in formats: (id, name, template, globs).
pub const BUILT_IN: [(&str, &str, &str, &str); 15] = [
    (
        "builtin-spring-boot",
        "Spring Boot",
        "%{TIMESTAMP:timestamp} %{LEVEL:level} %{INT:pid} --- [%{DATA:thread}] %{NOTSPACE:module} : %{GREEDY:message}",
        "app*.log",
    ),
    ("builtin-logcat", "Logcat", crate::log_format::LOGCAT_TEMPLATE, "logcat*"),
    // The other layouts of `adb logcat -v <layout>` and the text Android Studio copies (openspec logcat-advanced). No glob: a
    // file's first lines say which one it is (`sniffed_id`), and a live Logcat reads with its layout's by id
    // (`crate::adb::advanced::LogcatLayout::format_id`). `raw` has none: its lines are messages only.
    ("builtin-logcat-time", "Logcat · time", crate::log_format::LOGCAT_TIME_TEMPLATE, ""),
    ("builtin-logcat-brief", "Logcat · brief", crate::log_format::LOGCAT_BRIEF_TEMPLATE, ""),
    ("builtin-logcat-process", "Logcat · process", crate::log_format::LOGCAT_PROCESS_TEMPLATE, ""),
    ("builtin-logcat-tag", "Logcat · tag", crate::log_format::LOGCAT_TAG_TEMPLATE, ""),
    ("builtin-logcat-thread", "Logcat · thread", crate::log_format::LOGCAT_THREAD_TEMPLATE, ""),
    ("builtin-logcat-long", "Logcat · long", crate::log_format::LOGCAT_LONG_TEMPLATE, ""),
    (crate::adb::advanced::STUDIO_FORMAT_ID, "Logcat · Android Studio", crate::log_format::LOGCAT_STUDIO_TEMPLATE, ""),
    ("builtin-syslog", "Syslog", "%{TIMESTAMP:timestamp} %{NOTSPACE:host} %{DATA:module}[%{INT:pid}]: %{GREEDY:message}", "syslog*, messages*"),
    (
        "builtin-nginx-access",
        "Nginx access",
        r#"%{IP:client} - %{NOTSPACE:user} [%{TIMESTAMP:timestamp}] "%{DATA:request}" %{INT:status} %{INT:bytes} %{QUOTED:referrer} %{QUOTED:agent}"#,
        "access*.log",
    ),
    ("builtin-json-lines", "JSON Lines", r#"{"time":"%{TIMESTAMP:timestamp}","level":"%{LEVEL:level}","msg":"%{DATA:message}"%{GREEDY}"#, "*.jsonl"),
    // The lines of a Browser Console (`crate::browser_console`): no file name to match, a live source reads with it by id.
    (browser_console::FORMAT_ID, browser_console::FORMAT_NAME, browser_console::FORMAT_TEMPLATE, ""),
    // OTLP JSON Lines, read as telemetry by the built-in reader (`crate::telemetry::otlp`). No glob: a
    // file whose first line is OTLP is read as such whatever its format.
    (OTLP_FORMAT_ID, "OTLP JSON Lines", "%{GREEDY:message}", ""),
    // Plain text: the whole line is the MESSAGE, no columns split off. No glob: it is chosen by hand for a Log Space or a file.
    (RAW_FORMAT_ID, "Plain text", "%{GREEDY}", ""),
];

/// The id of the built-in "Plain text" format.
pub const RAW_FORMAT_ID: &str = "builtin-raw";

/// The id of the built-in "OTLP JSON Lines" format.
pub const OTLP_FORMAT_ID: &str = "builtin-otlp-json";

/// The telemetry reader of a built-in format as it ships (only OTLP JSON Lines has one).
pub(super) fn built_in_reader(id: &str) -> Option<ReaderRef> {
    (id == OTLP_FORMAT_ID).then_some(ReaderRef::Otlp)
}

/// Whether the pickers and the Log Formats page show `f` unasked. The other `adb logcat -v` layouts are left out, as a
/// file's first lines pick them (`resolve`): one shows while it is `in_use`, or once the user has changed it.
pub fn is_listed(f: &LogFormat, in_use: bool) -> bool {
    in_use || !f.id.starts_with("builtin-logcat-") || built_in(&f.id).is_none_or(|shipped| shipped != *f)
}

pub fn is_built_in(id: &str) -> bool {
    BUILT_IN.iter().any(|b| b.0 == id)
}

/// The built-in format of `id` as it ships (what Revert of an edited built-in could go back to).
pub fn built_in(id: &str) -> Option<LogFormat> {
    BUILT_IN.iter().find(|b| b.0 == id).map(|b| LogFormat { id: b.0.into(), name: b.1.into(), template: b.2.into(), globs: globs_of(b.3), reader: built_in_reader(b.0), mapping_gone: false })
}

/// `"a*.log, b*.log"` -> `["a*.log", "b*.log"]`.
pub fn globs_of(text: &str) -> Vec<String> {
    crate::log_format::glob_list(text)
}
