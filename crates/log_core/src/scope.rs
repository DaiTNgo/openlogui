//! Scope: which lines are kept (openspec change `main-view-scope`, ADR-0040).
//!
//! A Scope is the Filter's conditions (`ColumnFilter`, the same pass rule,
//! ADR-0024) held apart, tested on every line as it is read, before anything
//! is stored: a line that meets it is kept, a line that does not is kept
//! nowhere. It has no Time Range. Its columns may be any Filterable Column,
//! `message` (typed texts only) and `source`. A Continuation Line is kept or
//! dropped with its Parent Line; a line with no Parent Line above it (before
//! the first line with a time, or in a log that has none) is its own group.

use crate::column_key::ColumnKey;
use crate::filter::{ColumnFilter, FilterState, ValueState, ValueTest};
use crate::filter_index::{ViewIndexRead, column_value};
use crate::log_format::CompiledFormat;
use crate::model::LogEntry;
use crate::parser::text::{LineConfig, LineParser, record_event};
use crate::pattern::mask::Analyzed;
use crate::pattern::template::Template;
use crate::row_set::RowSet;
use crate::rows::Rows;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// The column of a Source File: what unticking a source in Sources writes.
pub const SOURCE_COLUMN: &str = "source";

/// The Scope of one Log Space or File View.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scope {
    #[serde(default)]
    pub columns: Vec<ColumnFilter>,
    /// The patterns it hides (Hide pattern, change `line-patterns`): a line
    /// whose Parent Line meets one is dropped, with its Continuation Lines.
    /// Each is kept as a template, so it means the same after the file grows
    /// or the app restarts. A line with no Parent Line is never hidden.
    #[serde(default, skip_serializing_if = "Vec::is_empty", deserialize_with = "crate::pattern::template::known_templates")]
    pub patterns: Vec<Template>,
    /// "Show all lines": the conditions are kept but every line is kept.
    /// Any change to a condition turns the Scope on again. Not saved.
    #[serde(skip)]
    pub off: bool,
}

impl Scope {
    /// Run `change` on the columns as a `FilterState`, the one place the
    /// pass rule and the value bookkeeping live. A change turns the Scope on.
    fn edit<T>(&mut self, change: impl FnOnce(&mut FilterState) -> T) -> T {
        let mut state = FilterState { columns: std::mem::take(&mut self.columns), ..FilterState::default() };
        let out = change(&mut state);
        self.columns = state.columns;
        self.off = false;
        out
    }

    /// Whether it has no condition: every line is kept.
    pub fn is_empty(&self) -> bool {
        self.patterns.is_empty() && self.columns.iter().all(|c| !c.is_active())
    }

    /// Whether it drops lines: it has a condition and is not off.
    pub fn is_applied(&self) -> bool {
        !self.off && !self.is_empty()
    }

    /// The conditions as the chip counts them: values and texts shown or
    /// hidden (an unticked source is one of them).
    pub fn condition_count(&self) -> usize {
        self.columns.iter().map(ColumnFilter::condition_count).sum::<usize>() + self.patterns.len()
    }

    /// How many sources are unticked. "Clear all" leaves them alone.
    pub fn sources_count(&self) -> usize {
        self.column(SOURCE_COLUMN).map_or(0, ColumnFilter::condition_count)
    }

    /// Whether "Clear all" has something to clear.
    pub fn can_clear(&self) -> bool {
        self.condition_count() > self.sources_count()
    }

    /// Hide the lines of `pattern`. Returns whether it was added (not already hidden).
    pub fn hide_pattern(&mut self, pattern: Template) -> bool {
        self.off = false;
        if self.patterns.contains(&pattern) {
            return false;
        }
        self.patterns.push(pattern);
        true
    }

    /// Show the lines of `pattern` again. Returns whether it was hidden.
    pub fn show_pattern_again(&mut self, pattern: &Template) -> bool {
        let n = self.patterns.len();
        self.patterns.retain(|p| p != pattern);
        self.off = false;
        self.patterns.len() != n
    }

    pub fn hides_pattern(&self, pattern: &Template) -> bool {
        self.patterns.contains(pattern)
    }

    pub fn column(&self, key: &str) -> Option<&ColumnFilter> {
        self.columns.iter().find(|c| c.condition.column == key)
    }

    /// What Filter Value `value` (any case) of column `key` does.
    pub fn value_state(&self, key: &str, value: &str) -> ValueState {
        let folded = crate::unicode_text::fold(value);
        self.column(key).map_or(ValueState::Off, |c| c.value_state(&folded))
    }

    /// Make Filter Value `value` of column `key` do `to`.
    pub fn set_value(&mut self, key: &str, value: &str, to: ValueState) {
        self.edit(|f| f.set_value(key, value, to));
    }

    /// The press on a Filter Value: Off → Show → Hide → Off.
    pub fn cycle_value(&mut self, key: &str, value: &str) {
        self.edit(|f| f.cycle_value(key, value));
    }

    /// Add a Custom Value (contains) of column `key` (`message`: a text).
    /// Blank or duplicate text is ignored.
    pub fn add_custom(&mut self, key: &str, text: &str) -> bool {
        self.edit(|f| f.add_custom(key, text))
    }

