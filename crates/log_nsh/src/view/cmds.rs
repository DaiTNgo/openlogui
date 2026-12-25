//! Commands for what the user does on a View with the mouse that was no
//! Command yet (openspec agent-group-mcp, tasks 5.1–5.7): Search, Filter,
//! Columns, going to and selecting rows, Bookmarks, Markers, Highlight Rules
//! and Focus Tabs, each with `args` instead of a press.
//!
//! Each acts on the View of its [`Ctx`] (`Scope::View`): on an Agent Tab in
//! the background it changes only that View's signals (nothing of the
//! user's tab, the window's list or the tab shown); on the View shown it
//! does what the UI does there, through the UI's own functions (the status
//! bar's note and Undo included). What every View shares (Bookmarks,
//! Markers, the Bookmarks lists, Highlight Rules) changes as when the user
//! changes it. Each gives back what it did, as JSON (MCP's `run_command`
//! answers with it).
//!
//! The lists of these (Scope, Filter, Search, Bookmarks, Markers, Highlight Rules, Focus Tabs) are here too: a
//! feature may not `use` the View above it (ticket 18). `shell/registry.rs` puts them
//! in the palette's order; those that mean nothing without `args` are left out of the palette's
//! list (`palette: false`).

use crate::spaces::{SharedSpace};
use crate::view::{TabView};
use log_core::view_cols::{Cols};
use crate::command::args::{Arg, ArgKind};
use crate::command::ctx::{Ctx, NO_LOG};
use crate::filter::compute::{ColInfo, RULE_COLOR_NAMES, rule_colors};
use log_core::focus_tab::FTab;
use crate::marks::SWATCH_NAMES;
use crate::command::Command;

use log_core::filter::ValueState;
use serde_json::{Value, json};

/// A Command on the View of its run, for a log tab, listed in the Command
/// Palette (it can run without `args`).
pub fn both(id: &'static str, group: &'static str, title: &'static str, args: &'static [Arg], run: fn(&Ctx) -> Result<Value, String>) -> Command {
    Command { log_only: true, args, ..Command::view(id, group, title, run) }
}

/// [`both`], left out of the Command Palette's list: it means nothing without `args`.
pub fn agent(id: &'static str, group: &'static str, title: &'static str, args: &'static [Arg], run: fn(&Ctx) -> Result<Value, String>) -> Command {
    Command { palette: false, ..both(id, group, title, args, run) }
}

// ----- reading `args` ----------------------------------------------------------

/// The Log Space (or File View) View `v` shows, as read.
pub(crate) fn space_of(v: TabView) -> Result<SharedSpace, String> {
    v.file.get_untracked().ok_or_else(|| NO_LOG.to_string())
}

/// Argument `name` as a whole number.
fn int(cx: &Ctx, name: &str) -> Option<i64> {
    cx.arg(name).and_then(Value::as_i64)
}

/// Argument `name` as a row of a view of `len` rows.
pub(crate) fn row_arg(cx: &Ctx, name: &str, len: usize) -> Result<usize, String> {
    let n = int(cx, name).ok_or_else(|| format!("missing `{name}`"))?;
    row_in(n, len)
}

fn row_in(n: i64, len: usize) -> Result<usize, String> {
    match usize::try_from(n) {
        Ok(n) if n < len => Ok(n),
        _ if len == 0 => Err("this view has no rows".into()),
        _ => Err(format!("row {n} is not in this view: its rows are 0 to {}", len - 1)),
    }
}

/// Argument `name` as rows of a view of `len` rows: sorted, no repeats, at least one.
fn rows_arg(cx: &Ctx, name: &str, len: usize) -> Result<Vec<usize>, String> {
    let given = cx.arg(name).and_then(Value::as_array).ok_or_else(|| format!("missing `{name}`"))?;
    let mut rows = given.iter().map(|n| row_in(n.as_i64().unwrap_or(-1), len)).collect::<Result<Vec<_>, _>>()?;
    rows.sort_unstable();
    rows.dedup();
    if rows.is_empty() {
        return Err(format!("`{name}` holds no row"));
    }
    Ok(rows)
}

/// Argument `name` as texts (none: empty).
fn texts(cx: &Ctx, name: &str) -> Vec<String> {
    cx.arg(name).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default()
}

// ----- 5.1 Search ------------------------------------------------------------

/// What Search: Set Regex takes.
pub const SET_REGEX: &[Arg] = &[Arg::required("on", ArgKind::Bool, "true: the Search Expression is one regex over the whole line; false: words joined by && and ||, \"quotes\" for a phrase.")];

/// Search: Clear: the Search field of the View emptied (no Matches).
pub fn clear_search(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    v.query.set(String::new());
    Ok(json!({ "query": "" }))
}

/// Search: Set Regex: the Regex switch of the View, on or off.
pub fn set_regex(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    let on = cx.flag("on").ok_or("missing `on`")?;
    v.regex.set(on);
    Ok(json!({ "on": on, "query": v.query.get_untracked() }))
}

// ----- 5.2 Filter --------------------------------------------------------------

const COLUMN: Arg = Arg::required("column", ArgKind::Text, "A column the Filter can use, by its key or its name as the Filter panel shows it (level, LEVEL, module, a field of the lines).");

/// What Filter: Set Values takes.
pub const FILTER_SET: &[Arg] = &[
    COLUMN,
    Arg::optional("show", ArgKind::Texts, "Values of the column to Show (a row passes when it holds one of the shown values)."),
    Arg::optional("hide", ArgKind::Texts, "Values of the column to Hide (a row holding one never passes)."),
    Arg::optional("off", ArgKind::Texts, "Values of the column that no longer show nor hide."),
    Arg::optional("only", ArgKind::Bool, "true: every other value and Custom Value of the column goes off first."),
];

/// What Filter: Set Custom Value takes.
pub const FILTER_CUSTOM: &[Arg] = &[
    COLUMN,
    Arg::required("text", ArgKind::Text, "The Custom Value: rows whose value in the column contains it, in any case, no regex."),
    Arg::optional("state", ArgKind::OneOf(&["show", "hide", "off"]), "show (left out), hide, or off (the Custom Value goes)."),
];

/// What Filter: Clear Column takes.
pub const FILTER_COLUMN: &[Arg] = &[COLUMN];

/// What Filter: Set Time Range takes.
pub const TIME_RANGE: &[Arg] = &[
    Arg::optional("from", ArgKind::Text, "The first time, in any form a line has (10:30, 2026-12-08 10:30:00) or back from the newest line (-15m); \"\" empties it; left out: as it is."),
    Arg::optional("to", ArgKind::Text, "The last time, as `from`."),
];

/// What Filter: Pause / Resume takes.
pub const PAUSE: &[Arg] = &[Arg::optional("on", ArgKind::Bool, "true: paused (conditions kept, every line passes), false: applied; left out: switched.")];

/// The key of the Filter column `given` names in View `v` (its key or its
/// name, any case). Every column is taken while the View's columns are not
/// worked out yet.
fn filter_column(v: TabView, given: &str) -> Result<String, String> {
    let g = given.trim();
    if matches!(g.to_lowercase().as_str(), "time" | "timestamp") {
        return Err("the time is filtered by the Time Range (filter.set_time_range)".into());
    }
    let cols = crate::view::filter_run::columns_now(v);
    let found = cols.iter().find(|c| c.key == g).or_else(|| cols.iter().find(|c| c.key.eq_ignore_ascii_case(g) || c.name.eq_ignore_ascii_case(g)));
    match found {
        Some(c) if c.overflow => Err(format!("{} has too many values to filter (at most 1000): search for it instead", c.name)),
        Some(c) => Ok(c.key.clone()),
        None if cols.is_empty() && !g.is_empty() => Ok(g.to_string()),
        None => Err(format!("no column \"{g}\" to filter on here; there are: {}", cols.iter().filter(|c| !c.overflow).map(|c| c.key.as_str()).collect::<Vec<_>>().join(", "))),
    }
}

