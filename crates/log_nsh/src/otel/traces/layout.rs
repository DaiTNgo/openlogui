//! The tab's pure parts: texts, Folds, bar and scale math, the widths of its parts and how they fit.

use crate::kit::*;
use log_core::telemetry::assemble::{NodeKind, TraceSummary, TraceTree, TreeRow};
use log_core::telemetry::diag::DiagGroup;
use log_core::telemetry::{Severity, SpanId, StatusCode, TraceId};
use std::collections::{BTreeMap, HashSet};

/// What the status bar says when the group is asked for on a Log Space with none
/// and no Log Format reads it (else [`no_telemetry_text`] names the Log Format).
pub const NO_TELEMETRY: &str = "This Log Space has no telemetry: no file of it is OTLP, and it reads with no Log Format that could name a Reader Plugin";

/// The button that opens the Telemetry section of the Log Format reading the Log Space.
pub const TELEMETRY_READER: &str = "Telemetry Reader…";
/// The status bar's button when "OpenTelemetry: Show Traces" finds no telemetry.
pub const CHOOSE_READER: &str = "Choose a Reader Plugin…";

/// Why "OpenTelemetry: Show Traces" finds no telemetry, the Log Format the Log Space
/// reads with named (spec `otel-viewer`, "Chọn plugin từ lệnh").
pub fn no_telemetry_text(format: Option<&str>) -> String {
    match format {
        Some(f) => format!("No telemetry here: the Log Format {f} has no Reader Plugin, and no file of this Log Space is OTLP"),
        None => NO_TELEMETRY.to_string(),
    }
}

/// A diagnostics group as the tab lists it: `<plugin> <version> · <field>: <reason>`
/// when a Reader Plugin read the file it happened in.
pub fn diag_text(plugin: Option<&str>, g: &DiagGroup) -> String {
    match plugin {
        Some(p) => format!("{p} · {g}"),
        None => g.to_string(),
    }
}

