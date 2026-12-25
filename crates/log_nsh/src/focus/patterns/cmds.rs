//! The Patterns tab's Commands for agents (MCP parity 09, ADR-0042, ADR-0025):
//! what the list, its row menu and the Hide / Focus cards do, with `args`.
//!
//! The tab itself keeps its state in signals of the group's body, which exist
//! only while the group is drawn. These Commands work on the View of their
//! run (an Agent Tab in the background too) and read the patterns of its Log
//! Space themselves: the model of the Log Space the tab last showed when it is
//! the right one (`KEPT`), else one of their own (`HEADLESS`, a few kept),
//! mined by the same background Scan. While the Scan runs a Command answers
//! `ready: false` with how far it is: run it again.
//!
//! Counted rows as in the tab: `over` is `main` (every Parent Line of the
//! view) or `focus` (the lines the View's Filter and Search pass).
//!
//! A pattern is named by the `id` `patterns.list` gives. It holds while the
//! Log Space is the same one: list again when a Command says there is none.

use super::*;
use crate::filter::compute::{stop_focusing, undo_point};
use crate::command::args::{Arg, ArgKind};
use crate::command::ctx::Ctx;
use crate::command::{Command, Scope};
use crate::ws::TabView;
use log_core::pattern::slots::slot_names;
use log_core::pattern::values::{MAX_VALUES, TOP};
use serde_json::{Value, json};
use std::collections::HashMap;

thread_local! {
    /// Models these Commands made for Log Spaces the tab does not show (by Log Space key); a few are kept.
    static HEADLESS: RefCell<HashMap<u64, ByPtr<Model>>> = RefCell::new(HashMap::new());
}

/// Models kept for Agent Tabs at most.
const KEEP: usize = 4;

/// How long a Command waits for a Scan of at most `FEW` lines to end: the new lines of a Live
/// Log Space are read by then, else one that never rests would always answer "still counting".
/// It holds the UI thread, so two frames at most.
const WAIT: Duration = Duration::from_millis(30);
const FEW: usize = 20_000;

/// Rows `patterns.list` gives when `limit` is left out, and at most.
const LIMIT: usize = 50;
const LIMIT_MAX: usize = 500;

const OVER: Arg = Arg::optional("over", ArgKind::OneOf(&["main", "focus"]), "What the patterns count: main (default): every line of the Main View; focus: the lines the Filter and Search pass.");
const ID: Arg = Arg::required("id", ArgKind::Int, "The pattern's `id` from patterns.list.");

/// What Patterns: List takes.
pub const LIST: &[Arg] = &[
    OVER,
    Arg::optional("sort", ArgKind::OneOf(&["count", "level", "first", "last"]), "count (default): most lines first; level: highest level first; first: started last first (what started late); last: seen last first (what is still happening)."),
    Arg::optional("find", ArgKind::Text, "Only patterns whose text contains this, in any case."),
    Arg::optional("level", ArgKind::Text, "Only patterns whose highest level is one of these, separated by commas: fatal, error, warn, info, debug, verbose, none (no level)."),
    Arg::optional("since", ArgKind::Time, "New since: a time of the log (10:05, -15m back from the newest line, a date); patterns first seen at or after it are `new`."),
    Arg::optional("only_new", ArgKind::Bool, "true: only the new patterns (needs `since`)."),
    Arg::optional("limit", ArgKind::Int, "How many patterns to give (default 50, at most 500)."),
];

/// What Patterns: Values takes.
pub const VALUES: &[Arg] = &[ID, OVER, Arg::optional("limit", ArgKind::Int, "How many values per ∅ to give, most frequent first (default 10, at most 1000).")];

/// What Patterns: Go to takes.
pub const GO: &[Arg] = &[
    ID,
    Arg::optional("to", ArgKind::OneOf(&["first", "last", "next", "prev"]), "first (default) or last line of the pattern; next or prev: after / before the selected line (round the end)."),
    OVER,
];