/// How many conditions View `v`'s Filter has on: columns with one, and the Time Range.
fn conditions(v: TabView) -> usize {
    let time = !v.time_from.get_untracked().trim().is_empty() || !v.time_to.get_untracked().trim().is_empty();
    v.filter.with_untracked(|f| f.columns.iter().filter(|c| c.is_active()).count()) + time as usize
}

/// What View `v`'s Filter does with column `key` now: the values it shows
/// and hides (Custom Values quoted), and the Filter as a whole.
fn column_state(v: TabView, key: &str) -> Value {
    let info: Option<ColInfo> = crate::view::filter_run::columns_now(v).into_iter().find(|c| c.key == key);
    let (show, hide) = v.filter.with_untracked(|f| f.column(key).map(|c| c.items(|x| info.as_ref().map_or_else(|| x.to_string(), |i| i.display(x)))).unwrap_or_default());
    json!({
        "column": key,
        "show": show,
        "hide": hide,
        "conditions": conditions(v),
        "paused": v.filter.with_untracked(|f| f.paused),
    })
}

/// Filter: Set Values: values of a column shown, hidden or off, as their
/// checkboxes in the Filter panel do.
pub fn set_filter(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    space_of(v)?;
    let key = filter_column(v, cx.text("column").unwrap_or_default())?;
    let (show, hide, off) = (texts(cx, "show"), texts(cx, "hide"), texts(cx, "off"));
    let only = cx.flag("only").unwrap_or(false);
    if show.is_empty() && hide.is_empty() && off.is_empty() && !only {
        return Err("give values in `show`, `hide` or `off`".into());
    }
    v.filter.update(|f| {
        if only {
            f.clear_column(&key);
        }
        for x in &off {
            f.set_value(&key, x, ValueState::Off);
        }
        for x in &show {
            f.set_value(&key, x, ValueState::Show);
        }
        for x in &hide {
            f.set_value(&key, x, ValueState::Hide);
        }
    });
    Ok(column_state(v, &key))
}

/// Filter: Set Custom Value: a Custom Value of a column added (shown or
/// hidden), or taken away, as "Find or add value" and its checkbox do.
pub fn set_custom(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    space_of(v)?;
    let key = filter_column(v, cx.text("column").unwrap_or_default())?;
    let text = cx.text("text").unwrap_or_default().trim().to_string();
    if text.is_empty() {
        return Err("`text` is empty".into());
    }
    let state = cx.text("state").unwrap_or("show");
    let folded = log_core::unicode_text::fold(&text);
    v.filter.update(|f| {
        // The same text, given before in another case, goes first.
        let old = f.column(&key).and_then(|c| c.customs().into_iter().find(|(t, _)| log_core::unicode_text::fold(t) == folded)).map(|(t, _)| t);
        if let Some(old) = old {
            f.remove_custom(&key, &old);
        }
        match state {
            "show" => {
                f.add_custom(&key, &text);
            }
            "hide" => {
                f.add_custom(&key, &text);
                f.cycle_custom(&key, &text);
            }
            _ => {}
        }
    });
    Ok(column_state(v, &key))
}

/// Filter: Clear Column: every condition of a column goes (the × of its card).
pub fn clear_column(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    let key = filter_column(v, cx.text("column").unwrap_or_default())?;
    v.filter.update(|f| f.clear_column(&key));
    Ok(column_state(v, &key))
}

/// Filter: Set Time Range: From and To, as typed in the Filter panel.
pub fn set_time_range(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    let (from, to) = (cx.text("from"), cx.text("to"));
    if from.is_none() && to.is_none() {
        return Err("give `from`, `to` or both (\"\" empties one)".into());
    }
    for t in [from, to].into_iter().flatten() {
        if !crate::filter::compute::time_ok(t) {
            return Err(format!("\"{t}\" is not a time: try 10:30, 2026-12-08 10:30:00 or -15m"));
        }
    }
    if let Some(t) = from {
        v.time_from.set(t.trim().to_string());
    }
    if let Some(t) = to {
        v.time_to.set(t.trim().to_string());
    }
    Ok(json!({ "from": v.time_from.get_untracked(), "to": v.time_to.get_untracked(), "conditions": conditions(v) }))
}

/// Filter: Clear Time Range: the Time Range's ×.
pub fn clear_time_range(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    crate::filter::compute::clear_time_range(cx.w, v.into());
    Ok(json!({ "conditions": conditions(v) }))
}

/// Filter: Pause / Resume: the conditions kept but not applied (every line
/// passes), or applied again.
pub fn pause_filter(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    let on = cx.flag("on").unwrap_or(!v.filter.with_untracked(|f| f.paused));
    v.filter.update(|f| f.paused = on);
    Ok(json!({ "on": on, "conditions": conditions(v) }))
}

/// Whether the Filter of the View shown is paused (the palette's On/Off).
pub fn filter_paused(w: crate::ws::Ws) -> bool {
    w.filter.paused()
}

/// Filter: Clear All: every condition and the Time Range go.
pub fn clear_filter(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    crate::filter::compute::clear_filter(cx.w, v.into());
    Ok(json!({ "conditions": 0 }))
}

// ----- Scope (main-view-scope 5.5) ----------------------------------------------

/// What Scope: Set Values takes.
pub const SCOPE_SET: &[Arg] = &[
    COLUMN,
    Arg::optional("hide", ArgKind::Texts, "Values of the column whose lines are not kept from now on (the lines held stay until dropped in the Scope panel)."),
    Arg::optional("show", ArgKind::Texts, "Values of the column to keep: a line is kept only when it holds one of the shown values."),
    Arg::optional("off", ArgKind::Texts, "Values of the column that no longer show nor hide."),
];

/// What Scope: Set Text takes.
pub const SCOPE_TEXT: &[Arg] = &[
    Arg::required("text", ArgKind::Text, "A text of the MESSAGE: lines whose message contains it, in any case, no regex."),
    Arg::optional("state", ArgKind::OneOf(&["hide", "show", "off"]), "hide (the default): not kept; show: kept only if it has one; off: the text goes."),
];

/// The Log Space the View of `cx` shows, as the Scope is its.
fn scope_space(cx: &Ctx) -> Result<(u64, TabView), String> {
    let v = cx.tab_view()?;
    let id = space_of(v)?.id;
    Ok((id, v))
}

fn scope_state(w: crate::ws::Ws, id: u64) -> Value {
    let s = crate::live::scope::scope_of(w, id);
    json!({ "conditions": s.condition_count(), "off": s.off, "columns": s.columns.iter().filter(|c| c.is_active()).map(|c| json!({
        "column": c.condition.column, "show": c.condition.values, "hide": c.hidden, "show_text": c.condition.custom, "hide_text": c.hidden_custom,
    })).collect::<Vec<_>>() })
}

/// Scope: Set Values: values of a column kept, not kept or off, as the Scope panel's checkboxes do.
pub fn set_scope(cx: &Ctx) -> Result<Value, String> {
    let (id, v) = scope_space(cx)?;
    let key = filter_column(v, cx.text("column").unwrap_or_default())?;
    let (show, hide, off) = (texts(cx, "show"), texts(cx, "hide"), texts(cx, "off"));
    if show.is_empty() && hide.is_empty() && off.is_empty() {
        return Err("give values in `show`, `hide` or `off`".into());
    }
    crate::live::scope::change(
        cx.w,
        id,
        |s| {
            for x in &off {
                s.set_value(&key, x, ValueState::Off);
            }
            for x in &show {
                s.set_value(&key, x, ValueState::Show);
            }
            for x in &hide {
                s.set_value(&key, x, ValueState::Hide);
            }
        },
        |n| if n > 0 { format!("Scope changed · {} held stay", crate::kit::plural(n as usize, "line")) } else { "Scope changed".to_string() },
    );
    Ok(scope_state(cx.w, id))
}

/// Scope: Set Text: a text of the MESSAGE not kept, kept or taken away.
pub fn set_scope_text(cx: &Ctx) -> Result<Value, String> {
    let (id, _) = scope_space(cx)?;
    let text = cx.text("text").unwrap_or_default().trim().to_string();
    if text.is_empty() {
        return Err("`text` is empty".into());
    }
    let state = cx.text("state").unwrap_or("hide").to_string();
    crate::live::scope::change(
        cx.w,
        id,
        |s| {
            s.remove_custom("message", &text);
            match state.as_str() {
                "hide" => {
                    s.add_hidden_custom("message", &text);
                }
                "show" => {
                    s.add_custom("message", &text);
                }
                _ => {}
            }
        },
        |_| "Scope changed".to_string(),
    );
    Ok(scope_state(cx.w, id))
}