    /// Add a Custom Value already hidden (the "Hide lines containing …" of a
    /// cell). Returns whether it was added.
    pub fn add_hidden_custom(&mut self, key: &str, text: &str) -> bool {
        self.edit(|f| {
            let added = f.add_custom(key, text);
            if added {
                f.cycle_custom(key, text.trim());
            }
            added
        })
    }

    pub fn remove_custom(&mut self, key: &str, text: &str) {
        self.edit(|f| f.remove_custom(key, text));
    }

    /// The press on a Custom Value: Show → Hide → gone.
    pub fn cycle_custom(&mut self, key: &str, text: &str) {
        self.edit(|f| f.cycle_custom(key, text));
    }

    /// Remove every condition of one column.
    pub fn clear_column(&mut self, key: &str) {
        self.edit(|f| f.clear_column(key));
    }

    /// "Clear all" of the Scope section: every condition but the ticks of
    /// the sources.
    pub fn clear_all_but_sources(&mut self) {
        self.columns.retain(|c| c.condition.column == SOURCE_COLUMN);
        self.patterns.clear();
        self.off = false;
    }

    /// Replace the conditions of every column but `source` by those of
    /// `from` (a Saved Scope applied); returns the columns of `from` that
    /// `has_column` says the view lacks, which are dropped.
    pub fn replace_but_sources(&mut self, from: &Scope, has_column: impl Fn(&str) -> bool) -> usize {
        let mut dropped = 0;
        self.columns.retain(|c| c.condition.column == SOURCE_COLUMN);
        self.patterns = from.patterns.clone();
        for column in from.columns.iter().filter(|c| c.is_active() && c.condition.column != SOURCE_COLUMN) {
            if has_column(&column.condition.column) {
                self.columns.push(column.clone());
            } else {
                dropped += 1;
            }
        }
        self.off = false;
        dropped
    }

    /// "Show all lines": turn the Scope off, the conditions kept.
    pub fn show_all(&mut self) {
        self.off = true;
    }

    /// The Scope on again after [`Self::show_all`], with the conditions it kept.
    pub fn turn_on(&mut self) {
        self.off = false;
    }

    /// Whether this Scope may keep a line that `old` did not: some value or
    /// text it shows is new, or one `old` hid is no longer hidden, or it is
    /// off. Sure of the opposite only when it is a narrowing of `old` in
    /// every column (a doubt says "wider": the sources are read again, which
    /// is right for any change).
    pub fn may_keep_more_than(&self, old: &Scope) -> bool {
        let rules = |s: &Scope| -> Vec<(String, Vec<String>, Vec<String>)> {
            if s.off {
                return Vec::new();
            }
            s.columns
                .iter()
                .map(|c| {
                    let shown = c.condition.values.iter().map(|v| format!("v:{v}")).chain(c.condition.custom.iter().map(|v| format!("c:{v}"))).collect();
                    let hidden = c.hidden.iter().map(|v| format!("v:{v}")).chain(c.hidden_custom.iter().map(|v| format!("c:{v}"))).collect();
                    (c.condition.column.clone(), shown, hidden)
                })
                .collect()
        };
        // A pattern hidden before and not now brings lines back.
        let pats = |s: &Scope| if s.off { Vec::new() } else { s.patterns.clone() };
        let new_patterns = pats(self);
        if pats(old).iter().any(|p| !new_patterns.contains(p)) {
            return true;
        }
        let (new, old) = (rules(self), rules(old));
        let of = |v: &[(String, Vec<String>, Vec<String>)], key: &str| v.iter().find(|(k, ..)| k == key).map(|(_, s, h)| (s.clone(), h.clone())).unwrap_or_default();
        let mut keys: Vec<&str> = new.iter().chain(&old).map(|(k, ..)| k.as_str()).collect();
        keys.sort_unstable();
        keys.dedup();
        keys.into_iter().any(|key| {
            let ((s_n, h_n), (s_o, h_o)) = (of(&new, key), of(&old, key));
            // Whether what the column keeps now is within what it kept.
            let within = if s_o.is_empty() {
                if s_n.is_empty() { h_o.iter().all(|v| h_n.contains(v)) } else { s_n.iter().all(|v| !h_o.contains(v) || h_n.contains(v)) }
            } else {
                !s_n.is_empty() && s_n.iter().all(|v| h_n.contains(v) || (s_o.contains(v) && !h_o.contains(v)))
            };
            !within
        })
    }

    /// The Scope compiled to test lines, or a test that keeps every line
    /// when it is empty or off.
    pub fn compile(&self) -> ScopeTest {
        if self.off {
            return ScopeTest::default();
        }
        let mut tests = Vec::new();
        for cf in &self.columns {
            let hidden = cf.hidden_condition();
            for (hide, condition) in [(false, &cf.condition), (true, &hidden)] {
                if condition.is_active() {
                    tests.push((hide, ValueTest::new(condition)));
                }
            }
        }
        let patterns = self.patterns.clone();
        let key = if tests.is_empty() && patterns.is_empty() { String::new() } else { serde_json::to_string(&(&self.columns, &patterns)).unwrap_or_default() };
        ScopeTest { tests, patterns, key }
    }
}

