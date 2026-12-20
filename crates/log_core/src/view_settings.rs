//! View Settings Text: how a Log Space is looked at (Scope, Filter and Time
//! Range, Search, Highlight Rules, hidden columns), written as a short TOML
//! text that can be pasted into a chat and onto a colleague's Log Space.
//!
//! This module is pure: it writes the text ([`ViewSettings::to_text`]), reads
//! it with every limit of ADR-0043 ([`from_text`]) and works out what a paste
//! would change ([`plan`]). The sheet, the Undo step and the MCP tools in
//! `log_nsh` all go through the same `plan`, so what the receiver is shown is
//! what is applied.
//!
//! The text is data. It is read into fixed structs; a key this version does
//! not know is listed in [`ViewSettings::unknown`] and never acted on; no key
//! names a file, a Device, a command or a setting.

use crate::filter::{ColumnCondition, ColumnFilter, FilterState, TimeRange, ValueState};
use crate::unicode_text::fold;
use serde::Serialize;
use std::collections::HashSet;
use toml::{Table, Value};

/// The version of the text this build writes and the newest it reads.
pub const VERSION: u32 = 1;

/// Largest text read: 64 KiB.
pub const MAX_BYTES: usize = 64 * 1024;
/// Most columns one part may name.
pub const MAX_COLUMNS: usize = 64;
/// Most values (all four keys together) one column may hold.
pub const MAX_VALUES: usize = 500;
/// Most Highlight Rules.
pub const MAX_RULES: usize = 200;
/// Longest string of the text, in characters.
pub const MAX_STRING: usize = 1_000;
/// Longest Search text, in characters.
pub const MAX_SEARCH: usize = 4_000;
/// Above this many characters the Copy sheet says the text is long for chat.
pub const CHAT_WARN: usize = 4_000;
/// A clipboard longer than this is never taken for View Settings Text by ⌘V
/// (so a huge paste is not even cleaned); a text between this and
/// [`MAX_BYTES`] is refused with the limit named.
const RECOGNISE_BYTES: usize = 1 << 20;

/// `RegexBuilder::size_limit` of a pasted regex: Search's own.
pub const REGEX_SIZE_LIMIT: usize = 1 << 20;
/// `RegexBuilder::dfa_size_limit` of a pasted regex: Search's own.
pub const REGEX_DFA_LIMIT: usize = 4 << 20;

// ─── Parts ───────────────────────────────────────────────────────────────────

/// One part of a View Settings Text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Scope,
    Filter,
    Search,
    Highlights,
    Columns,
}

impl Part {
    /// Every part, in the order the text writes them.
    pub const ALL: [Part; 5] = [Part::Scope, Part::Filter, Part::Search, Part::Highlights, Part::Columns];

    /// The table name in the text (`filter`).
    pub const fn name(self) -> &'static str {
        match self {
            Part::Scope => "scope",
            Part::Filter => "filter",
            Part::Search => "search",
            Part::Highlights => "highlights",
            Part::Columns => "columns",
        }
    }

    /// The name in a sentence (`Highlights`).
    pub const fn label(self) -> &'static str {
        match self {
            Part::Scope => "Scope",
            Part::Filter => "Filter",
            Part::Search => "Search",
            Part::Highlights => "Highlights",
            Part::Columns => "Columns",
        }
    }

    pub fn from_name(name: &str) -> Option<Part> {
        Part::ALL.into_iter().find(|p| p.name() == name)
    }
}

/// How a pasted part meets the receiver's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// The part of the view becomes the pasted one.
    Replace,
    /// The pasted part joins the view's.
    Add,
}

impl Mode {
    /// The default of each part: Scope, Highlights and Columns join (what the
    /// receiver curated stays); Filter replaces (it is one situation, two
    /// ANDed rarely list anything); Search has only one expression.
    pub const fn default_for(part: Part) -> Mode {
        match part {
            Part::Filter | Part::Search => Mode::Replace,
            Part::Scope | Part::Highlights | Part::Columns => Mode::Add,
        }
    }

    /// Whether `part` offers this mode (Search has Replace only).
    pub const fn allowed_for(self, part: Part) -> bool {
        !matches!((part, self), (Part::Search, Mode::Add))
    }

    pub fn from_name(name: &str) -> Option<Mode> {
        match name {
            "replace" => Some(Mode::Replace),
            "add" => Some(Mode::Add),
            _ => None,
        }
    }
}

/// A part to apply and how.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub part: Part,
    pub mode: Mode,
}

/// A part of the text per column: its conditions as the text writes them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ColumnConds {
    /// The Column Header name (`LEVEL`).
    pub column: String,
    /// Filter Values shown, as written (any case).
    pub show: Vec<String>,
    pub hide: Vec<String>,
    /// Custom Values: shown rows contain one of these.
    pub show_contains: Vec<String>,
    pub hide_contains: Vec<String>,
}

impl ColumnConds {
    pub fn is_empty(&self) -> bool {
        self.show.is_empty() && self.hide.is_empty() && self.show_contains.is_empty() && self.hide_contains.is_empty()
    }

    fn value_count(&self) -> usize {
        self.show.len() + self.hide.len() + self.show_contains.len() + self.hide_contains.len()
    }

    /// The conditions of a Filter column, written under `header`. Off values
    /// are not part of a `ColumnFilter`, so they are not written. `display`
    /// turns a folded Filter Value into the text the log shows.
    pub fn from_filter(header: &str, cf: &ColumnFilter, display: &dyn Fn(&str) -> String) -> Self {
        Self {
            column: header.to_string(),
            show: cf.condition.values.iter().map(|v| display(v)).collect(),
            hide: cf.hidden.iter().map(|v| display(v)).collect(),
            show_contains: cf.condition.custom.clone(),
            hide_contains: cf.hidden_custom.clone(),
        }
    }

    /// The same conditions as a Filter column of `key` (values folded, both
    /// lists without repeats). A value in both `show` and `hide` hides.
    pub fn to_filter(&self, key: &str) -> ColumnFilter {
        let mut cf = ColumnFilter {
            condition: ColumnCondition { column: key.to_string(), ..ColumnCondition::default() },
            ..ColumnFilter::default()
        };
        for v in &self.hide {
            push_folded(&mut cf.hidden, v);
        }
        for v in &self.show {
            let f = fold(v);
            if !cf.hidden.contains(&f) {
                push_folded(&mut cf.condition.values, v);
            }
        }
        for c in &self.hide_contains {
            push_custom(&mut cf.hidden_custom, &[], c);
        }
        for c in &self.show_contains {
            push_custom(&mut cf.condition.custom, &cf.hidden_custom, c);
        }
        cf
    }
}

fn push_folded(list: &mut Vec<String>, value: &str) {
    let f = fold(value);
    if !list.contains(&f) {
        list.push(f);
    }
}

/// Adds a Custom Value (trimmed) unless blank or already in `list` or
/// `other` (compared folded).
fn push_custom(list: &mut Vec<String>, other: &[String], text: &str) {
    let text = text.trim();
    if text.is_empty() {
        return;
    }
    let f = fold(text);
    if list.iter().chain(other).any(|c| fold(c) == f) {
        return;
    }
    list.push(text.to_string());
}

/// The Filter part: conditions per column and the Time Range as typed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct FilterPart {
    pub columns: Vec<ColumnConds>,
    pub time_from: String,
    pub time_to: String,
}

impl FilterPart {
    /// The part of a Filter. `header_of` gives a column key's Column Header
    /// name; `display` a folded Filter Value as the log shows it.
    pub fn from_state(state: &FilterState, header_of: &dyn Fn(&str) -> String, display: &dyn Fn(&str, &str) -> String) -> Self {
        let columns = state
            .columns
            .iter()
            .filter(|c| c.is_active())
            .map(|c| {
                let key = c.condition.column.as_str();
                ColumnConds::from_filter(&header_of(key), c, &|v| display(key, v))
            })
            .collect();
        Self { columns, time_from: state.time_range.from.clone(), time_to: state.time_range.to.clone() }
    }

    pub fn is_empty(&self) -> bool {
        self.columns.iter().all(ColumnConds::is_empty) && self.time_from.trim().is_empty() && self.time_to.trim().is_empty()
    }
}

/// The Search part.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct SearchPart {
    pub text: String,
    /// The Regex Switch.
    pub regex: bool,
    /// Phrase → `#RRGGBB`, only the Phrases whose color the user chose.
    pub colors: Vec<(String, String)>,
}

/// The Highlights part.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct HighlightsPart {
    /// The Highlight Template the list follows (information only).
    pub template: Option<String>,
    /// One rule a line, `<color> <condition>`; a switched-off rule starts
    /// with `off `.
    pub rules: Vec<String>,
}

/// A View Settings Text as a model.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ViewSettings {
    pub version: u32,
    /// The Log Format name of the view it was made from (information only).
    pub format: String,
    pub scope: Option<Vec<ColumnConds>>,
    pub filter: Option<FilterPart>,
    pub search: Option<SearchPart>,
    pub highlights: Option<HighlightsPart>,
    /// Column Header names switched off.
    pub columns: Option<Vec<String>>,
    /// Tables and keys this version does not know, as `[run]`, `[search] foo`.
    pub unknown: Vec<String>,
}

impl ViewSettings {
    pub fn new(format: &str) -> Self {
        Self { version: VERSION, format: format.to_string(), ..Self::default() }
    }