/// Scope: Show All Lines: the Scope off, its conditions kept.
pub fn scope_show_all(cx: &Ctx) -> Result<Value, String> {
    let (id, _) = scope_space(cx)?;
    crate::live::scope::show_all_lines(cx.w, id);
    Ok(scope_state(cx.w, id))
}

/// Scope: Clear All: every condition goes but the ticks of the sources.
pub fn scope_clear(cx: &Ctx) -> Result<Value, String> {
    let (id, _) = scope_space(cx)?;
    crate::live::scope::clear_all(cx.w, id);
    Ok(scope_state(cx.w, id))
}

/// Scope: Drop Held Now: the lines held that the Scope does not keep go.
pub fn scope_drop(cx: &Ctx) -> Result<Value, String> {
    let (id, _) = scope_space(cx)?;
    crate::live::scope::drop_outside(cx.w, id);
    Ok(scope_state(cx.w, id))
}

// ----- 5.3 Columns -------------------------------------------------------------

const COLUMN_KEY: Arg = Arg::required("column", ArgKind::Text, "A column by its key or its name in the Column Headers (level, LEVEL, source, a field, a Detected Field).");

/// What Columns: Hide and Columns: Show take.
pub const COLUMN_ARGS: &[Arg] = &[COLUMN_KEY];

/// The key of the column `given` names in View `v` (its key, or its name in
/// any case); as given when none has it.
fn col_key(v: TabView, given: &str) -> String {
    let g = given.trim();
    if g.eq_ignore_ascii_case("timestamp") || g.eq_ignore_ascii_case("time") {
        return "time".into();
    }
    if g.eq_ignore_ascii_case("message") {
        return "message".into();
    }
    if let Some(c) = Cols::listed(&v.fmt_fields(), true).into_iter().find(|c| c.key() == g || c.key().eq_ignore_ascii_case(g) || c.name().eq_ignore_ascii_case(g)) {
        return c.key().to_string();
    }
    let det = v.det_cols.with_untracked(|d| d.iter().find(|d| d.as_str() == g).cloned());
    let col = || {
        let c = crate::view::filter_run::columns_now(v);
        c.iter().find(|c| c.key == g).or_else(|| c.iter().find(|c| c.key.eq_ignore_ascii_case(g) || c.name.eq_ignore_ascii_case(g))).map(|c| c.key.clone())
    };
    det.or_else(col).unwrap_or_else(|| g.to_string())
}

/// The columns View `v` draws now, by key, MESSAGE last.
fn drawn(v: TabView) -> Vec<String> {
    let mut out: Vec<String> = v.layout().iter().map(|c| c.key().to_string()).collect();
    out.push("message".into());
    out
}

/// Columns: Hide: a column switched off, as "Hide column" of its header.
pub fn hide_column(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    let given = cx.text("column").unwrap_or_default();
    let key = col_key(v, given);
    if matches!(key.as_str(), "time" | "message") {
        return Err("TIMESTAMP and MESSAGE always show".into());
    }
    let name = crate::view::actions::hide_column_in(cx.w, v, &key).ok_or_else(|| format!("no column \"{given}\" here; it shows {}", drawn(v).join(", ")))?;
    Ok(json!({ "hidden": name, "columns": drawn(v) }))
}

/// Columns: Show: a column switched on, as its switch in Columns.
pub fn show_column(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    let given = cx.text("column").unwrap_or_default();
    let key = col_key(v, given);
    let name = crate::view::actions::show_column_in(cx.w, v, &key).ok_or_else(|| format!("no column \"{given}\" here (a column of the Log Format, source, or a field the lines hold)"))?;
    Ok(json!({ "shown": name, "columns": drawn(v) }))
}

/// Columns: Show All: "Show all" of Columns.
pub fn show_all_columns(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    let n = crate::view::actions::show_all_columns_in(cx.w, v);
    Ok(json!({ "showed": n, "columns": drawn(v) }))
}

/// What Columns: Toggle Line Numbers takes.
pub const LINE_NUMBERS: &[Arg] = &[Arg::optional("on", ArgKind::Bool, "true: the Gutter shows line numbers (in every Log Space), false: it does not; left out: switched.")];

/// Columns: Toggle Line Numbers: the "Line numbers" switch of Columns.
pub fn toggle_line_numbers(cx: &Ctx) -> Result<Value, String> {
    let on = cx.flag("on").unwrap_or(!nsh_core::prelude::untracked(|| crate::view::grid::line_numbers(cx.w)));
    crate::view::actions::show_line_numbers(cx.w, on);
    Ok(json!({ "on": on }))
}

// ----- 5.4 Going to and selecting rows -------------------------------------------

/// What Navigate: Go to Row takes.
pub const GO_TO_ROW: &[Arg] = &[Arg::required("row", ArgKind::Int, "The row (from 0, as read_rows numbers them) to select and bring into sight.")];

/// What Navigate: Select Rows takes.
pub const SELECT_ROWS: &[Arg] = &[
    Arg::required("from", ArgKind::Int, "The first row of the Line Selection (from 0); it becomes the selected line."),
    Arg::optional("to", ArgKind::Int, "The last row (left out: `from` alone)."),
];

/// Navigate: Go to Row: row `row` selected (on screen, scrolled into sight).
pub fn go_to_row(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    let len = space_of(v)?.space.len();
    let n = row_arg(cx, "row", len)?;
    cx.show_line(n);
    Ok(json!({ "selected": n }))
}

/// Navigate: Select Rows: on screen, rows `from`..=`to` become the Line
/// Selection (as a Shift-click in the gutter), `from` the selected line.
/// The Line Selection is the window's: on a tab in the background only
/// `from` is selected (`bookmark.create` takes rows itself).
pub fn select_rows(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    let len = space_of(v)?.space.len();
    let from = row_arg(cx, "from", len)?;
    let to = if cx.arg("to").is_some() { row_arg(cx, "to", len)? } else { from };
    let (lo, hi) = (from.min(to), from.max(to));
    if !cx.on_screen() {
        cx.show_line(from);
        return Ok(json!({
            "selected": from,
            "lines": 0,
            "message": "a Line Selection is the window's: on a tab not shown only `from` is selected (bookmark.create takes rows)",
        }));
    }
    let m = cx.w.marks;
    m.pick_lines((lo..=hi).collect());
    m.set_anchor(Some(from));
    cx.show_line(from);
    Ok(json!({ "selected": from, "lines": hi - lo + 1 }))
}

/// Navigate: Next / Previous Warning: the next Level Marker of a warning,
/// as the status bar's warning count goes to it.
pub fn jump_warning(cx: &Ctx, forward: bool) -> Result<Value, String> {
    super::nav::jump_marked(cx, crate::files::reading::WARN_MARK, forward)
}

// ----- 5.5 Bookmarks -------------------------------------------------------------

const LIST: Arg = Arg::required("list", ArgKind::Int, "A Bookmarks list by its number (the first is 1; get_state lists them).");

/// What Bookmark: Create takes.
pub const CREATE: &[Arg] = &[
    Arg::required("rows", ArgKind::Ints, "The rows (from 0) to keep: each run of rows next to each other is one Bookmark."),
    Arg::optional("note", ArgKind::Text, "Its note."),
    Arg::optional("list", ArgKind::Int, "The Bookmarks list it goes in (left out: the open one)."),
];

/// What Bookmark: Add Rows takes.
pub const ADD_ROWS: &[Arg] = &[
    Arg::required("bookmark", ArgKind::Int, "The Bookmark's id (get_state with include bookmarks gives them)."),
    Arg::required("rows", ArgKind::Ints, "The rows (from 0) to add to it."),
];