/// What Patterns: Focus and Stop Focusing take.
pub const FOCUS: &[Arg] = &[
    Arg::optional("id", ArgKind::Int, "The pattern's `id` from patterns.list."),
    Arg::optional("slot", ArgKind::Int, "With `value`: which ∅ of the pattern (from 1, as patterns.values numbers them); left out: the first ∅ that has the value."),
    Arg::optional("value", ArgKind::Text, "Fix one wildcard to this value (one of patterns.values): Focus on this value."),
    Arg::optional("text", ArgKind::Text, "Stop Focusing only: the condition by its text, as `focused_on` of patterns.list gives it."),
];

/// What Patterns: Focus takes (a pattern is needed).
const FOCUS_ON: &[Arg] = &[
    ID,
    FOCUS[1],
    FOCUS[2],
];

/// What Patterns: Hide takes.
pub const HIDE: &[Arg] = &[ID];

/// What Patterns: Show Again takes.
pub const SHOW_AGAIN: &[Arg] = &[
    Arg::optional("id", ArgKind::Int, "The pattern's `id` from patterns.list."),
    Arg::optional("text", ArgKind::Text, "The pattern by its text, as `hidden` of patterns.list gives it (the lines of a hidden pattern are not kept, so it has no count)."),
];

/// What Patterns: New Since takes.
pub const SINCE: &[Arg] = &[
    Arg::optional("since", ArgKind::Text, "A time of the log (10:05, -15m back from the newest line, a date); \"\" clears New since."),
    Arg::optional("from", ArgKind::OneOf(&["line", "break", "opened"]), "Instead of `since`: the time of the selected line, or of a live Log Space the last Break or when Patterns was first opened."),
    Arg::optional("only_new", ArgKind::Bool, "true (default): only the new patterns are listed; false: all, the new ones marked."),
];

/// Patterns: List, Values, Go to, Focus, Stop Focusing, Hide, Show Again, New Since (parity 09). The window's own Show is in `bottom/`.
pub fn commands() -> Vec<Command> {
    let agent = |id: &'static str, group: &'static str, title: &'static str, args: &'static [Arg], run: fn(&Ctx) -> Result<Value, String>| Command { palette: false, log_only: true, args, ..Command::view(id, group, title, run) };
    vec![
        agent("patterns.list", "Patterns", "List", LIST, list),
        agent("patterns.values", "Patterns", "Values", VALUES, values),
        agent("patterns.go", "Patterns", "Go to", GO, go),
        agent("patterns.focus", "Patterns", "Focus on Pattern", FOCUS_ON, focus),
        agent("patterns.unfocus", "Patterns", "Stop Focusing", FOCUS, unfocus),
        agent("patterns.hide", "Patterns", "Hide Pattern", HIDE, hide),
        agent("patterns.show_again", "Patterns", "Show Pattern Again", SHOW_AGAIN, show_again),
        // The tab's own New since: only where the tab shows.
        Command { scope: Scope::Window, ..agent("patterns.since", "Patterns", "New Since", SINCE, since) },
    ]
}

// ----- the patterns of the View's Log Space ----------------------------------------------------

/// What one of these Commands works on once the patterns are mined.
struct Ready {
    v: TabView,
    sp: SharedSpace,
    m: ByPtr<Model>,
}

/// What the Scan has got to: the Command is to be run again.
fn counting(sp: &SharedSpace, m: &Model) -> Value {
    let p = m.progress();
    json!({
        "ready": false,
        "counting": true,
        "progress_percent": (p.fraction() * 100.0) as u32,
        "lines_read": p.scanned,
        "lines": p.total,
        "patterns_so_far": p.patterns,
        "log_space": sp.id,
        "message": "Still counting the patterns of this Log Space: run this command again in a moment",
    })
}