    /// Whether `part` is there and holds something.
    pub fn has(&self, part: Part) -> bool {
        match part {
            Part::Scope => self.scope.as_ref().is_some_and(|c| c.iter().any(|c| !c.is_empty())),
            Part::Filter => self.filter.as_ref().is_some_and(|f| !f.is_empty()),
            Part::Search => self.search.as_ref().is_some_and(|s| !s.text.trim().is_empty()),
            Part::Highlights => self.highlights.as_ref().is_some_and(|h| !h.rules.is_empty()),
            Part::Columns => self.columns.as_ref().is_some_and(|c| !c.is_empty()),
        }
    }

    /// The parts that are there and hold something, in text order.
    pub fn present(&self) -> Vec<Part> {
        Part::ALL.into_iter().filter(|p| self.has(*p)).collect()
    }

    /// The text of the ticked parts (`only`) that are not empty.
    /// SOURCE conditions are the caller's to leave out: they are never given.
    pub fn to_text(&self, only: &[Part]) -> String {
        let parts: Vec<Part> = Part::ALL.into_iter().filter(|p| only.contains(p) && self.has(*p)).collect();
        let mut out = String::from("# log_gpui view settings · paste with ⌘V on a Log Space\n[view]\n");
        out.push_str(&format!("version = {}\n", self.version.max(1)));
        out.push_str(&format!("format = {}\n", toml_str(&self.format)));
        let names: Vec<String> = parts.iter().map(|p| toml_str(p.name())).collect();
        out.push_str(&format!("parts = [{}]\n", names.join(", ")));
        for part in parts {
            out.push('\n');
            out.push_str(&format!("[{}]\n", part.name()));
            match part {
                Part::Scope => write_columns(&mut out, self.scope.as_deref().unwrap_or_default()),
                Part::Filter => {
                    let f = self.filter.clone().unwrap_or_default();
                    write_columns(&mut out, &f.columns);
                    if !f.time_from.trim().is_empty() {
                        out.push_str(&format!("time_from = {}\n", toml_str(f.time_from.trim())));
                    }
                    if !f.time_to.trim().is_empty() {
                        out.push_str(&format!("time_to = {}\n", toml_str(f.time_to.trim())));
                    }
                }
                Part::Search => {
                    let s = self.search.clone().unwrap_or_default();
                    out.push_str(&format!("text = {}\n", toml_str(&s.text)));
                    out.push_str(&format!("regex = {}\n", s.regex));
                    if !s.colors.is_empty() {
                        let pairs: Vec<String> = s.colors.iter().map(|(k, c)| format!("{} = {}", key(k), toml_str(c))).collect();
                        out.push_str(&format!("colors = {{ {} }}\n", pairs.join(", ")));
                    }
                }
                Part::Highlights => {
                    let h = self.highlights.clone().unwrap_or_default();
                    if let Some(t) = h.template.as_deref().filter(|t| !t.is_empty()) {
                        out.push_str(&format!("template = {}\n", toml_str(t)));
                    }
                    out.push_str("rules = [\n");
                    for r in &h.rules {
                        out.push_str(&format!("  {},\n", toml_str(r)));
                    }
                    out.push_str("]\n");
                }
                Part::Columns => {
                    let hidden = self.columns.clone().unwrap_or_default();
                    out.push_str(&format!("hidden = {}\n", string_array(&hidden)));
                }
            }
        }
        out
    }
}

fn write_columns(out: &mut String, columns: &[ColumnConds]) {
    for c in columns.iter().filter(|c| !c.is_empty()) {
        let k = key(&c.column);
        for (name, values) in [("show", &c.show), ("hide", &c.hide), ("show_contains", &c.show_contains), ("hide_contains", &c.hide_contains)] {
            if !values.is_empty() {
                out.push_str(&format!("{k}.{name} = {}\n", string_array(values)));
            }
        }
    }
}

/// A TOML key: bare when it can be, else a quoted string.
fn key(name: &str) -> String {
    if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        name.to_string()
    } else {
        toml_str(name)
    }
}

fn string_array(items: &[String]) -> String {
    format!("[{}]", items.iter().map(|s| toml_str(s)).collect::<Vec<_>>().join(", "))
}

/// A TOML basic string. Control, bidi-override and zero-width characters are
/// written as `\uXXXX` so the copied text shows them and a value cannot look
/// like another.
fn toml_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if is_spoofing(c) => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

// ─── Reading ─────────────────────────────────────────────────────────────────

/// Why a text was not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadError {
    /// Not a View Settings Text at all.
    NotViewSettings,
    /// It is one, but TOML cannot read it.
    Syntax { line: Option<usize>, message: String },
    /// `version` is higher than [`VERSION`].
    NewerVersion(i64),
    /// A limit was passed; the message names it.
    Limit(String),
    /// A value of the wrong kind, a NUL…
    Invalid(String),
}

impl ReadError {
    pub fn message(&self) -> String {
        match self {
            ReadError::NotViewSettings => "The clipboard holds no view settings".to_string(),
            ReadError::Syntax { line: Some(l), message } => format!("line {l}: {message}"),
            ReadError::Syntax { line: None, message } => message.clone(),
            ReadError::NewerVersion(_) => "Made by a newer version of the app".to_string(),
            ReadError::Limit(m) | ReadError::Invalid(m) => m.clone(),
        }
    }
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for ReadError {}

fn is_zero_width(c: char) -> bool {
    matches!(c, '\u{200B}'..='\u{200D}' | '\u{2060}' | '\u{FEFF}')
}

/// A character that can make a value look like another: a control character
/// (but not a plain tab or line break, which TOML strings escape anyway), a
/// bidi override or isolate, a zero-width character.
fn is_spoofing(c: char) -> bool {
    (c.is_control() && c != '\n' && c != '\r' && c != '\t') || matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}') || is_zero_width(c)
}

/// `text` as the sheet shows it: the characters of [`is_spoofing`] as
/// `\u{202E}`.
pub fn escape_display(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if is_spoofing(c) || (c.is_control() && c != '\n') {
            out.push_str(&format!("\\u{{{:04X}}}", c as u32));
        } else {
            out.push(c);
        }
    }
    out
}

/// Undoes what chat apps do to a pasted text: a quote mark (`> `) at the
/// start of every line, code fences, non-breaking spaces, zero-width
/// characters at the ends of lines, typographic quotes, blank lines around.
/// A zero-width character inside a value is kept (the sheet shows it escaped).
pub fn clean(text: &str) -> String {
    let mapped: String = text
        .chars()
        .map(|c| match c {
            '\u{00A0}' | '\u{2007}' | '\u{202F}' => ' ',
            '\u{201C}' | '\u{201D}' | '\u{201E}' | '\u{201F}' => '"',
            '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}' => '\'',
            c => c,
        })
        .collect();
    let mut lines: Vec<&str> = mapped.lines().map(|l| l.trim_matches(is_zero_width)).collect();
    let quoted = lines.iter().filter(|l| !l.trim().is_empty()).all(|l| l.trim_start().starts_with('>'))
        && lines.iter().any(|l| !l.trim().is_empty());
    let unquoted: Vec<String> = lines
        .drain(..)
        .map(|l| {
            if quoted {
                let rest = l.trim_start().strip_prefix('>').unwrap_or(l);
                rest.strip_prefix(' ').unwrap_or(rest).to_string()
            } else {
                l.to_string()
            }
        })
        .collect();
    let kept: Vec<&str> = unquoted
        .iter()
        .map(String::as_str)
        .filter(|l| {
            let t = l.trim_start();
            !(t.starts_with("```") || t.starts_with("~~~"))
        })
        .collect();
    let start = kept.iter().position(|l| !l.trim().is_empty()).unwrap_or(kept.len());
    let end = kept.iter().rposition(|l| !l.trim().is_empty()).map_or(start, |i| i + 1);
    kept[start..end].join("\n")
}

/// Whether `text` (a clipboard) looks like a View Settings Text: after
/// [`clean`] it has a `[view]` line and a `version` line. Cheap; says
/// nothing of whether it reads. ⌘V uses it to decide whether to open the
/// Paste sheet, so a mistake in the text is reported there with its line.
pub fn looks_like(text: &str) -> bool {
    if text.len() > RECOGNISE_BYTES || !text.contains("[view]") {
        return false;
    }
    let cleaned = clean(text);
    let mut in_view = false;
    let mut view = false;
    for l in cleaned.lines().map(str::trim) {
        if l == "[view]" {
            in_view = true;
            view = true;
        } else if l.starts_with('[') {
            in_view = false;
        } else if in_view && l.starts_with("version") {
            return view;
        }
    }
    false
}

