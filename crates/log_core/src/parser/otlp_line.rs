//! The time, level and message of an OTLP JSON line (one line, one request, as the OpenTelemetry Collector's file
//! exporter writes it): they are in its records, not in its top-level keys. The records themselves are read by
//! `crate::telemetry::otlp`.
//!
//! A line of several records takes the earliest time and the highest level of them, so it sorts where it starts
//! and a Filter on ERROR finds every line that holds one. Spans give their start and metrics their data points'
//! time; neither has a level.
//!
//! Its message is what one record says: a log record's body (else its event name), of several the first of the
//! highest level; a span's or a metric's name. The other records are not in the message, but they are in the line:
//! Search and the Inspector read all of it.

use crate::model::LogLevel;
use serde::Deserialize;
use serde_json::value::RawValue;

/// What a line's records say.
#[derive(Debug, Default, PartialEq)]
pub(super) struct OtlpLine<'a> {
    /// Seconds since 1970 (UTC, as it stands), and the number as written.
    pub(super) time: Option<(f64, &'a str)>,
    pub(super) level: Option<OtlpLevel<'a>>,
    /// A stretch of the line, escapes as written; None when no record says anything.
    pub(super) message: Option<&'a str>,
    /// The records of the line: log records, spans and metrics.
    pub(super) records: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum OtlpLevel<'a> {
    /// `severityText` as written.
    Written(&'a str),
    /// The name of a `severityNumber`, for a record with no text.
    Named(&'static str),
}

/// `text` read as an OTLP line; `None` when it is not one.
pub(super) fn read(text: &str) -> Option<OtlpLine<'_>> {
    if !crate::telemetry::otlp::is_otlp_first_line(text) {
        return None;
    }
    let request: Request = serde_json::from_str(text).ok()?;
    let mut found = Found::default();
    for scope in request.logs.iter().flatten().flat_map(|r| r.scopes.iter().flatten()) {
        for l in scope.records.iter().flatten() {
            found.records += 1;
            found.time(l.time.and_then(nanos).or_else(|| l.observed.and_then(nanos)));
            let level = l.text.and_then(string).filter(|t| !t.is_empty()).map(OtlpLevel::Written).or_else(|| l.number.and_then(severity).map(OtlpLevel::Named));
            found.level(level);
            found.says(level.map_or(0, OtlpLevel::rank), l.body.and_then(body).or_else(|| l.event.and_then(string)));
        }
    }
    for scope in request.spans.iter().flatten().flat_map(|r| r.scopes.iter().flatten()) {
        for s in scope.spans.iter().flatten() {
            found.records += 1;
            // The name of the span that gives the time, else of the first.
            if found.time(s.start.and_then(nanos)) {
                found.message = None;
            }
            found.says(0, s.name.and_then(string));
        }
    }
    for scope in request.metrics.iter().flatten().flat_map(|r| r.scopes.iter().flatten()) {
        for m in scope.metrics.iter().flatten() {
            found.records += 1;
            found.says(0, m.name.and_then(string));
            for points in [&m.gauge, &m.sum, &m.histogram, &m.exponential, &m.summary].into_iter().flatten() {
                for p in points.points.iter().flatten() {
                    found.time(p.time.and_then(nanos));
                }
            }
        }
    }
    let time = found.time.map(|(ns, text)| ((ns / 1_000_000_000) as f64 + (ns / 1_000 % 1_000_000) as f64 / 1e6, text));
    Some(OtlpLine { time, level: found.level.map(|(_, l)| l), message: found.message.map(|(_, m)| m), records: found.records })
}

impl OtlpLevel<'_> {
    /// The higher the level, the more; 0 for a text that names none.
    fn rank(self) -> u8 {
        let (OtlpLevel::Written(text) | OtlpLevel::Named(text)) = self;
        match LogLevel::of_text(text) {
            LogLevel::Unknown => 0,
            known => known as u8 + 1,
        }
    }
}

