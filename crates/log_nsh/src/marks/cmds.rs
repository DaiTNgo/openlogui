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
    // On the text selected in a line of the window.
    let win = |id: &'static str, group: &'static str, title: &'static str, key: &'static str, run: fn(Ws)| Command { key: key.into(), log_only: true, ..Command::window(id, group, title, run) };
    vec![
        win("marker.add", "Marker", "Add", "m", |w| crate::marks::markers::mark_here(w, None)),
        win("highlight.add_everywhere", "Highlight", "Add Everywhere", "h", |w| crate::marks::markers::mark_everywhere(w, None)),
        Command { asks: true, args: COLOR_ARGS, scope: Scope::Window, ..v("highlight.color", "Highlight", "Color…", "mod+shift+h", highlight_color) },
        v("bookmark.add_lines", "Bookmark", "Add Lines", "b", |cx| bookmark(cx, false)),
        v("bookmark.add_to_last", "Bookmark", "Add to Last Used", "shift+b", |cx| bookmark(cx, true)),
        // Run by the Terminal's `/bookmark` (it means nothing without the Terminal's last command).
        Command { args: NOTE_ARGS, palette: false, ..v(crate::live::console::BOOKMARK_COMMAND, "Bookmark", "Last Command's Lines", "", last_command) },
    ]
}

/// What `/bookmark` takes.
const NOTE_ARGS: &[Arg] = &[Arg::optional("note", ArgKind::Text, "The Bookmark's note (left out: the command that caused the lines).")];

/// `/bookmark [note]`: the lines the last Terminal command caused become one
/// Bookmark (kept, with its Undo).
fn last_command(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let Some((space, rows, what)) = crate::live::console::caused_rows(w) else {
        return Err("The last command caused no new lines: nothing to bookmark".into());
    };
    if w.file.with(|f| f.as_ref().map(|f| f.key())) != Some(space) {
        return Err("Those lines are in another Log Space: show it to bookmark them".into());
    }
    if rows.is_empty() {
        return Err("Those lines are no longer held".into());
    }
    let n = rows.len();
    let note = cx.text("note").filter(|t| !t.is_empty()).map_or(what, str::to_string);
    let list = w.marks.list().get_untracked();
    crate::marks::actions::change_kept(w, "Bookmarked", |k| {
        let id = k.next_id;
        k.next_id += 1;
        k.bookmarks.push(log_core::bookmarks::Bookmark { id, space, rows: rows.clone().into(), note, list, gone: Default::default(), by: None });
        k.last = Some(id);
    });
    crate::live::console::note(w, format!("▸ Bookmarked {}", crate::kit::plural(n, "line")));
    Ok(json!({ "lines": n }))
}

/// What Color… takes instead of its menu.
const COLOR_ARGS: &[Arg] = &[
    Arg::required("color", ArgKind::OneOf(&SWATCH_NAMES), "The color of the Marker or Text Highlight."),
    Arg::optional("everywhere", ArgKind::Bool, "true: the selected text in every line (a Text Highlight); false or left out: a Marker on it in this line."),
];

/// Color… (⌘⇧H): the text selected in a line in `color`, as a Marker
/// there or, `everywhere`, a Text Highlight. Without a color, the menu of
/// the six (each item calls this again with its own). The selection is
/// the window's: only on the View shown.
pub fn highlight_color(cx: &Ctx) -> Result<Value, String> {
    let w = cx.window()?;
    let Some(name) = cx.text("color") else {
        crate::marks::markers::color_menu(w);
        return Ok(Value::Null);
    };
    let i = SWATCH_NAMES.iter().position(|n| *n == name).ok_or_else(|| format!("there is no color {name}"))?;
    if w.marks.text_sel().get_untracked().is_none() {
        return Err("no text is selected in a line".into());
    }
    if cx.flag("everywhere").unwrap_or(false) { crate::marks::markers::mark_everywhere(w, Some(i)) } else { crate::marks::markers::mark_here(w, Some(i)) }
    Ok(Value::Null)
}

/// B (⇧B: `to_last`, the Bookmark used last): on screen, the lines
/// selected in the gutter or the selected line (`crate::marks::actions::bookmark_lines`); on a
/// View in the background, its selected line, the Bookmark by `cx.actor`.
fn bookmark(cx: &Ctx, to_last: bool) -> Result<Value, String> {
    if cx.on_screen() {
        if to_last { crate::marks::actions::add_to_last(cx.w) } else { crate::marks::actions::bookmark_lines(cx.w, None) }
        return Ok(Value::Null);
    }
    let v = cx.tab_view()?;
    let space = v.file.with_untracked(|f| f.as_ref().map(|f| f.key())).ok_or(NO_LOG)?;
    let row = v.selected.get_untracked().ok_or("no line is selected in this tab")?;
    crate::marks::actions::bookmark_rows_in(cx.w, space, &[row], to_last, cx.actor.as_deref());
    Ok(json!({ "row": row }))
}