/// Reads a View Settings Text: cleans it, checks the limits, parses it with
/// the fixed schema, collects what it does not know.
pub fn from_text(text: &str) -> Result<ViewSettings, ReadError> {
    if text.len() > MAX_BYTES {
        return Err(ReadError::Limit(format!(
            "The text is {} KiB; the limit is {} KiB",
            text.len().div_ceil(1024),
            MAX_BYTES / 1024
        )));
    }
    if text.contains('\0') {
        return Err(ReadError::Invalid("The text holds a NUL character".to_string()));
    }
    let cleaned = clean(text);
    let table: Table = match cleaned.parse::<Table>() {
        Ok(t) => t,
        Err(e) => {
            if !looks_like(text) {
                return Err(ReadError::NotViewSettings);
            }
            let line = e.span().map(|s| cleaned[..s.start.min(cleaned.len())].matches('\n').count() + 1);
            return Err(ReadError::Syntax { line, message: e.message().to_string() });
        }
    };
    let Some(view) = table.get("view").and_then(Value::as_table) else { return Err(ReadError::NotViewSettings) };
    let Some(version) = view.get("version") else { return Err(ReadError::NotViewSettings) };
    let Some(version) = version.as_integer() else { return Err(ReadError::Invalid("[view] version: expected a whole number".to_string())) };
    if version > i64::from(VERSION) {
        return Err(ReadError::NewerVersion(version));
    }
    if version < 1 {
        return Err(ReadError::Invalid("[view] version: expected 1 or higher".to_string()));
    }
    let mut vs = ViewSettings { version: version as u32, ..ViewSettings::default() };
    for (k, v) in view {
        match k.as_str() {
            "version" | "parts" => {}
            "format" => vs.format = string(v, "[view] format", MAX_STRING)?,
            _ => vs.unknown.push(format!("[view] {k}")),
        }
    }
    for (name, value) in &table {
        match name.as_str() {
            "view" => {}
            "scope" => vs.scope = Some(read_columns(value, "scope", None, &mut vs.unknown)?),
            "filter" => {
                let mut part = FilterPart::default();
                part.columns = read_columns(value, "filter", Some((&mut part.time_from, &mut part.time_to)), &mut vs.unknown)?;
                vs.filter = Some(part);
            }
            "search" => vs.search = Some(read_search(value, &mut vs.unknown)?),
            "highlights" => vs.highlights = Some(read_highlights(value, &mut vs.unknown)?),
            "columns" => vs.columns = Some(read_hidden(value, &mut vs.unknown)?),
            other => vs.unknown.push(format!("[{other}]")),
        }
    }
    Ok(vs)
}

fn string(v: &Value, path: &str, max: usize) -> Result<String, ReadError> {
    let Some(s) = v.as_str() else { return Err(ReadError::Invalid(format!("{path}: expected a string"))) };
    if s.chars().count() > max {
        return Err(ReadError::Limit(format!("{path}: longer than {max} characters")));
    }
    Ok(s.to_string())
}

fn string_list(v: &Value, path: &str) -> Result<Vec<String>, ReadError> {
    let Some(a) = v.as_array() else { return Err(ReadError::Invalid(format!("{path}: expected a list of strings"))) };
    a.iter().map(|x| string(x, path, MAX_STRING)).collect()
}

fn read_columns(
    value: &Value,
    part: &str,
    mut time: Option<(&mut String, &mut String)>,
    unknown: &mut Vec<String>,
) -> Result<Vec<ColumnConds>, ReadError> {
    let Some(t) = value.as_table() else { return Err(ReadError::Invalid(format!("[{part}]: expected a table"))) };
    let mut out = Vec::new();
    for (name, v) in t {
        if let (Some((from, to)), "time_from" | "time_to") = (time.as_mut(), name.as_str()) {
            let s = string(v, &format!("[{part}] {name}"), MAX_STRING)?;
            if name == "time_from" {
                **from = s;
            } else {
                **to = s;
            }
            continue;
        }
        let Some(ct) = v.as_table() else {
            unknown.push(format!("[{part}] {name}"));
            continue;
        };
        let mut c = ColumnConds { column: name.clone(), ..ColumnConds::default() };
        for (k, kv) in ct {
            let path = format!("[{part}] {name}.{k}");
            match k.as_str() {
                "show" => c.show = string_list(kv, &path)?,
                "hide" => c.hide = string_list(kv, &path)?,
                "show_contains" => c.show_contains = string_list(kv, &path)?,
                "hide_contains" => c.hide_contains = string_list(kv, &path)?,
                _ => unknown.push(path),
            }
        }
        if c.value_count() > MAX_VALUES {
            return Err(ReadError::Limit(format!("[{part}] {name}: more than {MAX_VALUES} values")));
        }
        out.push(c);
    }
    if out.len() > MAX_COLUMNS {
        return Err(ReadError::Limit(format!("[{part}]: more than {MAX_COLUMNS} columns")));
    }
    Ok(out)
}

fn read_search(value: &Value, unknown: &mut Vec<String>) -> Result<SearchPart, ReadError> {
    let Some(t) = value.as_table() else { return Err(ReadError::Invalid("[search]: expected a table".to_string())) };
    let mut s = SearchPart::default();
    for (k, v) in t {
        match k.as_str() {
            "text" => s.text = string(v, "[search] text", MAX_SEARCH)?,
            "regex" => s.regex = v.as_bool().ok_or_else(|| ReadError::Invalid("[search] regex: expected true or false".to_string()))?,
            "colors" => {
                let Some(ct) = v.as_table() else { return Err(ReadError::Invalid("[search] colors: expected a table".to_string())) };
                for (phrase, color) in ct {
                    s.colors.push((phrase.clone(), string(color, &format!("[search] colors.{phrase}"), MAX_STRING)?));
                }
                if s.colors.len() > MAX_COLUMNS {
                    return Err(ReadError::Limit(format!("[search] colors: more than {MAX_COLUMNS} Phrases")));
                }
            }
            _ => unknown.push(format!("[search] {k}")),
        }
    }
    Ok(s)
}

fn read_highlights(value: &Value, unknown: &mut Vec<String>) -> Result<HighlightsPart, ReadError> {
    let Some(t) = value.as_table() else { return Err(ReadError::Invalid("[highlights]: expected a table".to_string())) };
    let mut h = HighlightsPart::default();
    for (k, v) in t {
        match k.as_str() {
            "template" => h.template = Some(string(v, "[highlights] template", MAX_STRING)?),
            "rules" => {
                h.rules = string_list(v, "[highlights] rules")?;
                if h.rules.len() > MAX_RULES {
                    return Err(ReadError::Limit(format!("[highlights] rules: more than {MAX_RULES} rules")));
                }
            }
            _ => unknown.push(format!("[highlights] {k}")),
        }
    }
    Ok(h)
}

fn read_hidden(value: &Value, unknown: &mut Vec<String>) -> Result<Vec<String>, ReadError> {
    let Some(t) = value.as_table() else { return Err(ReadError::Invalid("[columns]: expected a table".to_string())) };
    let mut hidden = Vec::new();
    for (k, v) in t {
        match k.as_str() {
            "hidden" => hidden = string_list(v, "[columns] hidden")?,
            _ => unknown.push(format!("[columns] {k}")),
        }
    }
    if hidden.len() > MAX_COLUMNS {
        return Err(ReadError::Limit(format!("[columns] hidden: more than {MAX_COLUMNS} columns")));
    }
    Ok(hidden)
}

// ─── Planning a paste ────────────────────────────────────────────────────────

/// A column of the view a text is pasted onto.
#[derive(Debug, Clone, Default)]
pub struct ColumnInfo {
    /// The column key (`level`), as Filter and Highlight Rules name it.
    pub key: String,
    /// The Column Header name (`LEVEL`).
    pub header: String,
    /// Whether it lists Filter Values (not above 1,000 distinct values).
    pub filterable: bool,
    /// The Filter Values the log holds so far, folded (to say "not seen yet").
    pub known: HashSet<String>,
    /// Whether the column can be switched off (TIMESTAMP and MESSAGE cannot).
    pub can_hide: bool,
}

/// What reading a typed time bound says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeCheck {
    Ok,
    /// Readable, counted back from the newest line (`-15m`).
    Relative,
    Unreadable,
}

/// A Highlight Template of the view's Log Format.
#[derive(Debug, Clone)]
pub struct TemplateInfo {
    pub name: String,
    /// Its rules as lines (`<color> <condition>`).
    pub rules: Vec<String>,
}

/// The view a text is pasted onto, as it is now.
#[derive(Debug, Clone)]
pub struct Current<'a> {
    /// The Log Format name of the view.
    pub format: &'a str,
    /// The Scope's columns, the SOURCE conditions left out (the ticks of the
    /// Sources stay as they are, whatever a paste does).
    pub scope: &'a [ColumnFilter],
    /// The columns a Scope can hold: the Filter's, and MESSAGE (typed texts only).
    pub scope_columns: &'a [ColumnInfo],
    pub filter: &'a FilterState,
    pub search_text: &'a str,
    pub search_regex: bool,
    /// The Highlight Rules as lines, `off ` in front of a switched-off one.
    pub highlight_rules: &'a [String],
    /// The Template the list follows now.
    pub followed_template: Option<&'a str>,
    /// The view's Log Format's Templates.
    pub templates: &'a [TemplateInfo],
    /// Column Header names switched off.
    pub hidden_columns: &'a [String],
    /// The Filter's columns (their values, for Scope and Filter).
    pub columns: &'a [ColumnInfo],
    /// The columns the view draws (those Columns lists), for the Columns
    /// part: only `header` and `can_hide` count.
    pub view_columns: &'a [ColumnInfo],
}

/// What the plan asks of the app.
pub struct Env<'a> {
    /// Reads a typed time bound against the log's time forms.
    pub check_time: &'a dyn Fn(&str) -> TimeCheck,
    /// Whether the Highlight Rule line (`color condition`, no `off`) reads
    /// against the view's columns; the error when it does not.
    pub check_rule: &'a dyn Fn(&str) -> Result<(), String>,
    /// A folded Filter Value of a column key as the log shows it.
    pub display: &'a dyn Fn(&str, &str) -> String,
}

/// Whether the list follows a Template after the paste.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TemplateLink {
    /// The same rules as the Template: follow it.
    Follow(String),
    /// The Log Space's own list (●); `suggest` pre-fills "Save as new template".
    Own { suggest: Option<String> },
}