/// What Bookmark: Rename List takes.
pub const RENAME_LIST: &[Arg] = &[LIST, Arg::required("name", ArgKind::Text, "Its new name (at most 40 characters; \"\": its default name again).")];

/// What Bookmark: Close List and Bookmark: Switch List take.
pub const LIST_ARGS: &[Arg] = &[LIST];

/// Argument `list` (or `name`) as a Bookmarks list there is.
fn list_arg(cx: &Ctx, name: &str) -> Result<u32, String> {
    let lists = cx.w.marks.lists().get_untracked();
    let n = int(cx, name).ok_or_else(|| format!("missing `{name}`"))?;
    u32::try_from(n).ok().filter(|n| lists.contains(n)).ok_or_else(|| format!("there is no Bookmarks list {n}; there are {lists:?}"))
}

/// Bookmark: Create: Bookmarks on rows of the View, made by the agent that
/// asked (its card names it).
pub fn create_bookmark(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    let sp = space_of(v)?;
    let rows = rows_arg(cx, "rows", sp.space.len())?;
    let list = if cx.arg("list").is_some() { list_arg(cx, "list")? } else { cx.w.marks.list().get_untracked() };
    let note = cx.text("note").unwrap_or_default().to_string();
    let mut ids = Vec::new();
    crate::marks::actions::change_kept(cx.w, "Bookmarked", |k| ids = k.bookmark_runs(sp.key(), &rows, &note, list, cx.actor.as_deref()));
    Ok(json!({ "bookmarks": ids, "list": list, "rows": rows.len() }))
}

/// Bookmark: Add Rows: rows of the View join a Bookmark of its Log Space.
pub fn add_rows(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    let sp = space_of(v)?;
    let id = int(cx, "bookmark").and_then(|n| u64::try_from(n).ok()).ok_or("missing `bookmark`")?;
    let rows = rows_arg(cx, "rows", sp.space.len())?;
    let space = cx.w.marks.kept().with_untracked(|k| k.bookmarks.iter().find(|b| b.id == id).map(|b| b.space)).ok_or_else(|| format!("there is no Bookmark {id}"))?;
    if space != sp.key() {
        return Err(format!("Bookmark {id} is of another Log Space (or File View) than this tab shows"));
    }
    crate::marks::actions::add_rows_to_bookmark(cx.w, id, &rows);
    let len = cx.w.marks.kept().with_untracked(|k| k.bookmarks.iter().find(|b| b.id == id).map_or(0, |b| b.len()));
    Ok(json!({ "bookmark": id, "lines": len }))
}

/// Bookmark: Rename List: a Bookmarks list's name, as typed on its tab.
pub fn rename_list(cx: &Ctx) -> Result<Value, String> {
    let n = list_arg(cx, "list")?;
    let name = crate::marks::actions::rename_list(cx.w, n, cx.text("name").unwrap_or_default());
    Ok(json!({ "list": n, "name": name }))
}

/// Bookmark: Close List: its Bookmarks move to the first list left (its ×), with an Undo.
pub fn close_list(cx: &Ctx) -> Result<Value, String> {
    let n = list_arg(cx, "list")?;
    let done = crate::marks::actions::close_list(cx.w, n).ok_or("the last Bookmarks list stays")?;
    Ok(json!({ "closed": n, "moved": done.moved, "to": done.to }))
}

/// What Bookmark: Close Other Lists takes.
pub const KEEP_LIST: &[Arg] = &[Arg::optional("list", ArgKind::Int, "The Bookmarks list that stays (left out: the open one).")];

/// Bookmark: Close Other Lists: their Bookmarks move to the list that stays, with one Undo.
pub fn close_other_lists(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let n = if cx.arg("list").is_some() { list_arg(cx, "list")? } else { w.marks.list().get_untracked() };
    let done = crate::marks::actions::close_other_lists(w, n);
    Ok(json!({ "closed": done.closed, "moved": done.moved, "to": done.to }))
}

/// Bookmark: Close Unused Lists: those without a name of their own and without a Bookmark in any Log Space, with one Undo.
pub fn close_unused_lists(cx: &Ctx) -> Result<Value, String> {
    Ok(json!({ "closed": crate::marks::actions::close_unused_lists(cx.w) }))
}

/// Bookmark: Switch List: the Bookmarks list that is open (and that a new
/// Bookmark goes in). On screen the Bottom View shows it, as a press on its tab.
pub fn switch_list(cx: &Ctx) -> Result<Value, String> {
    let n = list_arg(cx, "list")?;
    if cx.on_screen() {
        crate::marks::actions::open_list(cx.w, n);
    } else {
        crate::marks::actions::select_list(cx.w, n);
    }
    Ok(json!({ "list": n, "name": crate::marks::actions::list_name(cx.w, n) }))
}

/// What Bookmark: Remove and Bookmark: Set Target take (Set Target: none = off).
pub const BOOKMARK_ARG: &[Arg] = &[Arg::required("bookmark", ArgKind::Int, "The Bookmark's id (get_state with include bookmarks gives them).")];

/// What Bookmark: Set Target takes.
pub const TARGET_ARGS: &[Arg] = &[Arg::optional("bookmark", ArgKind::Int, "The Bookmark \"+ Add lines\" is turned on for: + and B add to it until it is turned off (left out: turned off).")];

/// What Bookmark: Remove Line takes.
pub const REMOVE_LINE: &[Arg] = &[
    Arg::required("bookmark", ArgKind::Int, "The Bookmark's id."),
    Arg::optional("row", ArgKind::Int, "The row (from 0) to take out of it."),
    Arg::optional("file", ArgKind::Int, "A line no longer held (a Live Log Space's, `gone` in get_state): its `file`."),
    Arg::optional("seq", ArgKind::Int, "A line no longer held: its `seq` (with `file`)."),
];

/// What Bookmark: Set Note takes.
pub const SET_NOTE: &[Arg] = &[
    Arg::required("bookmark", ArgKind::Int, "The Bookmark's id."),
    Arg::required("note", ArgKind::Text, "Its note (\"\" clears it)."),
];

/// What Bookmark: Move takes.
pub const MOVE: &[Arg] = &[
    Arg::required("bookmark", ArgKind::Int, "The Bookmark's id."),
    Arg::optional("list", ArgKind::Int, "The Bookmarks list it goes to (left out: its own, to reorder it)."),
    Arg::optional("index", ArgKind::Int, "Its place among that list's Bookmarks, from 0 (left out: last)."),
];

/// What Bookmark: Export takes.
pub const EXPORT: &[Arg] = &[
    LIST,
    Arg::required("format", ArgKind::OneOf(&["markdown", "png"]), "`markdown`: the Markdown of the list with every note and the whole lines; `png`: its pictures (`<path>-1.png`, ...)."),
    Arg::required("path", ArgKind::Path, "Where it is written: a `.md` or `.png` at its end is dropped (`incident` gives `incident.md` or `incident-1.png`); made, or replaced."),
];

/// Argument `bookmark` as a Bookmark there is.
fn bookmark_arg(cx: &Ctx) -> Result<u64, String> {
    let id = int(cx, "bookmark").and_then(|n| u64::try_from(n).ok()).ok_or("missing `bookmark`")?;
    cx.w.marks.kept().with_untracked(|k| k.bookmarks.iter().any(|b| b.id == id)).then_some(id).ok_or_else(|| format!("there is no Bookmark {id}"))
}

/// Bookmark: Remove: Bookmark `bookmark` goes (its ×), with an Undo.
pub fn remove_bookmark(cx: &Ctx) -> Result<Value, String> {
    let id = bookmark_arg(cx)?;
    crate::marks::actions::remove_bookmark(cx.w, id);
    Ok(json!({ "removed": id }))
}