/// A Scope compiled once, run per line as it is read.
#[derive(Debug, Clone, Default)]
pub struct ScopeTest {
    /// Per column: whether it hides, and the folded values and texts.
    tests: Vec<(bool, ValueTest)>,
    /// The patterns it hides.
    patterns: Vec<Template>,
    /// The conditions as text: what two tests that keep the same lines share.
    key: String,
}

impl ScopeTest {
    /// Whether it keeps every line.
    pub fn keeps_all(&self) -> bool {
        self.tests.is_empty() && self.patterns.is_empty()
    }

    /// The conditions as text (empty when every line is kept).
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Whether a condition reads the message of a line.
    pub fn reads_message(&self) -> bool {
        !self.patterns.is_empty() || self.tests.iter().any(|(_, t)| t.column.key() == "message")
    }

    /// Whether a line is kept, `value` giving its value in a column by key
    /// (`message`: the Parent Line's message). A line with no value in a
    /// column meets none of its values: it fails a column that shows some,
    /// and passes a column that only hides.
    pub fn keeps<'a>(&self, value: impl Fn(&str) -> Option<&'a str>) -> bool {
        self.keeps_columns(&value) && !self.hides_message(value("message"))
    }

    /// [`keeps`](Self::keeps) for a line with no Parent Line above it (before
    /// the first line with a time): it is its own group, and no pattern hides it.
    pub fn keeps_orphan<'a>(&self, value: impl Fn(&str) -> Option<&'a str>) -> bool {
        self.keeps_columns(&value)
    }

    fn keeps_columns<'a>(&self, value: &impl Fn(&str) -> Option<&'a str>) -> bool {
        self.tests.iter().all(|(hide, test)| test.matches(value(test.column.key())) != *hide)
    }

    /// Whether `message` (a Parent Line's) meets a pattern the Scope hides.
    fn hides_message(&self, message: Option<&str>) -> bool {
        if self.patterns.is_empty() {
            return false;
        }
        let message = message.unwrap_or("");
        let line = Analyzed::new(message);
        self.patterns.iter().any(|t| t.matches(&line, message))
    }

    /// [`keeps`](Self::keeps) for a parsed line.
    pub fn keeps_entry(&self, entry: &LogEntry) -> bool {
        if self.keeps_all() {
            return true;
        }
        if entry.has_time { self.keeps(|key| column_value(entry, key)) } else { self.keeps_orphan(|key| column_value(entry, key)) }
    }

    /// Whether the column `key` is one a Scope reads from the line itself
    /// (every column but those of the file: `source`, `log_name`).
    pub fn reads_line_column(key: &str) -> bool {
        !ColumnKey::parse(key).is_some_and(ColumnKey::of_file)
    }
}

/// Decides lines in the order they are read: a Parent Line by the Scope, a
/// Continuation Line as its Parent Line, a line before the first line with
/// a time as a group of its own.
#[derive(Debug)]
pub struct GroupKeeper<'a> {
    test: &'a ScopeTest,
    /// Whether a line with a time was met, and whether its group is kept.
    parent: Option<bool>,
}

impl<'a> GroupKeeper<'a> {
    pub fn new(test: &'a ScopeTest) -> Self {
        Self { test, parent: None }
    }

    /// Whether the next line, `entry`, is kept.
    pub fn keep(&mut self, entry: &LogEntry) -> bool {
        if entry.has_time {
            let kept = self.test.keeps_entry(entry);
            self.parent = Some(kept);
            kept
        } else {
            // Above the first line with a time, a line is its own group.
            self.parent.unwrap_or_else(|| self.test.keeps_entry(entry))
        }
    }
}

impl Scope {
    /// The rows of `rows` the Scope keeps (a narrowing applied to lines
    /// held): the Filter's pass rule on the conditions, a Continuation Line
    /// with its Parent Line, a line with no Parent Line above it on its own.
    /// A Scope that keeps everything gives every row.
    pub fn kept_rows<R: Rows + ?Sized>(&self, index: &ViewIndexRead, rows: &R) -> RowSet {
        let len = rows.len();
        if !self.is_applied() {
            return RowSet::from_range(0..len);
        }
        FilterState { columns: self.columns.clone(), hidden_patterns: self.patterns.clone(), ..FilterState::default() }.evaluate(index, rows)
    }
}

/// What `LineKeeper::filter` kept of a batch of lines.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Kept {
    pub lines: Vec<String>,
    /// The length each kept line had where it came from (a source's `bytes`),
    /// with the bytes of the lines dropped after it added.
    pub lens: Vec<u32>,
    /// Bytes of lines dropped before the first line kept: they belong to the
    /// line before the batch, which the caller holds.
    pub lead_bytes: u64,
    /// Lines dropped.
    pub dropped: u64,
    /// Where in the batch each kept line was.
    pub from: Vec<usize>,
    /// The lines kept only in part, by their place in `lines`: an OTLP line of
    /// several records, and the places in it (0-based) of those kept.
    pub partly: Vec<(usize, Vec<u32>)>,
}