/// What a part becomes.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PartResult {
    /// Nothing to apply (the part was skipped, or changes nothing).
    None,
    /// The Scope's columns in full.
    Scope { columns: Vec<ColumnFilter> },
    /// The Filter in full, Time Range included.
    Filter { filter: FilterState },
    Search {
        text: String,
        regex: bool,
        /// Phrase colors the paste sets (`#RRGGBB`).
        colors: Vec<(String, String)>,
    },
    Highlights {
        /// The valid pasted rules in order, `off ` in front of a switched-off one.
        pasted: Vec<String>,
        /// The list after the paste (what `Add` or `Replace` gives).
        result: Vec<String>,
        link: TemplateLink,
    },
    /// The Column Header names switched off after the paste.
    Columns { hidden: Vec<String> },
}

/// One ticked part, planned.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PartPlan {
    pub part: Part,
    pub mode: Mode,
    /// What changes, before → after, one line each.
    pub changes: Vec<String>,
    /// What is left out and why (`column `PID` — not in this log`).
    pub skipped: Vec<String>,
    /// Things to know: not seen yet, a state that flips, a relative time, a Template.
    pub notes: Vec<String>,
    pub result: PartResult,
}

impl PartPlan {
    fn new(part: Part, mode: Mode) -> Self {
        Self { part, mode, changes: Vec::new(), skipped: Vec::new(), notes: Vec::new(), result: PartResult::None }
    }

    /// Whether applying it changes the view.
    pub fn changes_view(&self) -> bool {
        !matches!(self.result, PartResult::None) && !self.changes.is_empty()
    }
}

/// What pasting a text would do.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Plan {
    /// "Made for X; this Log Space reads with Y" when the Log Formats differ.
    pub format_note: Option<String>,
    pub parts: Vec<PartPlan>,
    /// Tables and keys this version does not know.
    pub not_understood: Vec<String>,
}

impl Plan {
    pub fn part(&self, part: Part) -> Option<&PartPlan> {
        self.parts.iter().find(|p| p.part == part)
    }

    /// How many items were left out, over all parts.
    pub fn skipped_count(&self) -> usize {
        self.parts.iter().map(|p| p.skipped.len()).sum()
    }

    /// Whether any part changes the view.
    pub fn changes_view(&self) -> bool {
        self.parts.iter().any(PartPlan::changes_view)
    }

    /// The plan as plain text: the sheet's content, and what MCP `dry_run`
    /// returns.
    pub fn report(&self) -> String {
        let mut out = String::new();
        if let Some(n) = &self.format_note {
            out.push_str(n);
            out.push('\n');
        }
        for p in &self.parts {
            out.push_str(&format!("{} ({})\n", p.part.label(), if p.mode == Mode::Add { "add" } else { "replace" }));
            for l in &p.changes {
                out.push_str(&format!("  {l}\n"));
            }
            for l in &p.notes {
                out.push_str(&format!("  {l}\n"));
            }
            for l in &p.skipped {
                out.push_str(&format!("  Skipped: {l}\n"));
            }
        }
        if !self.not_understood.is_empty() {
            let items: Vec<String> = self.not_understood.iter().map(|k| format!("`{}`", escape_display(k))).collect();
            out.push_str(&format!("Not understood: {}\n", items.join(", ")));
        }
        out
    }
}

/// The defaults of a pasted text: each present part, its default mode.
pub fn default_choices(pasted: &ViewSettings) -> Vec<Choice> {
    pasted.present().into_iter().map(|part| Choice { part, mode: Mode::default_for(part) }).collect()
}

/// Works out what pasting `pasted` onto `current` does, for each ticked part
/// in `choices` that the text holds. Pure: nothing is changed.
pub fn plan(current: &Current<'_>, pasted: &ViewSettings, choices: &[Choice], env: &Env<'_>) -> Plan {
    let format_note = (!pasted.format.is_empty() && !pasted.format.eq_ignore_ascii_case(current.format))
        .then(|| format!("Made for {}; this Log Space reads with {}", escape_display(&pasted.format), current.format));
    let mut parts = Vec::new();
    for part in Part::ALL {
        let Some(choice) = choices.iter().find(|c| c.part == part) else { continue };
        if !pasted.has(part) {
            continue;
        }
        let mode = if choice.mode.allowed_for(part) { choice.mode } else { Mode::Replace };
        parts.push(match part {
            Part::Scope => plan_scope(current, pasted, mode, env),
            Part::Filter => plan_filter(current, pasted, mode, env),
            Part::Search => plan_search(current, pasted, mode),
            Part::Highlights => plan_highlights(current, pasted, mode, env),
            Part::Columns => plan_columns_hidden(current, pasted, mode),
        });
    }
    Plan { format_note, parts, not_understood: pasted.unknown.clone() }
}

fn find_column<'a>(columns: &'a [ColumnInfo], name: &str) -> Option<&'a ColumnInfo> {
    let n = name.trim();
    columns.iter().find(|c| c.header.eq_ignore_ascii_case(n)).or_else(|| columns.iter().find(|c| c.key.eq_ignore_ascii_case(n)))
}

fn state_word(s: ValueState) -> &'static str {
    match s {
        ValueState::Off => "Off",
        ValueState::Show => "Show",
        ValueState::Hide => "Hide",
    }
}

/// A column's conditions in a few words: `show E, F · hide X`.
fn describe(cf: &ColumnFilter, display: &dyn Fn(&str) -> String) -> String {
    let mut parts = Vec::new();
    let list = |items: Vec<String>| items.join(", ");
    if !cf.condition.values.is_empty() {
        parts.push(format!("show {}", list(cf.condition.values.iter().map(|v| escape_display(&display(v))).collect())));
    }
    if !cf.condition.custom.is_empty() {
        parts.push(format!("show containing {}", list(cf.condition.custom.iter().map(|v| format!("“{}”", escape_display(v))).collect())));
    }
    if !cf.hidden.is_empty() {
        parts.push(format!("hide {}", list(cf.hidden.iter().map(|v| escape_display(&display(v))).collect())));
    }
    if !cf.hidden_custom.is_empty() {
        parts.push(format!("hide containing {}", list(cf.hidden_custom.iter().map(|v| format!("“{}”", escape_display(v))).collect())));
    }
    if parts.is_empty() { "nothing".to_string() } else { parts.join(" · ") }
}

/// `src`'s conditions joined into `dst`; a value `dst` has in another state
/// takes `src`'s and is listed in `conflicts`.
fn join_column(dst: &mut ColumnFilter, src: &ColumnFilter, header: &str, display: &dyn Fn(&str) -> String, conflicts: &mut Vec<String>) {
    for (values, to) in [(&src.condition.values, ValueState::Show), (&src.hidden, ValueState::Hide)] {
        for v in values {
            let was = dst.value_state(v);
            if was == to {
                continue;
            }
            dst.condition.values.retain(|x| x != v);
            dst.hidden.retain(|x| x != v);
            if was != ValueState::Off {
                conflicts.push(format!("{header} `{}`: {} → {}", escape_display(&display(v)), state_word(was), state_word(to)));
            }
            match to {
                ValueState::Show => dst.condition.values.push(v.clone()),
                ValueState::Hide => dst.hidden.push(v.clone()),
                ValueState::Off => {}
            }
        }
    }
    for (customs, to) in [(&src.condition.custom, ValueState::Show), (&src.hidden_custom, ValueState::Hide)] {
        for c in customs {
            let f = fold(c);
            let shown = dst.condition.custom.iter().position(|x| fold(x) == f);
            let hidden = dst.hidden_custom.iter().position(|x| fold(x) == f);
            let was = match (shown, hidden) {
                (Some(_), _) => ValueState::Show,
                (_, Some(_)) => ValueState::Hide,
                _ => ValueState::Off,
            };
            if was == to {
                continue;
            }
            if let Some(i) = shown {
                dst.condition.custom.remove(i);
            }
            if let Some(i) = hidden {
                dst.hidden_custom.remove(i);
            }
            if was != ValueState::Off {
                conflicts.push(format!("{header} “{}”: {} → {}", escape_display(c), state_word(was), state_word(to)));
            }
            match to {
                ValueState::Show => dst.condition.custom.push(c.clone()),
                ValueState::Hide => dst.hidden_custom.push(c.clone()),
                ValueState::Off => {}
            }
        }
    }
}