/// Bookmark: Remove Line: row `row`, or the line no longer held `file`/`seq`,
/// leaves a Bookmark (it goes with no line left), with an Undo.
pub fn remove_line(cx: &Ctx) -> Result<Value, String> {
    let id = bookmark_arg(cx)?;
    let b = cx.w.marks.kept().with_untracked(|k| k.bookmarks.iter().find(|b| b.id == id).cloned()).ok_or_else(|| format!("there is no Bookmark {id}"))?;
    if let Some(row) = int(cx, "row") {
        let row = usize::try_from(row).ok().filter(|r| b.rows.binary_search(r).is_ok()).ok_or_else(|| format!("row {row} is not in Bookmark {id}"))?;
        let rest: Vec<usize> = b.rows.iter().copied().filter(|&r| r != row).collect();
        crate::marks::actions::set_bookmark_rows(cx.w, id, rest);
    } else if let (Some(file), Some(seq)) = (int(cx, "file"), int(cx, "seq")) {
        let file = usize::try_from(file).map_err(|_| "`file` is not a file place")?;
        if !b.gone.iter().any(|g| g.file == file && g.seq == seq) {
            return Err(format!("Bookmark {id} has no line no longer held with file {file} and seq {seq}"));
        }
        crate::marks::actions::remove_gone_line(cx.w, id, file, seq);
    } else {
        return Err("give `row`, or `file` and `seq` of a line no longer held".into());
    }
    let left = cx.w.marks.kept().with_untracked(|k| k.bookmarks.iter().find(|b| b.id == id).map(|b| b.len()));
    Ok(json!({ "bookmark": id, "lines": left.unwrap_or(0), "removed_bookmark": left.is_none() }))
}

/// Bookmark: Set Note: a Bookmark's note, as typed on its card, with an Undo.
pub fn set_note(cx: &Ctx) -> Result<Value, String> {
    let id = bookmark_arg(cx)?;
    crate::marks::actions::set_note_undoable(cx.w, id, cx.text("note").unwrap_or_default().to_string());
    Ok(json!({ "bookmark": id }))
}

/// Bookmark: Move: to another Bookmarks list ("Move to ▸") and/or a place
/// in it (⋮⋮), with an Undo.
pub fn move_bookmark(cx: &Ctx) -> Result<Value, String> {
    let id = bookmark_arg(cx)?;
    let own = cx.w.marks.kept().with_untracked(|k| k.bookmarks.iter().find(|b| b.id == id).map_or(1, |b| b.list));
    let list = if cx.arg("list").is_some() { list_arg(cx, "list")? } else { own };
    let index = match int(cx, "index") {
        Some(n) => Some(usize::try_from(n).map_err(|_| "`index` counts from 0")?),
        None => None,
    };
    if list == own && index.is_none() {
        return Err("give another `list`, or an `index` to reorder".into());
    }
    crate::marks::actions::place_bookmark(cx.w, id, list, index);
    Ok(json!({ "bookmark": id, "list": list }))
}

/// Bookmark: Set Target: "+ Add lines" on (or off) for a Bookmark.
pub fn set_target(cx: &Ctx) -> Result<Value, String> {
    let id = if cx.arg("bookmark").is_some() { Some(bookmark_arg(cx)?) } else { None };
    crate::marks::actions::set_target(cx.w, id);
    Ok(json!({ "target": id }))
}

/// Bookmark: Export: the Bookmarks of `list` made on this tab's Log Space
/// written as Markdown or pictures, off the UI thread (the status bar says
/// when it is done).
pub fn export_list(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    let sp = space_of(v)?;
    let list = list_arg(cx, "list")?;
    let png = match cx.text("format") {
        Some("markdown") => false,
        Some("png") => true,
        other => return Err(format!("`format` is markdown or png, not {other:?}")),
    };
    let typed = cx.text("path").ok_or("missing `path`")?;
    let path = crate::files::paths::expand(typed.trim());
    if path.is_dir() {
        return Err(format!("{} is a folder: give the file's path", path.display()));
    }
    let bookmarks: Vec<crate::marks::Bookmark> = cx.w.marks.kept().with_untracked(|k| k.bookmarks.iter().filter(|b| b.space == sp.key() && b.list == list).cloned().collect());
    if bookmarks.is_empty() {
        return Err(format!("no Bookmark of this tab's Log Space is in list {list}"));
    }
    let title = crate::spaces::show::name_of(cx.w, sp.key()).unwrap_or_default();
    let names = crate::marks::export_names(&path);
    crate::marks::actions::export_bookmarks_in_background(cx.w, sp, bookmarks, title, path, !png, png);
    let written = if png { names.image(1) } else { names.markdown };
    Ok(json!({ "list": list, "format": if png { "png" } else { "markdown" }, "writing": written.to_string_lossy() }))
}

// ----- 5.6 Markers and Highlight Rules ---------------------------------------------

/// What Marker: Paint takes.
pub const PAINT: &[Arg] = &[
    Arg::required("row", ArgKind::Int, "The row (from 0)."),
    Arg::required("text", ArgKind::Text, "The text to paint: its first place in the line as stored, letter case as written."),
    Arg::optional("color", ArgKind::OneOf(&SWATCH_NAMES), "Its color (left out: the color used last, or the next one on a Marker already there, as M)."),
];

/// What Marker: Remove takes.
pub const UNPAINT: &[Arg] = &[
    Arg::required("row", ArgKind::Int, "The row (from 0)."),
    Arg::optional("text", ArgKind::Text, "The Markers on this text (its first place in the line) go; left out: every Marker of the row."),
];

pub(crate) use crate::marks::cmds::text_range;

/// Marker: Paint: a Marker on text of a row (M), made by the agent that asked.
pub fn paint_marker(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    let sp = space_of(v)?;
    let row = row_arg(cx, "row", sp.space.len())?;
    let text = cx.text("text").unwrap_or_default();
    if text.is_empty() {
        return Err("`text` is empty".into());
    }
    let range = text_range(&sp, row, text)?;
    let swatch = match cx.text("color") {
        Some(c) => Some(SWATCH_NAMES.iter().position(|n| *n == c).ok_or_else(|| format!("there is no color {c}"))?),
        None => None,
    };
    let painted = crate::marks::markers::mark_range(cx.w, sp.key(), row, range.clone(), swatch, cx.actor.as_deref());
    Ok(json!({ "row": row, "from": range.start, "to": range.end, "color": SWATCH_NAMES[painted] }))
}

/// Marker: Remove: the Markers on text of a row (or all of the row) go ("Remove marker").
pub fn remove_marker(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    let sp = space_of(v)?;
    let row = row_arg(cx, "row", sp.space.len())?;
    let range = match cx.text("text").filter(|t| !t.is_empty()) {
        Some(t) => text_range(&sp, row, t)?,
        None => 0..usize::MAX,
    };
    let removed = crate::marks::markers::remove_markers(cx.w, sp.key(), row, range);
    Ok(json!({ "row": row, "removed": removed }))
}

const RULE_COLOR: Arg = Arg::optional("color", ArgKind::OneOf(&RULE_COLOR_NAMES), "One of the six swatches of the Highlights panel.");

/// What Highlight: Add Rule takes.
pub const ADD_RULE: &[Arg] = &[
    Arg::required("rule", ArgKind::Text, "The condition as New rule takes it: a column's value (LEVEL = ERROR) or a Search Expression over the line (timeout && payment)."),
    Arg::optional("color", ArgKind::OneOf(&RULE_COLOR_NAMES), "One of the six swatches (left out: New rule's color, as the panel gives it)."),
];

/// What Highlight: Edit Rule takes.
pub const EDIT_RULE: &[Arg] = &[
    Arg::required("id", ArgKind::Int, "The rule's id (get_state with include highlight_rules gives them)."),
    Arg::optional("rule", ArgKind::Text, "Its new condition, as New rule takes it."),
    RULE_COLOR,
    Arg::optional("on", ArgKind::Bool, "Switched on (true) or off without being removed (false)."),
    Arg::optional("pinned", ArgKind::Bool, "Pinned to the overview ruler (true) or let go (false); at most three are pinned."),
];

/// What Highlight: Move Rule takes.
pub const MOVE_RULE: &[Arg] = &[
    Arg::required("id", ArgKind::Int, "The rule's id."),
    Arg::required("index", ArgKind::Int, "Its new place in the list, from 0 (the rule on top wins)."),
];

/// What Highlight: Remove Rule takes.
pub const REMOVE_RULE: &[Arg] = &[Arg::required("id", ArgKind::Int, "The rule's id.")];

