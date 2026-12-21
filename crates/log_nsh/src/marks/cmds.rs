//! Commands of Marks: Markers, Text Highlights, Bookmarks.
//! Bookmarks run on an Agent Tab in the background too; Markers and Text
//! Highlights act on the text selected in the window, so only where it shows.

use crate::marks::SWATCH_NAMES;
use crate::command::args::{Arg, ArgKind};
use crate::command::ctx::{Ctx, NO_LOG};
use crate::command::{Command, Scope};
use crate::ws::*;
use serde_json::{Value, json};

pub fn commands() -> Vec<Command> {
    // On the View of the run, shown or not.
    let v = |id: &'static str, group: &'static str, title: &'static str, key: &'static str, run: fn(&Ctx) -> Result<Value, String>| Command { key: key.into(), log_only: true, ..Command::view(id, group, title, run) };
    vec![
        Command { args: MARKER_ARGS, ..v("marker.add", "Marker", "Add", "m", marker_add) },
        Command { args: EVERYWHERE_ARGS, ..v("highlight.add_everywhere", "Highlight", "Add Everywhere", "h", add_everywhere) },
        Command { asks: true, args: COLOR_ARGS, ..v("highlight.color", "Highlight", "Color…", "mod+shift+h", highlight_color) },
        v("bookmark.add_lines", "Bookmark", "Add Lines", "b", |cx| bookmark(cx, false)),
        v("bookmark.add_to_last", "Bookmark", "Add to Last Used", "shift+b", |cx| bookmark(cx, true)),
    ]
}

/// The text an agent names instead of selecting it.
const PICK: [Arg; 4] = [
    Arg::optional("row", ArgKind::Int, "The row (from 0) holding the text: with `text` or `start` and `end`, it stands for the selection a user makes (left out: the text selected in the window, only on the tab shown)."),
    Arg::optional("text", ArgKind::Text, "The text: its first place in the line as stored, letter case as written."),
    Arg::optional("start", ArgKind::Int, "Instead of `text`: where the text starts, in bytes of the line as stored."),
    Arg::optional("end", ArgKind::Int, "Instead of `text`: where the text ends (not included), in bytes of the line as stored."),
];

const COLOR: Arg = Arg::optional("color", ArgKind::OneOf(&SWATCH_NAMES), "Its color (left out: the color used last, or the next one on one already there).");

/// What Marker: Add takes.
const MARKER_ARGS: &[Arg] = &[PICK[0], PICK[1], PICK[2], PICK[3], COLOR];

/// What Highlight: Add Everywhere takes (`text`, or `start` and `end`, only to name the text).
const EVERYWHERE_ARGS: &[Arg] = &[PICK[0], PICK[1], PICK[2], PICK[3], COLOR];

/// What Color… takes instead of its menu.
const COLOR_ARGS: &[Arg] = &[
    Arg::required("color", ArgKind::OneOf(&SWATCH_NAMES), "The color of the Marker or Text Highlight."),
    Arg::optional("everywhere", ArgKind::Bool, "true: the selected text in every line (a Text Highlight); false or left out: a Marker on it in this line."),
    PICK[0],
    PICK[1],
    PICK[2],
    PICK[3],
];

/// The text of a line an agent names with `row` and `text` (or `start`, `end`):
/// None when it names none (the window's selection is meant).
struct Picked {
    space: u64,
    row: usize,
    range: std::ops::Range<usize>,
    text: String,
}