/// The earliest time, the highest level and what its record says so far.
#[derive(Default)]
struct Found<'a> {
    time: Option<(u64, &'a str)>,
    level: Option<(u8, OtlpLevel<'a>)>,
    message: Option<(u8, &'a str)>,
    records: u32,
}

impl<'a> Found<'a> {
    /// Whether `t` is the earliest so far.
    fn time(&mut self, t: Option<(u64, &'a str)>) -> bool {
        let earlier = t.filter(|t| self.time.is_none_or(|had| t.0 < had.0));
        self.time = earlier.or(self.time);
        earlier.is_some()
    }

    fn says(&mut self, rank: u8, message: Option<&'a str>) {
        if let Some(m) = message.filter(|m| !m.is_empty() && self.message.is_none_or(|(had, _)| rank > had)) {
            self.message = Some((rank, m));
        }
    }

    fn level(&mut self, l: Option<OtlpLevel<'a>>) {
        let Some(l) = l else { return };
        // A text that names no level is shown only when no record has one.
        let rank = l.rank();
        if self.level.is_none_or(|(had, _)| rank > had) {
            self.level = Some((rank, l));
        }
    }
}

/// The text between the quotes of a string.
fn string(v: &RawValue) -> Option<&str> {
    v.get().strip_prefix('"')?.strip_suffix('"')
}

/// What a body (an OTLP AnyValue) says: its text, or another value as written.
fn body(v: &RawValue) -> Option<&str> {
    let v: AnyValue = serde_json::from_str(v.get()).ok()?;
    let other = [v.int, v.double, v.bool, v.array, v.list, v.bytes].into_iter().flatten().next();
    v.string.and_then(string).or_else(|| other.map(|o| string(o).unwrap_or(o.get()))).filter(|t| !t.is_empty())
}

/// Nanoseconds since 1970, a string or (against the spec, but written by some) a number; 0 is no time.
fn nanos(v: &RawValue) -> Option<(u64, &str)> {
    let text = string(v).unwrap_or(v.get());
    text.parse().ok().filter(|n| *n > 0).map(|n| (n, text))
}

/// The name of a `severityNumber` (1 to 24, four to a level).
fn severity(v: &RawValue) -> Option<&'static str> {
    const NAMES: [&str; 6] = ["TRACE", "DEBUG", "INFO", "WARN", "ERROR", "FATAL"];
    let n: usize = v.get().parse().ok()?;
    NAMES.get(n.checked_sub(1)? / 4).copied()
}

// Only what is looked at. Leaves are raw: a value of another type than the spec's is passed over, not an error.

#[derive(Deserialize)]
struct Request<'a> {
    #[serde(borrow, rename = "resourceLogs")]
    logs: Option<Vec<ResourceLogs<'a>>>,
    #[serde(borrow, rename = "resourceSpans")]
    spans: Option<Vec<ResourceSpans<'a>>>,
    #[serde(borrow, rename = "resourceMetrics")]
    metrics: Option<Vec<ResourceMetrics<'a>>>,
}

#[derive(Deserialize)]
struct ResourceLogs<'a> {
    #[serde(borrow, rename = "scopeLogs")]
    scopes: Option<Vec<ScopeLogs<'a>>>,
}

#[derive(Deserialize)]
struct ScopeLogs<'a> {
    #[serde(borrow, rename = "logRecords")]
    records: Option<Vec<LogRecord<'a>>>,
}

#[derive(Deserialize)]
struct LogRecord<'a> {
    #[serde(borrow, rename = "timeUnixNano")]
    time: Option<&'a RawValue>,
    #[serde(borrow, rename = "observedTimeUnixNano")]
    observed: Option<&'a RawValue>,
    #[serde(borrow, rename = "severityText")]
    text: Option<&'a RawValue>,
    #[serde(borrow, rename = "severityNumber")]
    number: Option<&'a RawValue>,
    #[serde(borrow)]
    body: Option<&'a RawValue>,
    #[serde(borrow, rename = "eventName")]
    event: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct AnyValue<'a> {
    #[serde(borrow, rename = "stringValue")]
    string: Option<&'a RawValue>,
    #[serde(borrow, rename = "intValue")]
    int: Option<&'a RawValue>,
    #[serde(borrow, rename = "doubleValue")]
    double: Option<&'a RawValue>,
    #[serde(borrow, rename = "boolValue")]
    bool: Option<&'a RawValue>,
    #[serde(borrow, rename = "arrayValue")]
    array: Option<&'a RawValue>,
    #[serde(borrow, rename = "kvlistValue")]
    list: Option<&'a RawValue>,
    #[serde(borrow, rename = "bytesValue")]
    bytes: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct ResourceSpans<'a> {
    #[serde(borrow, rename = "scopeSpans")]
    scopes: Option<Vec<ScopeSpans<'a>>>,
}