/// The columns of Scope or Filter after pasting `pasted` with `mode`.
fn plan_conditions(
    label: &str,
    pasted: &[ColumnConds],
    current: &[ColumnFilter],
    mode: Mode,
    cols: &[ColumnInfo],
    env: &Env<'_>,
    pp: &mut PartPlan,
) -> Vec<ColumnFilter> {
    // The pasted columns that exist, by key, each joined with a repeat of it.
    let mut resolved: Vec<(&ColumnInfo, ColumnFilter)> = Vec::new();
    let mut conflicts = Vec::new();
    for c in pasted.iter().filter(|c| !c.is_empty()) {
        let Some(info) = find_column(cols, &c.column) else {
            pp.skipped.push(format!("column `{}` — not in this log", escape_display(&c.column)));
            continue;
        };
        let mut cf = c.to_filter(&info.key);
        let display = |v: &str| (env.display)(&info.key, v);
        if !info.filterable && (!cf.condition.values.is_empty() || !cf.hidden.is_empty()) {
            let n = cf.condition.values.len() + cf.hidden.len();
            pp.skipped.push(format!("column `{}` — too many values ({n} listed)", info.header));
            cf.condition.values.clear();
            cf.hidden.clear();
        } else if info.filterable {
            for v in cf.condition.values.iter().chain(&cf.hidden) {
                if !info.known.contains(v) {
                    pp.notes.push(format!("{} `{}` — not seen yet", info.header, escape_display(&display(v))));
                }
            }
        }
        if !cf.is_active() {
            continue;
        }
        match resolved.iter_mut().find(|(i, _)| i.key == info.key) {
            Some((_, existing)) => join_column(existing, &cf, &info.header, &display, &mut conflicts),
            None => resolved.push((info, cf)),
        }
    }
    let header_of = |key: &str| cols.iter().find(|c| c.key == key).map_or_else(|| key.to_string(), |c| c.header.clone());
    let display_of = |key: &str| {
        let key = key.to_string();
        move |v: &str| (env.display)(&key, v)
    };
    let mut result: Vec<ColumnFilter> = match mode {
        Mode::Replace => Vec::new(),
        Mode::Add => current.to_vec(),
    };
    for (info, cf) in &resolved {
        let before = current.iter().find(|c| c.condition.column == info.key);
        let display = display_of(&info.key);
        let before_text = before.map_or_else(|| "nothing".to_string(), |b| describe(b, &display));
        match result.iter_mut().find(|c| c.condition.column == info.key) {
            Some(dst) => join_column(dst, cf, &info.header, &display, &mut conflicts),
            None => result.push(cf.clone()),
        }
        let after = result.iter().find(|c| c.condition.column == info.key).expect("just set");
        let after_text = describe(after, &display);
        if after_text != before_text {
            pp.changes.push(format!("{label} · {}: {after_text} (now: {before_text})", info.header));
        }
    }
    if mode == Mode::Replace {
        for b in current.iter().filter(|b| b.is_active() && !result.iter().any(|r| r.condition.column == b.condition.column)) {
            let display = display_of(&b.condition.column);
            pp.changes.push(format!("{label} · {}: nothing (now: {})", header_of(&b.condition.column), describe(b, &display)));
        }
    }
    pp.notes.extend(conflicts);
    result.retain(ColumnFilter::is_active);
    result
}

fn plan_scope(current: &Current<'_>, pasted: &ViewSettings, mode: Mode, env: &Env<'_>) -> PartPlan {
    let mut pp = PartPlan::new(Part::Scope, mode);
    let cols = plan_conditions("Scope", pasted.scope.as_deref().unwrap_or_default(), current.scope, mode, current.scope_columns, env, &mut pp);
    pp.result = PartResult::Scope { columns: cols };
    pp
}

fn plan_filter(current: &Current<'_>, pasted: &ViewSettings, mode: Mode, env: &Env<'_>) -> PartPlan {
    let mut pp = PartPlan::new(Part::Filter, mode);
    let part = pasted.filter.clone().unwrap_or_default();
    let columns = plan_conditions("Filter", &part.columns, &current.filter.columns, mode, current.columns, env, &mut pp);
    let mut range = match mode {
        Mode::Replace => TimeRange::default(),
        Mode::Add => current.filter.time_range.clone(),
    };
    for (name, typed, slot) in [("time_from", part.time_from.trim(), &mut range.from), ("time_to", part.time_to.trim(), &mut range.to)] {
        if typed.is_empty() {
            continue;
        }
        match (env.check_time)(typed) {
            TimeCheck::Ok => *slot = typed.to_string(),
            TimeCheck::Relative => {
                *slot = typed.to_string();
                pp.notes.push(format!("{name} `{}` is relative to the newest line here", escape_display(typed)));
            }
            TimeCheck::Unreadable => pp.skipped.push(format!("{name} `{}` — not a time this log reads", escape_display(typed))),
        }
    }
    let now = &current.filter.time_range;
    if range != *now {
        let show = |r: &TimeRange| match (r.from.trim(), r.to.trim()) {
            ("", "") => "none".to_string(),
            (f, "") => format!("from {f}"),
            ("", t) => format!("to {t}"),
            (f, t) => format!("{f} – {t}"),
        };
        pp.changes.push(format!("Filter · Time Range: {} (now: {})", show(&range), show(now)));
    }
    let mut filter = current.filter.clone();
    filter.columns = columns;
    filter.time_range = range;
    filter.paused = false;
    pp.result = PartResult::Filter { filter };
    pp
}

fn plan_search(current: &Current<'_>, pasted: &ViewSettings, _mode: Mode) -> PartPlan {
    let mut pp = PartPlan::new(Part::Search, Mode::Replace);
    let s = pasted.search.clone().unwrap_or_default();
    let text = s.text.trim().to_string();
    let mut phrases: Vec<String> = Vec::new();
    if s.regex {
        if let Err(e) = regex::RegexBuilder::new(&text)
            .case_insensitive(true)
            .size_limit(REGEX_SIZE_LIMIT)
            .dfa_size_limit(REGEX_DFA_LIMIT)
            .build()
        {
            pp.skipped.push(format!("the Search — the regex does not compile: {}", first_line(&e.to_string())));
            return pp;
        }
    } else {
        match crate::search_expr::parse(&text) {
            Ok(Some(expr)) => {
                let m = crate::search_expr::Matcher::compile(&expr);
                phrases = m.phrase_keys().into_iter().map(str::to_string).collect();
            }
            Ok(None) => return pp,
            Err(e) => {
                pp.skipped.push(format!("the Search — {}", e.message()));
                return pp;
            }
        }
    }
    let mut colors = Vec::new();
    for (phrase, color) in &s.colors {
        if !is_hex_color(color) {
            pp.skipped.push(format!("color of `{}` — `{}` is not #RRGGBB", escape_display(phrase), escape_display(color)));
        } else if phrases.iter().any(|p| *p == fold(phrase)) {
            colors.push((fold(phrase), color.to_ascii_uppercase()));
            pp.notes.push(format!("`{}` takes the color {}", escape_display(phrase), color.to_ascii_uppercase()));
        }
    }
    let kind = |regex: bool| if regex { " (regex)" } else { "" };
    let now = if current.search_text.trim().is_empty() { "nothing".to_string() } else { format!("`{}`{}", escape_display(current.search_text), kind(current.search_regex)) };
    let after = format!("`{}`{}", escape_display(&text), kind(s.regex));
    if now != after || !colors.is_empty() {
        pp.changes.push(format!("Search: {after} (now: {now})"));
    }
    pp.result = PartResult::Search { text, regex: s.regex, colors };
    pp
}

fn first_line(s: &str) -> String {
    s.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or(s).trim().to_string()
}

fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// A rule line split into whether it is off, its color word and condition.
fn split_rule(line: &str) -> (bool, &str, &str) {
    let line = line.trim();
    let (off, rest) = match line.split_once(char::is_whitespace) {
        Some(("off", rest)) => (true, rest.trim()),
        _ => (false, line),
    };
    let (color, cond) = rest.split_once(char::is_whitespace).map_or((rest, ""), |(a, b)| (a, b.trim()));
    (off, color, cond)
}

fn rule_line(off: bool, color: &str, cond: &str) -> String {
    format!("{}{color} {cond}", if off { "off " } else { "" })
}

fn plan_highlights(current: &Current<'_>, pasted: &ViewSettings, mode: Mode, env: &Env<'_>) -> PartPlan {
    let mut pp = PartPlan::new(Part::Highlights, mode);
    let part = pasted.highlights.clone().unwrap_or_default();
    let mut valid: Vec<String> = Vec::new();
    for line in &part.rules {
        let (off, color, cond) = split_rule(line);
        let bare = format!("{color} {cond}");
        match (env.check_rule)(&bare) {
            Ok(()) => valid.push(rule_line(off, color, cond)),
            Err(e) => pp.skipped.push(format!("rule `{}` — {e}", escape_display(line.trim()))),
        }
    }
    // The list after the paste, joined as `merge_pasted` does: a condition
    // already there (ASCII case aside) takes the pasted color.
    let mut result: Vec<String> = if mode == Mode::Replace { Vec::new() } else { current.highlight_rules.to_vec() };
    let (mut added, mut recolored) = (0usize, 0usize);
    for line in &valid {
        let (off, color, cond) = split_rule(line);
        let found = result.iter().position(|r| split_rule(r).2.eq_ignore_ascii_case(cond));
        match found {
            Some(i) => {
                let (was_off, was_color, was_cond) = split_rule(&result[i]);
                if was_color != color {
                    recolored += 1;
                    result[i] = rule_line(was_off, color, was_cond);
                }
            }
            None => {
                added += 1;
                result.push(rule_line(off, color, cond));
            }
        }
    }
    let summary = match mode {
        Mode::Add => {
            let mut bits = Vec::new();
            if added > 0 {
                bits.push(format!("+{added} rule{}", if added == 1 { "" } else { "s" }));
            }
            if recolored > 0 {
                bits.push(format!("{recolored} recolored"));
            }
            bits.join(", ")
        }
        Mode::Replace => {
            if result.as_slice() == current.highlight_rules { String::new() } else { format!("{} rule{} (now: {})", result.len(), if result.len() == 1 { "" } else { "s" }, current.highlight_rules.len()) }
        }
    };
    if !summary.is_empty() {
        pp.changes.push(format!("Highlights: {summary}"));
    }
    // Which Template the list follows afterwards (paste never makes one).
    let bare: Vec<String> = result.iter().map(|r| { let (_, c, t) = split_rule(r); format!("{c} {t}") }).collect();
    let same = |t: &TemplateInfo| t.rules.len() == bare.len() && t.rules.iter().zip(&bare).all(|(a, b)| a.trim() == b.trim());
    let named = part.template.as_deref().filter(|n| !n.is_empty());
    let named_template = named.and_then(|n| current.templates.iter().find(|t| t.name.eq_ignore_ascii_case(n)));
    let followed = current.followed_template.and_then(|n| current.templates.iter().find(|t| t.name == n));
    let link = if let Some(t) = named_template.filter(|t| same(t)) {
        pp.notes.push(format!("Matches your Template “{}” — will follow it", t.name));
        TemplateLink::Follow(t.name.clone())
    } else if let Some(t) = followed.filter(|t| same(t)) {
        TemplateLink::Follow(t.name.clone())
    } else {
        let suggest = named.map(|n| {
            if named_template.is_some() {
                pp.notes.push(format!("Differs from your Template “{}” — it becomes this Log Space's own list", named_template.map_or(n, |t| t.name.as_str())));
            }
            unique_name(n, current.templates)
        });
        TemplateLink::Own { suggest }
    };
    if !valid.is_empty() || mode == Mode::Replace {
        pp.result = PartResult::Highlights { pasted: valid, result, link };
    }
    pp
}