fn picked(cx: &Ctx) -> Result<Option<Picked>, String> {
    let (start, end) = (cx.arg("start").and_then(Value::as_u64), cx.arg("end").and_then(Value::as_u64));
    let text = cx.text("text").filter(|t| !t.is_empty());
    if cx.arg("row").is_none() {
        if text.is_some() || start.is_some() || end.is_some() {
            return Err("`text`, `start` and `end` need `row`".into());
        }
        return Ok(None);
    }
    let sp = crate::view::cmds::space_of(cx.tab_view()?)?;
    let row = crate::view::cmds::row_arg(cx, "row", sp.space.len())?;
    let range = match (text, start, end) {
        (Some(t), None, None) => crate::view::cmds::text_range(&sp, row, t)?,
        (None, Some(s), Some(e)) => {
            let (raw, _) = sp.space.raw(row).ok_or_else(|| format!("row {row} cannot be read"))?;
            let (s, e) = (s as usize, e as usize);
            if s >= e || e > raw.len() || !raw.is_char_boundary(s) || !raw.is_char_boundary(e) {
                return Err(format!("`start` and `end` must enclose some text of row {row} (its line is {} bytes, as stored; cut on letters)", raw.len()));
            }
            s..e
        }
        _ => return Err("give `text`, or `start` and `end`".into()),
    };
    let (raw, _) = sp.space.raw(row).ok_or_else(|| format!("row {row} cannot be read"))?;
    let text = raw[range.clone()].to_string();
    Ok(Some(Picked { space: sp.key(), row, range, text }))
}

/// The swatch named by argument `color`, if given.
fn swatch_arg(cx: &Ctx) -> Result<Option<usize>, String> {
    match cx.text("color") {
        Some(c) => Ok(Some(SWATCH_NAMES.iter().position(|n| *n == c).ok_or_else(|| format!("there is no color {c}"))?)),
        None => Ok(None),
    }
}

/// M: a Marker on the text selected in the window, or on the text `row` and `text` name.
fn marker_add(cx: &Ctx) -> Result<Value, String> {
    let swatch = swatch_arg(cx)?;
    let Some(p) = picked(cx)? else {
        cx.window()?.mark_here(swatch);
        return Ok(Value::Null);
    };
    let painted = cx.w.mark_range(p.space, p.row, p.range.clone(), swatch, cx.actor.as_deref());
    Ok(json!({ "row": p.row, "from": p.range.start, "to": p.range.end, "color": SWATCH_NAMES[painted] }))
}

/// H: the text selected in the window, or the text `row` and `text` name, painted everywhere.
fn add_everywhere(cx: &Ctx) -> Result<Value, String> {
    let swatch = swatch_arg(cx)?;
    let Some(p) = picked(cx)? else {
        cx.window()?.mark_everywhere(swatch);
        return Ok(Value::Null);
    };
    let painted = cx.w.highlight_text(&p.text, swatch).ok_or("that text cannot be highlighted (one line, not only blanks)")?;
    Ok(json!({ "text": p.text, "color": SWATCH_NAMES[painted] }))
}

/// Color… (⌘⇧H): the text selected in a line in `color`, as a Marker
/// there or, `everywhere`, a Text Highlight. Without a color, the menu of
/// the six (each item calls this again with its own). The selection is
/// the window's: only on the View shown; `row` with `text` (or `start` and
/// `end`) names the text instead, on any View.
pub fn highlight_color(cx: &Ctx) -> Result<Value, String> {
    let named = picked(cx)?;
    if named.is_none() {
        let w = cx.window()?;
        let Some(name) = cx.text("color") else {
            w.color_menu();
            return Ok(Value::Null);
        };
        let i = SWATCH_NAMES.iter().position(|n| *n == name).ok_or_else(|| format!("there is no color {name}"))?;
        if w.marks.text_sel.get_untracked().is_none() {
            return Err("no text is selected in a line".into());
        }
        if cx.flag("everywhere").unwrap_or(false) { w.mark_everywhere(Some(i)) } else { w.mark_here(Some(i)) }
        return Ok(Value::Null);
    }
    if cx.text("color").is_none() {
        return Err("missing `color`".into());
    }
    if cx.flag("everywhere").unwrap_or(false) { add_everywhere(cx) } else { marker_add(cx) }
}

/// B (⇧B: `to_last`, the Bookmark used last): on screen, the lines
/// selected in the gutter or the selected line (`Ws::bookmark_lines`); on a
/// View in the background, its selected line, the Bookmark by `cx.actor`.
fn bookmark(cx: &Ctx, to_last: bool) -> Result<Value, String> {
    if cx.on_screen() {
        if to_last { cx.w.add_to_last() } else { cx.w.bookmark_lines(None) }
        return Ok(Value::Null);
    }
    let v = cx.tab_view()?;
    let space = v.file.with_untracked(|f| f.as_ref().map(|f| f.key())).ok_or(NO_LOG)?;
    let row = v.selected.get_untracked().ok_or("no line is selected in this tab")?;
    cx.w.bookmark_rows_in(space, &[row], to_last, cx.actor.as_deref());
    Ok(json!({ "row": row }))
}

