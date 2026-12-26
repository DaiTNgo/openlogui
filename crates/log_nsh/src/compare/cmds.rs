//! Compare's Commands: "Compare: New…" (the picker, or a Compare tab at
//! once from arguments), "Compare: Next Difference" and "Previous Difference".

use crate::command::args::{Arg, ArgKind};
use crate::command::ctx::Ctx;
use crate::command::Command;
use crate::command::Scope;
use crate::spaces::entry::{CompareSide, CompareSpec, StartKeyword};
use crate::ws::*;
use super::{Outcome, Pane, Phase, Tab};
use log_core::compare::{RowKind, Shown, differing_values, layout};
use serde_json::{Value, json};

/// What Compare: New… takes instead of the picker.
pub const NEW_ARGS: &[Arg] = &[
    Arg::required("keyword", ArgKind::Text, "The Start Keyword: a Run starts at each line that contains it (like Search)."),
    Arg::optional("regex", ArgKind::Bool, "The keyword is a regular expression (default false)."),
    Arg::optional("left_run", ArgKind::Int, "The Run on the left, counted from 1 (needed; compare.runs lists them, `defaults` is what the picker chooses)."),
    Arg::optional("right_run", ArgKind::Int, "The Run on the right, counted from 1 (needed)."),
    Arg::optional("left", ArgKind::Int, "The id of the Log Space on the left (left out: the one the target's tab shows)."),
    Arg::optional("right", ArgKind::Int, "The id of the Log Space on the right (left out: the left's)."),
];

fn int(cx: &Ctx, name: &str) -> Option<i64> {
    cx.arg(name).and_then(Value::as_i64)
}

/// Compare: New…: without arguments the picker shows; with them the Compare tab opens
/// at once (it reads the Log Spaces in the background and says if a Run is not there).
pub fn new(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let shown = || cx.tab_view().ok().and_then(|v| v.file.with_untracked(|f| f.as_ref().map(|f| f.id)));
    if !cx.has_args() {
        let w = cx.window()?;
        super::picker::open(w, shown());
        return Ok(Value::Null);
    }
    let keyword = cx.text("keyword").map(str::trim).filter(|k| !k.is_empty()).ok_or("`keyword` is empty")?.to_string();
    let regex = cx.flag("regex").unwrap_or(false);
    let space = |name: &str, fallback: Option<u64>| -> Result<u64, String> {
        let id = int(cx, name).map(|i| i as u64).or(fallback).ok_or_else(|| "no Log Space is shown: give `left`".to_string())?;
        w.spaces.with_untracked(|v| v.iter().any(|e| e.id == id)).then_some(id).ok_or_else(|| format!("there is no Log Space {id}"))
    };
    let left = space("left", shown())?;
    let right = space("right", Some(left))?;
    let run = |name: &str| -> Result<Option<usize>, String> {
        match int(cx, name) {
            None => Ok(None),
            Some(n) if n >= 1 => Ok(Some(n as usize - 1)),
            Some(_) => Err(format!("`{name}` counts Runs from 1")),
        }
    };
    let (Some(l), Some(r)) = (run("left_run")?, run("right_run")?) else {
        return Err("give `left_run` and `right_run`: the Runs are counted from 1 (compare.runs lists them)".to_string());
    };
    let kw = StartKeyword { text: keyword, regex };
    let spec = CompareSpec { id: super::next_id(w), left: CompareSide { space: left, keyword: kw.clone(), run: l }, right: CompareSide { space: right, keyword: kw, run: r } };
    let id = spec.id;
    super::open(w, spec);
    Ok(json!({ "compare": id }))
}

/// The Compare tab shown, for Next / Previous Difference: the one of the window the user is in. An agent means the main window's.
fn shown_tab(cx: &Ctx) -> Result<u64, String> {
    let w = cx.window()?;
    let page = if cx.actor.is_some() { w.page.get_untracked() } else { crate::ws::page_in_hand(w) };
    match page {
        Some(Page::Compare(id)) => Ok(id),
        _ => Err("no Compare tab is shown".to_string()),
    }
}

/// The Compare tab `compare` names (an id from `compare.new`), else the one shown.
fn tab_of(cx: &Ctx) -> Result<u64, String> {
    match int(cx, "compare") {
        Some(id) => {
            let id = id as u64;
            cx.w.cmp.spec(id).map(|_| id).ok_or_else(|| format!("there is no Compare tab {id} (`compare.new` gives its id)"))
        }
        None => shown_tab(cx).map_err(|_| "give `compare` (the id `compare.new` returned): no Compare tab is shown".to_string()),
    }
}

/// The pane `side` names.
fn pane_arg(cx: &Ctx) -> Result<Pane, String> {
    match cx.text("side") {
        Some("left") => Ok(Pane::Left),
        Some("right") => Ok(Pane::Right),
        _ => Err("`side` is `left` or `right`".to_string()),
    }
}