/// The model of `sp`, its Scan going on from the lines that came since; a new one when there is none.
fn model_of(w: Ws, sp: &SharedSpace) -> ByPtr<Model> {
    let sources = sources_of(&sp.space);
    let now: Vec<Seen> = sources.iter().enumerate().map(|(i, s)| Seen { key: sp.space.files.get(i).and_then(|f| f.row_key()), lines: s.lines() }).collect();
    let scope = crate::live::scope::scope_of(w, sp.id).compile().key().to_string();
    let format = format_key(sp);
    let lineage = sp.space.lineage();
    let key = sp.key();
    let kept = KEPT.with(|k| k.borrow().clone());
    let own = HEADLESS.with(|h| h.borrow().get(&key).cloned());
    for m in [kept, own].into_iter().flatten().filter(|m| m.key == key && m.scope == scope && m.format == format) {
        let Some(plan) = reconcile(&m.seen.borrow(), &now) else { continue };
        let same = m.lineage.get() == lineage && *m.seen.borrow() == now;
        if !same && !m.scanning() {
            go_on_scan(&m, lineage, sources, now, &plan);
        }
        return m;
    }
    let m = ByPtr(Rc::new(new_model(sp, scope, format, sources, now)));
    HEADLESS.with(|h| {
        let mut h = h.borrow_mut();
        if h.len() >= KEEP {
            h.clear();
        }
        h.insert(key, m.clone());
    });
    m
}

/// The View's Log Space with its patterns mined. `Err(answer)`: the Scan is not done, the answer says how far.
fn ready(cx: &Ctx) -> Result<Result<Ready, Value>, String> {
    let v = cx.tab_view()?;
    let sp = v.file.get_untracked().ok_or_else(|| crate::command::ctx::NO_LOG.to_string())?;
    let m = model_of(cx.w, &sp);
    if let Some(e) = m.progress().error {
        return Err(format!("the patterns could not be mined: {e}"));
    }
    let start = Instant::now();
    while m.scanning() && m.progress().total <= FEW && start.elapsed() < WAIT {
        std::thread::sleep(Duration::from_millis(1));
    }
    if m.scanning() {
        return Ok(Err(counting(&sp, &m)));
    }
    Ok(Ok(Ready { v, sp, m }))
}

/// The Focus's rows of View `v` as the tab counts them (Search ∩ Filter): `None` when it lists nothing to count.
fn focus_rows_of(v: &TabView, key: u64) -> Option<Arc<RowSet>> {
    let found = v.found.get_untracked();
    let searching = found.compiled.is_some();
    let s_rows = if found.space == key { found.rows.clone() } else { Arc::new(RowSet::new()) };
    let f_rows = match v.passing.get_untracked() {
        Some(p) if p.space == key => match p.rows {
            FilterPass::Rows(r) => Some(r),
            FilterPass::All { .. } => None,
        },
        _ => None,
    };
    match (f_rows, searching) {
        (Some(f), true) => Some(Arc::new(s_rows.intersect(&f))),
        (Some(f), false) => Some(f),
        (None, true) => Some(s_rows),
        (None, false) => None,
    }
}

fn over_of(cx: &Ctx) -> Over {
    if cx.text("over") == Some("focus") { Over::Focus } else { Over::Main }
}

fn snapshot_of(r: &Ready, over: Over) -> Snapshot {
    let counting = match over {
        Over::Main => Counting::Main,
        Over::Focus => Counting::Focus(focus_rows_of(&r.v, r.sp.key())),
    };
    compute(&r.sp.space, &r.m.table, counting)
}

fn id_of(cx: &Ctx) -> Result<PatternId, String> {
    let n = cx.arg("id").and_then(Value::as_i64).ok_or("missing `id`")?;
    u32::try_from(n).map(PatternId).map_err(|_| format!("{n} is not a pattern id (patterns.list gives them)"))
}

fn no_pattern(id: PatternId) -> String {
    format!("there is no pattern {} among the lines counted (patterns.list gives the ids; the Log Space may have changed)", id.0)
}

/// The template of pattern `id`.
fn template_of(r: &Ready, id: PatternId) -> Result<Template, String> {
    if id.is_other() {
        return Err("\"Other messages\" is no pattern: it holds the messages after the cap".into());
    }
    r.m.table.read().template(id).cloned().ok_or_else(|| no_pattern(id))
}

fn secs(t: Option<f64>) -> Value {
    t.map_or(Value::Null, |s| Value::String(full_time(s)))
}