/// What the head says of the records the tab does not show, each only when
/// there are any; empty when there are none.
pub fn left_out_text(log_only_traces: usize, untraced_logs: u64) -> String {
    let traces = (log_only_traces > 0).then(|| format!("{} with only logs", counted(log_only_traces as u64, "trace")));
    let logs = (untraced_logs > 0).then(|| format!("{} with no trace id", counted(untraced_logs, "log")));
    [traces, logs].into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// What the empty tab says: the plugin not installed first, else how many lines
/// could not be read and the most common reason, else that only log records
/// (`logs` of them) were read.
pub fn empty_text(missing: Option<&str>, errors: u64, top: Option<&str>, logs: u64) -> String {
    if let Some(name) = missing {
        return format!("Plugin {name} is not installed");
    }
    match (errors, top) {
        (0, _) if logs == 1 => "1 log record was read, but no spans.".to_string(),
        (0, _) if logs > 1 => format!("{} were read, but no spans.", counted(logs, "log record")),
        (0, _) => "No span was read from this Log Space's lines.".to_string(),
        (e, Some(t)) => format!("No span was read: {} could not be read. The most common: {t}", plural(e as usize, "line")),
        (e, None) => format!("No span was read: {} could not be read.", plural(e as usize, "line")),
    }
}

/// Above this many spans, a trace opens folded from depth 3 down.
pub const FOLD_ABOVE: usize = 10_000;
/// The depth rows fold from in a trace above [`FOLD_ABOVE`] spans.
pub const FOLD_DEPTH: usize = 3;
/// The narrowest a bar is drawn, as a share of the waterfall's width, so a
/// span of no length still shows.
pub const MIN_BAR: f32 = 0.002;
/// How many colors services take turns at.
pub const SERVICE_COLORS: usize = 7;

#[cfg(test)]
pub(crate) use crate::otel::{ListFilter, SortBy};

/// The traces the list shows, filtered and in order, the way the model's
/// Assembler thread orders them (`otel::trace_order`). Ties keep the older first.
#[cfg(test)]
pub fn visible_traces(all: &[TraceSummary], filter: &ListFilter, sort: SortBy) -> Vec<TraceSummary> {
    // As if each trace had its root span only.
    let q = filter.query();
    let named = |t: &TraceSummary| t.root_name.to_lowercase().contains(&q) || t.root_service.to_lowercase().contains(&q);
    let mut out: Vec<TraceSummary> = all.iter().filter(|t| filter.keeps(t, named(t))).cloned().collect();
    out.sort_by(|a, b| crate::otel::trace_cmp(a, b, sort));
    out
}

/// `n` of `word`, grouped as the user's locale writes it: "1 trace", "1,204 traces".
pub fn counted(n: u64, word: &str) -> String {
    let s = if n == 1 { "" } else { "s" };
    format!("{} {word}{s}", grouped(n))
}

/// The head's count: "120 traces", and while filtered "3 of 120 traces".
pub fn count_text(shown: usize, total: usize, filtered: bool) -> String {
    let total = counted(total as u64, "trace");
    if filtered { format!("{} of {total}", grouped(shown)) } else { total }
}

/// What the list's row says for a trace's root: its name, or that it has none.
pub fn root_label(t: &TraceSummary) -> &str {
    if t.has_root { &t.root_name } else { log_core::telemetry::assemble::VIRTUAL_ROOT_NAME }
}

/// A duration for a person: "850 µs", "182 ms", "4.2 s", "2 m 05 s".
pub fn duration_text(ns: u64) -> String {
    match ns {
        n if n < 1_000 => format!("{n} ns"),
        n if n < 1_000_000 => format!("{} µs", n / 1_000),
        n if n < 10_000_000 => format!("{:.1} ms", n as f64 / 1e6),
        n if n < 1_000_000_000 => format!("{} ms", n / 1_000_000),
        n if n < 60_000_000_000 => format!("{:.1} s", n as f64 / 1e9),
        n => {
            let s = n / 1_000_000_000;
            format!("{} m {:02} s", s / 60, s % 60)
        }
    }
}

/// Which row a fold is kept for: a span by its id, the made-up rows by what
/// they are, so a fold stays put as a Live trace grows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FoldKey {
    Span(SpanId),
    VirtualRoot,
    OrphanGroup,
    LogGroup,
}

pub fn fold_key(r: &TreeRow) -> FoldKey {
    match r.kind {
        NodeKind::Span => FoldKey::Span(r.span.span_id),
        NodeKind::VirtualRoot => FoldKey::VirtualRoot,
        NodeKind::OrphanGroup => FoldKey::OrphanGroup,
        NodeKind::LogGroup => FoldKey::LogGroup,
    }
}

/// The folds of one trace's waterfall.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Folds {
    pub trace: Option<TraceId>,
    pub folded: HashSet<FoldKey>,
    /// The trace opened folded, and "Open all" was not pressed since.
    pub opened_folded: bool,
}

impl Folds {
    /// The folds a trace opens with: none, or above [`FOLD_ABOVE`] spans,
    /// every row at [`FOLD_DEPTH`] that has children.
    pub fn opening(tree: &TraceTree) -> Folds {
        let folded = if tree.rows.len() > FOLD_ABOVE {
            tree.rows.iter().filter(|r| r.depth == FOLD_DEPTH && r.has_children).map(fold_key).collect()
        } else {
            HashSet::new()
        };
        let opened_folded = !folded.is_empty();
        Folds { trace: Some(tree.trace_id), folded, opened_folded }
    }

    /// Whether the tab says that this trace opened folded.
    pub fn says_folded(&self) -> bool {
        self.opened_folded && !self.folded.is_empty()
    }

    pub fn open_all(&mut self) {
        self.folded.clear();
        self.opened_folded = false;
    }

    /// Keeps these folds when `tree` is the trace they are for (a Live
    /// trace grew); a new trace opens with its own.
    pub fn for_tree(self, tree: &TraceTree) -> Folds {
        if self.trace == Some(tree.trace_id) { self } else { Folds::opening(tree) }
    }