#[derive(Deserialize)]
struct ScopeSpans<'a> {
    #[serde(borrow)]
    spans: Option<Vec<Span<'a>>>,
}

#[derive(Deserialize)]
struct Span<'a> {
    #[serde(borrow, rename = "startTimeUnixNano")]
    start: Option<&'a RawValue>,
    #[serde(borrow)]
    name: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct ResourceMetrics<'a> {
    #[serde(borrow, rename = "scopeMetrics")]
    scopes: Option<Vec<ScopeMetrics<'a>>>,
}

#[derive(Deserialize)]
struct ScopeMetrics<'a> {
    #[serde(borrow)]
    metrics: Option<Vec<Metric<'a>>>,
}

#[derive(Deserialize)]
struct Metric<'a> {
    #[serde(borrow)]
    name: Option<&'a RawValue>,
    #[serde(borrow)]
    gauge: Option<Points<'a>>,
    #[serde(borrow)]
    sum: Option<Points<'a>>,
    #[serde(borrow)]
    histogram: Option<Points<'a>>,
    #[serde(borrow, rename = "exponentialHistogram")]
    exponential: Option<Points<'a>>,
    #[serde(borrow)]
    summary: Option<Points<'a>>,
}

#[derive(Deserialize)]
struct Points<'a> {
    #[serde(borrow, rename = "dataPoints")]
    points: Option<Vec<Point<'a>>>,
}

#[derive(Deserialize)]
struct Point<'a> {
    #[serde(borrow, rename = "timeUnixNano")]
    time: Option<&'a RawValue>,
}

#[cfg(test)]
mod tests {
    use crate::model::{LogEntry, LogLevel};
    use crate::parser::text::LineParser;

    fn entry(line: &str) -> LogEntry {
        LineParser::new().parse(1, line)
    }

