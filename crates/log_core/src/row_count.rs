//! Rows counted by group: a column, a stretch of time, or both, as a small text
//! table. Pure: the caller reads the rows and gives them one by one to
//! [`Counter::add`].

use std::collections::HashMap;
use std::fmt::Write as _;

/// How many distinct groups are kept. Rows of any group past it are only
/// counted, on the "not grouped" line.
pub const MAX_GROUPS: usize = 100_000;

/// The groups listed when the caller names no limit.
const LISTED: usize = 20;
/// The same by a stretch of time alone: a quiet stretch must not drop out.
const LISTED_STRETCHES: usize = 200;
/// The most groups listed, whatever the caller asks.
const LISTED_MAX: usize = 500;

/// The year the parser gives a time written without one.
const NO_YEAR: i32 = 1972;

/// What rows are grouped by.
#[derive(Clone, Debug, PartialEq)]
pub enum By {
    /// The value of a column: `module`, `level`, `source` or a Detected Field.
    Column(String),
    /// A stretch of time, in µs.
    Every(i64),
}

/// The columns that are always there.
const COLUMNS: [&str; 3] = ["module", "level", "source"];

/// "module", a field, or "10s" / "1m" / "1h" / "1d". Err lists what there is.
///
/// A field written like a stretch of time is the field.
pub fn parse_by(text: &str, fields: &[String]) -> Result<By, String> {
    if COLUMNS.contains(&text) || fields.iter().any(|f| f == text) {
        return Ok(By::Column(text.to_string()));
    }
    if let Some(name) = COLUMNS.iter().find(|c| c.eq_ignore_ascii_case(text)) {
        return Ok(By::Column(name.to_string()));
    }
    if let Some(step) = stretch(text) {
        return Ok(By::Every(step));
    }
    let mut there: Vec<&str> = COLUMNS.to_vec();
    there.extend(fields.iter().map(String::as_str).filter(|f| !COLUMNS.contains(f)));
    Err(format!(
        "cannot count by \"{text}\": use one of {}, or a stretch of time such as 10s, 1m, 1h, 1d",
        there.join(", ")
    ))
}

/// The µs of `<n>s|m|h|d`, with n at least 1 and the result in range.
fn stretch(text: &str) -> Option<i64> {
    let unit = text.chars().next_back()?;
    let seconds: i64 = match unit {
        's' => 1,
        'm' => 60,
        'h' => 3_600,
        'd' => 86_400,
        _ => return None,
    };
    let digits = text.strip_suffix(unit)?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n: i64 = digits.parse().ok()?;
    if n < 1 {
        return None;
    }
    n.checked_mul(seconds)?.checked_mul(1_000_000)
}

/// Rows with their first and last time.
#[derive(Default)]
struct Span {
    rows: usize,
    first_ts: Option<i64>,
    first: String,
    last_ts: Option<i64>,
    last: String,
}

impl Span {
    /// First and last go by `ts_us`. A row with none counts for them only while
    /// no row has one, and then by order of arrival.
    fn add(&mut self, ts_us: Option<i64>, time: &str) {
        let (first, last) = if self.rows == 0 {
            (true, true)
        } else {
            let first = match (ts_us, self.first_ts) {
                (Some(new), Some(old)) => new < old,
                (Some(_), None) => true,
                (None, _) => false,
            };
            let last = match (ts_us, self.last_ts) {
                (Some(new), Some(old)) => new >= old,
                (Some(_), None) | (None, None) => true,
                (None, Some(_)) => false,
            };
            (first, last)
        };
        if first {
            self.first_ts = ts_us;
            self.first.clear();
            self.first.push_str(time);
        }
        if last {
            self.last_ts = ts_us;
            self.last.clear();
            self.last.push_str(time);
        }
        self.rows += 1;
    }
}

struct Group {
    /// Which stretch of time: `ts_us` divided by the stretch, rounded down.
    stretch: Option<i64>,
    /// The values of the columns, in `by` order.
    values: Vec<Option<String>>,
    span: Span,
}

/// What is not listed between two groups of a list by time.
#[derive(Default)]
struct LeftOut {
    /// Groups past the limit, and their rows.
    groups: usize,
    rows: usize,
    /// Stretches of time that no group is in.
    empty: i64,
}