/// Keeps the lines of a stream (a Live source's batches, in order) that the
/// Scope keeps, before they are stored anywhere. It remembers the group of
/// the latest Parent Line across batches, so a stack trace cut between two
/// batches is kept or dropped whole.
#[derive(Debug, Clone)]
pub struct LineKeeper {
    test: Arc<ScopeTest>,
    parser: LineParser,
    /// Each record of an OTLP line that has several is judged by itself
    /// (`IndexOptions::splits`), as each is a row.
    splits: bool,
    /// The group of the latest line with a time is kept (`None`: no such line yet).
    parent: Option<bool>,
    /// Lines read, to number them for the parser.
    seen: usize,
    /// Lines dropped since the keeper was made.
    dropped: u64,
}

impl LineKeeper {
    pub fn new(test: Arc<ScopeTest>, format: Option<Arc<CompiledFormat>>, config: Arc<LineConfig>, splits: bool) -> Self {
        let mut parser = LineParser::new();
        parser.set_format(format);
        parser.set_config(config);
        Self { test, parser, splits, parent: None, seen: 0, dropped: 0 }
    }

    /// The same Scope for a stream that starts over: no latest Parent Line,
    /// nothing counted (the older lines a Live source reads back arrive in
    /// batches of their own).
    pub fn restarted(&self) -> Self {
        Self { parent: None, seen: 0, dropped: 0, ..self.clone() }
    }

    /// Read lines with another Log Format and Detected Fields from now on.
    pub fn read_with(&mut self, format: Option<Arc<CompiledFormat>>, config: Arc<LineConfig>, splits: bool) {
        self.parser.set_format(format);
        self.parser.set_config(config);
        self.splits = splits;
    }

    /// Whether it keeps every line: the batches can go on untouched.
    pub fn keeps_all(&self) -> bool {
        self.test.keeps_all()
    }

    /// Keep by `test` from the next line on. The group of the line read last
    /// stays as it was decided, so a trace cut by the change goes with its
    /// Parent Line.
    pub fn set_test(&mut self, test: Arc<ScopeTest>) {
        self.test = test;
    }

    /// The conditions it keeps by, as `ScopeTest::key` gives them.
    pub fn scope_key(&self) -> &str {
        self.test.key()
    }

    /// Lines dropped since it was made.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// Keep what the Scope keeps of `lines`, the next lines of the stream.
    /// `bytes` is the length of each line where it came from (empty: not
    /// known, each line's own length and its line break are used).
    pub fn filter(&mut self, lines: Vec<String>, bytes: &[u32]) -> Kept {
        self.filter_of(lines, bytes, |_| None)
    }

    /// [`Self::filter`] for lines of which only some records are left: `left`
    /// gives their places for the line at a place in `lines` (None: all are).
    pub fn filter_of(&mut self, lines: Vec<String>, bytes: &[u32], left: impl Fn(usize) -> Option<Vec<u32>>) -> Kept {
        let mut out = Kept::default();
        let known = bytes.len() == lines.len();
        for (i, line) in lines.into_iter().enumerate() {
            let len = if known { bytes[i] } else { line.len() as u32 + 1 };
            self.seen += 1;
            let records = self.splits.then(|| crate::index::records::split_line(&line, self.parser.format())).flatten();
            let keeps = if let Some(records) = &records {
                let left = left(i);
                let mut kept = Vec::new();
                for (n, record) in (0..).zip(records) {
                    let keeps = self.test.keeps_entry(&LogEntry::from_event(record_event(self.seen, record)));
                    self.parent = Some(keeps);
                    if keeps && left.as_ref().is_none_or(|l| l.contains(&n)) {
                        kept.push(n);
                    }
                }
                let any = !kept.is_empty();
                if any && kept.len() < records.len() {
                    out.partly.push((out.lines.len(), kept));
                }
                any
            } else {
                let entry = self.parser.parse(self.seen, &line);
                if entry.has_time {
                    self.parent = Some(self.test.keeps_entry(&entry));
                }
                // Above the first line with a time, a line is its own group.
                self.parent.unwrap_or_else(|| self.test.keeps_entry(&entry))
            };
            if keeps {
                out.lines.push(line);
                out.lens.push(len);
                out.from.push(i);
            } else {
                self.dropped += 1;
                out.dropped += 1;
                match out.lens.last_mut() {
                    Some(last) => *last += len,
                    None => out.lead_bytes += u64::from(len),
                }
            }
        }
        out
    }
}

/// How a source can give its lines again when the Scope is widened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SourceKind {
    /// A file on this computer.
    LocalFile,
    /// A Local Live File: it stays on disk.
    LocalLiveFile,
    /// A file unpacked from an archive.
    ArchiveFile,
    /// A Remote File, as far as the remote still has it.
    RemoteFile,
    Logcat,
    RemoteCommand,
    TerminalLogSpace,
    BrowserConsole,
}

impl SourceKind {
    /// Whether its lines can be read again (a file); the others flow once
    /// and only keep new lines after the Scope is widened.
    pub fn is_rereadable(self) -> bool {
        matches!(self, Self::LocalFile | Self::LocalLiveFile | Self::ArchiveFile | Self::RemoteFile)
    }

    /// Its name in the Scope hint ("… only get new lines").
    pub fn hint_group(self) -> &'static str {
        match self {
            Self::LocalFile | Self::LocalLiveFile | Self::ArchiveFile | Self::RemoteFile => "files",
            Self::Logcat => "Logcat",
            Self::RemoteCommand => "commands",
            Self::TerminalLogSpace => "terminals",
            Self::BrowserConsole => "browser consoles",
        }
    }
}

