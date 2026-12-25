//! What a call picks (`where`, a time range, a search) and what `read`,
//! `search` and `count` answer with it.

use crate::logs::{Log, View};
use crate::patterns;
use log_core::row_text::Options as RowOptions;
use log_core::filter::{FilterState, ValueState, parse_time_bound};
use log_core::palette::Tone;
use log_core::row_count::{By, Counter, parse_by};
use log_core::row_set::RowSet;
use log_core::row_text::{self, Fold, Format};
use log_core::search::{Bad, Compiled};
use serde_json::{Map, Value};
use std::sync::atomic::{AtomicBool, Ordering};

pub const DEFAULT_LIMIT: usize = 50;
pub const MAX_LIMIT: usize = 500;
const DEFAULT_GROUPS: usize = 20;
pub(crate) const DEFAULT_COLUMNS: [&str; 5] = ["row", "time", "level", "module", "message"];
/// The most rows `count` parses at a time.
const RUN: usize = 1024;
const CANCELLED: &str = "stopped";

/// The rows a call picks.
#[derive(Default)]
pub struct Pick {
    pub where_: Option<Map<String, Value>>,
    pub time_from: Option<String>,
    pub time_to: Option<String>,
    pub query: Option<String>,
    pub regex: bool,
    /// Only the rows of this pattern (an id `patterns` gave).
    pub pattern: Option<u64>,
}

/// The values of one column in `where`.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Values {
    #[serde(default)]
    show: Vec<String>,
    #[serde(default)]
    hide: Vec<String>,
}

/// How `read` and `search` give rows.
#[derive(Default)]
pub struct Page {
    pub from: Option<usize>,
    pub last: Option<usize>,
    pub before: Option<usize>,
    pub limit: Option<usize>,
    pub columns: Option<Vec<String>>,
    pub format: Option<String>,
    pub fold: Option<String>,
    pub max_chars: Option<usize>,
    pub with_block: bool,
}

/// The rows passing `pick`, ascending (blocking), and what to say of a value
/// in `where` that no row has: an empty answer must not look like a clean log.
pub(crate) fn selected(log: &View, pick: &Pick, stop: &AtomicBool) -> Result<(RowSet, Vec<String>), String> {
    selected_in(log, pick, stop, false)
}

/// [`selected`]; with `waiting` for rows still to come, a column or value in
/// `where` that no row has yet is not wrong.
pub(crate) fn selected_in(log: &View, pick: &Pick, stop: &AtomicBool, waiting: bool) -> Result<(RowSet, Vec<String>), String> {
    let space = &*log.space;
    let mut notes = Vec::new();
    let search = match &pick.query {
        Some(q) => match Compiled::compile(q, pick.regex, Tone::Light) {
            Ok(Some(c)) => Some(c),
            Ok(None) => return Err("the query is empty".into()),
            Err(Bad { message, .. }) => return Err(format!("query: {message}")),
        },
        None => None,
    };
    let from = pick.time_from.as_deref().unwrap_or("");
    let to = pick.time_to.as_deref().unwrap_or("");
    let narrowed = pick.where_.as_ref().is_some_and(|w| !w.is_empty()) || !from.trim().is_empty() || !to.trim().is_empty();
    let mut set: RowSet = if narrowed {
        space.with_rows(|rows, index| -> Result<RowSet, String> {
            let mut known: Vec<String> = ["level", "module", "source"].iter().map(|s| s.to_string()).collect();
            known.extend(log.fields.iter().cloned());
            let mut filter = FilterState::default();
            for (column, values) in pick.where_.iter().flatten() {
                if !known.contains(column) && !(waiting && space.is_empty()) {
                    return Err(format!("where: unknown column \"{column}\"; there are {}", known.join(", ")));
                }
                let values: Values = serde_json::from_value(values.clone()).map_err(|e| format!("where.{column}: {e} (give show and/or hide, lists of values)"))?;
                let held = index.column(column);
                if !waiting && !held.is_some_and(|c| c.overflow || c.values.iter().any(|v| v.count > 0)) {
                    return Err(format!("where: no row of this log has a {column}. If the lines hold one, open the log again with log_format or a template that names it; or use search"));
                }
                for v in &values.show {
                    if held.is_some_and(|c| !c.overflow && !c.values.iter().any(|h| h.count > 0 && h.folded == log_core::unicode_text::fold(v))) {
                        notes.push(format!("note: no row has {column} {v:?}"));
                    }
                    filter.set_value(column, v, ValueState::Show);
                }
                for v in &values.hide {
                    filter.set_value(column, v, ValueState::Hide);
                }
            }
            for (name, text) in [("time_from", from), ("time_to", to)] {
                if parse_time_bound(text, index.anchor_day()).is_err() {
                    return Err(format!("{name}: \"{text}\" is not a time; write it like 2026-12-22 10:42:03 or 10:42"));
                }
            }
            filter.set_time_range(from, to);
            filter.evaluate_cancellable(index, rows, stop).ok_or_else(|| CANCELLED.to_string())
        })?
    } else {
        (0..space.len()).collect()
    };
    if let Some(search) = search {
        let found = log_core::search_scan::scan(space, &search, &|| stop.load(Ordering::Relaxed)).ok_or(CANCELLED)?;
        set = set.intersect(&found);
    }
    Ok((set, notes))
}