impl LeftOut {
    /// At most one line for the groups cut and one for the empty stretches, so
    /// the limit bounds the table. `keys`: the columns before "rows".
    fn write(&mut self, text: &mut String, keys: usize, timed: bool, capped: bool) {
        let left = std::mem::take(self);
        if left.groups > 0 {
            let groups = if left.groups == 1 { "group" } else { "groups" };
            let when = if timed { "" } else { " with no time" };
            let _ = writeln!(text, "(cut: {} {groups}{when}){}{}", left.groups, "\t".repeat(keys), left.rows);
        }
        if left.empty > 0 {
            // Past the cap, rows that are not grouped may lie in them.
            let what = if capped { "with no grouped rows" } else { "empty" };
            let _ = writeln!(text, "(gap: {} {what})", left.empty);
        }
    }
}

/// Counts rows into groups.
pub struct Counter {
    by: Vec<By>,
    groups: HashMap<String, Group>,
    /// The key of the row being added, kept to not allocate for every row.
    key: String,
    all: Span,
    not_grouped: usize,
    max_groups: usize,
}

/// The counted rows.
pub struct Table {
    /// Every row given to [`Counter::add`].
    pub total: usize,
    /// Tab-separated, with a header line. Lines that are not a group, and cells
    /// that stand for a missing value, start with `(`; a value that starts with
    /// `(` is written `\(`.
    pub text: String,
}

impl Counter {
    /// A counter by what a caller names (see [`parse_by`]).
    pub fn parse(by: &[String], fields: &[String]) -> Result<Counter, String> {
        Counter::new(by.iter().map(|b| parse_by(b, fields)).collect::<Result<_, _>>()?)
    }

    /// At most two; two `Every` are refused.
    pub fn new(by: Vec<By>) -> Result<Counter, String> {
        if by.len() > 2 {
            return Err("count takes at most two things to group by".to_string());
        }
        if by.iter().filter(|b| matches!(b, By::Every(_))).count() > 1 {
            return Err("count takes only one stretch of time".to_string());
        }
        if by.iter().any(|b| matches!(b, By::Every(step) if *step < 1)) {
            return Err("a stretch of time must be longer than nothing".to_string());
        }
        Ok(Counter {
            by,
            groups: HashMap::new(),
            key: String::new(),
            all: Span::default(),
            not_grouped: 0,
            max_groups: MAX_GROUPS,
        })
    }

    /// How many groups to list: `asked`, else 200 by a stretch of time alone and
    /// 20 by anything else.
    pub fn limit(&self, asked: Option<usize>) -> usize {
        let unasked = if matches!(self.by[..], [By::Every(_)]) { LISTED_STRETCHES } else { LISTED };
        asked.unwrap_or(unasked).clamp(1, LISTED_MAX)
    }

    /// The columns to give to `add`, in order (the `Column`s of `by`).
    pub fn columns(&self) -> Vec<String> {
        self.by
            .iter()
            .filter_map(|b| match b {
                By::Column(name) => Some(name.clone()),
                By::Every(_) => None,
            })
            .collect()
    }

    /// One row: its values for `columns()` (None: it has none), its time in µs
    /// and as text.
    pub fn add(&mut self, values: &[Option<&str>], ts_us: Option<i64>, time: &str) {
        self.all.add(ts_us, time);
        if self.by.is_empty() {
            return;
        }
        let stretch = self.by.iter().find_map(|b| match b {
            By::Every(step) => ts_us.map(|ts| ts.div_euclid(*step)),
            By::Column(_) => None,
        });
        let columns = self.by.iter().filter(|b| matches!(b, By::Column(_))).count();

        self.key.clear();
        if let Some(n) = stretch {
            let _ = write!(self.key, "{n}");
        }
        for i in 0..columns {
            // The length keeps one value from running into the next.
            match values.get(i).copied().flatten() {
                Some(v) => {
                    let _ = write!(self.key, "|{}:{v}", v.len());
                }
                None => self.key.push_str("|-"),
            }
        }

        if let Some(group) = self.groups.get_mut(self.key.as_str()) {
            group.span.add(ts_us, time);
        } else if self.groups.len() < self.max_groups {
            let mut span = Span::default();
            span.add(ts_us, time);
            let values = (0..columns).map(|i| values.get(i).copied().flatten().map(str::to_string)).collect();
            self.groups.insert(self.key.clone(), Group { stretch, values, span });
        } else {
            self.not_grouped += 1;
        }
    }

