//! What the user sees on a View and an agent could not read before (MCP parity, ticket 02): the status bar's
//! level totals and Search position, the Line Selection with its Δt, the columns' order and widths, the Live
//! detail, the Inspector, the Search and Focus Find histories, what ⌘Z would undo, and the decoration of a row
//! (Markers, Text Highlights, the Highlight Rule that colors it, Bookmarks). `get_state` and `read_rows` call
//! these on the UI thread, untracked; nothing here changes anything.

use crate::search::history::Which;
use crate::spaces::timeline::Space;
use crate::view::TabView;
use log_core::view_cols::Cols;
use crate::ws::{ViewId, Ws};
use log_core::filter::FilterPass;
use serde_json::{Value, json};
use std::collections::HashSet;

/// The most rows of a Line Selection `get_state` lists.
const MAX_SELECTION_ROWS: usize = 500;
/// The most Breaks `get_state` lists.
const MAX_BREAKS: usize = 200;
/// How far back the Time band looks for a line of the same MODULE or file when an agent asks
/// (the window's own limit is 200 000: read in the background there, here on the UI thread).
const LOOK_BACK: usize = 20_000;
/// The most lines of an Inspector block an agent gets.
const MAX_BLOCK: usize = 2000;

/// Errors and warnings the status bar shows for View `v`: of the rows its Filter lets through when it has one,
/// else of all rows. Reads the Log Space's level counts, so it costs nothing on a big one.
pub fn levels(v: &TabView) -> Option<Value> {
    let sp = v.file.get_untracked()?;
    let key = sp.key();
    let rows = v.passing.with_untracked(|p| match p.as_ref().filter(|p| p.space == key).map(|p| &p.rows) {
        Some(FilterPass::Rows(r)) => Some(r.clone()),
        _ => None,
    });
    let filtered = rows.is_some();
    let [errors, warnings] = match rows {
        None => sp.space.level_prefix(sp.space.len()),
        Some(rows) => {
            let total = sp.space.len();
            let (_, all) = crate::view::ruler::count_levels((0..rows.len()).filter_map(|i| rows.get(i)), total, 1, |r| sp.space.level_at(r));
            all
        }
    };
    Some(json!({ "errors": errors, "warnings": warnings, "of": if filtered { "passing rows" } else { "all rows" } }))
}

/// Where the selected row is among the Search's Matches: "2 of 5", "5 matches", "No matches" (as the
/// status bar says it); None with no Search or while its text is wrong.
pub fn search_position(v: &TabView) -> Option<String> {
    if v.query.get_untracked().trim().is_empty() {
        return None;
    }
    v.found.with_untracked(|m| {
        m.compiled.as_ref()?;
        let at = v.selected.get_untracked().and_then(|s| m.rows.binary_search(&s).ok());
        Some(crate::focus::scan::position_text(at, m.rows.len(), "match", "matches"))
    })
}

/// The Line Selection of the tab on screen (the lines selected in the gutter): how many, the first rows
/// (up to 500), and the span between its earliest and latest timestamps (Δt) as the status bar says it.
pub fn selection(w: Ws, v: &TabView) -> Option<Value> {
    let sp = v.file.get_untracked()?;
    let rows = w.marks.lines().get_untracked();
    if rows.is_empty() {
        return None;
    }
    let count = rows.len();
    let span = if count <= crate::view::delta::SCAN_NOW {
        crate::view::delta::selection_span(&sp.space, &rows)
    } else {
        // A run of one file: its ends are enough; else the status bar reads it in the background and so do not we.
        crate::view::delta::selection_span_quick(&sp.space, &rows).flatten()
    };
    let delta = (count >= 2).then(|| span.map(|s| json!({ "text": s.text(), "ms": s.ms }))).flatten();
    Some(json!({
        "count": count,
        "rows": rows.iter().take(MAX_SELECTION_ROWS).collect::<Vec<_>>(),
        "truncated": count > MAX_SELECTION_ROWS,
        "delta": delta,
    }))
}