    pub fn is_folded(&self, r: &TreeRow) -> bool {
        self.folded.contains(&fold_key(r))
    }

    /// `←`: folds the row (when it has children). Returns whether it changed.
    pub fn fold(&mut self, r: &TreeRow) -> bool {
        r.has_children && self.folded.insert(fold_key(r))
    }

    /// `→`: opens the row. Returns whether it changed.
    pub fn unfold(&mut self, r: &TreeRow) -> bool {
        self.folded.remove(&fold_key(r))
    }

    pub fn toggle(&mut self, r: &TreeRow) {
        if !self.unfold(r) {
            self.fold(r);
        }
    }
}

/// The indices into `tree.rows` of the rows in sight: a folded row's
/// descendants (the rows after it that are deeper) are left out.
pub fn rows_in_sight(tree: &TraceTree, folds: &Folds) -> Vec<usize> {
    let mut out = Vec::with_capacity(tree.rows.len());
    let mut skip_below: Option<usize> = None;
    for (i, r) in tree.rows.iter().enumerate() {
        if let Some(d) = skip_below {
            if r.depth > d {
                continue;
            }
            skip_below = None;
        }
        out.push(i);
        if r.has_children && folds.is_folded(r) {
            skip_below = Some(r.depth);
        }
    }
    out
}

/// `←` on a row that cannot fold (no children, or folded already) moves to
/// its parent: the nearest row above that is less deep.
pub fn parent_row(tree: &TraceTree, i: usize) -> Option<usize> {
    let d = tree.rows.get(i)?.depth;
    (0..i).rev().find(|&j| tree.rows[j].depth < d)
}

/// Where a bar sits on the trace's time axis: its left edge and width as
/// shares of the waterfall's width (0..=1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    pub left: f32,
    pub width: f32,
}

/// Where a time falls on the trace's axis, as a share (clamped to 0..=1).
pub fn at(tree: &TraceTree, t_ns: u64) -> f32 {
    let span = tree.end_ns.saturating_sub(tree.start_ns);
    if span == 0 {
        return 0.0;
    }
    (t_ns.saturating_sub(tree.start_ns) as f64 / span as f64).clamp(0.0, 1.0) as f32
}

pub fn bar(tree: &TraceTree, r: &TreeRow) -> Bar {
    let left = at(tree, r.start_ns);
    let right = at(tree, r.end_ns.max(r.start_ns));
    let width = (right - left).max(MIN_BAR);
    Bar { left: left.min(1.0 - width), width }
}

/// Where each log dot of a row sits, as a share of the waterfall's width.
pub fn log_dots(tree: &TraceTree, r: &TreeRow) -> Vec<f32> {
    r.logs.iter().map(|l| at(tree, l.time_ns)).collect()
}

/// Above this many logs on a row, those falling on one place get one mark.
pub const MARKS_ALL: usize = 200;
/// The places a lane is cut in for that: finer than a mark is wide.
const MARK_SLOTS: f32 = 400.0;

/// The marks a row draws, as (place, which of its logs): all of them, or above
/// [`MARKS_ALL`] one for each place, an error before the others.
pub fn log_marks(tree: &TraceTree, r: &TreeRow) -> Vec<(f32, usize)> {
    let all = log_dots(tree, r).into_iter().enumerate().map(|(j, x)| (x, j));
    if r.logs.len() <= MARKS_ALL {
        return all.collect();
    }
    let error = |j: usize| r.logs[j].severity.0 >= Severity::ERROR.0;
    let mut slots: BTreeMap<u32, (f32, usize)> = BTreeMap::new();
    for (x, j) in all {
        let held = slots.entry((x * MARK_SLOTS) as u32).or_insert((x, j));
        if error(j) && !error(held.1) {
            *held = (x, j);
        }
    }
    slots.into_values().collect()
}