/// The `level` argument: names separated by commas, empty for all levels.
fn levels_of(typed: &str) -> Result<Vec<log_core::model::LogLevel>, String> {
    use log_core::model::LogLevel::*;
    typed
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| match s.to_ascii_lowercase().as_str() {
            "fatal" => Ok(Fatal),
            "error" => Ok(Error),
            "warn" => Ok(Warn),
            "info" => Ok(Info),
            "debug" => Ok(Debug),
            "verbose" => Ok(Verbose),
            "none" => Ok(Unknown),
            _ => Err(format!("`level` \"{s}\" is not one of fatal, error, warn, info, debug, verbose, none")),
        })
        .collect()
}

// ----- List ----------------------------------------------------------------------------------

/// Patterns: List: the rows of the Patterns tab, as its sort, Find, level and New since narrow them.
fn list(cx: &Ctx) -> Result<Value, String> {
    let r = match ready(cx)? {
        Ok(r) => r,
        Err(counting) => return Ok(counting),
    };
    let over = over_of(cx);
    let snap = snapshot_of(&r, over);
    let sort = match cx.text("sort") {
        Some("level") => Sort::Level,
        Some("first") => Sort::First,
        Some("last") => Sort::Last,
        _ => Sort::Count,
    };
    let since = match cx.text("since").map(str::trim).filter(|s| !s.is_empty()) {
        Some(typed) => Some(read_since(typed, &r.sp.space).ok_or_else(|| format!("`since` \"{typed}\" is not a time of this log (10:05, -15m, 2026-12-14 10:05:00)"))?),
        None => None,
    };
    let only_new = cx.flag("only_new").unwrap_or(false);
    if only_new && since.is_none() {
        return Err("`only_new` needs `since`".into());
    }
    let levels = levels_of(cx.text("level").unwrap_or_default())?;
    let narrow = Narrow { find: cx.text("find").unwrap_or_default().to_string(), since, only_new, levels };
    let order = ordering::arrange(&snap.items, sort, &narrow);
    let limit = cx.arg("limit").and_then(Value::as_i64).map_or(LIMIT, |n| (n.max(1) as usize).min(LIMIT_MAX));
    let table = r.m.table.read();
    let focus = r.v.filter.get_untracked();
    let items: Vec<Value> = order
        .iter()
        .take(limit)
        .map(|&i| {
            let it = &snap.items[i];
            let focused = table.template(it.id).is_some_and(|t| focus.focuses_on(t));
            json!({
                "id": it.id.0,
                "text": it.text,
                "count": it.counted.count,
                "share": if snap.total == 0 { 0.0 } else { it.counted.count as f64 / snap.total as f64 },
                "first_row": it.counted.first,
                "last_row": it.counted.last,
                "first_time": secs(it.first_time),
                "last_time": secs(it.last_time),
                "level": Some(level_text(it.level)).filter(|l| !l.is_empty()),
                "rhythm": it.counted.spark,
                "wildcards": it.text.matches(WILD).count(),
                "new": since.is_some() && ordering::is_new(it, since),
                "focused": focused,
                "hideable": it.hideable,
                "other": it.id.is_other(),
            })
        })
        .collect();
    let first = snap.items.iter().filter_map(|i| i.first_time).fold(None, |a: Option<f64>, t| Some(a.map_or(t, |a| a.min(t))));
    let last = snap.items.iter().filter_map(|i| i.last_time).fold(None, |a: Option<f64>, t| Some(a.map_or(t, |a| a.max(t))));
    let hidden: Vec<String> = crate::live::scope::scope_of(cx.w, r.sp.id).patterns.iter().map(|p| p.text()).collect();
    Ok(json!({
        "ready": true,
        "over": if over == Over::Focus { "focus" } else { "main" },
        "lines": snap.total,
        "patterns": snap.patterns,
        "capped": snap.capped,
        "notice": snap.notice,
        "matching": order.len(),
        "shown": items.len(),
        "rhythm_buckets": SPARK,
        "span": { "from": secs(first), "to": secs(last) },
        "items": items,
        "focused_on": focus.patterns.iter().map(|p| p.text()).collect::<Vec<_>>(),
        "hidden": hidden,
    }))
}

// ----- Values ----------------------------------------------------------------------------------