/// The columns of View `v`: shown in the order both views draw them (`key` and `name` each), hidden, and the widths
/// set by hand (`px` at text size `font`; a column not listed is Auto-fit).
pub fn columns(v: &TabView, fields: &[String], merged: bool) -> Value {
    let cols: Cols = v.cols.get_untracked();
    let det = v.det_cols.get_untracked();
    let layout = cols.layout(fields, merged, &det);
    let shown: Vec<Value> = layout
        .iter()
        .map(|c| {
            let width = cols.manual(c.key()).map(|m| json!({ "px": m.px, "font": m.font }));
            json!({ "key": c.key(), "name": c.name(), "width": width.unwrap_or(json!("auto")) })
        })
        .collect();
    let hidden: Vec<String> = Cols::listed(fields, merged).into_iter().filter(|c| !layout.contains(c)).map(|c| c.name()).collect();
    json!({ "shown": layout.iter().map(|c| c.name()).collect::<Vec<_>>(), "hidden": hidden, "order": shown })
}

/// What a Live Log Space shows beyond Follow and Pause: since when it is paused, the lines that wait and those that
/// left the Live Window meanwhile (`left_window`), the rows added while scrolled up
/// (`unseen`, of the tab on screen), what each file holds and has waiting, whether Load more has older lines, the
/// Breaks (rotation, reconnect; none for one file alone, which draws none) and the seconds until each lost file is
/// tried again.
pub fn live(w: Ws, space: u64, part: Option<usize>, on_screen: bool) -> Option<Value> {
    let info = w.live.info().with_untracked(|m| m.get(&space).cloned())?;
    let waiting = crate::live::waiting_by_file(space);
    let files: Vec<Value> = info
        .files
        .iter()
        .enumerate()
        .map(|(i, f)| {
            json!({
                "name": f.name,
                "device": f.device,
                "label": f.label,
                "status": f.status,
                "state": format!("{:?}", f.state).to_ascii_lowercase(),
                "held": f.held,
                "waiting": waiting.get(i),
                "errors": f.errors,
                // Lost: since when, which try it is, and the seconds until the next.
                "lost": f.lost.as_ref().map(|(since, attempt, secs)| json!({ "since": since, "attempt": attempt, "retry_in_s": secs, "why": f.why })),
            })
        })
        .collect();
    let breaks: Vec<Value> = info.breaks.iter().filter(|_| part.is_none()).take(MAX_BREAKS).map(|(row, text)| json!({ "row": row, "text": text })).collect();
    let mut out = json!({
        "paused_since": info.paused,
        "waiting": info.waiting,
        "left_window": info.left,
        "can_load_more": info.can_load_more,
        "files": files,
        "breaks": breaks,
        "trailing_breaks": if part.is_none() { info.trailing } else { Vec::new() },
    });
    if on_screen {
        out["unseen"] = json!(w.live.unseen().get_untracked());
    }
    Some(out)
}