/// A span's share of its trace's duration, as a percent ("42%").
pub fn share_of_trace(tree: &TraceTree, r: &TreeRow) -> u32 {
    let total = tree.end_ns.saturating_sub(tree.start_ns);
    if total == 0 {
        return 100;
    }
    let own = r.end_ns.saturating_sub(r.start_ns);
    ((own as f64 / total as f64) * 100.0).round().min(100.0) as u32
}

/// Which of [`SERVICE_COLORS`] a service takes: the same service always
/// the same color, in this trace and every other one.
pub fn service_color(service: &str) -> usize {
    // FNV-1a: stable across runs, unlike the std hasher.
    let mut h: u32 = 0x811c_9dc5;  // token-ok: FNV-1a offset basis, a hash constant and not a color
    for b in service.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);  // token-ok: FNV-1a prime, a hash constant and not a color
    }
    (h as usize) % SERVICE_COLORS
}

/// A time of day, UTC, to the millisecond: "10:05:12.481".
pub fn time_text(ns: u64) -> String {
    chrono::DateTime::from_timestamp_nanos(ns as i64).format("%H:%M:%S%.3f").to_string()
}

/// What a log record says where one line stands for it: its body, else its event
/// name (a log needs no body), else that it has none.
pub fn log_says(l: &log_core::telemetry::LogRec) -> String {
    [&l.body, &l.event_name].into_iter().find(|t| !t.trim().is_empty()).cloned().unwrap_or_else(|| "(no body)".to_string())
}

/// Date and time, UTC, to the millisecond: "2026-12-05 10:05:12.481 UTC".
pub fn date_time_text(ns: u64) -> String {
    chrono::DateTime::from_timestamp_nanos(ns as i64).format("%Y-%m-%d %H:%M:%S%.3f UTC").to_string()
}

/// Date and time, UTC, as short as a row of the trace list needs: "12-05 10:05:12".
pub fn day_time_text(ns: u64) -> String {
    chrono::DateTime::from_timestamp_nanos(ns as i64).format("%m-%d %H:%M:%S").to_string()
}

/// Whether these times fall on more than one day (UTC). Stops at the first that does.
pub fn of_many_days(times: impl IntoIterator<Item = u64>) -> bool {
    const DAY_NS: u64 = 86_400_000_000_000;
    let mut days = times.into_iter().map(|t| t / DAY_NS);
    let Some(first) = days.next() else { return false };
    days.any(|d| d != first)
}

/// What a dashed row says when the mouse is over it.
pub fn node_hint(kind: NodeKind) -> Option<&'static str> {
    match kind {
        NodeKind::Span => None,
        NodeKind::VirtualRoot => Some("This trace's root span is in none of the files read; this row stands for it."),
        NodeKind::OrphanGroup => Some("These spans name a parent that is in none of the files read."),
        NodeKind::LogGroup => Some("These log records name no span of this trace that was read."),
    }
}

/// The guard of design decision 8: a span chosen in the tab moves the Main
/// View, and the Main View's current line moves the tab, but the move the
/// tab made does not come back to it.
#[derive(Debug, Default)]
pub struct LinkGuard {
    /// The Main View row the tab moved to and has not heard back of yet.
    sent: Option<usize>,
}

impl LinkGuard {
    /// The tab moves the Main View to `row`.
    pub fn send(&mut self, row: usize) {
        self.sent = Some(row);
    }

    /// The Main View's current line is now `row`: whether the tab should
    /// follow it. The echo of the tab's own move is not followed, once.
    pub fn should_follow(&mut self, row: usize) -> bool {
        match self.sent.take() {
            Some(s) if s == row => false,
            _ => true,
        }
    }
}

// ----- what a waterfall row says ----------------------------------------------------------

/// Where the text of a row stands against its bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelSide {
    After,
    Before,
    Inside,
}

/// The text of a row by its bar: its side, and its left edge in the lane, in px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LabelAt {
    pub side: LabelSide,
    pub left: f32,
}