fn is_continuation(log: &View, row: usize) -> bool {
    log.space.row_time(row).is_some_and(|(_, continuation)| continuation)
}

/// Each Continuation Line of `set` as its Parent Line.
pub(crate) fn as_parents(log: &View, set: &RowSet) -> RowSet {
    set.into_iter().map(|n| if is_continuation(log, n) { log.space.timed_row(n).unwrap_or(n) } else { n }).collect()
}

/// How the rows of `page` are written, its columns checked against `fields`
/// (`any_column`: they are taken as asked, for a log with no rows yet).
pub(crate) fn options(fields: &[String], asked: &[String], page: &Page, any_column: bool) -> Result<(Vec<String>, RowOptions), String> {
    let format = match page.format.as_deref() {
        None | Some("text") => Format::Text,
        Some("json") => Format::Json,
        Some(_) => return Err("format is text or json".into()),
    };
    let fold = match page.fold.as_deref() {
        None | Some("same") => Fold::Same,
        Some("similar") => Fold::Similar,
        Some("off") => Fold::Off,
        Some(_) => return Err("fold is same, similar or off".into()),
    };
    let columns = match row_text::check_columns(asked, fields) {
        Err(_) if any_column => asked.to_vec(),
        checked => checked?,
    };
    Ok((columns, RowOptions { format, fold, max_chars: page.max_chars }))
}