/// The block of row `n` as the Inspector shows it (its Parent Line and its Continuation Lines): the raw text, the
/// pretty JSON of each line that holds some, and the Time band (Δt to the line above, the line above of the same
/// MODULE or file, and the first line or the last Break). `n` None: the View's selected row.
pub fn inspector(w: Ws, v: &TabView, n: Option<usize>) -> Result<Value, String> {
    let sp = v.file.get_untracked().ok_or("This tab has no lines yet: its Log Space is still being read")?;
    let Some(n) = n.or_else(|| v.selected.get_untracked()) else {
        return Ok(json!({ "row": null, "note": "No line is selected: give `row`" }));
    };
    if n >= sp.space.len() {
        return Err(format!("Row {n} is past the last row ({} rows)", sp.space.len()));
    }
    let rows = sp.space.block(n, MAX_BLOCK);
    let lines: Vec<String> = rows.iter().map(|&r| sp.space.raw(r).map(|(l, _)| l).unwrap_or_default()).collect();
    let pretty: Vec<Value> = rows
        .iter()
        .zip(&lines)
        .filter(|(_, l)| log_core::pretty_json::find_json(l).is_some())
        .map(|(&row, line)| {
            let text = log_core::pretty_json::rows(line).iter().map(|p| format!("{}{}", "  ".repeat(p.depth), &line[p.range.clone()])).collect::<Vec<_>>().join("\n");
            json!({ "row": row, "text": text })
        })
        .collect();
    use crate::spaces::timeline::time_band::{Kind, Mark, Origin, band, look};
    let origin = match w.live.info().with_untracked(|m| m.get(&sp.id).cloned()) {
        Some(info) if sp.part.is_none() => Origin::Break(info.breaks.range(..=n).next_back().map(|(r, _)| *r)),
        Some(_) => Origin::Break(None),
        None => Origin::Static,
    };
    let looked = look(&sp.space, n, LOOK_BACK);
    let time: Vec<Value> = band(&sp.space, n, origin, Some(looked), None)
        .into_iter()
        .map(|s| {
            let kind = match s.kind {
                Kind::Prev => "previous",
                Kind::Module => "module",
                Kind::Process => "process",
                Kind::Next => "next",
                Kind::First => "first",
                Kind::Break => "break",
            };
            let ms = match &s.mark {
                Mark::At(_, span) => Some(span.ms),
                _ => None,
            };
            json!({ "kind": kind, "label": s.label, "text": s.mark.text(), "ms": ms, "from_row": s.mark.row() })
        })
        .collect();
    Ok(json!({
        "row": n,
        "rows": rows,
        "raw": lines.join("\n"),
        "pretty": pretty,
        "time_band": time,
        "truncated": rows.len() >= MAX_BLOCK,
    }))
}

/// The Search and Focus Find histories (newest first), each entry with its Regex switch.
pub fn history(w: Ws) -> Value {
    let of = |which| w.hist.of(which).with_untracked(|h| h.items.iter().map(|e| json!({ "text": e.text, "regex": e.regex })).collect::<Vec<_>>());
    json!({ "search": of(Which::Search), "focus_find": of(Which::Find) })
}

/// The rows matching View `v`'s Search, 200 from Match `from` (0-based): row, time, level, message. With the
/// count and the position text; none while no Search is in force. Pages by `from_hit`.
pub fn search_hits(v: &TabView, from: usize) -> Value {
    let Some(sp) = v.file.get_untracked() else { return Value::Null };
    let key = sp.key();
    let rows = v.found.with_untracked(|m| (m.compiled.is_some() && m.space == key).then(|| m.rows.clone()));
    let Some(rows) = rows else { return Value::Null };
    let list: Vec<Value> = (from..(from + 200).min(rows.len()))
        .filter_map(|i| rows.get(i))
        .filter_map(|n| {
            let r = sp.space.parsed(n, 1).pop()?;
            Some(json!({ "row": n, "time": r.time(), "level": r.level(), "message": r.message() }))
        })
        .collect();
    json!({ "total": rows.len(), "from_hit": from, "rows": list })
}

/// One Device transfer as `get_state` gives it, finished ones too: size, speed (bytes a second, while it runs),
/// where a download was saved, the files of a folder done and failed.
pub fn transfer(t: &crate::devices::Transfer) -> Value {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    let running = !t.finished && !t.waiting && t.started_ms > 0 && now > t.started_ms;
    json!({
        "id": t.id,
        "what": t.what,
        "up": t.up,
        "done": t.done,
        "total": t.total,
        "finished": t.finished,
        "error": t.error,
        "speed": running.then(|| t.done.saturating_mul(1000) / (now - t.started_ms).max(1)),
        "saved": t.saved.as_ref().map(|p| p.display().to_string()),
        "files": t.files.map(|(done, of)| json!({ "done": done, "of": of, "failed": t.failed })),
        "waiting": t.waiting,
        "cancelled": t.cancelled,
        "install": t.install,
    })
}