/// Where a text `text` wide goes in a lane `lane` wide: after the bar, else
/// before it, else inside it. It never leaves the lane; `None` when no place
/// holds it.
pub fn label_at(bar: Bar, lane: f32, text: f32) -> Option<LabelAt> {
    let gap = sp::XS;
    let (from, to) = (bar.left * lane, (bar.left + bar.width) * lane);
    if to + gap + text <= lane {
        Some(LabelAt { side: LabelSide::After, left: to + gap })
    } else if from - gap - text >= 0.0 {
        Some(LabelAt { side: LabelSide::Before, left: from - gap - text })
    } else if to - from >= text + 2.0 * gap && from + gap + text <= lane {
        Some(LabelAt { side: LabelSide::Inside, left: from + gap })
    } else {
        None
    }
}

/// What is written by a row's bar, and where: "service · duration" where the
/// row names its service and both fit, else the duration alone.
pub fn bar_label(bar: Bar, lane: f32, service: Option<&str>, duration: &str) -> Option<(String, LabelAt)> {
    let place = |text: String| label_at(bar, lane, text.chars().count() as f32 * font::mono_char_w()).map(|at| (text, at));
    service.and_then(|s| place(format!("{s} · {duration}"))).or_else(|| place(duration.to_string()))
}

/// Whether row `i` writes its service: where it differs from its parent row's,
/// and where no span stands above it. The made-up rows have none.
pub fn shows_service(tree: &TraceTree, i: usize) -> bool {
    let Some(r) = tree.rows.get(i) else { return false };
    if r.kind != NodeKind::Span || r.span.service.is_empty() {
        return false;
    }
    parent_row(tree, i).is_none_or(|p| tree.rows[p].kind != NodeKind::Span || tree.rows[p].span.service != r.span.service)
}

/// The name a waterfall row writes: the group of logs says how many it holds.
pub fn row_name(r: &TreeRow) -> String {
    match r.kind {
        NodeKind::LogGroup => format!("{} ({})", r.span.name, grouped(r.logs.len())),
        _ => r.span.name.to_string(),
    }
}

/// The label of a row, for screen readers and the pointer: all of it, the
/// service of every span included.
pub fn row_says(r: &TreeRow) -> String {
    let mut out = row_name(r);
    if r.kind == NodeKind::Span && !r.span.service.is_empty() {
        out.push_str(&format!(" · {}", r.span.service));
    }
    // The group of logs has no duration: it is no span.
    if r.kind != NodeKind::LogGroup {
        out.push_str(&format!(" · {}", duration_text(r.end_ns.saturating_sub(r.start_ns))));
    }
    if r.open {
        out.push_str(" so far");
    }
    if r.span.status == StatusCode::Error {
        out.push_str(" · error");
    }
    if let Some(h) = node_hint(r.kind) {
        out.push_str(&format!(". {h}"));
    }
    out
}

/// The width of the waterfall's lane of bars: the waterfall less the rows'
/// side padding, the name column and the gap after it.
pub fn lane_width(f: &Fitted) -> f32 {
    (f.fall - 2.0 * sp::MD - f.name - sp::SM).max(0.0)
}

// ----- the widths of the tab's parts ---------------------------------------------------

/// The narrowest each part may be: the trace list, the span details, the
/// waterfall's name column and its lane of bars; and the waterfall, which
/// keeps this much whatever the others want.
pub const LIST_MIN: f32 = 200.0;
pub const DETAIL_MIN: f32 = 240.0;
pub const NAME_MIN: f32 = 120.0;
pub const LANE_MIN: f32 = 120.0;
pub const WATERFALL_MIN: f32 = 240.0;
/// A trace list narrower than this shows only its root span and duration
/// (the errors are the dot before the name): the Spans and Errors columns
/// would leave the name no room.
pub const LIST_FULL: f32 = 300.0;
/// The least room one label of the waterfall's time scale takes.
pub const TICK_W: f32 = 100.0;

/// How many steps the time scale of a lane `lane` wide is cut in (1 to 4):
/// each label gets `TICK_W`.
pub fn scale_steps(lane: f32) -> u64 {
    ((lane / TICK_W).floor() as u64).clamp(1, 4)
}