    fn logs(records: &str) -> String {
        format!(r#"{{"resourceLogs":[{{"resource":{{}},"scopeLogs":[{{"scope":{{}},"logRecords":[{records}]}}]}}]}}"#)
    }

    /// Whether it has a time, the time, its text, the level and its text.
    fn read(line: &str) -> (bool, f64, String, LogLevel, String) {
        let e = entry(line);
        assert_eq!(e.raw_line.as_str(), line);
        (e.has_time, if e.has_time { e.timestamp } else { 0.0 }, e.time_str().into(), e.level, e.level_text().into())
    }

    #[test]
    fn a_log_record_gives_its_line_the_time_and_level() {
        let line = logs(r#"{"timeUnixNano":"1765900000380000000","observedTimeUnixNano":"1765900009000000000","severityNumber":17,"severityText":"ERROR","body":{"stringValue":"no"}}"#);
        assert_eq!(read(&line), (true, 1765900000.38, "2025-12-16 15:46:40.380Z".into(), LogLevel::Error, "ERROR".into()));
        // The cell shows a stretch of the line.
        assert_eq!(entry(&line).span_text("level"), Some("ERROR"));
        assert_eq!(entry(&line).span_text("timestamp"), Some("1765900000380000000"));
    }

    #[test]
    fn the_time_cell_is_a_date_go_to_time_reads() {
        let line = logs(r#"{"timeUnixNano":"1765900000481999999","body":{"stringValue":"no"}}"#);
        let e = entry(&line);
        let row = crate::space::reading::ParsedRow::of(&e, "otel.json".into());
        // Cut to the millisecond, never into the next one.
        assert_eq!((row.time(), row.time.at()), ("2025-12-16 15:46:40.481Z", None));
        assert_eq!(crate::space::reading::clock_ms(row.time()), Some(((15 * 60 + 46) * 60 + 40) * 1000 + 481));
        assert_eq!(crate::live::sources::shown_time(row.time(), 1200).as_deref(), Some("2025-12-16 15:46:41.681Z +1.20s"));
        // The column's value is what the cell shows; the line keeps the number.
        assert_eq!(crate::column_key::ColumnKey::Timestamp.value(&e), Some("2025-12-16 15:46:40.481Z"));
        assert!(e.raw_line.contains("1765900000481999999"));
    }

    #[test]
    fn the_severity_number_and_the_observed_time_stand_in() {
        for (number, level, name) in [(1, LogLevel::Verbose, "TRACE"), (8, LogLevel::Debug, "DEBUG"), (9, LogLevel::Info, "INFO"), (14, LogLevel::Warn, "WARN"), (17, LogLevel::Error, "ERROR"), (24, LogLevel::Fatal, "FATAL")] {
            let line = logs(&format!(r#"{{"timeUnixNano":"0","observedTimeUnixNano":"1765900000000000000","severityNumber":{number},"severityText":""}}"#));
            assert_eq!(read(&line), (true, 1765900000.0, "2025-12-16 15:46:40.000Z".into(), level, name.into()));
        }
        // No severity (0 is UNSPECIFIED), and a time written as a number.
        let line = logs(r#"{"timeUnixNano":1765900000000000000,"severityNumber":0}"#);
        assert_eq!(read(&line), (true, 1765900000.0, "2025-12-16 15:46:40.000Z".into(), LogLevel::Unknown, String::new()));
    }

    #[test]
    fn several_records_give_the_earliest_time_and_the_highest_level() {
        let line = logs(
            r#"{"timeUnixNano":"1765900002000000000","severityText":"Information"},{"timeUnixNano":"1765900001000000000","severityNumber":13},{"severityText":"error","severityNumber":17},{"timeUnixNano":"1765900003000000000","severityText":"odd"}"#,
        );
        assert_eq!(read(&line), (true, 1765900001.0, "2025-12-16 15:46:41.000Z".into(), LogLevel::Error, "error".into()));
    }

    #[test]
    fn spans_and_metrics_have_a_time_and_no_level() {
        let spans = r#"{"resourceSpans":[{"scopeSpans":[{"spans":[{"name":"b","startTimeUnixNano":"1765900002000000000","endTimeUnixNano":"1765900003000000000"},{"name":"a","startTimeUnixNano":"1765900001000000000"}]}]}]}"#;
        assert_eq!(read(spans), (true, 1765900001.0, "2025-12-16 15:46:41.000Z".into(), LogLevel::Unknown, String::new()));
        for kind in ["gauge", "sum", "histogram", "exponentialHistogram", "summary"] {
            let line = format!(r#"{{"resourceMetrics":[{{"scopeMetrics":[{{"metrics":[{{"name":"m","{kind}":{{"dataPoints":[{{"startTimeUnixNano":"1765900000000000000","timeUnixNano":"1765900005000000000","asInt":"1"}}]}}}}]}}]}}]}}"#);
            assert_eq!(read(&line), (true, 1765900005.0, "2025-12-16 15:46:45.000Z".into(), LogLevel::Unknown, String::new()), "{kind}");
        }
    }

    fn message(line: &str) -> String {
        let e = entry(line);
        assert_eq!(e.span_text("message"), Some(e.payload()), "the cell shows a stretch of the line");
        e.payload().to_string()
    }

    #[test]
    fn the_message_is_the_body_of_the_record() {
        assert_eq!(message(&logs(r#"{"body":{"stringValue":"card declined"}}"#)), "card declined");
        // As the line has it, as the message of any JSON line.
        assert_eq!(message(&logs(r#"{"body":{"stringValue":"a \"b\"\nc"}}"#)), r#"a \"b\"\nc"#);
        for (body, says) in [
            (r#"{"intValue":"42"}"#, "42"),
            (r#"{"doubleValue":1.5}"#, "1.5"),
            (r#"{"boolValue":false}"#, "false"),
            (r#"{"kvlistValue":{"values":[{"key":"a","value":{"intValue":"1"}}]}}"#, r#"{"values":[{"key":"a","value":{"intValue":"1"}}]}"#),
        ] {
            assert_eq!(message(&logs(&format!(r#"{{"body":{body}}}"#))), says);
        }
        // No body: the name of the event.
        assert_eq!(message(&logs(r#"{"eventName":"device.app.lifecycle","body":{"stringValue":""}}"#)), "device.app.lifecycle");
    }

    #[test]
    fn several_records_say_what_the_one_with_the_level_says() {
        let line = logs(r#"{"severityNumber":9,"body":{"stringValue":"one"}},{"severityNumber":17,"body":{"stringValue":"two"}},{"severityNumber":17,"body":{"stringValue":"three"}}"#);
        assert_eq!((message(&line).as_str(), entry(&line).level), ("two", LogLevel::Error));
        // The text is all still there.
        assert_eq!(entry(&line).raw_line.as_str(), line);
        assert_eq!(message(&logs(r#"{"severityNumber":17},{"body":{"stringValue":"two"}}"#)), "two");
    }

    #[test]
    fn a_line_counts_the_records_its_message_leaves_out() {
        let more = |line: &str| entry(line).more_records();
        assert_eq!(more(&logs(r#"{"body":{"stringValue":"one"}}"#)), 0);
        assert_eq!(more(&logs(r#"{"body":{"stringValue":"one"}},{},{"severityNumber":17,"body":{"stringValue":"three"}}"#)), 2);
        assert_eq!(more(r#"{"resourceSpans":[{"scopeSpans":[{"spans":[{"name":"a"}]},{"spans":[{"name":"b"}]}]}]}"#), 1);
        assert_eq!(more(r#"{"resourceMetrics":[{"scopeMetrics":[{"metrics":[{"name":"a"},{"name":"b"}]}]}]}"#), 1);
        // None says anything: the message is the whole line, and nothing is left out.
        assert_eq!(more(&logs("{},{}")), 0);
        assert_eq!(more("2026-12-08 10:00:01.000 INFO api heartbeat ok"), 0);
    }

    #[test]
    fn spans_and_metrics_say_their_name() {
        assert_eq!(message(r#"{"resourceSpans":[{"scopeSpans":[{"spans":[{"name":"b","startTimeUnixNano":"1765900002000000000"},{"name":"GET /a","startTimeUnixNano":"1765900001000000000"}]}]}]}"#), "GET /a");
        assert_eq!(message(r#"{"resourceMetrics":[{"scopeMetrics":[{"metrics":[{"name":"http.duration"},{"name":"other"}]}]}]}"#), "http.duration");
    }

    #[test]
    fn a_line_that_says_nothing_is_its_own_message() {
        for line in [logs(""), logs(r#"{"severityNumber":9,"body":null}"#), logs(r#"{"body":{"stringValue":""}}"#), logs(r#"{"body":7}"#)] {
            assert_eq!(message(&line), line);
        }
    }

    #[test]
    fn odd_values_do_not_lose_the_line() {
        for records in ["", r#"{"timeUnixNano":"soon","severityText":7,"severityNumber":"x"}"#, r#"{"timeUnixNano":null,"severityText":null}"#] {
            assert_eq!(read(&logs(records)), (false, 0.0, String::new(), LogLevel::Unknown, String::new()), "{records}");
        }
        assert!(!entry(r#"{"resourceLogs":null}"#).has_time);
        assert!(!entry(r#"{"resourceLogs":{"scopeLogs":1}}"#).has_time);
        // Cut short: no JSON, so no OTLP.
        assert!(!entry(r#"{"resourceLogs":[{"scopeLogs":[{"logRecords":[{"timeUnixNano":"1765900000000000000""#).has_time);
        // Other JSON reads as before.
        let e = entry(r#"{"time":"2026-12-25T10:00:00Z","level":"warn","msg":"x"}"#);
        assert_eq!((e.payload(), e.level), ("x", LogLevel::Warn));
    }

    #[test]
    fn a_line_with_spaces_around_it_keeps_its_stretches() {
        let line = format!("  {}  ", logs(r#"{ "timeUnixNano" : "1765900000000000000" , "severityText" : "WARN" }"#));
        assert_eq!(entry(&line).time_str(), "2025-12-16 15:46:40.000Z");
        assert_eq!(entry(&line).span_text("level"), Some("WARN"));
    }
}