/// The pattern `id` of snapshot `snap`, with its walk.
fn item_walk(snap: &Snapshot, id: PatternId) -> Result<(Item, Walk), String> {
    let item = snap.items.iter().find(|i| i.id == id).cloned().ok_or_else(|| no_pattern(id))?;
    Ok((item, Walk::new(snap.rows.rows(id), &snap.counted)))
}

/// The values behind the wildcards of pattern `id` as the tab reads them, `limit` of each.
fn read_values(r: &Ready, snap: &Snapshot, id: PatternId, limit: usize) -> Result<(Item, Template, Values), String> {
    let template = template_of(r, id)?;
    let (item, walk) = item_walk(snap, id)?;
    let of = walk.len();
    let vals = tally_top(&r.sp.space, template.clone(), &walk, of, None, limit);
    Ok((item, template, vals))
}

/// Patterns: Values: what the ∅ of a pattern stand for (the tab's ∅ chip), most frequent first; each ∅ has its name, kind (varied, same or different on every line), number of distinct values and first value read.
fn values(cx: &Ctx) -> Result<Value, String> {
    let r = match ready(cx)? {
        Ok(r) => r,
        Err(counting) => return Ok(counting),
    };
    let id = id_of(cx)?;
    let snap = snapshot_of(&r, over_of(cx));
    let limit = cx.arg("limit").and_then(Value::as_i64).map_or(TOP, |n| (n.max(1) as usize).min(MAX_VALUES));
    let (item, template, vals) = read_values(&r, &snap, id, limit)?;
    let names = slot_names(&template);
    let slots: Vec<Value> = vals
        .slots
        .iter()
        .enumerate()
        .map(|(n, s)| {
            json!({
                "slot": n + 1,
                "name": names.get(n),
                "kind": s.kind.as_str(),
                "distinct": s.distinct,
                "first": s.first,
                "lines": s.total,
                "more_values": s.more,
                "values": s.values.iter().map(|v| json!({
                    "value": v.text,
                    "count": v.count,
                    "share": if s.total == 0 { 0.0 } else { v.count as f64 / s.total as f64 },
                    "focusable": v.fix.clone().and_then(|f| template.fixed(n, f)).is_some(),
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    Ok(json!({ "ready": true, "id": id.0, "text": item.text, "lines_read": vals.read, "lines": vals.of, "slots": slots }))
}

// ----- Go to ---------------------------------------------------------------------------------

/// Patterns: Go to: the first, last, next or previous line of a pattern selected (the row menu's Go to first / last, N and ⇧N).
fn go(cx: &Ctx) -> Result<Value, String> {
    let r = match ready(cx)? {
        Ok(r) => r,
        Err(counting) => return Ok(counting),
    };
    let id = id_of(cx)?;
    let snap = snapshot_of(&r, over_of(cx));
    let (_, walk) = item_walk(&snap, id)?;
    let current = r.v.selected.get_untracked();
    let to = cx.text("to").unwrap_or("first");
    let step = match (to, current) {
        ("last", _) | ("prev", None) => walk.last(),
        ("next", Some(cur)) => walk.next_after(cur),
        ("prev", Some(cur)) => walk.prev_before(cur),
        _ => walk.first(),
    };
    let Some(s) = step else { return Err("this pattern has no line among the lines counted".into()) };
    cx.show_line(s.row);
    Ok(json!({ "selected": s.row, "k": s.k, "of": s.n, "wrapped": s.wrapped }))
}

// ----- Focus and Stop Focusing -----------------------------------------------------------------

/// The pattern condition of `id` with `value` fixed in `slot` (first ∅ that has it when `slot` is left out), or the pattern itself without `value`.
fn condition_of(cx: &Ctx, r: &Ready, id: PatternId) -> Result<(Template, String), String> {
    let template = template_of(r, id)?;
    let text = template.text();
    let Some(value) = cx.text("value") else { return Ok((template, text)) };
    let snap = snapshot_of(r, Over::Main);
    let (_, _, vals) = read_values(r, &snap, id, MAX_VALUES)?;
    let only = cx.arg("slot").and_then(Value::as_i64);
    for (n, slot) in vals.slots.iter().enumerate() {
        if only.is_some_and(|s| s != n as i64 + 1) {
            continue;
        }
        let Some(v) = slot.values.iter().find(|v| v.text == value) else { continue };
        let Some(fixed) = v.fix.clone().and_then(|f| template.fixed(n, f)) else { continue };
        return Ok((fixed, format!("{text} = {value}")));
    }
    Err(format!("no ∅ of pattern {} has the value \"{value}\" among its {MAX_VALUES} most frequent (patterns.values lists them, `limit` for more than {TOP})", id.0))
}

/// What Focus holds now, for the answer.
fn focus_state(v: &TabView) -> Value {
    json!({ "focused_on": v.filter.with_untracked(|f| f.patterns.iter().map(|p| p.text()).collect::<Vec<_>>()) })
}

/// Patterns: Focus on Pattern: a pattern condition of the Filter, with one Undo step (the row menu's Focus on pattern; `value`: Focus on this value).
fn focus(cx: &Ctx) -> Result<Value, String> {
    let r = match ready(cx)? {
        Ok(r) => r,
        Err(counting) => return Ok(counting),
    };
    let id = id_of(cx)?;
    let (template, text) = condition_of(cx, &r, id)?;
    let (w, v) = (cx.w, r.v);
    let before = undo_point(w, v.into());
    if !v.filter.with_untracked(|f| !f.focuses_on(&template)) {
        return Ok(json!({ "changed": false, "message": "the Focus is on it already", "focus": focus_state(&v)["focused_on"] }));
    }
    v.filter.update(|f| {
        f.focus_pattern(template.clone());
    });
    if cx.on_screen() {
        let short: String = text.chars().take(60).collect();
        w.did(format!("Focus on pattern: {short}"), before);
        if !crate::bottom::in_sight(w, crate::bottom::FpTab::Focus) {
            crate::bottom::open_on(w, crate::bottom::FpTab::Focus);
        }
    }
    Ok(json!({ "changed": true, "text": text, "focus": focus_state(&v)["focused_on"] }))
}

/// Patterns: Stop Focusing: the × of a pattern condition (the Patterns card, the row menu's Stop focusing). By `id` (and `value`), or by `text` as `focused_on` gives it.
fn unfocus(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    let template = if let Some(text) = cx.text("text") {
        v.filter.with_untracked(|f| f.patterns.iter().find(|p| p.text() == text).cloned()).ok_or_else(|| format!("the Focus is not on \"{text}\" (patterns.list gives `focused_on`)"))?
    } else {
        let r = match ready(cx)? {
            Ok(r) => r,
            Err(counting) => return Ok(counting),
        };
        condition_of(cx, &r, id_of(cx)?)?.0
    };
    if !v.filter.with_untracked(|f| f.focuses_on(&template)) {
        return Err("the Focus is not on that pattern".into());
    }
    stop_focusing(cx.w, v.into(), &template);
    Ok(json!({ "changed": true, "focus": focus_state(&v)["focused_on"] }))
}

// ----- Hide and Show Again ---------------------------------------------------------------------

/// Patterns: Hide Pattern: a pattern condition of the Scope, so its lines (and their Continuation Lines) are dropped at once and no longer kept as they are read; one Undo step.
fn hide(cx: &Ctx) -> Result<Value, String> {
    let r = match ready(cx)? {
        Ok(r) => r,
        Err(counting) => return Ok(counting),
    };
    let id = id_of(cx)?;
    let template = template_of(&r, id)?;
    if !r.m.table.read().stats(id).is_some_and(|s| s.hideable()) {
        return Err("this pattern cannot be hidden: its lines all come before the first time, and those are always kept".into());
    }
    let text = template.text();
    let short = crate::live::scope::short(&text);
    let changed = crate::live::scope::change(cx.w, r.sp.id, move |s| { s.hide_pattern(template); }, move |_| format!("Dropped from the Main View: {short}"));
    Ok(json!({ "changed": changed, "hidden": crate::live::scope::scope_of(cx.w, r.sp.id).patterns.iter().map(|p| p.text()).collect::<Vec<_>>() }))
}

/// Patterns: Show Pattern Again: a pattern of the Scope's "Hidden by the Scope" list kept again from now on (lines already dropped stay dropped).
fn show_again(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    let sp = v.file.get_untracked().ok_or_else(|| crate::command::ctx::NO_LOG.to_string())?;
    let hidden = crate::live::scope::scope_of(cx.w, sp.id).patterns;
    let template = if let Some(text) = cx.text("text") {
        hidden.iter().find(|p| p.text() == text).cloned().ok_or_else(|| format!("\"{text}\" is not hidden by the Scope (patterns.list gives `hidden`)"))?
    } else {
        let r = match ready(cx)? {
            Ok(r) => r,
            Err(counting) => return Ok(counting),
        };
        let t = template_of(&r, id_of(cx)?)?;
        if !hidden.contains(&t) {
            return Err("that pattern is not hidden by the Scope".into());
        }
        t
    };
    let short = crate::live::scope::short(&template.text());
    crate::live::scope::change(cx.w, sp.id, move |s| { s.show_pattern_again(&template); }, move |_| format!("Showing again: {short}"));
    Ok(json!({ "changed": true, "hidden": crate::live::scope::scope_of(cx.w, sp.id).patterns.iter().map(|p| p.text()).collect::<Vec<_>>() }))
}

// ----- New since -------------------------------------------------------------------------------

/// Patterns: New Since: the Patterns tab's New since menu ("At a time…", since the current line, the last Break, this tab was opened; Clear). Shows the tab.
fn since(cx: &Ctx) -> Result<Value, String> {
    let w = cx.window()?;
    let sp = w.file.get_untracked().ok_or_else(|| crate::command::ctx::NO_LOG.to_string())?;
    let typed = match (cx.text("since").map(str::trim), cx.text("from")) {
        (Some(""), None) => String::new(),
        (Some(t), None) => {
            // Without a time in the log the tab lets go of New since.
            if own_time(&sp.space, sp.space.len().saturating_sub(1), true).is_none() || !super::head::since_reads(w, t) {
                return Err(format!("`since` \"{t}\" is not a time of this log (10:05, -15m, 2026-12-14 10:05:00)"));
            }
            t.to_string()
        }
        (None, Some(from)) => {
            let (at, none) = match from {
                "break" => (super::head::last_break(w, &sp), "there is no Break in this Log Space"),
                "opened" => {
                    let opened = KEPT.with(|k| k.borrow().as_ref().filter(|m| m.key == sp.key()).and_then(|m| m.opened_at));
                    (opened.filter(|_| crate::live::is_live(w, sp.id)), "Patterns was not opened yet on this Log Space, or it is not live")
                }
                _ => (w.selected.get_untracked().and_then(|row| own_time(&sp.space, row, true)), "no line with a time is selected"),
            };
            full_time(at.ok_or(none)?)
        }
        _ => return Err("give `since` or `from`".into()),
    };
    let only_new = !typed.is_empty() && cx.flag("only_new").unwrap_or(true);
    w.bottom.since_asked().set(Some((typed.clone(), only_new)));
    crate::bottom::open_on(w, crate::bottom::FpTab::Patterns);
    Ok(json!({ "since": typed, "only_new": only_new }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each takes `args` and is for agents; the ids are the ones the ticket names.
    #[test]
    fn the_patterns_commands_are_for_agents_and_take_args() {
        let all = commands();
        let ids: Vec<&str> = all.iter().map(|c| &*c.id).collect();
        assert_eq!(ids, ["patterns.list", "patterns.values", "patterns.go", "patterns.focus", "patterns.unfocus", "patterns.hide", "patterns.show_again", "patterns.since"]);
        assert!(all.iter().all(|c| !c.palette && !c.args.is_empty() && c.log_only));
    }

    #[test]
    fn focus_asks_for_a_pattern_and_stop_focusing_may_name_it_by_text() {
        let all = commands();
        let arg = |id: &str, name: &str| all.iter().find(|c| c.id == id).unwrap().args.iter().find(|a| a.name == name).map(|a| a.required);
        assert_eq!(arg("patterns.focus", "id"), Some(true));
        assert_eq!(arg("patterns.unfocus", "id"), Some(false));
        assert_eq!(arg("patterns.unfocus", "text"), Some(false));
        assert_eq!(arg("patterns.show_again", "text"), Some(false));
    }
}