/// `name`, or `name 2`, `name 3`… when a Template has it already.
fn unique_name(name: &str, templates: &[TemplateInfo]) -> String {
    let taken = |n: &str| templates.iter().any(|t| t.name.eq_ignore_ascii_case(n));
    if !taken(name) {
        return name.to_string();
    }
    (2..).map(|i| format!("{name} {i}")).find(|n| !taken(n)).expect("endless range")
}

fn plan_columns_hidden(current: &Current<'_>, pasted: &ViewSettings, mode: Mode) -> PartPlan {
    let mut pp = PartPlan::new(Part::Columns, mode);
    let mut wanted: Vec<String> = Vec::new();
    for name in pasted.columns.as_deref().unwrap_or_default() {
        // A column the log does not have has nothing to hide: not listed.
        let Some(info) = find_column(current.view_columns, name) else { continue };
        if !info.can_hide {
            pp.skipped.push(format!("column `{}` — always shown", info.header));
        } else if !wanted.contains(&info.header) {
            wanted.push(info.header.clone());
        }
    }
    let mut hidden: Vec<String> = if mode == Mode::Add { current.hidden_columns.to_vec() } else { Vec::new() };
    for h in &wanted {
        if !hidden.iter().any(|x| x.eq_ignore_ascii_case(h)) {
            hidden.push(h.clone());
        }
    }
    let now: HashSet<String> = current.hidden_columns.iter().map(|h| h.to_ascii_uppercase()).collect();
    let after: HashSet<String> = hidden.iter().map(|h| h.to_ascii_uppercase()).collect();
    if now != after {
        let show = |v: &[String]| if v.is_empty() { "nothing hidden".to_string() } else { format!("hide {}", v.join(", ")) };
        pp.changes.push(format!("Columns: {} (now: {})", show(&hidden), show(current.hidden_columns)));
    }
    pp.result = PartResult::Columns { hidden };
    pp
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cols() -> Vec<ColumnInfo> {
        let mk = |key: &str, header: &str, known: &[&str], can_hide: bool| ColumnInfo {
            key: key.into(),
            header: header.into(),
            filterable: true,
            known: known.iter().map(|s| fold(s)).collect(),
            can_hide,
        };
        vec![
            mk("timestamp", "TIMESTAMP", &[], false),
            mk("level", "LEVEL", &["E", "F", "I"], true),
            mk("tag", "TAG", &["Payment", "chatty"], true),
            mk("pid", "PID", &[], true),
            mk("message", "MESSAGE", &[], false),
        ]
    }

    fn all_ok_env<'a>(display: &'a dyn Fn(&str, &str) -> String, time: &'a dyn Fn(&str) -> TimeCheck, rule: &'a dyn Fn(&str) -> Result<(), String>) -> Env<'a> {
        Env { check_time: time, check_rule: rule, display }
    }

    fn run(current: &Current<'_>, text: &str, choices: &[Choice]) -> Plan {
        let pasted = from_text(text).expect("reads");
        let display = |_: &str, v: &str| v.to_string();
        let time = |t: &str| if t.starts_with('-') { TimeCheck::Relative } else if t.contains(':') { TimeCheck::Ok } else { TimeCheck::Unreadable };
        let rule = |l: &str| if l.split_whitespace().count() >= 2 { Ok(()) } else { Err("not a rule".to_string()) };
        plan(current, &pasted, choices, &all_ok_env(&display, &time, &rule))
    }

    fn current<'a>(columns: &'a [ColumnInfo], filter: &'a FilterState) -> Current<'a> {
        Current {
            format: "Android logcat",
            scope: &[],
            scope_columns: columns,
            filter,
            search_text: "",
            search_regex: false,
            highlight_rules: &[],
            followed_template: None,
            templates: &[],
            hidden_columns: &[],
            columns,
            view_columns: columns,
        }
    }

    fn sample() -> ViewSettings {
        let mut vs = ViewSettings::new("Android logcat");
        vs.scope = Some(vec![ColumnConds { column: "TAG".into(), hide: vec!["chatty".into(), "Choreographer".into()], ..Default::default() }]);
        vs.filter = Some(FilterPart {
            columns: vec![
                ColumnConds { column: "LEVEL".into(), show: vec!["E".into(), "F".into()], ..Default::default() },
                ColumnConds { column: "LOG NAME".into(), hide_contains: vec!["a \"b\" \\ c".into()], ..Default::default() },
            ],
            time_from: "10:05:00".into(),
            time_to: "10:10:00".into(),
        });
        vs.search = Some(SearchPart { text: "timeout && payment".into(), regex: false, colors: vec![("timeout".into(), "#E5484D".into())] });
        vs.highlights = Some(HighlightsPart {
            template: Some("Crash triage".into()),
            rules: vec!["red-strong LEVEL = E".into(), "orange timeout && payment".into(), "off blue GC_".into()],
        });
        vs.columns = Some(vec!["PID".into(), "TID".into()]);
        vs
    }

    /// The model of a text, with the columns sorted as the reader gives them.
    fn sorted(mut vs: ViewSettings) -> ViewSettings {
        if let Some(s) = vs.scope.as_mut() {
            s.sort_by(|a, b| a.column.cmp(&b.column));
        }
        if let Some(f) = vs.filter.as_mut() {
            f.columns.sort_by(|a, b| a.column.cmp(&b.column));
        }
        vs
    }

    #[test]
    fn every_part_round_trips() {
        let vs = sample();
        let text = vs.to_text(&Part::ALL);
        assert!(text.starts_with("# log_gpui view settings"));
        assert!(text.contains("version = 1\nformat = \"Android logcat\""));
        assert!(text.contains("TAG.hide = [\"chatty\", \"Choreographer\"]"), "{text}");
        assert!(text.contains("LEVEL.show = [\"E\", \"F\"]"));
        assert!(text.contains("\"LOG NAME\".hide_contains"));
        let back = from_text(&text).expect("reads back");
        assert_eq!(back, sorted(ViewSettings { unknown: vec![], ..vs }));
    }

    #[test]
    fn only_ticked_non_empty_parts_are_written() {
        let mut vs = sample();
        vs.search = Some(SearchPart::default());
        let text = vs.to_text(&[Part::Filter, Part::Search, Part::Columns]);
        assert!(text.contains("parts = [\"filter\", \"columns\"]"), "{text}");
        assert!(text.contains("[filter]") && text.contains("[columns]"));
        assert!(!text.contains("[search]") && !text.contains("[highlights]") && !text.contains("[scope]"));
        let back = from_text(&text).unwrap();
        assert!(back.highlights.is_none() && back.scope.is_none());
    }

    #[test]
    fn generated_phrase_colors_are_not_written() {
        let mut vs = sample();
        vs.search = Some(SearchPart { text: "error && timeout".into(), regex: false, colors: vec![] });
        let text = vs.to_text(&[Part::Search]);
        assert!(!text.contains("colors"), "{text}");
    }

    #[test]
    fn text_mangled_by_chat_reads_back() {
        let text = sample().to_text(&Part::ALL);
        // Smart quotes, as macOS and Word make them; every quote is curly.
        let curly = text.replace('"', "“");
        let mangled = format!("```toml\n{curly}\n```");
        let quoted: String = mangled.lines().map(|l| format!("> {l}\n")).collect();
        let nbsp = quoted.replace("version = 1", "version\u{00A0}=\u{00A0}1");
        let back = from_text(&nbsp).expect("mangled text reads");
        assert_eq!(back.version, 1);
        assert_eq!(back.filter.unwrap().time_from, "10:05:00");
        assert_eq!(back.columns.unwrap(), ["PID", "TID"]);
    }

    #[test]
    fn zero_width_at_line_ends_is_dropped_but_inside_a_value_kept() {
        let text = "\u{200B}[view]\u{200B}\nversion = 1\n[columns]\nhidden = [\"P\\u200BID\"]\u{FEFF}\n";
        let vs = from_text(text).unwrap();
        assert_eq!(vs.columns.unwrap(), ["P\u{200B}ID"]);
        assert_eq!(escape_display("P\u{200B}ID"), "P\\u{200B}ID");
    }

    #[test]
    fn recognises_only_view_settings() {
        assert!(looks_like(&sample().to_text(&Part::ALL)));
        assert!(looks_like("> ```\n> [view]\n> version = 1\n> ```"));
        assert!(!looks_like("hello"));
        assert!(!looks_like("[view]\nname = 1\n"));
        assert!(!looks_like(&"x".repeat(2 << 20)));
        assert_eq!(from_text("hello"), Err(ReadError::NotViewSettings));
        assert_eq!(from_text("[other]\nversion = 1"), Err(ReadError::NotViewSettings));
    }

    #[test]
    fn a_syntax_error_names_the_line() {
        let e = from_text("[view]\nversion = 1\nformat = \n").unwrap_err();
        match e {
            ReadError::Syntax { line, .. } => assert_eq!(line, Some(3)),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn each_limit_refuses_and_names_itself() {
        let head = "[view]\nversion = 1\n";
        let big = format!("{head}# {}\n", "x".repeat(MAX_BYTES));
        assert!(matches!(from_text(&big), Err(ReadError::Limit(m)) if m.contains("64 KiB")));
        assert!(matches!(from_text(&format!("{head}\0")), Err(ReadError::Invalid(m)) if m.contains("NUL")));

        let many_cols: String = (0..=MAX_COLUMNS).map(|i| format!("C{i}.show = [\"a\"]\n")).collect();
        assert!(matches!(from_text(&format!("{head}[filter]\n{many_cols}")), Err(ReadError::Limit(m)) if m.contains("columns")));

        let values = (0..=MAX_VALUES).map(|i| format!("\"v{i}\"")).collect::<Vec<_>>().join(", ");
        assert!(matches!(from_text(&format!("{head}[filter]\nTAG.show = [{values}]\n")), Err(ReadError::Limit(m)) if m.contains("500")));

        let rules = (0..=MAX_RULES).map(|i| format!("\"red r{i}\"")).collect::<Vec<_>>().join(", ");
        assert!(matches!(from_text(&format!("{head}[highlights]\nrules = [{rules}]\n")), Err(ReadError::Limit(m)) if m.contains("200")));

        let long = "y".repeat(MAX_STRING + 1);
        assert!(matches!(from_text(&format!("{head}[filter]\nTAG.show = [\"{long}\"]\n")), Err(ReadError::Limit(m)) if m.contains("1000")));

        let search = "z".repeat(MAX_SEARCH + 1);
        assert!(matches!(from_text(&format!("{head}[search]\ntext = \"{search}\"\n")), Err(ReadError::Limit(m)) if m.contains("4000")));
    }

    #[test]
    fn a_newer_version_refuses() {
        let e = from_text("[view]\nversion = 2\n[filter]\nTAG.show = [\"a\"]\n").unwrap_err();
        assert_eq!(e.message(), "Made by a newer version of the app");
    }

    #[test]
    fn an_unknown_table_is_listed_and_not_acted_on() {
        let vs = from_text("[view]\nversion = 1\nextra = 1\n[run]\ncmd = \"rm -rf ~\"\n[search]\ntext = \"a\"\nbogus = 1\n").unwrap();
        assert_eq!(vs.unknown, ["[view] extra", "[run]", "[search] bogus"]);
        let columns = cols();
        let f = FilterState::default();
        let p = run(&current(&columns, &f), "[view]\nversion = 1\n[run]\ncmd = \"x\"\n", &[]);
        assert_eq!(p.not_understood, ["[run]"]);
        assert!(p.parts.is_empty());
    }

    #[test]
    fn columns_match_case_insensitively_and_missing_ones_are_skipped() {
        let columns = cols();
        let f = FilterState::default();
        let text = "[view]\nversion = 1\nformat = \"nginx access\"\n[filter]\nlevel.show = [\"E\"]\nPID.hide = [\"1\"]\nGHOST.hide = [\"x\"]\n";
        let p = run(&current(&columns, &f), text, &[Choice { part: Part::Filter, mode: Mode::Replace }]);
        let fp = p.part(Part::Filter).unwrap();
        assert_eq!(fp.skipped, ["column `GHOST` — not in this log"]);
        let PartResult::Filter { filter } = &fp.result else { panic!() };
        assert_eq!(filter.value_state("level", "e"), ValueState::Show);
        assert_eq!(filter.value_state("pid", "1"), ValueState::Hide);
        assert_eq!(p.format_note.as_deref(), Some("Made for nginx access; this Log Space reads with Android logcat"));
        assert_eq!(p.skipped_count(), 1);
    }

    #[test]
    fn filter_replace_sets_what_text_says_and_clears_the_rest() {
        let columns = cols();
        let mut f = FilterState::default();
        f.set_value("tag", "Payment", ValueState::Show);
        f.set_time_range("1:00", "2:00");
        let text = "[view]\nversion = 1\n[filter]\nLEVEL.show = [\"E\", \"F\"]\ntime_from = \"10:05:00\"\n";
        let p = run(&current(&columns, &f), text, &[Choice { part: Part::Filter, mode: Mode::Replace }]);
        let PartResult::Filter { filter } = &p.part(Part::Filter).unwrap().result else { panic!() };
        assert_eq!(filter.value_state("tag", "payment"), ValueState::Off);
        assert_eq!(filter.value_state("level", "F"), ValueState::Show);
        assert_eq!(filter.time_range, TimeRange { from: "10:05:00".into(), to: String::new() });
        let changes = p.part(Part::Filter).unwrap().changes.join("\n");
        assert!(changes.contains("LEVEL: show e, f (now: nothing)"), "{changes}");
        assert!(changes.contains("TAG: nothing (now: show payment)"), "{changes}");
        assert!(changes.contains("Time Range: from 10:05:00 (now: 1:00 – 2:00)"), "{changes}");
    }

    #[test]
    fn add_joins_values_and_the_pasted_state_wins_with_a_note() {
        let columns = cols();
        let mut f = FilterState::default();
        f.set_value("tag", "Payment", ValueState::Show);
        let text = "[view]\nversion = 1\n[filter]\nTAG.hide = [\"Payment\", \"chatty\"]\n";
        let p = run(&current(&columns, &f), text, &[Choice { part: Part::Filter, mode: Mode::Add }]);
        let fp = p.part(Part::Filter).unwrap();
        let PartResult::Filter { filter } = &fp.result else { panic!() };
        assert_eq!(filter.value_state("tag", "payment"), ValueState::Hide);
        assert_eq!(filter.value_state("tag", "chatty"), ValueState::Hide);
        assert_eq!(fp.notes, ["TAG `payment`: Show → Hide"]);
    }

    #[test]
    fn values_not_seen_yet_are_kept_and_noted() {
        let columns = cols();
        let f = FilterState::default();
        let p = run(&current(&columns, &f), "[view]\nversion = 1\n[filter]\nTAG.show = [\"NewService\"]\n", &[Choice { part: Part::Filter, mode: Mode::Replace }]);
        let fp = p.part(Part::Filter).unwrap();
        assert_eq!(fp.notes, ["TAG `newservice` — not seen yet"]);
        let PartResult::Filter { filter } = &fp.result else { panic!() };
        assert_eq!(filter.value_state("tag", "NewService"), ValueState::Show);
    }

    #[test]
    fn a_column_with_too_many_values_takes_custom_values_only() {
        let mut columns = cols();
        columns.iter_mut().find(|c| c.key == "tag").unwrap().filterable = false;
        let f = FilterState::default();
        let text = "[view]\nversion = 1\n[filter]\nTAG.show = [\"a\", \"b\"]\nTAG.hide_contains = [\"noise\"]\n";
        let p = run(&current(&columns, &f), text, &[Choice { part: Part::Filter, mode: Mode::Replace }]);
        let fp = p.part(Part::Filter).unwrap();
        assert_eq!(fp.skipped, ["column `TAG` — too many values (2 listed)"]);
        let PartResult::Filter { filter } = &fp.result else { panic!() };
        assert_eq!(filter.column("tag").unwrap().hidden_custom, ["noise"]);
        assert!(filter.column("tag").unwrap().condition.values.is_empty());
    }

    #[test]
    fn time_bounds_unreadable_skip_and_relative_note() {
        let columns = cols();
        let f = FilterState::default();
        let p = run(&current(&columns, &f), "[view]\nversion = 1\n[filter]\ntime_from = \"-15m\"\ntime_to = \"banana\"\n", &[Choice { part: Part::Filter, mode: Mode::Replace }]);
        let fp = p.part(Part::Filter).unwrap();
        assert_eq!(fp.skipped, ["time_to `banana` — not a time this log reads"]);
        assert_eq!(fp.notes, ["time_from `-15m` is relative to the newest line here"]);
        let PartResult::Filter { filter } = &fp.result else { panic!() };
        assert_eq!(filter.time_range, TimeRange { from: "-15m".into(), to: String::new() });
    }

    #[test]
    fn search_checks_the_expression_the_regex_and_the_colors() {
        let columns = cols();
        let f = FilterState::default();
        let cur = current(&columns, &f);
        let ch = [Choice { part: Part::Search, mode: Mode::Replace }];
        let p = run(&cur, &sample().to_text(&[Part::Search]), &ch);
        let sp = p.part(Part::Search).unwrap();
        let PartResult::Search { text, colors, .. } = &sp.result else { panic!() };
        assert_eq!(text, "timeout && payment");
        assert_eq!(colors, &[("timeout".to_string(), "#E5484D".to_string())]);
        assert_eq!(sp.changes, ["Search: `timeout && payment` (now: nothing)"]);

        let p = run(&cur, "[view]\nversion = 1\n[search]\ntext = \"(a\"\n", &ch);
        assert!(p.part(Part::Search).unwrap().skipped[0].starts_with("the Search — "));
        assert_eq!(p.part(Part::Search).unwrap().result, PartResult::None);

        let p = run(&cur, "[view]\nversion = 1\n[search]\ntext = \"(\"\nregex = true\n", &ch);
        assert!(p.part(Part::Search).unwrap().skipped[0].contains("does not compile"));

        // A regex over the size limit is refused rather than built.
        let p = run(&cur, "[view]\nversion = 1\n[search]\ntext = \"(\\\\pL{1000}){1000}\"\nregex = true\n", &ch);
        assert_eq!(p.part(Part::Search).unwrap().result, PartResult::None);

        // A nested quantifier is fine to build (the engine is linear time).
        let p = run(&cur, "[view]\nversion = 1\n[search]\ntext = \"(a+)+$\"\nregex = true\n", &ch);
        assert!(matches!(p.part(Part::Search).unwrap().result, PartResult::Search { regex: true, .. }));
    }

    #[test]
    fn search_is_replace_only() {
        assert!(!Mode::Add.allowed_for(Part::Search));
        let columns = cols();
        let f = FilterState::default();
        let p = run(&current(&columns, &f), "[view]\nversion = 1\n[search]\ntext = \"a\"\n", &[Choice { part: Part::Search, mode: Mode::Add }]);
        assert_eq!(p.part(Part::Search).unwrap().mode, Mode::Replace);
    }

    #[test]
    fn highlights_add_recolors_and_appends() {
        let columns = cols();
        let f = FilterState::default();
        let rules = ["orange timeout".to_string()];
        let mut cur = current(&columns, &f);
        cur.highlight_rules = &rules;
        let text = "[view]\nversion = 1\n[highlights]\nrules = [\"red timeout\", \"blue GC_\"]\n";
        let p = run(&cur, text, &[Choice { part: Part::Highlights, mode: Mode::Add }]);
        let hp = p.part(Part::Highlights).unwrap();
        assert_eq!(hp.changes, ["Highlights: +1 rule, 1 recolored"]);
        let PartResult::Highlights { result, .. } = &hp.result else { panic!() };
        assert_eq!(result, &["red timeout".to_string(), "blue GC_".to_string()]);
    }

    #[test]
    fn highlight_rules_that_do_not_read_are_skipped() {
        let columns = cols();
        let f = FilterState::default();
        let text = "[view]\nversion = 1\n[highlights]\nrules = [\"red ok\", \"lonely\"]\n";
        let p = run(&current(&columns, &f), text, &[Choice { part: Part::Highlights, mode: Mode::Add }]);
        let hp = p.part(Part::Highlights).unwrap();
        assert_eq!(hp.skipped, ["rule `lonely` — not a rule"]);
        let PartResult::Highlights { pasted, .. } = &hp.result else { panic!() };
        assert_eq!(pasted, &["red ok".to_string()]);
    }

    #[test]
    fn highlights_follow_a_template_only_when_the_rules_are_identical() {
        let columns = cols();
        let f = FilterState::default();
        let templates = [TemplateInfo { name: "Crash triage".into(), rules: vec!["red-strong LEVEL = E".into(), "orange timeout && payment".into(), "blue GC_".into()] }];
        let mut cur = current(&columns, &f);
        cur.templates = &templates;
        let text = sample().to_text(&[Part::Highlights]);
        // `off blue GC_` is the same rule; on/off does not count.
        let p = run(&cur, &text, &[Choice { part: Part::Highlights, mode: Mode::Replace }]);
        let hp = p.part(Part::Highlights).unwrap();
        let PartResult::Highlights { link, .. } = &hp.result else { panic!() };
        assert_eq!(link, &TemplateLink::Follow("Crash triage".into()));
        assert_eq!(hp.notes, ["Matches your Template “Crash triage” — will follow it"]);

        let different = [TemplateInfo { name: "Crash triage".into(), rules: vec!["red other".into()] }];
        cur.templates = &different;
        let p = run(&cur, &text, &[Choice { part: Part::Highlights, mode: Mode::Replace }]);
        let hp = p.part(Part::Highlights).unwrap();
        let PartResult::Highlights { link, .. } = &hp.result else { panic!() };
        assert_eq!(link, &TemplateLink::Own { suggest: Some("Crash triage 2".into()) });
        assert!(hp.notes[0].starts_with("Differs from your Template “Crash triage”"), "{:?}", hp.notes);

        cur.templates = &[];
        let p = run(&cur, &text, &[Choice { part: Part::Highlights, mode: Mode::Replace }]);
        let PartResult::Highlights { link, .. } = &p.part(Part::Highlights).unwrap().result else { panic!() };
        assert_eq!(link, &TemplateLink::Own { suggest: Some("Crash triage".into()) });
    }

    #[test]
    fn columns_add_hides_and_never_shows() {
        let columns = cols();
        let f = FilterState::default();
        let hidden = ["TAG".to_string()];
        let mut cur = current(&columns, &f);
        cur.hidden_columns = &hidden;
        let text = "[view]\nversion = 1\n[columns]\nhidden = [\"pid\", \"TID\", \"MESSAGE\"]\n";
        let p = run(&cur, text, &[Choice { part: Part::Columns, mode: Mode::Add }]);
        let cp = p.part(Part::Columns).unwrap();
        let PartResult::Columns { hidden } = &cp.result else { panic!() };
        assert_eq!(hidden, &["TAG".to_string(), "PID".to_string()]);
        assert_eq!(cp.skipped, ["column `MESSAGE` — always shown"]);
        let p = run(&cur, text, &[Choice { part: Part::Columns, mode: Mode::Replace }]);
        let PartResult::Columns { hidden } = &p.part(Part::Columns).unwrap().result else { panic!() };
        assert_eq!(hidden, &["PID".to_string()]);
    }

    #[test]
    fn scope_adds_replaces_and_reads_message_texts() {
        let columns = cols();
        let f = FilterState::default();
        let text = "[view]\nversion = 1\n[scope]\nTAG.hide = [\"chatty\"]\nMESSAGE.hide_contains = [\"heartbeat\"]\nNOPE.show = [\"x\"]\n";
        let mut cur = current(&columns, &f);
        let mut scope_cols: Vec<ColumnInfo> = columns.iter().filter(|c| c.key != "message").cloned().collect();
        let without = scope_cols.clone();
        scope_cols.push(ColumnInfo { key: "message".into(), header: "MESSAGE".into(), filterable: false, known: Default::default(), can_hide: false });
        cur.scope_columns = &scope_cols;
        let p = run(&cur, text, &[Choice { part: Part::Scope, mode: Mode::Add }]);
        let sp = p.part(Part::Scope).unwrap();
        assert_eq!(sp.skipped, ["column `NOPE` — not in this log"]);
        let PartResult::Scope { columns: out } = &sp.result else { panic!("{:?}", sp.result) };
        let keys: Vec<&str> = out.iter().map(|c| c.condition.column.as_str()).collect();
        assert_eq!(keys, ["tag", "message"]);
        assert!(sp.changes.iter().any(|c| c.starts_with("Scope · TAG")), "{:?}", sp.changes);
        assert!(sp.changes.iter().any(|c| c.starts_with("Scope · MESSAGE")), "{:?}", sp.changes);
        // Without MESSAGE among the Scope's columns it is skipped, not silently dropped.
        cur.scope_columns = &without;
        let p = run(&cur, text, &[Choice { part: Part::Scope, mode: Mode::Add }]);
        assert!(p.part(Part::Scope).unwrap().skipped.iter().any(|s| s.contains("MESSAGE")));
    }

    #[test]
    fn unticked_parts_are_not_planned_and_defaults_fit_each_part() {
        let columns = cols();
        let f = FilterState::default();
        let text = sample().to_text(&Part::ALL);
        let pasted = from_text(&text).unwrap();
        let choices = default_choices(&pasted);
        let modes: Vec<(Part, Mode)> = choices.iter().map(|c| (c.part, c.mode)).collect();
        assert_eq!(
            modes,
            [(Part::Scope, Mode::Add), (Part::Filter, Mode::Replace), (Part::Search, Mode::Replace), (Part::Highlights, Mode::Add), (Part::Columns, Mode::Add)]
        );
        let p = run(&current(&columns, &f), &text, &[Choice { part: Part::Columns, mode: Mode::Add }]);
        assert_eq!(p.parts.len(), 1);
        assert!(p.report().contains("Columns (add)"));
    }

    #[test]
    fn control_and_bidi_characters_are_written_escaped_and_shown_escaped() {
        let mut vs = ViewSettings::new("x");
        vs.filter = Some(FilterPart { columns: vec![ColumnConds { column: "TAG".into(), show_contains: vec!["a\u{202E}b".into()], ..Default::default() }], ..Default::default() });
        let text = vs.to_text(&[Part::Filter]);
        assert!(text.contains("a\\u202Eb"), "{text}");
        assert!(!text.contains('\u{202E}'));
        let back = from_text(&text).unwrap();
        assert_eq!(back.filter.unwrap().columns[0].show_contains, ["a\u{202E}b"]);
        assert_eq!(escape_display("a\u{202E}b"), "a\\u{202E}b");
    }

    #[test]
    fn column_conds_round_trip_through_a_filter_column() {
        let mut f = FilterState::default();
        f.set_value("tag", "Payment", ValueState::Show);
        f.set_value("tag", "Chatty", ValueState::Hide);
        f.add_custom("tag", "Foo");
        f.cycle_custom("tag", "Foo");
        let cf = f.column("tag").unwrap();
        let conds = ColumnConds::from_filter("TAG", cf, &|v| v.to_uppercase());
        assert_eq!(conds.show, ["PAYMENT"]);
        assert_eq!(conds.hide_contains, ["Foo"]);
        assert_eq!(&conds.to_filter("tag"), cf);
    }
}