pub fn next(cx: &Ctx) -> Result<Value, String> {
    let id = shown_tab(cx)?;
    super::step(cx.w, id, true);
    Ok(Value::Null)
}

pub fn previous(cx: &Ctx) -> Result<Value, String> {
    let id = shown_tab(cx)?;
    super::step(cx.w, id, false);
    Ok(Value::Null)
}

// ----- for agents: the Runs, the differences, Update, Open Line, folds ---------------------

/// What `compare.runs` takes.
pub const RUNS_ARGS: &[Arg] = &[
    Arg::required("space", ArgKind::Int, "The id of the Log Space (from get_state)."),
    Arg::required("keyword", ArgKind::Text, "The Start Keyword: a Run starts at each line that contains it."),
    Arg::optional("regex", ArgKind::Bool, "The keyword is a regular expression (default false)."),
    Arg::optional("from", ArgKind::Int, "The first Run to give, counted from 1 (default 1)."),
    Arg::optional("limit", ArgKind::Int, "How many Runs at most (default 100, at most 500)."),
];

/// Compare's Runs of a Log Space, as the picker lists them. The Log Space is
/// read first when it is not (then `{"reading": true}`: ask again).
pub fn runs(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let space = int(cx, "space").ok_or("give `space`")? as u64;
    let text = cx.text("keyword").map(str::trim).filter(|k| !k.is_empty()).ok_or("`keyword` is empty")?.to_string();
    let kw = StartKeyword { text, regex: cx.flag("regex").unwrap_or(false) };
    if !w.spaces.with_untracked(|v| v.iter().any(|e| e.id == space)) {
        return Err(format!("there is no Log Space {space}"));
    }
    let from = int(cx, "from").unwrap_or(1).max(1) as usize;
    let limit = int(cx, "limit").unwrap_or(100).clamp(1, 500) as usize;
    let compiled = match super::build::compile(&kw) {
        Ok(Some(c)) => c,
        Ok(None) => return Err("`keyword` is empty".to_string()),
        Err(bad) => return Err(bad.message),
    };
    let Some(sp) = crate::spaces::show::loaded_space_untracked(w, space) else {
        // Not read yet: it is, quietly, and the next call finds it.
        super::with_space(w, space, |_, _| {});
        return Ok(json!({ "reading": true, "note": "the Log Space is being read: call again in a moment" }));
    };
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let all = super::build::list_runs(&sp.space, &compiled, &cancel).ok_or("the Log Space could not be read")?;
    let total = all.len();
    let page: Vec<Value> = all
        .iter()
        .enumerate()
        .skip(from - 1)
        .take(limit)
        .map(|(i, r)| {
            json!({
                "run": i + 1,
                "start": r.start_text,
                "start_row": r.info.rows.start,
                "lines": r.info.lines(),
                "duration_s": r.info.duration,
                "has_error": r.info.has_error,
            })
        })
        .collect();
    let next = (from - 1 + page.len() < total).then(|| from + page.len());
    let defaults = {
        let infos: Vec<_> = all.iter().map(|r| r.info.clone()).collect();
        let right = log_core::compare::default_right(&infos);
        let left = log_core::compare::default_left(&infos, right);
        json!({ "left_run": left.map(|i| i + 1), "right_run": right.map(|i| i + 1) })
    };
    Ok(json!({ "space": space, "total": total, "runs": page, "next_from": next, "defaults": defaults }))
}

/// What `compare.diff` takes.
pub const DIFF_ARGS: &[Arg] = &[
    Arg::optional("compare", ArgKind::Int, "The id `compare.new` returned (left out: the Compare tab shown)."),
    Arg::optional("from", ArgKind::Int, "The first difference to give, counted from 1 (default 1)."),
    Arg::optional("limit", ArgKind::Int, "How many differences at most (default 20, at most 200; a page also stops after about 500 rows, `next_from` says where to go on)."),
    Arg::optional("values", ArgKind::Bool, "true: gives the lines equal but for their values (cart=52, cart=31) instead; `from` and `limit` count these. `value_differences` says how many there are."),
];

/// One line of a side, as the rows give it.
fn line_json(b: &super::Built, i: usize) -> Value {
    let l = &b.side.lines[i];
    json!({ "line": i, "log_row": b.rows.get(i), "level": super::view::level_name(l.level), "message": l.message, "dt_s": l.dt, "source": l.source })
}

fn kind_name(k: RowKind) -> &'static str {
    match k {
        RowKind::Same => "same",
        RowKind::Level => "level",
        RowKind::LeftOnly => "left_only",
        RowKind::RightOnly => "right_only",
    }
}