/// Bookmark and Marker, with `args` (agent-group-mcp 5.5, 5.6).
pub fn agent_commands() -> Vec<Command> {
    use crate::view::cmds as vc;
    vec![
        vc::agent("bookmark.create", "Bookmark", "Create", vc::CREATE, vc::create_bookmark),
        vc::agent("bookmark.add_rows", "Bookmark", "Add Rows", vc::ADD_ROWS, vc::add_rows),
        vc::agent("bookmark.rename_list", "Bookmark", "Rename List", vc::RENAME_LIST, vc::rename_list),
        vc::agent("bookmark.close_list", "Bookmark", "Close List", vc::LIST_ARGS, vc::close_list),
        vc::agent("bookmark.switch_list", "Bookmark", "Switch List", vc::LIST_ARGS, vc::switch_list),
        vc::agent("bookmark.remove", "Bookmark", "Remove", vc::BOOKMARK_ARG, vc::remove_bookmark),
        vc::agent("bookmark.remove_line", "Bookmark", "Remove Line", vc::REMOVE_LINE, vc::remove_line),
        vc::agent("bookmark.set_note", "Bookmark", "Set Note", vc::SET_NOTE, vc::set_note),
        vc::agent("bookmark.move", "Bookmark", "Move", vc::MOVE, vc::move_bookmark),
        vc::agent("bookmark.set_target", "Bookmark", "Set Target", vc::TARGET_ARGS, vc::set_target),
        vc::agent("bookmark.export", "Bookmark", "Export", vc::EXPORT, vc::export_list),
        vc::agent("marker.paint", "Marker", "Paint", vc::PAINT, vc::paint_marker),
        vc::agent("marker.remove", "Marker", "Remove", vc::UNPAINT, vc::remove_marker),
        vc::agent("highlight.text_on", "Highlight", "Text Highlight On", TEXT_ON, text_on),
        vc::agent("highlight.text_remove", "Highlight", "Text Highlight Remove", TEXT_REMOVE, text_remove),
    ]
}

/// What Highlight: Text Highlight On takes.
const TEXT_ON: &[Arg] = &[
    Arg::required("text", ArgKind::Text, "The Text Highlight's text (any letter case: it is found as the panel finds it)."),
    Arg::required("on", ArgKind::Bool, "true: painted again; false: switched off, not removed."),
];

/// What Highlight: Text Highlight Remove takes.
const TEXT_REMOVE: &[Arg] = &[Arg::required("text", ArgKind::Text, "The Text Highlight's text (any letter case).")];

/// The key of the Text Highlight named by argument `text`, when there is one.
fn text_key(cx: &Ctx) -> Result<String, String> {
    let text = cx.text("text").filter(|t| !t.is_empty()).ok_or("missing `text`")?;
    let key = log_core::unicode_text::fold(text);
    if !cx.w.marks.kept.with_untracked(|k| k.highlights.iter().any(|h| h.key() == key)) {
        return Err(format!("there is no Text Highlight \"{text}\" (get_state with include highlight_rules lists them)"));
    }
    Ok(key)
}

/// The Text Highlights panel's switch: a Text Highlight on or off.
fn text_on(cx: &Ctx) -> Result<Value, String> {
    let key = text_key(cx)?;
    let on = cx.flag("on").ok_or("missing `on`")?;
    cx.w.set_text_highlight_on(&key, on);
    Ok(json!({ "text": cx.text("text"), "on": on }))
}

/// The Text Highlights panel's ×: a Text Highlight gone everywhere (one Undo step).
fn text_remove(cx: &Ctx) -> Result<Value, String> {
    let key = text_key(cx)?;
    cx.w.remove_text_highlight(&key);
    Ok(json!({ "removed": cx.text("text") }))
}