/// Argument `color` as a rule swatch in the Theme in use.
fn rule_color(cx: &Ctx) -> Result<Option<u32>, String> {
    let Some(name) = cx.text("color") else { return Ok(None) };
    let i = RULE_COLOR_NAMES.iter().position(|n| *n == name).ok_or_else(|| format!("there is no swatch {name}"))?;
    Ok(Some(rule_colors()[i]))
}

/// The Filter columns a rule is read against: the View's (the window's when
/// the View is the user's while an Agent Tab shows).
fn rule_columns(cx: &Ctx) -> Vec<ColInfo> {
    crate::view::filter_run::columns_now(cx.tab_view().unwrap_or_else(|_| crate::view::actions::user_view(cx.w)))
}

/// Argument `id` as a Highlight Rule there is, in the list of the View of `cx`
/// (an Agent Tab's own, or the user's Log Space's: `agent_group::rule_of`).
fn rule_id(cx: &Ctx) -> Result<u64, String> {
    let id = int(cx, "id").and_then(|n| u64::try_from(n).ok()).ok_or("missing `id`")?;
    if !crate::view::agent_groups::has_rule(cx, id) {
        return Err(format!("there is no Highlight Rule {id}"));
    }
    Ok(id)
}

/// Highlight Rule `id` as an agent reads it.
fn rule_json(cx: &Ctx, id: u64) -> Value {
    let colors = rule_colors();
    crate::view::agent_groups::rule_of(cx, id).map_or(Value::Null, |r| {
        json!({
            "id": r.id,
            "rule": r.text,
            "color": colors.iter().position(|c| *c == r.color).map(|i| RULE_COLOR_NAMES[i]),
            "on": r.on,
            "pinned": r.pinned,
        })
    })
}

/// Highlight: Add Rule: New rule with its condition typed, at the end of the
/// list of the tab it acts on (an Agent Tab's own or the user's Log Space's;
/// never a Highlight Template).
pub fn add_rule(cx: &Ctx) -> Result<Value, String> {
    let color = rule_color(cx)?;
    let id = crate::view::agent_groups::add_rule(cx, cx.text("rule").unwrap_or_default(), color, &rule_columns(cx))?;
    Ok(rule_json(cx, id))
}

/// Highlight: Edit Rule: its condition edited in place, its swatch, its switch.
pub fn edit_rule(cx: &Ctx) -> Result<Value, String> {
    let id = rule_id(cx)?;
    let color = rule_color(cx)?;
    let on = cx.flag("on");
    let typed = cx.text("rule");
    let pinned = cx.flag("pinned");
    if typed.is_none() && color.is_none() && on.is_none() && pinned.is_none() {
        return Err("give `rule`, `color`, `on` or `pinned`".into());
    }
    crate::view::agent_groups::edit_rule(cx, id, typed, color, on, &rule_columns(cx))?;
    if let Some(pin) = pinned {
        crate::view::agent_groups::pin_rule(cx, id, pin)?;
    }
    Ok(rule_json(cx, id))
}

/// Highlight: Move Rule: the rule dragged to place `index` of the list.
pub fn move_rule(cx: &Ctx) -> Result<Value, String> {
    let id = rule_id(cx)?;
    let to = int(cx, "index").and_then(|n| usize::try_from(n).ok()).ok_or("`index` is a place from 0")?;
    crate::view::agent_groups::move_rule(cx, id, to)?;
    Ok(rule_json(cx, id))
}

/// Highlight: Remove Rule: its ×, with an Undo on the user's tab.
pub fn remove_rule(cx: &Ctx) -> Result<Value, String> {
    let id = rule_id(cx)?;
    crate::view::agent_groups::remove_rule(cx, id)?;
    Ok(json!({ "removed": id }))
}

// ----- 5.7 Focus Tabs -------------------------------------------------------------

/// What Focus Tab: Open takes.
pub const OPEN_TAB: &[Arg] = &[
    Arg::optional("find", ArgKind::Text, "Its Focus Find (left out: empty)."),
    Arg::optional("regex", ArgKind::Bool, "true: the Focus Find is a regex."),
    Arg::optional("find_filter", ArgKind::Bool, "true: its Find Filter is on (it lists only the lines its Focus Find finds)."),
];

/// What Focus Tab: Close takes.
pub const CLOSE_TAB: &[Arg] = &[Arg::optional("tab", ArgKind::Int, "The tab by its number (Focus Tab N); left out: the open one.")];

/// What Focus Tab: Duplicate takes.
pub const DUPLICATE_TAB: &[Arg] = &[Arg::optional("tab", ArgKind::Int, "The tab to copy, by its number (Focus Tab N); left out: the open one. The copy has its Focus Find, Regex and Find Filter.")];

/// What Focus Tab: Switch takes.
pub const SWITCH_TAB: &[Arg] = &[Arg::required("tab", ArgKind::Int, "The tab to open, by its number (Focus Tab N).")];

/// The Focus Tabs of the View of `cx`, and the place of the open one.
fn focus_tabs(cx: &Ctx) -> Result<(Vec<FTab>, usize), String> {
    if cx.on_screen() {
        let fp = cx.w.fp;
        return Ok((fp.tabs().get_untracked(), fp.active().get_untracked()));
    }
    let v = cx.tab_view()?;
    Ok((v.focus_tabs.get_untracked(), v.focus_active.get_untracked()))
}

/// The Focus Tabs of the View of `cx` as an agent reads them: their numbers and the open one's.
fn tabs_json(cx: &Ctx) -> Value {
    let Ok((tabs, at)) = focus_tabs(cx) else { return Value::Null };
    json!({ "tabs": tabs.iter().map(|t| t.number).collect::<Vec<_>>(), "open": tabs.get(at).map(|t| t.number) })
}

/// The place among the View's Focus Tabs of the one numbered `tab`.
fn tab_place(cx: &Ctx, tab: i64) -> Result<usize, String> {
    let (tabs, _) = focus_tabs(cx)?;
    tabs.iter().position(|t| i64::from(t.number) == tab).ok_or_else(|| format!("there is no Focus Tab {tab}; there are {:?}", tabs.iter().map(|t| t.number).collect::<Vec<_>>()))
}

/// Focus Tab: Open: a new Focus Tab (+), opened, with its Focus Find and
/// Find Filter. On screen the Bottom View shows it, as + does.
pub fn open_focus_tab(cx: &Ctx) -> Result<Value, String> {
    let find = cx.text("find").unwrap_or_default().to_string();
    let (find_regex, find_filter) = (cx.flag("regex").unwrap_or(false), cx.flag("find_filter").unwrap_or(false));
    let make = move |number| FTab { number, find, find_regex, find_filter };
    let number = if cx.on_screen() {
        let w = cx.w;
        let number = w.fp.tabs().with_untracked(|v| crate::focus::tabs::next_number(&v.iter().map(|t| t.number).collect::<Vec<_>>()));
        crate::focus::tabs::add_tab(w, make);
        number
    } else {
        crate::focus::tabs::add_view_tab(cx.tab_view()?.into(), make)
    };
    let mut out = tabs_json(cx);
    out["tab"] = json!(number);
    Ok(out)
}

/// Focus Tab: Close: a Focus Tab closed (the last one stays).
pub fn close_focus_tab(cx: &Ctx) -> Result<Value, String> {
    let (tabs, at) = focus_tabs(cx)?;
    let i = match int(cx, "tab") {
        Some(n) => tab_place(cx, n)?,
        None => at,
    };
    if tabs.len() <= 1 {
        return Err("the last Focus Tab stays".into());
    }
    let number = tabs.get(i).map(|t| t.number);
    if cx.on_screen() {
        crate::focus::tabs::close_tab(cx.w, i);
    } else {
        crate::focus::tabs::close_view_tab(cx.tab_view()?.into(), i);
    }
    let mut out = tabs_json(cx);
    out["closed"] = json!(number);
    Ok(out)
}