    /// The table, with at most `limit` groups (at least one).
    ///
    /// The groups kept are the ones with most rows; among equal ones the earlier
    /// stretch, then the key. Without a stretch of time they are listed most
    /// rows first, each with its first and last time, and the others are one
    /// "other" line. With one they are listed by time, then most rows first, and
    /// the others are "cut" lines, each where its groups would be. The rows of
    /// all lines add up to the total.
    pub fn finish(self, limit: usize) -> Table {
        let total = self.all.rows;
        let mut text = String::new();
        if self.by.is_empty() {
            text.push_str("rows\tfirst\tlast\n");
            let _ = writeln!(text, "{total}\t{}\t{}", escape(&self.all.first), escape(&self.all.last));
            return Table { total, text };
        }

        for by in &self.by {
            match by {
                By::Column(name) => text.push_str(&escape(name)),
                By::Every(_) => text.push_str("time"),
            }
            text.push('\t');
        }
        // The stretch already says when: first and last would only repeat it.
        let timed = self.by.iter().any(|b| matches!(b, By::Every(_)));
        text.push_str(if timed { "rows\n" } else { "rows\tfirst\tlast\n" });

        // A row with no time comes after every stretch.
        let when = |g: &Group| (g.stretch.is_none(), g.stretch);
        let mut groups: Vec<Group> = self.groups.into_values().collect();
        groups.sort_by(|a, b| {
            b.span.rows.cmp(&a.span.rows).then_with(|| when(a).cmp(&when(b))).then_with(|| a.values.cmp(&b.values))
        });
        let limit = limit.max(1);
        let keys = self.by.len();
        if timed {
            let capped = self.not_grouped > 0;
            let mut groups: Vec<(bool, Group)> = groups.into_iter().enumerate().map(|(i, g)| (i < limit, g)).collect();
            groups.sort_by(|(_, a), (_, b)| {
                when(a).cmp(&when(b)).then_with(|| b.span.rows.cmp(&a.span.rows)).then_with(|| a.values.cmp(&b.values))
            });
            let mut left = LeftOut::default();
            // The stretch of the group before, listed or cut.
            let mut before: Option<i64> = None;
            for (listed, group) in &groups {
                match (before, group.stretch) {
                    (Some(a), Some(b)) if a < b => {
                        left.empty = left.empty.saturating_add(b.saturating_sub(a).saturating_sub(1));
                    }
                    // From here on the groups have no time.
                    (Some(_), None) => left.write(&mut text, keys, true, capped),
                    _ => {}
                }
                before = group.stretch;
                if *listed {
                    left.write(&mut text, keys, group.stretch.is_some(), capped);
                    write_group(&mut text, &self.by, group);
                } else {
                    left.groups += 1;
                    left.rows += group.span.rows;
                }
            }
            left.write(&mut text, keys, before.is_some(), capped);
        } else {
            let cut = if groups.len() > limit { groups.split_off(limit) } else { Vec::new() };
            for group in &groups {
                write_group(&mut text, &self.by, group);
            }
            if !cut.is_empty() {
                // The label is in the first column; the count stays under "rows".
                let rows: usize = cut.iter().map(|g| g.span.rows).sum();
                let _ = writeln!(text, "(other: {} groups){}{rows}\t\t", cut.len(), "\t".repeat(keys));
            }
        }
        let end = if timed { "" } else { "\t\t" };
        if self.not_grouped > 0 {
            let _ = writeln!(
                text,
                "(not grouped: past {} groups){}{}{end}",
                self.max_groups,
                "\t".repeat(keys),
                self.not_grouped
            );
        }
        Table { total, text }
    }
}

/// The line of one group: its keys, its rows and, without a stretch of time,
/// its first and last time.
fn write_group(text: &mut String, by: &[By], group: &Group) {
    let mut values = group.values.iter();
    let mut timed = false;
    for by in by {
        match by {
            By::Every(step) => {
                timed = true;
                match group.stretch {
                    Some(n) => text.push_str(&label(n.saturating_mul(*step), *step)),
                    None => text.push_str("(no time)"),
                }
            }
            By::Column(name) => match values.next().and_then(Option::as_deref) {
                Some("") => text.push_str("(empty)"),
                Some(v) => text.push_str(&cell(v)),
                None => {
                    let _ = write!(text, "(no {})", escape(name));
                }
            },
        }
        text.push('\t');
    }
    let span = &group.span;
    let _ = match timed {
        true => writeln!(text, "{}", span.rows),
        false => writeln!(text, "{}\t{}\t{}", span.rows, escape(&span.first), escape(&span.last)),
    };
}