/// The rows of `o` equal but for their values: what the page paints yellow. The two messages normalize alike, so other text is other values.
fn value_rows(o: &Outcome) -> Vec<usize> {
    let differ = |r: &log_core::compare::Row| match (r.kind, r.left, r.right) {
        (RowKind::Same, Some(l), Some(rr)) => o.left.side.lines[l].message != o.right.side.lines[rr].message,
        _ => false,
    };
    o.cmp.rows.iter().enumerate().filter(|&(_, r)| differ(r)).map(|(i, _)| i).collect()
}

/// Row `r` of `o` (one of [`value_rows`]): both lines, and each pair of values that differ, left then right.
fn value_row_json(o: &Outcome, r: usize) -> Value {
    let row = o.cmp.rows[r];
    let (Some(l), Some(rr)) = (row.left, row.right) else { return Value::Null };
    let (a, b) = (&o.left.side.lines[l].message, &o.right.side.lines[rr].message);
    let (left, right) = differing_values(a, b);
    let values: Vec<Value> = left.into_iter().zip(right).map(|(x, y)| json!([&a[x], &b[y]])).collect();
    json!({ "row": r, "left": line_json(&o.left, l), "right": line_json(&o.right, rr), "values": values })
}

/// The most rows one page of `compare.diff` holds.
const DIFF_ROWS: usize = 500;

/// Where the two Runs part and every difference, with the rows of both
/// sides, paged by difference; with `values`, the equal lines whose values differ.
pub fn diff(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let id = tab_of(cx)?;
    let tab = w.cmp.tab(id);
    let Some(o) = tab.outcome.clone() else {
        super::shown(w, id);
        return Ok(match tab.phase {
            Phase::Failed(why) => json!({ "compare": id, "phase": "failed", "why": why }),
            _ => json!({ "compare": id, "phase": "reading", "note": "the two Log Spaces are being read: call again in a moment" }),
        });
    };
    let from = int(cx, "from").unwrap_or(1).max(1) as usize;
    let limit = int(cx, "limit").unwrap_or(20).clamp(1, 200) as usize;
    let side = |b: &super::Built, pane: Pane| {
        json!({
            "space": b.space, "name": b.name, "run": b.run_no, "start": b.run.start_text, "lines": b.side.lines.len(),
            "cut_at_10000_lines": b.side.truncated, "live": b.live, "new_lines": super::has_new_lines(w, &o, pane),
        })
    };
    let by_value = value_rows(&o);
    let values = cx.flag("values").unwrap_or(false);
    let total = o.cmp.differences.len();
    let end = if values { by_value.len() } else { total };
    let mut out = Vec::new();
    let mut rows_used = 0;
    let mut at = from - 1;
    if values {
        out.extend(by_value.iter().skip(at).take(limit).map(|&r| value_row_json(&o, r)));
        at += out.len();
    }
    while !values && at < total && out.len() < limit {
        let range = o.cmp.differences[at].clone();
        if !out.is_empty() && rows_used + range.len() > DIFF_ROWS {
            break;
        }
        rows_used += range.len();
        let rows: Vec<Value> = range
            .clone()
            .map(|r| {
                let row = o.cmp.rows[r];
                json!({
                    "row": r,
                    "kind": kind_name(row.kind),
                    "left": row.left.map(|i| line_json(&o.left, i)),
                    "right": row.right.map(|i| line_json(&o.right, i)),
                })
            })
            .collect();
        out.push(json!({ "difference": at + 1, "rows": rows }));
        at += 1;
    }
    let summary = o.summary.as_ref().map(|s| {
        json!({
            "kind": kind_name(s.kind), "dt_s": s.dt, "message": s.message,
            "levels": s.levels.map(|(a, b)| [super::view::level_name(a), super::view::level_name(b)]),
        })
    });
    Ok(json!({
        "compare": id,
        "phase": "ready",
        "left": side(&o.left, Pane::Left),
        "right": side(&o.right, Pane::Right),
        "rows": o.cmp.rows.len(),
        "differences": total,
        "value_differences": by_value.len(),
        "first_difference": summary,
        "current": tab.difference.map(|d| d + 1),
        "only_differences": tab.only_differences,
        "from": from,
        "page": out,
        "next_from": (at < end).then_some(at + 1),
    }))
}

/// What `compare.update` takes.
pub const UPDATE_ARGS: &[Arg] = &[Arg::optional("compare", ArgKind::Int, "The id `compare.new` returned (left out: the Compare tab shown).")];

/// "New lines · Update": the two Log Spaces are read again and compared.
pub fn update(cx: &Ctx) -> Result<Value, String> {
    let id = tab_of(cx)?;
    if cx.w.cmp.tab(id).outcome.is_none() {
        return Err("the Compare tab has not been read yet: use `compare.diff`".to_string());
    }
    super::compute(cx.w, id, true);
    Ok(json!({ "compare": id, "note": "reading again: `compare.diff` gives the result when it is done" }))
}