/// Focus Tab: Duplicate: a new Focus Tab with the Find, Regex and Find
/// Filter of tab `tab` (the open one when left out); the copy opens.
pub fn duplicate_focus_tab(cx: &Ctx) -> Result<Value, String> {
    let (tabs, at) = focus_tabs(cx)?;
    let i = match int(cx, "tab") {
        Some(n) => tab_place(cx, n)?,
        None => at,
    };
    let mut src = tabs.get(i).cloned().ok_or("there is no Focus Tab to copy")?;
    // On the View shown the open tab's Find is the pane's: the copy takes it as typed.
    if cx.on_screen() {
        if let Some(t) = crate::focus::tabs::kept_tabs(cx.w).0.get(i) {
            src = t.clone();
        }
    }
    let make = move |number| FTab { number, ..src };
    let number = if cx.on_screen() {
        let w = cx.w;
        let number = w.fp.tabs().with_untracked(|v| crate::focus::tabs::next_number(&v.iter().map(|t| t.number).collect::<Vec<_>>()));
        crate::focus::tabs::add_tab(w, make);
        number
    } else {
        crate::focus::tabs::add_view_tab(cx.tab_view()?.into(), make)
    };
    let mut out = tabs_json(cx);
    out["tab"] = json!(number);
    Ok(out)
}

/// Focus Tab: Switch: another Focus Tab is the open one (its Focus Find
/// and Find Filter apply; Search and the Filter are the Log Space's).
pub fn switch_focus_tab(cx: &Ctx) -> Result<Value, String> {
    let i = tab_place(cx, int(cx, "tab").ok_or("missing `tab`")?)?;
    if cx.on_screen() {
        crate::focus::tabs::switch_tab(cx.w, i);
    } else {
        cx.tab_view()?.focus_active.set(i);
    }
    Ok(tabs_json(cx))
}

/// Columns: Hide, Show, Show All, Auto-fit All.
pub fn columns() -> Vec<Command> {
    use crate::view::cmds as vc;
    vec![
        vc::agent("columns.hide", "Columns", "Hide", vc::COLUMN_ARGS, vc::hide_column),
        vc::agent("columns.show", "Columns", "Show", vc::COLUMN_ARGS, vc::show_column),
        vc::both("columns.show_all", "Columns", "Show All", &[], vc::show_all_columns),
        // Every column back to Auto-fit (column-resize): on the View shown.
        Command { log_only: true, ..Command::window("columns.auto_fit_all", "Columns", "Auto-fit All", crate::view::columns::auto_fit_all) },
        // The Gutter's numbers, in every Log Space.
        Command { on: Some(crate::view::grid::line_numbers), ..vc::both("columns.toggle_line_numbers", "Columns", "Toggle Line Numbers", vc::LINE_NUMBERS, vc::toggle_line_numbers) },
    ]
}

/// The current line of the Main View moves (only on the View shown: it goes by what is in sight).
fn move_on(cx: &Ctx, step: crate::view::Step) -> Result<Value, String> {
    crate::view::move_line(cx.window()?, step);
    Ok(Value::Null)
}

/// Navigate: Go to Time, Next/Previous Error, Bookmark, Break, Warning; Go to Row, Select Rows.
pub fn navigate() -> Vec<Command> {
    use log_core::keymap::Command as K;
    use crate::view::cmds as vc;
    use crate::view::Step;
    let nav = |id: &'static str, title: &'static str, keymap: Option<K>, run: fn(&Ctx) -> Result<Value, String>| Command { keymap, log_only: true, ..Command::view(id, "Navigate", title, run) };
    vec![
        Command { asks: true, args: super::nav::GO_TO_TIME_ARGS, ..nav("navigate.go_to_time", "Go to Time…", Some(K::GoToTime), super::nav::go_to_time) },
        nav("navigate.next_error", "Next Error", Some(K::GoNextError), |cx| super::nav::jump_error(cx, true)),
        nav("navigate.prev_error", "Previous Error", Some(K::GoPrevError), |cx| super::nav::jump_error(cx, false)),
        nav("navigate.next_bookmark", "Next Bookmark", Some(K::GoNextBookmark), |cx| crate::view::nav::jump_bookmark(cx, true)),
        nav("navigate.prev_bookmark", "Previous Bookmark", Some(K::GoPrevBookmark), |cx| crate::view::nav::jump_bookmark(cx, false)),
        // Listed only on a Live Log Space's tab (see LIVE_ONLY).
        nav("navigate.next_break", "Next Break", Some(K::GoNextBreak), |cx| crate::view::nav::jump_break(cx, true)),
        nav("navigate.prev_break", "Previous Break", Some(K::GoPrevBreak), |cx| crate::view::nav::jump_break(cx, false)),
        // Rows and Level Markers (agent-group-mcp 5.4, 5.6).
        vc::agent("navigate.go_to_row", "Navigate", "Go to Row", vc::GO_TO_ROW, vc::go_to_row),
        vc::agent("navigate.select_rows", "Navigate", "Select Rows", vc::SELECT_ROWS, vc::select_rows),
        // By the Gutter's line number; a line the Scope did not keep goes to the next kept one (main-view-scope 3.3).
        nav("navigate.next_warning", "Next Warning", Some(K::GoNextWarning), |cx| vc::jump_warning(cx, true)),
        nav("navigate.prev_warning", "Previous Warning", Some(K::GoPrevWarning), |cx| vc::jump_warning(cx, false)),
        // By the keys too (`view::line_keys` binds them).
        nav("navigate.page_up", "Page Up", Some(K::PageUp), |cx| move_on(cx, Step::PageUp)),
        nav("navigate.page_down", "Page Down", Some(K::PageDown), |cx| move_on(cx, Step::PageDown)),
        nav("navigate.first_line", "First Line", Some(K::FirstLine), |cx| move_on(cx, Step::First)),
        nav("navigate.last_line", "Last Line", Some(K::LastLine), |cx| move_on(cx, Step::Last)),
    ]
}

/// Scope: Set Values, Set Text, Show All Lines, Clear All, Drop Held Lines Now (an agent changes it as the user does; Saved Scopes have no Command at all).
pub fn scope_commands() -> Vec<Command> {
    use crate::view::cmds as vc;
    vec![
        // The Scope with `args` (main-view-scope 5.5): an agent changes it as the user does; Saved Scopes have no Command at all.
        vc::agent("scope.set", "Scope", "Set Values", vc::SCOPE_SET, vc::set_scope),
        vc::agent("scope.set_text", "Scope", "Set Text", vc::SCOPE_TEXT, vc::set_scope_text),
        vc::both("scope.show_all", "Scope", "Show All Lines", &[], vc::scope_show_all),
        vc::both("scope.clear_all", "Scope", "Clear All", &[], vc::scope_clear),
        vc::both("scope.drop_held", "Scope", "Drop Held Lines Now", &[], vc::scope_drop),
    ]
}


/// Filter: Set Values, Set Custom Value, Clear Column, Set Time Range, Clear Time Range, Pause / Resume, Clear All.
pub fn filter_commands() -> Vec<Command> {
    use crate::view::cmds as vc;
    vec![
        vc::agent("filter.set", "Filter", "Set Values", vc::FILTER_SET, vc::set_filter),
        vc::agent("filter.set_custom", "Filter", "Set Custom Value", vc::FILTER_CUSTOM, vc::set_custom),
        vc::agent("filter.clear_column", "Filter", "Clear Column", vc::FILTER_COLUMN, vc::clear_column),
        vc::agent("filter.set_time_range", "Filter", "Set Time Range", vc::TIME_RANGE, vc::set_time_range),
        vc::both("filter.clear_time_range", "Filter", "Clear Time Range", &[], vc::clear_time_range),
        Command { on: Some(vc::filter_paused), ..vc::both("filter.pause", "Filter", "Pause / Resume", vc::PAUSE, vc::pause_filter) },
        vc::both("filter.clear_all", "Filter", "Clear All", &[], vc::clear_filter),
    ]
}


/// Clear and Set Regex, on the View of the run (agent-group-mcp 5.1).
pub fn search_commands() -> Vec<Command> {
    use crate::view::cmds as vc;
    vec![
        vc::both("search.clear", "Search", "Clear", &[], vc::clear_search),
        vc::agent("search.set_regex", "Search", "Set Regex", vc::SET_REGEX, vc::set_regex),
    ]
}