/// What ⌘Z (or the note's Undo) would take back: the note's own text while it is on screen with an Undo, and
/// the area of the change (the newest step of the Undo stack), with how many steps wait.
pub fn undo(w: Ws) -> Value {
    use crate::ws::Undo as U;
    let depth = w.undo_stack.with_untracked(|v| v.len());
    let Some(area) = w.undo_stack.with_untracked(|v| {
        v.last().map(|u| match u {
            U::Marks(_) => "marks".to_string(),
            U::Commands(_) => "commands".into(),
            U::Compare(_) => "compare".into(),
            U::Spaces(_) => "log_spaces".into(),
            U::View(_) => "view".into(),
            U::Filter(_) => "filter".into(),
            U::Highlight(_) => "highlights".into(),
            U::Formats(_) => "log_formats".into(),
            U::Live(_) => "live".into(),
            U::Group(steps) => format!("several changes ({})", steps.len()),
        })
    }) else {
        return json!({ "depth": 0, "label": null });
    };
    use crate::ws::ToastButton as B;
    let note = w.toast.with_untracked(|t| t.as_ref().filter(|t| matches!(t.button, Some(B::Undo | B::UndoAnd(_)))).map(|t| t.text.clone()));
    json!({ "depth": depth, "label": note.unwrap_or_else(|| format!("Last change to {area}")), "area": area })
}

/// What the rows `rows` of what `space` names (`SharedSpace::key`, as Markers, Bookmarks and paints keep it) carry that `read_rows` shows with `decor`: Markers (byte range of
/// the line, color, who), Text Highlights (the stretches they paint now), the Highlight Rule that colors the row
/// in View `view` (its id from `highlight_rules`, and the color), and the Bookmarks that hold it (id and list).
/// A row with nothing gives no entry. `sp` is the Log Space read, for the lines' text.
pub fn decor(w: Ws, space: u64, sp: &Space, view: Option<ViewId>, rows: &[usize]) -> std::collections::HashMap<usize, Value> {
    let wanted: HashSet<usize> = rows.iter().copied().collect();
    let mut out: std::collections::HashMap<usize, serde_json::Map<String, Value>> = Default::default();
    let hex = |c: &log_core::palette::HighlightColor| crate::kit::css_hex(crate::marks::paint_rgb(c));
    let kept = w.marks.kept().get_untracked();
    for m in kept.markers.iter().filter(|m| m.space == space && wanted.contains(&m.row)) {
        let list: Vec<Value> = m.marks.iter().map(|t| json!({ "start": t.range.start, "end": t.range.end, "color": hex(&t.color), "by": t.by })).collect();
        out.entry(m.row).or_default().insert("markers".into(), Value::Array(list));
    }
    for b in kept.bookmarks.iter().filter(|b| b.space == space) {
        for &r in rows.iter().filter(|r| b.rows.binary_search(r).is_ok()) {
            let e = out.entry(r).or_default().entry("bookmarks").or_insert_with(|| json!([]));
            if let Some(a) = e.as_array_mut() {
                a.push(json!({ "id": b.id, "list": b.list }));
            }
        }
    }
    let off = w.marks.hl_off().get_untracked();
    let on: Vec<_> = kept.highlights.iter().filter(|h| !off.contains(&h.key())).cloned().collect();
    if !on.is_empty() {
        let matcher = log_core::text_highlight::HighlightMatcher::new(&on);
        for &r in rows {
            let Some((line, _)) = sp.raw(r) else { continue };
            let hits: Vec<Value> = matcher.ranges(&line).iter().map(|h| json!({ "start": h.range.start, "end": h.range.end, "color": hex(&h.color) })).collect();
            if !hits.is_empty() {
                out.entry(r).or_default().insert("text_highlights".into(), Value::Array(hits));
            }
        }
    }
    if let Some(tv) = view.and_then(|id| crate::view::actions::view(w, id)) {
        tv.paints.with_untracked(|p| {
            let Some(p) = p.as_ref().filter(|p| p.space == space) else { return };
            for &r in rows {
                let Some(place) = p.bytes().get(r).copied().filter(|&b| b > 0) else { continue };
                let (Some(id), Some(color)) = (p.ids.get(place as usize - 1), p.colors.get(place as usize - 1)) else { continue };
                out.entry(r).or_default().insert("rule".into(), json!({ "id": id, "color": crate::kit::css_hex(*color) }));
            }
        });
    }
    out.into_iter().map(|(k, v)| (k, Value::Object(v))).collect()
}
