//! The built-in OTLP JSON Lines reader (spec `telemetry-mapping`).

use log_core::telemetry::convert::Reason;
use log_core::telemetry::diag::Level;
use log_core::telemetry::model::*;
use log_core::telemetry::otlp;

fn sample() -> Vec<String> {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/otlp/sample.jsonl")).unwrap().lines().map(str::to_string).collect()
}

fn src(line: u64) -> Src {
    Src { file: 0, line }
}

#[test]
fn first_line_tells_otlp() {
    let lines = sample();
    assert!(lines.iter().all(|l| otlp::is_otlp_first_line(l)));
    assert!(otlp::is_otlp_first_line("\u{feff}{ \"resourceLogs\": []}"));
    assert!(!otlp::is_otlp_first_line(r#"{"time":"2026-01-01","msg":"x"}"#));
    assert!(!otlp::is_otlp_first_line("2026-01-01 INFO hello"));
}

#[test]
fn span_line_reads_whole() {
    let out = otlp::read(&sample()[0], src(0));
    assert!(out.hits.is_empty(), "{:?}", out.hits);
    let [Record::Span(s)] = out.records.as_slice() else { panic!("{:?}", out.records) };
    assert_eq!(s.trace_id.unwrap().to_string(), "5b8efff798038103d269b633813fc60c");
    assert_eq!(s.span_id.unwrap().to_string(), "eee19b7ec3c1b174");
    assert_eq!(s.parent, None);
    assert_eq!((s.name.as_str(), s.kind, s.status), ("POST /orders", SpanKind::Server, StatusCode::Error));
    assert_eq!(s.status_message, "payment timeout");
    assert_eq!(s.end_ns.unwrap() - s.start_ns.unwrap(), 412_000_000);
    assert_eq!((s.service.as_str(), s.scope.as_str()), ("checkout", "io.opentelemetry.http"));
    assert_eq!(attr(&s.attrs, "http.response.status_code"), Some(&AttrValue::Int(500)));
    assert_eq!(attr(&s.resource, "service.name"), Some(&AttrValue::Str("checkout".into())));
    assert_eq!(s.src, src(0));
}

#[test]
fn log_line_reads_with_its_span() {
    let out = otlp::read(&sample()[1], src(1));
    let [Record::Log(l)] = out.records.as_slice() else { panic!("{:?}", out.records) };
    assert_eq!(l.severity, Severity::ERROR);
    assert_eq!(l.body, "payment gateway timeout after 3 retries");
    assert_eq!(l.span_id.unwrap().to_string(), "eee19b7ec3c1b174");
    assert_eq!(attr(&l.attrs, "payment.provider"), Some(&AttrValue::Str("acme-pay".into())));
}

#[test]
fn metric_line_is_passed_over_without_error() {
    let out = otlp::read(&sample()[2], src(2));
    assert!(out.records.is_empty() && out.hits.is_empty());
}

#[test]
fn fixes_are_warnings() {
    let line = r#"{"resourceSpans":[{"scopeSpans":[{"spans":[{"traceId":"W47/95gDgQPSabYzgT/GDA==","spanId":"eee19b7ec3c1b174","parentSpanId":"0000000000000000","name":"a","startTimeUnixNano":1765900000000000000,"endTimeUnixNano":"1765900000000000001"}]}]}]}"#;
    let out = otlp::read(line, src(0));
    let [Record::Span(s)] = out.records.as_slice() else { panic!("{:?}", out.hits) };
    assert_eq!(s.trace_id.unwrap().to_string(), "5b8efff798038103d269b633813fc60c");
    assert_eq!(s.parent, None);
    assert_eq!(s.service, UNKNOWN_SERVICE);
    assert!(out.hits.iter().all(|h| h.level == Level::Warning));
    assert!(out.hits.iter().any(|h| h.reason == Reason::Base64Id && h.field == "trace id"));
    assert!(out.hits.iter().any(|h| h.reason == Reason::NumberNotString && h.field == "start"));
}

#[test]
fn broken_lines_are_counted() {
    assert_eq!(otlp::read("{not json", src(3)).hits[0].reason, Reason::NotJson);
    assert_eq!(otlp::read(r#"{"hello":1}"#, src(3)).hits[0].reason, Reason::NotOtlp);
    let no_id = r#"{"resourceSpans":[{"scopeSpans":[{"spans":[{"traceId":"5b8efff798038103d269b633813fc60c","name":"a","startTimeUnixNano":"1","endTimeUnixNano":"2"}]}]}]}"#;
    let out = otlp::read(no_id, src(4));
    assert!(out.records.is_empty());
    assert_eq!((out.hits[0].field, &out.hits[0].reason), ("span id", &Reason::Missing));
}

#[test]
fn read_span_finds_one_span_of_a_line() {
    let id = SpanId([0xee, 0xe1, 0x9b, 0x7e, 0xc3, 0xc1, 0xb1, 0x74]);
    assert_eq!(otlp::read_span(&sample()[0], src(0), id).unwrap().name, "POST /orders");
    assert!(otlp::read_span(&sample()[0], src(0), SpanId([1; 8])).is_none());
}

/// One OTLP logs line with scope `app` 1.2 and the given log records.
fn logs_line(records: &str) -> String {
    format!(r#"{{"resourceLogs":[{{"scopeLogs":[{{"scope":{{"name":"app","version":"1.2","attributes":[{{"key":"team","value":{{"stringValue":"pay"}}}}]}},"logRecords":[{records}]}}]}}]}}"#)
}

fn logs_of(out: &FullOut) -> Vec<&LogRec> {
    out.records.iter().filter_map(|r| if let Record::Log(l) = r { Some(l) } else { None }).collect()
}

#[test]
fn event_without_body_is_kept() {
    let line = logs_line(r#"{"timeUnixNano":"5","eventName":"cart.emptied","attributes":[{"key":"items","value":{"intValue":"2"}}]}"#);
    let out = otlp::read(&line, src(0));
    assert!(out.hits.is_empty(), "{:?}", out.hits);
    let [l] = logs_of(&out)[..] else { panic!("{:?}", out.records) };
    assert_eq!((l.body.as_str(), l.event_name.as_str()), ("", "cart.emptied"));
    assert_eq!(attr(&l.attrs, "items"), Some(&AttrValue::Int(2)));
    assert_eq!(otlp::read_lines([(0, line.as_str())]).logs.len(), 1);
}

#[test]
fn log_without_body_or_event_name_is_kept() {
    let out = otlp::read(&logs_line(r#"{"timeUnixNano":"5"}"#), src(0));
    assert!(out.hits.is_empty(), "{:?}", out.hits);
    let [l] = logs_of(&out)[..] else { panic!("{:?}", out.records) };
    assert_eq!((l.body.as_str(), l.event_name.as_str()), ("", ""));
}

#[test]
fn event_name_field_wins_over_the_old_attribute() {
    let old = r#""attributes":[{"key":"event.name","value":{"stringValue":"old"}}]"#;
    let line = logs_line(&format!(r#"{{"timeUnixNano":"5",{old}}},{{"timeUnixNano":"6","eventName":"new","body":{{"stringValue":"both"}},{old}}}"#));
    let out = otlp::read(&line, src(0));
    let [a, b] = logs_of(&out)[..] else { panic!("{:?}", out.records) };
    assert_eq!(a.event_name, "old");
    assert_eq!((b.event_name.as_str(), b.body.as_str()), ("new", "both"));
}

#[test]
fn log_without_time_is_an_error() {
    let out = otlp::read(&logs_line(r#"{"eventName":"x","body":{"stringValue":"b"}}"#), src(0));
    assert!(out.records.is_empty());
    assert_eq!((out.hits.len(), out.hits[0].field, &out.hits[0].reason), (1, "time", &Reason::Missing));
}

#[test]
fn log_keeps_scope_dropped_count_and_observed_time() {
    let line = logs_line(r#"{"timeUnixNano":"5","observedTimeUnixNano":"9","droppedAttributesCount":3},{"observedTimeUnixNano":"7","droppedAttributesCount":"4"}"#);
    let out = otlp::read(&line, src(0));
    assert!(out.hits.is_empty(), "{:?}", out.hits);
    let [a, b] = logs_of(&out)[..] else { panic!("{:?}", out.records) };
    assert_eq!((a.time_ns, a.observed_ns, a.dropped_attrs), (5, Some(9), 3));
    assert_eq!((b.time_ns, b.observed_ns, b.dropped_attrs), (7, Some(7), 4));
    assert_eq!((a.scope.as_str(), a.scope_version.as_str()), ("app", "1.2"));
    assert_eq!(attr(&a.scope_attrs, "team"), Some(&AttrValue::Str("pay".into())));
}

#[test]
fn span_keeps_scope_and_dropped_counts() {
    let ids = r#""traceId":"5b8efff798038103d269b633813fc60c","spanId":"eee19b7ec3c1b174""#;
    let span = format!(
        r#"{{{ids},"name":"a","startTimeUnixNano":"1","endTimeUnixNano":"2","droppedAttributesCount":1,"droppedEventsCount":"2","droppedLinksCount":3,"events":[{{"timeUnixNano":"1","name":"e","droppedAttributesCount":4}}],"links":[{{{ids},"droppedAttributesCount":"5"}}]}}"#
    );
    let line = format!(r#"{{"resourceSpans":[{{"scopeSpans":[{{"scope":{{"name":"http","version":"2.0","attributes":[{{"key":"team","value":{{"stringValue":"web"}}}}]}},"spans":[{span}]}}]}}]}}"#);
    let out = otlp::read(&line, src(0));
    assert!(out.hits.is_empty(), "{:?}", out.hits);
    let [Record::Span(s)] = out.records.as_slice() else { panic!("{:?}", out.records) };
    assert_eq!((s.dropped_attrs, s.dropped_events, s.dropped_links), (1, 2, 3));
    assert_eq!((s.events[0].dropped_attrs, s.links[0].dropped_attrs), (4, 5));
    assert_eq!((s.scope.as_str(), s.scope_version.as_str()), ("http", "2.0"));
    assert_eq!(attr(&s.scope_attrs, "team"), Some(&AttrValue::Str("web".into())));
}