/// The answer of `read` and `search` (blocking). `searched` says which.
pub fn rows(log: &Log, pick: &Pick, page: &Page, searched: bool, stop: &AtomicBool) -> Result<String, String> {
    if page.last.is_some() && page.from.is_some() {
        return Err("give from or last, not both".into());
    }
    if page.before.is_some() && page.last.is_none() {
        return Err("before goes with last".into());
    }
    let kept = &log.patterns;
    let mut log = log.view()?;
    if pick.pattern.is_some() {
        patterns::as_scanned(&mut log, kept);
    }
    let log = &log;
    let asked: Vec<String> = match &page.columns {
        Some(c) if !c.is_empty() => c.clone(),
        _ => DEFAULT_COLUMNS.iter().map(|s| s.to_string()).collect(),
    };
    let (columns, options) = options(&log.fields, &asked, page, false)?;
    let format = options.format;
    let mut notes = log.notes.clone();
    let (mut set, said) = selected(log, pick, stop)?;
    notes.extend(said);
    if let Some(id) = pick.pattern {
        let (of, said) = patterns::rows_of(log, kept, id, patterns::WAIT, stop)?;
        set = set.intersect(&of);
        notes.extend(said);
    }
    // A page of `read` is a page of entries: stack trace lines would take the
    // place of the rows asked for. `search` keeps the line that matched.
    let mut hidden = 0;
    if page.with_block || !searched {
        let entries = as_parents(log, &set);
        if !page.with_block {
            hidden = set.len() - entries.len();
        }
        set = entries;
    }

    let total = set.len();
    let (start, end) = match page.last {
        Some(n) => {
            let end = page.before.map_or(total, |b| set.partition_point(b));
            (end.saturating_sub(n.min(MAX_LIMIT)), end)
        }
        None => {
            let start = set.partition_point(page.from.unwrap_or(0));
            let limit = page.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
            (start, total.min(start + limit))
        }
    };
    let picked: Vec<usize> = (start..end).filter_map(|i| set.get(i)).collect();
    let out_rows = log.space.out_rows(&picked, &columns, page.with_block);
    let mut out = row_text::render(&columns, &out_rows, &options);
    // Records found by their resource or scope only: their own text has no Match to show.
    if searched {
        if let Some(Ok(Some(search))) = pick.query.as_deref().map(|q| Compiled::compile(q, pick.regex, Tone::Light)) {
            let found: Vec<(usize, usize)> = out_rows.iter().take(out.shown).map(|r| r.row).enumerate().filter(|&(_, n)| log.space.found_by_resource(n, &search)).collect();
            if format == Format::Json {
                for &(i, _) in &found {
                    if let Some(row) = out.rows.get_mut(i) {
                        row["found_by"] = "resource".into();
                    }
                }
            } else if !found.is_empty() {
                let rows: Vec<String> = found.iter().map(|(_, n)| n.to_string()).collect();
                notes.push(format!("note: found by resource or scope only: rows {}", rows.join(", ")));
            }
        }
    }

    let len = log.space.len();
    let mut first = if searched {
        format!("{total} matches in {len} rows")
    } else if total + hidden == len {
        format!("{total} rows")
    } else {
        format!("{total} of {len} rows pass")
    };
    first.push_str(&format!("; {} shown", out.shown));
    if out.folded > 0 {
        first.push_str(&format!(" ({} folded)", out.folded));
    }
    if hidden > 0 {
        first.push_str(&format!("; {hidden} Continuation Lines not shown (with_block)"));
    }
    if page.last.is_some() {
        if out.left > 0 {
            let at = out.next_row.map(|r| format!(", from={r}")).unwrap_or_default();
            first.push_str(&format!("; {} newer left out by max_chars{at}", out.left));
        }
        if start > 0 {
            if let Some(oldest) = picked.first() {
                first.push_str(&format!("; {start} older: last with before={oldest}"));
            }
        }
    } else {
        let left = total - end + out.left;
        if left > 0 {
            if let Some(next) = out.next_row.or_else(|| set.get(end)) {
                first.push_str(&format!("; {left} more: from={next}"));
            }
        }
    }

    let body = match format {
        Format::Text => out.text,
        Format::Json => Value::Array(out.rows).to_string(),
    };
    notes.insert(0, first);
    if !picked.is_empty() {
        notes.push(body);
    }
    Ok(notes.join("\n"))
}

/// The answer of `count` (blocking).
pub fn count(log: &Log, pick: &Pick, by: &[String], limit: Option<usize>, stop: &AtomicBool) -> Result<String, String> {
    let log = &log.view()?;
    let mut known: Vec<String> = ["level", "module", "source"].iter().map(|s| s.to_string()).collect();
    known.extend(log.fields.iter().cloned());
    let by: Vec<By> = by.iter().map(|b| parse_by(b, &known)).collect::<Result<_, _>>()?;
    let mut counter = Counter::new(by)?;
    let columns = counter.columns();
    let mut notes = log.notes.clone();
    let (set, said) = selected(log, pick, stop)?;
    notes.extend(said);
    let set = as_parents(log, &set);

    let mut rows = set.into_iter().peekable();
    while let Some(from) = rows.next() {
        if stop.load(Ordering::Relaxed) {
            return Err(CANCELLED.into());
        }
        let mut n = 1;
        while n < RUN && rows.next_if_eq(&(from + n)).is_some() {
            n += 1;
        }
        for (i, row) in log.space.parsed(from, n).iter().enumerate() {
            // A Continuation Line whose Parent Line has no time stays itself.
            if is_continuation(log, from + i) {
                continue;
            }
            let values: Vec<Option<&str>> = columns
                .iter()
                .map(|c| {
                    let v = match c.as_str() {
                        "level" => row.level(),
                        "module" => row.tag(),
                        "source" => &row.source,
                        field => row.field(field).0,
                    };
                    (!v.is_empty()).then_some(v)
                })
                .collect();
            counter.add(&values, log.space.own_time(from + i), row.time());
        }
    }
    let table = counter.finish(limit.unwrap_or(DEFAULT_GROUPS).clamp(1, MAX_LIMIT));
    notes.insert(0, format!("{} rows counted", table.total));
    notes.push(table.text);
    Ok(notes.join("\n"))
}