/// What `compare.open_line` takes.
pub const OPEN_LINE_ARGS: &[Arg] = &[
    Arg::optional("compare", ArgKind::Int, "The id `compare.new` returned (left out: the Compare tab shown)."),
    Arg::required("side", ArgKind::OneOf(&["left", "right"]), "Which half of the row."),
    Arg::required("row", ArgKind::Int, "The row of the comparison (`row` in `compare.diff`)."),
];

/// Open Line: the line of a row opens in its Log Space's tab, selected.
pub fn open_line(cx: &Ctx) -> Result<Value, String> {
    let w = cx.window()?;
    let id = tab_of(cx)?;
    let pane = pane_arg(cx)?;
    let row = int(cx, "row").filter(|r| *r >= 0).ok_or("give `row`")? as usize;
    let o = w.cmp.tab(id).outcome.ok_or("the Compare tab has not been read yet: use `compare.diff`")?;
    let r = o.cmp.rows.get(row).ok_or_else(|| format!("there is no row {row}: the comparison has {}", o.cmp.rows.len()))?;
    if match pane { Pane::Left => r.left, Pane::Right => r.right }.is_none() {
        return Err("that side has no line in this row".to_string());
    }
    w.cmp.update(id, |t: &mut Tab| {
        t.at = Some((row, pane));
        t.difference = o.cmp.difference_of(row);
    });
    super::open_line(w, id);
    Ok(json!({ "compare": id, "space": o.built(pane).space }))
}

/// What `compare.fold` takes.
pub const FOLD_ARGS: &[Arg] = &[
    Arg::optional("compare", ArgKind::Int, "The id `compare.new` returned (left out: the Compare tab shown)."),
    Arg::optional("only_differences", ArgKind::Bool, "Leave the equal rows out (true) or show them (false)."),
    Arg::optional("open", ArgKind::Int, "A row of the comparison inside a fold of equal rows: that fold opens."),
    Arg::optional("close_all", ArgKind::Bool, "Fold the equal rows again (every fold opened is closed)."),
];

/// The folds and "Only differences" of a Compare tab, as its page keeps them.
pub fn fold(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let id = tab_of(cx)?;
    let o = w.cmp.tab(id).outcome.ok_or("the Compare tab has not been read yet: use `compare.diff`")?;
    let (only, open, close_all) = (cx.flag("only_differences"), int(cx, "open"), cx.flag("close_all").unwrap_or(false));
    if only.is_none() && open.is_none() && !close_all {
        return Err("give `only_differences`, `open` or `close_all`".to_string());
    }
    let mut start = None;
    if let Some(row) = open {
        let row = usize::try_from(row).map_err(|_| "`open` counts rows from 0".to_string())?;
        let all = layout(&o.cmp, false, &Default::default());
        start = all.iter().find_map(|s| match s {
            Shown::Fold(r) if r.contains(&row) => Some(r.start),
            _ => None,
        });
        if start.is_none() {
            return Err(format!("row {row} is not inside a fold of equal rows"));
        }
    }
    w.cmp.update(id, |t: &mut Tab| {
        if let Some(on) = only {
            t.only_differences = on;
        }
        if close_all {
            t.open.clear();
        }
        if let Some(s) = start {
            t.open.insert(s);
        }
    });
    let t = w.cmp.tab(id);
    Ok(json!({ "compare": id, "only_differences": t.only_differences, "open_folds": t.open.iter().collect::<Vec<_>>() }))
}

/// New…, Next Difference, Previous Difference, and what an agent reads and does besides.
pub fn commands() -> Vec<Command> {
    vec![
        // Compare: two Runs of a Log Space side by side. New… asks (the picker) unless it is given arguments.
        Command { asks: true, args: crate::compare::cmds::NEW_ARGS, ..Command::view("compare.new", "Compare", "New…", crate::compare::cmds::new) },
        Command::view("compare.next", "Compare", "Next Difference", crate::compare::cmds::next),
        Command::view("compare.previous", "Compare", "Previous Difference", crate::compare::cmds::previous),
        Command { args: RUNS_ARGS, palette: false, ..Command::view("compare.runs", "Compare", "List Runs", runs) },
        Command { args: DIFF_ARGS, palette: false, ..Command::view("compare.diff", "Compare", "Read Differences", diff) },
        Command { args: UPDATE_ARGS, ..Command::view("compare.update", "Compare", "New lines · Update", update) },
        Command { args: OPEN_LINE_ARGS, palette: false, scope: Scope::Window, ..Command::view("compare.open_line", "Compare", "Open Line", open_line) },
        Command { args: FOLD_ARGS, palette: false, ..Command::view("compare.fold", "Compare", "Folds and Only Differences", fold) },
    ]
}