/// The Scope's warning for a Log Space with these kinds of source: the
/// lines a one-way stream drops are lost. Empty when every source can be
/// read again (ADR-0040: widening reads files again, so nothing to say).
/// It names only the streams the Log Space has.
pub fn scope_hint(kinds: &[SourceKind]) -> String {
    let mut streams: Vec<&str> = Vec::new();
    for k in kinds.iter().filter(|k| !k.is_rereadable()) {
        let g = k.hint_group();
        if !streams.contains(&g) {
            streams.push(g);
        }
    }
    let list = match streams.as_slice() {
        [] => return String::new(),
        [one] => (*one).to_string(),
        [init @ .., last] => format!("{} and {}", init.join(", "), last),
    };
    let mut chars = list.chars();
    let list: String = chars.next().into_iter().flat_map(char::to_uppercase).chain(chars).collect();
    let verb = if streams.as_slice() == ["Logcat"] { "gets" } else { "get" };
    format!("Lines outside the Scope are lost: {list} only {verb} new lines.")
}

/// The Filter's hint: it narrows only the Focus.
pub const FILTER_HINT: &str = "Narrows only the Focus below. The Main View keeps every kept line.";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::LogLevel;

    fn line(n: usize, ts: f64, tag: &str, text: &str) -> LogEntry {
        LogEntry::new(n, ts, String::new(), tag.to_string(), LogLevel::Info, text.to_string(), format!("{tag}: {text}"))
    }

    fn cont(n: usize, parent: usize, text: &str) -> LogEntry {
        let mut e = line(n, 0.0, "", text);
        e.has_time = false;
        e.parent = Some(parent);
        e
    }

    fn kept(scope: &Scope, entries: &[LogEntry]) -> Vec<usize> {
        let test = scope.compile();
        let mut keeper = GroupKeeper::new(&test);
        entries.iter().enumerate().filter(|(_, e)| keeper.keep(e)).map(|(i, _)| i).collect()
    }

    /// Hide pattern (change `line-patterns`): the lines of a pattern are dropped with their
    /// Continuation Lines; a line before the first one with a time is never hidden.
    #[test]
    fn a_hidden_pattern_drops_its_lines_and_their_continuations() {
        let mut orphan = line(1, 0.0, "net", "retry 9/9 after 1 ms");
        orphan.has_time = false;
        let entries = [
            orphan,
            line(2, 1.0, "net", "retry 1/3 after 20 ms"),
            cont(3, 2, "  at retry()"),
            line(4, 2.0, "net", "heartbeat ok"),
            line(5, 3.0, "net", "retry 2/3 after 40 ms"),
        ];
        let template = Template::from_text("retry ∅/∅ after ∅ ms");
        let mut scope = Scope::default();
        assert!(scope.hide_pattern(template.clone()) && !scope.hide_pattern(template.clone()), "twice is once");
        assert!(scope.is_applied() && scope.condition_count() == 1 && scope.hides_pattern(&template));
        assert!(scope.compile().reads_message() && !scope.compile().keeps_all());
        // The orphan stays; the two retries and the trace under the first go.
        assert_eq!(kept(&scope, &entries), vec![0, 3]);
        // The lines held are narrowed the same way.
        let rows: Vec<LogEntry> = entries.to_vec();
        let index = crate::filter_index::FilterIndex::build(&rows);
        let held: Vec<usize> = scope.kept_rows(&index.read(), &rows).iter().collect();
        assert_eq!(held, vec![0, 3]);
        // The key tells two Scopes with different patterns apart; it is kept as the template.
        let mut other = Scope::default();
        other.hide_pattern(Template::from_text("heartbeat ok"));
        assert_ne!(scope.compile().key(), other.compile().key());
        let json = serde_json::to_string(&scope).unwrap();
        assert_eq!(serde_json::from_str::<Scope>(&json).unwrap(), scope);
        assert!(!serde_json::to_string(&Scope::default()).unwrap().contains("patterns"));
        // Showing it again widens the Scope; Show all lines turns it off, the pattern kept.
        let mut shown = scope.clone();
        assert!(shown.show_pattern_again(&template) && !shown.show_pattern_again(&template));
        assert!(shown.may_keep_more_than(&scope) && !scope.may_keep_more_than(&shown));
        let mut off = scope.clone();
        off.show_all();
        assert!(off.compile().keeps_all() && off.may_keep_more_than(&scope) && off.hides_pattern(&template));
        // Clear all takes it out; replacing the conditions by a Saved Scope's brings its patterns.
        let mut cleared = scope.clone();
        cleared.clear_all_but_sources();
        assert!(cleared.is_empty());
        let mut applied = Scope::default();
        applied.replace_but_sources(&scope, |_| true);
        assert_eq!(applied.patterns, scope.patterns);
    }

    #[test]
    fn an_empty_scope_keeps_every_line() {
        let scope = Scope::default();
        assert!(scope.is_empty() && !scope.is_applied() && scope.compile().keeps_all());
        let entries = [line(1, 1.0, "a", "x"), line(2, 2.0, "b", "y")];
        assert_eq!(kept(&scope, &entries), vec![0, 1]);
    }

    /// The Filter's pass rule: Hide drops what meets it, Show keeps only
    /// what meets one; a line with no value in the column fails a Show and
    /// passes a Hide.
    #[test]
    fn the_pass_rule_is_the_filters() {
        let entries = [line(1, 1.0, "chatty", "a"), line(2, 2.0, "net", "b"), line(3, 3.0, "", "c"), line(4, 4.0, "db", "d")];
        let mut hide = Scope::default();
        hide.set_value("module", "CHATTY", ValueState::Hide);
        assert_eq!(kept(&hide, &entries), vec![1, 2, 3]);
        let mut show = Scope::default();
        show.set_value("module", "net", ValueState::Show);
        show.set_value("module", "db", ValueState::Show);
        assert_eq!(kept(&show, &entries), vec![1, 3]);
        // The same rows the Filter keeps.
        let mut filter = FilterState::default();
        filter.set_value("module", "net", ValueState::Show);
        filter.set_value("module", "db", ValueState::Show);
        let rows = entries.to_vec();
        let index = crate::filter_index::FilterIndex::build(&rows);
        let by_filter: Vec<usize> = filter.evaluate(&index.read(), &rows).iter().collect();
        assert_eq!(by_filter, kept(&show, &entries));
    }

    #[test]
    fn message_texts_hide_and_show_without_case() {
        let entries = [line(1, 1.0, "a", "Heartbeat ok"), line(2, 2.0, "a", "paid"), line(3, 3.0, "a", "heartbeat late")];
        let mut scope = Scope::default();
        assert!(scope.add_hidden_custom("message", "heartbeat"));
        assert!(!scope.add_hidden_custom("message", " HEARTBEAT "));
        assert_eq!(kept(&scope, &entries), vec![1]);
        assert_eq!(scope.condition_count(), 1);
    }

    #[test]
    fn continuation_lines_go_with_their_parent() {
        let entries = [
            line(1, 1.0, "a", "ok"),
            line(2, 2.0, "a", "heartbeat"),
            cont(3, 2, "    at A.b"),
            cont(4, 2, "    at C.d"),
            line(5, 3.0, "a", "fine"),
            cont(6, 5, "    NullPointer here"),
        ];
        let mut scope = Scope::default();
        scope.add_hidden_custom("message", "heartbeat");
        assert_eq!(kept(&scope, &entries), vec![0, 4, 5]);
        // A text only a Continuation Line has does not cut it off its parent.
        let mut scope = Scope::default();
        scope.add_hidden_custom("message", "NullPointer");
        assert_eq!(kept(&scope, &entries), vec![0, 1, 2, 3, 4, 5]);
    }

    /// Above the first line with a time a line has no Parent Line: it is
    /// its own group, so a log with no time at all is judged line by line.
    #[test]
    fn a_line_with_no_parent_line_is_its_own_group() {
        let mut head = line(1, 0.0, "chatty", "banner");
        head.has_time = false;
        let mut plain = line(2, 0.0, "net", "plain");
        plain.has_time = false;
        let mut bare = line(3, 0.0, "", "no tag");
        bare.has_time = false;
        let entries = [head, plain, bare, line(4, 1.0, "chatty", "x"), cont(5, 4, "   at"), line(6, 2.0, "net", "y")];
        let mut hide = Scope::default();
        hide.set_value("module", "chatty", ValueState::Hide);
        assert_eq!(kept(&hide, &entries), vec![1, 2, 5]);
        // A Show drops the lines that have no value in the column.
        let mut show = Scope::default();
        show.set_value("module", "net", ValueState::Show);
        assert_eq!(kept(&show, &entries), vec![1, 5]);
    }

    #[test]
    fn a_change_that_keeps_more_is_told_from_one_that_keeps_less() {
        let none = Scope::default();
        let mut hide = Scope::default();
        hide.set_value("module", "chatty", ValueState::Hide);
        let mut hide2 = hide.clone();
        hide2.set_value("module", "BufferQueue", ValueState::Hide);
        let mut show = Scope::default();
        show.set_value("module", "net", ValueState::Show);
        let mut show2 = show.clone();
        show2.set_value("module", "db", ValueState::Show);
        // Adding a Hide or a Show to nothing, a Hide to a Hide: keeps less.
        assert!(!hide.may_keep_more_than(&none));
        assert!(!show.may_keep_more_than(&none));
        assert!(!hide2.may_keep_more_than(&hide));
        // Removing them, a second Show: keeps more.
        assert!(none.may_keep_more_than(&hide));
        assert!(none.may_keep_more_than(&show));
        assert!(hide.may_keep_more_than(&hide2));
        assert!(show2.may_keep_more_than(&show));
        assert!(!show.may_keep_more_than(&show2));
        // Swapping one Hide for another: keeps lines the first hid.
        let mut other = Scope::default();
        other.set_value("module", "BufferQueue", ValueState::Hide);
        assert!(other.may_keep_more_than(&hide));
        // Off keeps more; on again keeps less; a Hide of a Show value inside the Show keeps less.
        let mut off = hide.clone();
        off.show_all();
        assert!(off.may_keep_more_than(&hide));
        assert!(!hide.may_keep_more_than(&off));
        let mut narrower = show2.clone();
        narrower.set_value("module", "db", ValueState::Hide);
        assert!(!narrower.may_keep_more_than(&show2));
        // Texts count too.
        let mut text = Scope::default();
        text.add_hidden_custom("message", "heartbeat");
        assert!(!text.may_keep_more_than(&none));
        assert!(none.may_keep_more_than(&text));
    }

    #[test]
    fn sources_are_values_of_a_column() {
        let mut a = line(1, 1.0, "t", "x");
        a.source = Some("worker.log".into());
        let mut b = line(2, 2.0, "t", "y");
        b.source = Some("api.log".into());
        let mut scope = Scope::default();
        scope.set_value(SOURCE_COLUMN, "worker.log", ValueState::Hide);
        assert_eq!(kept(&scope, &[a.clone(), b.clone()]), vec![1]);
        assert_eq!(scope.value_state(SOURCE_COLUMN, "WORKER.log"), ValueState::Hide);
        // "Clear all" keeps the ticks of the sources, and has nothing to do when only they are left.
        assert!(!scope.can_clear() && !scope.is_empty());
        scope.set_value("module", "t", ValueState::Hide);
        assert_eq!((scope.condition_count(), scope.sources_count(), scope.can_clear()), (2, 1, true));
        scope.clear_all_but_sources();
        assert_eq!((scope.condition_count(), scope.sources_count(), scope.can_clear()), (1, 1, false));
        assert_eq!(kept(&scope, &[a, b]), vec![1]);
    }

    #[test]
    fn show_all_turns_off_and_a_change_turns_on() {
        let mut scope = Scope::default();
        scope.set_value("module", "chatty", ValueState::Hide);
        assert!(scope.is_applied());
        scope.show_all();
        assert!(scope.off && !scope.is_applied() && scope.compile().keeps_all());
        assert!(!scope.is_empty(), "the conditions are kept");
        scope.set_value("module", "net", ValueState::Hide);
        assert!(!scope.off && scope.is_applied());
        scope.show_all();
        let off = scope.clone();
        scope.turn_on();
        assert!(scope.is_applied() && scope.condition_count() == 2, "the conditions it kept");
        assert!(!scope.may_keep_more_than(&off), "a narrowing: nothing is read again for it");
        // `off` is not saved.
        scope.show_all();
        let saved = serde_json::to_string(&scope).unwrap();
        assert!(!saved.contains("off"));
        let back: Scope = serde_json::from_str(&saved).unwrap();
        assert!(!back.off && back.columns == scope.columns);
    }

    #[test]
    fn a_saved_scope_replaces_columns_and_keeps_sources() {
        let mut saved = Scope::default();
        saved.set_value("tag", "chatty", ValueState::Hide);
        saved.set_value("module", "net", ValueState::Hide);
        saved.set_value(SOURCE_COLUMN, "x.log", ValueState::Hide);
        let mut scope = Scope::default();
        scope.set_value("module", "old", ValueState::Hide);
        scope.set_value(SOURCE_COLUMN, "worker.log", ValueState::Hide);
        let dropped = scope.replace_but_sources(&saved, |c| c != "tag");
        assert_eq!(dropped, 1);
        assert_eq!(scope.value_state("module", "old"), ValueState::Off);
        assert_eq!(scope.value_state("module", "net"), ValueState::Hide);
        assert_eq!(scope.value_state(SOURCE_COLUMN, "worker.log"), ValueState::Hide);
        assert_eq!(scope.value_state(SOURCE_COLUMN, "x.log"), ValueState::Off);
    }

    /// The key says which lines a test keeps: what the Index Cache and the
    /// Live files compare to know a Scope changed.
    #[test]
    fn a_tests_key_tells_scopes_that_keep_other_lines_apart() {
        let mut hide = Scope::default();
        hide.set_value("module", "chatty", ValueState::Hide);
        let mut other = Scope::default();
        other.set_value("module", "net", ValueState::Hide);
        assert_eq!(Scope::default().compile().key(), "");
        assert_ne!(hide.compile().key(), "");
        assert_ne!(hide.compile().key(), other.compile().key());
        assert_eq!(hide.compile().key(), hide.clone().compile().key());
        // Off keeps every line, as an empty Scope does.
        let mut off = hide.clone();
        off.show_all();
        assert_eq!(off.compile().key(), "");
        assert!(!hide.compile().keeps_all() && off.compile().keeps_all());
    }

    fn keeper(scope: &Scope) -> LineKeeper {
        LineKeeper::new(Arc::new(scope.compile()), None, Arc::default(), true)
    }

    fn stream() -> Vec<String> {
        [
            "banner",
            "2026-12-08 10:00:01.000 [INFO] [chatty] noise",
            "    at A.b",
            "2026-12-08 10:00:02.000 [INFO] [net] hello",
            "    at C.d",
            "2026-12-08 10:00:03.000 [INFO] [chatty] more noise",
            "2026-12-08 10:00:04.000 [INFO] [db] bye",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect()
    }

    #[test]
    fn a_stream_drops_lines_before_they_are_stored() {
        let mut scope = Scope::default();
        scope.set_value("module", "chatty", ValueState::Hide);
        let lines = stream();
        let lens: Vec<u32> = lines.iter().map(|l| l.len() as u32 + 1).collect();
        let mut keeper = keeper(&scope);
        let kept = keeper.filter(lines.clone(), &lens);
        assert_eq!(kept.lines, [lines[0].clone(), lines[3].clone(), lines[4].clone(), lines[6].clone()]);
        assert_eq!(kept.dropped, 3);
        assert_eq!(keeper.dropped(), 3);
        // Every byte is accounted for: dropped lines count to the line before.
        assert_eq!(u64::from(kept.lens.iter().sum::<u32>()) + kept.lead_bytes, u64::from(lens.iter().sum::<u32>()));
        assert_eq!(kept.lens[0], lens[0] + lens[1] + lens[2]);
        assert_eq!(kept.lens[2], lens[4] + lens[5]);
    }

    /// The same lines in any split into batches: a group cut between two
    /// batches is decided by its Parent Line in the first.
    #[test]
    fn a_stack_trace_cut_between_batches_is_kept_or_dropped_whole() {
        let mut scope = Scope::default();
        scope.set_value("module", "chatty", ValueState::Hide);
        let lines = stream();
        let whole = keeper(&scope).filter(lines.clone(), &[]).lines;
        for cut in 1..lines.len() {
            let mut k = keeper(&scope);
            let mut got = k.filter(lines[..cut].to_vec(), &[]).lines;
            got.extend(k.filter(lines[cut..].to_vec(), &[]).lines);
            assert_eq!(got, whole, "cut at {cut}");
        }
    }

    #[test]
    fn a_stream_with_no_times_is_judged_line_by_line() {
        let mut scope = Scope::default();
        scope.add_hidden_custom("message", "noise");
        let lines: Vec<String> = ["noise one", "keep two", "a noise three", "keep four"].iter().map(|s| s.to_string()).collect();
        let kept = keeper(&scope).filter(lines.clone(), &[]);
        assert_eq!(kept.lines, vec![lines[1].clone(), lines[3].clone()]);
        assert_eq!(kept.dropped, 2);
    }

    #[test]
    fn a_stream_keeps_everything_with_an_empty_scope() {
        let lines = stream();
        let mut k = keeper(&Scope::default());
        assert!(k.keeps_all());
        let kept = k.filter(lines.clone(), &[]);
        assert_eq!((kept.lines, kept.dropped), (lines, 0));
    }

    /// Narrowing held lines gives the rows a scoped read of the same text keeps.
    #[test]
    fn narrowing_held_rows_matches_reading_them_under_the_scope() {
        use crate::index::BytesSource;
        use crate::index::indexing::{IndexOptions, index_all};
        let text = stream().join("\n") + "\n";
        let mut scope = Scope::default();
        scope.set_value("module", "chatty", ValueState::Hide);
        let rows = crate::space_view::ParsedFile::from_text(&text);
        let entries: Vec<LogEntry> = (0..rows.len()).map(|r| (*rows.entry(r).unwrap()).clone()).collect();
        let index = crate::filter_index::FilterIndex::build(&entries);
        let narrowed: Vec<usize> = scope.kept_rows(&index.read(), &entries).iter().collect();
        let options = IndexOptions { scope: Arc::new(scope.compile()), ..IndexOptions::default() };
        let (data, _) = index_all(&BytesSource::new(text.into_bytes()), &options);
        let numbers: Vec<usize> = (0..data.file.len()).map(|r| data.file.file_line(r) as usize - 1).collect();
        assert_eq!(narrowed, numbers);
        assert_eq!(narrowed, vec![0, 3, 4, 6]);
        // Off or empty: every row.
        scope.show_all();
        assert_eq!(scope.kept_rows(&index.read(), &entries).len(), entries.len());
    }

    #[test]
    fn the_hint_names_only_the_kinds_of_source_the_space_has() {
        use SourceKind::*;
        assert_eq!(scope_hint(&[LocalFile, RemoteFile, LocalLiveFile, ArchiveFile]), "");
        assert_eq!(scope_hint(&[Logcat]), "Lines outside the Scope are lost: Logcat only gets new lines.");
        assert_eq!(scope_hint(&[LocalFile, Logcat]), "Lines outside the Scope are lost: Logcat only gets new lines.");
        assert_eq!(scope_hint(&[RemoteCommand]), "Lines outside the Scope are lost: Commands only get new lines.");
        assert_eq!(
            scope_hint(&[LocalFile, RemoteFile, Logcat, RemoteCommand, TerminalLogSpace, BrowserConsole]),
            "Lines outside the Scope are lost: Logcat, commands, terminals and browser consoles only get new lines."
        );
        assert!(!SourceKind::Logcat.is_rereadable() && SourceKind::RemoteFile.is_rereadable());
    }
}

/// The Scope a new Log Space reading with `key` starts on: the ★ Saved Scope of the format, else none.
pub fn starting(key: &crate::hl_template::FormatKey) -> Scope {
    crate::saved_scope_store::with(|s| s.default_scope(key).map(|d| d.scope.clone())).unwrap_or_default()
}