/// Bookmark and Marker, with `args` (agent-group-mcp 5.5, 5.6).
pub fn bookmark_marker_commands() -> Vec<Command> {
    use crate::view::cmds as vc;
    vec![
        vc::agent("bookmark.create", "Bookmark", "Create", vc::CREATE, vc::create_bookmark),
        vc::agent("bookmark.add_rows", "Bookmark", "Add Rows", vc::ADD_ROWS, vc::add_rows),
        vc::agent("bookmark.rename_list", "Bookmark", "Rename List", vc::RENAME_LIST, vc::rename_list),
        vc::agent("bookmark.close_list", "Bookmark", "Close List", vc::LIST_ARGS, vc::close_list),
        vc::both("bookmark.close_other_lists", "Bookmark", "Close Other Lists", vc::KEEP_LIST, vc::close_other_lists),
        vc::both("bookmark.close_unused_lists", "Bookmark", "Close Unused Lists", &[], vc::close_unused_lists),
        vc::agent("bookmark.switch_list", "Bookmark", "Switch List", vc::LIST_ARGS, vc::switch_list),
        vc::agent("bookmark.remove", "Bookmark", "Remove", vc::BOOKMARK_ARG, vc::remove_bookmark),
        vc::agent("bookmark.remove_line", "Bookmark", "Remove Line", vc::REMOVE_LINE, vc::remove_line),
        vc::agent("bookmark.set_note", "Bookmark", "Set Note", vc::SET_NOTE, vc::set_note),
        vc::agent("bookmark.move", "Bookmark", "Move", vc::MOVE, vc::move_bookmark),
        vc::agent("bookmark.set_target", "Bookmark", "Set Target", vc::TARGET_ARGS, vc::set_target),
        vc::agent("bookmark.export", "Bookmark", "Export", vc::EXPORT, vc::export_list),
        vc::agent("marker.paint", "Marker", "Paint", vc::PAINT, vc::paint_marker),
        vc::agent("marker.remove", "Marker", "Remove", vc::UNPAINT, vc::remove_marker),
        vc::agent("highlight.text_on", "Highlight", "Text Highlight On", crate::marks::cmds::TEXT_ON, crate::marks::cmds::text_on),
        vc::agent("highlight.text_remove", "Highlight", "Text Highlight Remove", crate::marks::cmds::TEXT_REMOVE, crate::marks::cmds::text_remove),
    ]
}


/// Add Rule, Edit Rule, Remove Rule (agent-group-mcp 5.7).
pub fn highlight_commands() -> Vec<Command> {
    use crate::view::cmds as vc;
    // The Project's rules: from any tab.
    let any = |c: Command| Command { log_only: false, ..c };
    let mut out = vec![
        any(vc::agent("highlight.add_rule", "Highlight", "Add Rule", vc::ADD_RULE, vc::add_rule)),
        any(vc::agent("highlight.edit_rule", "Highlight", "Edit Rule", vc::EDIT_RULE, vc::edit_rule)),
        any(vc::agent("highlight.move_rule", "Highlight", "Move Rule", vc::MOVE_RULE, vc::move_rule)),
        any(vc::agent("highlight.remove_rule", "Highlight", "Remove Rule", vc::REMOVE_RULE, vc::remove_rule)),
    ];
    out.extend(crate::view::hl_templates::commands());
    out
}


/// Open, Close, Switch (agent-group-mcp 5.7).
pub fn focus_tab_commands() -> Vec<Command> {
    use crate::view::cmds as vc;
    let mut out = vec![
        vc::agent("focus_tab.open", "Focus Tab", "Open", vc::OPEN_TAB, vc::open_focus_tab),
        vc::agent("focus_tab.close", "Focus Tab", "Close", vc::CLOSE_TAB, vc::close_focus_tab),
        vc::agent("focus_tab.duplicate", "Focus Tab", "Duplicate", vc::DUPLICATE_TAB, vc::duplicate_focus_tab),
        vc::agent("focus_tab.switch", "Focus Tab", "Switch", vc::SWITCH_TAB, vc::switch_focus_tab),
    ];
    // The Patterns tab's (parity 09).
    out.extend(crate::focus::patterns::cmds::commands());
    out
}


/// Navigate: Next / Previous Marker, and Columns: Set Width, Auto-fit (one column), added after the rest.
pub fn more() -> Vec<Command> {
    use log_core::keymap::Command as K;
    let nav = |id: &'static str, title: &'static str, keymap: K, run: fn(&Ctx) -> Result<Value, String>| Command { keymap: Some(keymap), log_only: true, ..Command::view(id, "Navigate", title, run) };
    vec![
        nav("navigate.next_marker", "Next Marker", K::GoNextMarker, |cx| super::nav::jump_marker(cx, true)),
        nav("navigate.prev_marker", "Previous Marker", K::GoPrevMarker, |cx| super::nav::jump_marker(cx, false)),
        Command { palette: false, log_only: true, args: COLUMN_WIDTH_ARGS, scope: crate::command::Scope::Window, ..Command::view("columns.set_width", "Columns", "Set Width", set_column_width) },
        Command { palette: false, log_only: true, args: COLUMN_ARGS_FIT, scope: crate::command::Scope::Window, ..Command::view("columns.auto_fit", "Columns", "Auto-fit", auto_fit_column) },
    ]
}

/// What Columns: Set Width takes.
pub const COLUMN_WIDTH_ARGS: &[Arg] = &[COLUMN_KEY, Arg::required("px", ArgKind::Number, "The width in points, as a drag of the column's handle sets it (not below the floor the handle keeps).")];

/// What Columns: Auto-fit takes.
pub const COLUMN_ARGS_FIT: &[Arg] = &[COLUMN_KEY];

/// Columns: Set Width: one column `px` wide, as a drag of its handle.
fn set_column_width(cx: &Ctx) -> Result<Value, String> {
    let w = cx.window()?;
    let v = cx.tab_view()?;
    let given = cx.text("column").unwrap_or_default();
    let key = col_key(v, given);
    if !drawn(v).contains(&key) {
        return Err(format!("no column \"{given}\" shows here; it shows {}", drawn(v).join(", ")));
    }
    let px = cx.arg("px").and_then(Value::as_f64).ok_or("missing `px`")?;
    super::grid::set_width(w, &key, px as f32);
    super::columns::settled(w);
    Ok(json!({ "column": key, "px": super::grid::column_width(w, &key) }))
}

/// Columns: Auto-fit: one column back to the width of its longest value.
fn auto_fit_column(cx: &Ctx) -> Result<Value, String> {
    let w = cx.window()?;
    let v = cx.tab_view()?;
    let given = cx.text("column").unwrap_or_default();
    let key = col_key(v, given);
    if !drawn(v).contains(&key) {
        return Err(format!("no column \"{given}\" shows here; it shows {}", drawn(v).join(", ")));
    }
    super::columns::auto_fit_one(w, &key);
    Ok(json!({ "column": key }))
}

#[cfg(test)]
mod scope_commands_tests {
    /// An agent changes the Scope as the user does (on a View, with `args`),
    /// and has no Command at all for Saved Scopes (main-view-scope 5.5).
    #[test]
    fn agents_can_change_the_scope_but_have_no_command_for_saved_scopes() {
        let all = super::scope_commands();
        let scope: Vec<&str> = all.iter().map(|c| &*c.id).collect();
        assert_eq!(scope, ["scope.set", "scope.set_text", "scope.show_all", "scope.clear_all", "scope.drop_held"]);
        for id in ["scope.set", "scope.set_text"] {
            let c = all.iter().find(|c| c.id == id).unwrap();
            assert!(!c.args.is_empty() && !c.palette, "{id} takes `args` and is for agents");
        }
        assert!(all.iter().all(|c| !c.id.contains("saved")), "no Command for Saved Scopes");
    }
}

#[cfg(test)]
mod navigate_tests {
    /// Navigate commands run on the View of the run, shown or not.
    #[test]
    fn every_navigate_command_is_on_a_view() {
        for c in super::navigate() {
            assert_eq!(c.scope, crate::command::Scope::View, "{}", c.id);
        }
    }
}