/// The start of a stretch on the log's own clock: `us` is already local, so no
/// time zone is applied. No year for a log that writes none.
fn label(us: i64, step: i64) -> String {
    let Some(at) = chrono::DateTime::from_timestamp_micros(us) else {
        return format!("{us}us");
    };
    let at = at.naive_utc();
    let clock = if step % 86_400_000_000 == 0 {
        ""
    } else if step % 60_000_000 == 0 {
        " %H:%M"
    } else if step % 1_000_000 == 0 {
        " %H:%M:%S"
    } else {
        " %H:%M:%S%.6f"
    };
    let date = if chrono::Datelike::year(&at) == NO_YEAR { "%m-%d" } else { "%Y-%m-%d" };
    at.format(&format!("{date}{clock}")).to_string()
}

/// `text` with nothing in it that would break the table.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() || c == '\u{2028}' || c == '\u{2029}' => {
                let _ = write!(out, "\\u{{{:x}}}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out
}

/// A value in a key column: it must not look like the table's own words.
fn cell(value: &str) -> String {
    let escaped = escape(value);
    if escaped.starts_with('(') { format!("\\{escaped}") } else { escaped }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: i64 = 1_000_000;
    /// 2026-12-22 10:00:00 on the log's clock.
    const T: i64 = 1_797_933_600 * S;

    fn column(name: &str) -> By {
        By::Column(name.to_string())
    }

    fn counter(by: Vec<By>) -> Counter {
        Counter::new(by).expect("a valid by")
    }

    /// The rows of every group, "other" and "not grouped" line.
    fn summed(table: &Table, keys: usize) -> usize {
        table
            .text
            .lines()
            .skip(1)
            .filter(|l| !l.starts_with("(gap:"))
            .map(|l| l.split('\t').nth(keys).and_then(|n| n.parse::<usize>().ok()).expect("a count"))
            .sum()
    }

    fn lines(table: &Table) -> Vec<&str> {
        table.text.lines().collect()
    }

    #[test]
    fn parses_by() {
        let fields = vec!["user".to_string(), "5m".to_string()];
        assert_eq!(parse_by("module", &fields), Ok(column("module")));
        assert_eq!(parse_by("LEVEL", &fields), Ok(column("level")));
        assert_eq!(parse_by("source", &fields), Ok(column("source")));
        assert_eq!(parse_by("user", &fields), Ok(column("user")));
        assert_eq!(parse_by("5m", &fields), Ok(column("5m")));
        assert_eq!(parse_by("5m", &[]), Ok(By::Every(300 * S)));
        assert_eq!(parse_by("10s", &[]), Ok(By::Every(10 * S)));
        assert_eq!(parse_by("1h", &[]), Ok(By::Every(3_600 * S)));
        assert_eq!(parse_by("1d", &[]), Ok(By::Every(86_400 * S)));
        for bad in ["0s", "-1m", "+1m", "m", "", "1w", "1é", "99999999999999999d", "9999999999999s"] {
            assert!(parse_by(bad, &[]).is_err(), "{bad}");
        }
        let error = parse_by("host", &fields).expect_err("unknown");
        assert!(error.contains("module, level, source, user, 5m"), "{error}");
    }

    #[test]
    fn refuses_too_much() {
        assert!(Counter::new(vec![column("a"), column("b"), column("c")]).is_err());
        assert!(Counter::new(vec![By::Every(S), By::Every(S)]).is_err());
        assert!(Counter::new(vec![By::Every(0)]).is_err());
        assert_eq!(counter(vec![By::Every(S), column("module")]).columns(), ["module"]);
    }

    #[test]
    fn one_column() {
        let mut c = counter(vec![column("module")]);
        c.add(&[Some("net")], Some(T + 2 * S), "c");
        c.add(&[Some("ui")], Some(T), "a");
        c.add(&[Some("net")], Some(T + S), "b");
        c.add(&[None], None, "");
        let t = c.finish(20);
        assert_eq!(t.total, 4);
        assert_eq!(
            lines(&t),
            ["module\trows\tfirst\tlast", "net\t2\tb\tc", "(no module)\t1\t\t", "ui\t1\ta\ta"]
        );
        assert_eq!(summed(&t, 1), 4);
    }

    #[test]
    fn a_minute_and_a_column() {
        let mut c = counter(vec![By::Every(60 * S), column("module")]);
        for (module, at) in [("ui", 0), ("net", 1), ("net", 59), ("ui", 60), ("db", 300)] {
            c.add(&[Some(module)], Some(T + at * S), &at.to_string());
        }
        c.add(&[Some("ui")], None, "?");
        let t = c.finish(20);
        assert_eq!(
            lines(&t),
            [
                "time\tmodule\trows",
                "2026-12-22 10:00\tnet\t2",
                "2026-12-22 10:00\tui\t1",
                "2026-12-22 10:01\tui\t1",
                "(gap: 3 empty)",
                "2026-12-22 10:05\tdb\t1",
                "(no time)\tui\t1",
            ]
        );
        assert_eq!(t.total, 6);
        assert_eq!(summed(&t, 2), 6);
    }

    #[test]
    fn a_cut_stretch_is_not_empty() {
        let mut c = counter(vec![By::Every(S)]);
        for at in [0, 0, 1, 3, 3] {
            c.add(&[], Some(T + at * S), "t");
        }
        let t = c.finish(2);
        assert_eq!(
            lines(&t),
            [
                "time\trows",
                "2026-12-22 10:00:00\t2",
                "(cut: 1 group)\t1",
                "(gap: 1 empty)",
                "2026-12-22 10:00:03\t2",
            ]
        );
        assert_eq!(summed(&t, 1), 5);
    }

    /// Rows by the second: `(second, rows)`.
    fn by_second(seconds: &[(i64, usize)]) -> Counter {
        let mut c = counter(vec![By::Every(S)]);
        for &(at, rows) in seconds {
            for _ in 0..rows {
                c.add(&[], Some(T + at * S), "t");
            }
        }
        c
    }

    #[test]
    fn a_cut_is_said_at_the_start_in_the_middle_and_at_the_end() {
        let t = by_second(&[(0, 1), (1, 2), (2, 9), (3, 3), (4, 8), (5, 1)]).finish(2);
        assert_eq!(
            lines(&t),
            [
                "time\trows",
                "(cut: 2 groups)\t3",
                "2026-12-22 10:00:02\t9",
                "(cut: 1 group)\t3",
                "2026-12-22 10:00:04\t8",
                "(cut: 1 group)\t1",
            ]
        );
        assert_eq!((t.total, summed(&t, 1)), (24, 24));
    }

    #[test]
    fn a_cut_beside_gaps_is_one_line_and_so_are_they() {
        let t = by_second(&[(0, 1), (3, 9), (5, 1), (7, 1), (8, 9), (10, 1)]).finish(2);
        assert_eq!(
            lines(&t),
            [
                "time\trows",
                "(cut: 1 group)\t1",
                "(gap: 2 empty)",
                "2026-12-22 10:00:03\t9",
                "(cut: 2 groups)\t2",
                "(gap: 2 empty)",
                "2026-12-22 10:00:08\t9",
                "(cut: 1 group)\t1",
                "(gap: 1 empty)",
            ]
        );
        assert_eq!((t.total, summed(&t, 1)), (22, 22));
    }

    #[test]
    fn a_cut_by_time_and_a_column() {
        let mut c = counter(vec![By::Every(S), column("module")]);
        for (at, module, rows) in [(Some(0), "net", 5), (Some(0), "ui", 1), (Some(1), "db", 1), (Some(2), "net", 4), (None, "net", 3), (None, "ui", 1)] {
            for _ in 0..rows {
                c.add(&[Some(module)], at.map(|at| T + at * S), "t");
            }
        }
        let t = c.finish(3);
        assert_eq!(
            lines(&t),
            [
                "time\tmodule\trows",
                "2026-12-22 10:00:00\tnet\t5",
                "(cut: 2 groups)\t\t2",
                "2026-12-22 10:00:02\tnet\t4",
                "(no time)\tnet\t3",
                "(cut: 1 group with no time)\t\t1",
            ]
        );
        assert_eq!((t.total, summed(&t, 2)), (15, 15));
    }

    #[test]
    fn a_cut_stretch_and_a_cut_group_with_no_time_are_two_lines() {
        let mut c = by_second(&[(0, 3), (1, 1)]);
        c.add(&[], None, "?");
        let t = c.finish(1);
        assert_eq!(
            lines(&t),
            ["time\trows", "2026-12-22 10:00:00\t3", "(cut: 1 group)\t1", "(cut: 1 group with no time)\t1"]
        );
        assert_eq!((t.total, summed(&t, 1)), (5, 5));
    }

    #[test]
    fn rows_past_the_cap_add_up_with_a_cut() {
        let mut c = by_second(&[]);
        c.max_groups = 2;
        for at in [0, 0, 2, 4] {
            c.add(&[], Some(T + at * S), "t");
        }
        let t = c.finish(1);
        assert_eq!(
            lines(&t),
            [
                "time\trows",
                "2026-12-22 10:00:00\t2",
                "(cut: 1 group)\t1",
                "(gap: 1 with no grouped rows)",
                "(not grouped: past 2 groups)\t1",
            ]
        );
        assert_eq!((t.total, summed(&t, 1)), (4, 4));
    }

    #[test]
    fn every_stretch_is_listed_unless_a_limit_is_given() {
        let day: Vec<(i64, usize)> = (0..200).map(|at| (at, 1)).collect();
        let c = by_second(&day);
        let limit = c.limit(None);
        assert_eq!(c.finish(limit).text.lines().count(), 201);
        assert_eq!(by_second(&[]).limit(Some(7)), 7);
        assert_eq!(by_second(&[]).limit(Some(0)), 1);
        assert_eq!(by_second(&[]).limit(Some(9_999)), 500);
        assert_eq!(counter(vec![By::Every(S), column("module")]).limit(None), 20);
        assert_eq!(counter(vec![column("module")]).limit(None), 20);
        assert_eq!(counter(Vec::new()).limit(None), 20);
    }

    #[test]
    fn stretches_round_down_before_1970() {
        let mut c = counter(vec![By::Every(60 * S)]);
        c.add(&[], Some(-1), "x");
        assert!(c.finish(5).text.contains("1969-12-31 23:59\t1"));
    }

    #[test]
    fn no_year_is_not_shown() {
        // 1972-03-01 00:00:00.
        assert_eq!(label(68_256_000 * S, 60 * S), "03-01 00:00");
        assert_eq!(label(T, 86_400 * S), "2026-12-22");
    }

    #[test]
    fn limit_cuts_groups() {
        let mut c = counter(vec![column("module"), column("level")]);
        for (m, l) in [("a", "E"), ("a", "E"), ("a", "I"), ("b", "E"), ("c", "E")] {
            c.add(&[Some(m), Some(l)], None, "");
        }
        let t = c.finish(2);
        assert_eq!(
            lines(&t),
            ["module\tlevel\trows\tfirst\tlast", "a\tE\t2\t\t", "a\tI\t1\t\t", "(other: 2 groups)\t\t2\t\t"]
        );
        assert_eq!(summed(&t, 2), t.total);
    }

    #[test]
    fn rows_past_the_cap_are_still_counted() {
        let mut c = counter(vec![column("id")]);
        c.max_groups = 2;
        for id in ["1", "2", "3", "4", "1"] {
            c.add(&[Some(id)], None, "");
        }
        let t = c.finish(1);
        assert_eq!(
            lines(&t),
            ["id\trows\tfirst\tlast", "1\t2\t\t", "(other: 1 groups)\t1\t\t", "(not grouped: past 2 groups)\t2\t\t"]
        );
        assert_eq!(summed(&t, 1), 5);
    }

    #[test]
    fn values_cannot_break_or_imitate_the_table() {
        let mut c = counter(vec![column("user")]);
        for v in [Some("a\tb\nc\u{1}\\"), Some("(no user)"), Some(""), None] {
            c.add(&[v], None, "");
        }
        let t = c.finish(20);
        assert_eq!(t.text.lines().count(), 5);
        for cell in ["a\\tb\\nc\\u{1}\\\\\t1", "\\(no user)\t1", "(empty)\t1", "\n(no user)\t1"] {
            assert!(t.text.contains(cell), "{cell} in {}", t.text);
        }
    }

    #[test]
    fn values_do_not_run_into_each_other() {
        let mut c = counter(vec![column("a"), column("b")]);
        c.add(&[Some("x|1:y"), Some("z")], None, "");
        c.add(&[Some("x"), Some("y|1:z")], None, "");
        assert_eq!(c.finish(20).text.lines().count(), 3);
    }

    #[test]
    fn no_by() {
        let mut c = counter(Vec::new());
        c.add(&[], Some(T + S), "b");
        c.add(&[], Some(T), "a");
        c.add(&[], None, "?");
        let t = c.finish(20);
        assert_eq!((t.total, lines(&t)), (3, vec!["rows\tfirst\tlast", "3\ta\tb"]));
    }
}