/// The widths the user set by dragging, for the whole app (`otel_tab.tsv`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Widths {
    pub list: f32,
    pub detail: f32,
    pub name: f32,
}

impl Default for Widths {
    fn default() -> Self {
        Widths { list: 300.0, detail: 320.0, name: 240.0 }
    }
}

/// One of the tab's three splitters.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Split {
    /// Between the trace list and the waterfall.
    List,
    /// The left edge of the span details.
    Detail,
    /// Between the waterfall's names and its bars.
    Name,
}

impl Widths {
    pub fn get(&self, s: Split) -> f32 {
        match s {
            Split::List => self.list,
            Split::Detail => self.detail,
            Split::Name => self.name,
        }
    }

    pub fn with(mut self, s: Split, v: f32) -> Self {
        match s {
            Split::List => self.list = v,
            Split::Detail => self.detail = v,
            Split::Name => self.name = v,
        }
        self
    }

    /// `list 300` lines, one per width.
    pub fn to_text(&self) -> String {
        format!("list\t{}\ndetail\t{}\nname\t{}\n", self.list.round(), self.detail.round(), self.name.round())
    }

    /// What `to_text` wrote; a line missing or unreadable keeps its default.
    pub fn from_text(t: &str) -> Self {
        let mut w = Widths::default();
        for line in t.lines() {
            let Some((k, v)) = line.split_once('\t') else { continue };
            let Ok(v) = v.trim().parse::<f32>() else { continue };
            if !v.is_finite() || v <= 0.0 {
                continue;
            }
            match k.trim() {
                "list" => w.list = v,
                "detail" => w.detail = v,
                "name" => w.name = v,
                _ => {}
            }
        }
        w
    }
}

/// The widths as drawn in a tab `avail` wide: the waterfall keeps
/// `WATERFALL_MIN` first. When the details do not fit beside it they lie
/// over its right edge (`overlay`) instead of pushing it away.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fitted {
    pub list: f32,
    pub detail: f32,
    pub name: f32,
    pub overlay: bool,
    /// The waterfall's width.
    pub fall: f32,
}

pub fn fit(avail: f32, want: Widths, detail: bool) -> Fitted {
    let avail = avail.max(0.0);
    let list = want.list.max(LIST_MIN).min((avail - WATERFALL_MIN).max(LIST_MIN));
    let want_detail = want.detail.max(DETAIL_MIN);
    let (detail_w, overlay) = if !detail {
        (0.0, false)
    } else if avail - list - WATERFALL_MIN >= want_detail {
        (want_detail, false)
    } else {
        (want_detail.min((avail - list).max(DETAIL_MIN)), true)
    };
    let fall = (avail - list - if overlay { 0.0 } else { detail_w }).max(0.0);
    let name = want.name.max(NAME_MIN).min((fall - LANE_MIN).max(NAME_MIN));
    Fitted { list, detail: detail_w, name, overlay, fall }
}

/// How narrow and how wide splitter `s` may make its part, in a tab `avail`
/// wide drawn as `f`.
pub fn drag_range(s: Split, avail: f32, f: &Fitted) -> (f32, f32) {
    let (lo, hi) = match s {
        Split::List => (LIST_MIN, avail - WATERFALL_MIN - if f.overlay { 0.0 } else { f.detail }),
        Split::Detail => (DETAIL_MIN, if f.overlay { avail - f.list } else { avail - f.list - WATERFALL_MIN }),
        Split::Name => (NAME_MIN, f.fall - LANE_MIN),
    };
    (lo, hi.max(lo))
}

/// The width splitter `s` sets when the pointer moved `dx` from where it
/// took it at `start`: the details' splitter is on their left edge, so they
/// grow as it goes left.
pub fn dragged(s: Split, start: f32, dx: f32, range: (f32, f32)) -> f32 {
    let v = if s == Split::Detail { start - dx } else { start + dx };
    v.clamp(range.0, range.1)
}
