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
        win("marker.add", "Marker", "Add", "m", |w| w.mark_here(None)),
        win("highlight.add_everywhere", "Highlight", "Add Everywhere", "h", |w| w.mark_everywhere(None)),
        Command { asks: true, args: COLOR_ARGS, scope: Scope::Window, ..v("highlight.color", "Highlight", "Color…", "mod+shift+h", highlight_color) },
        v("bookmark.add_lines", "Bookmark", "Add Lines", "b", |cx| bookmark(cx, false)),
        v("bookmark.add_to_last", "Bookmark", "Add to Last Used", "shift+b", |cx| bookmark(cx, true)),
    ]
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
        w.color_menu();
        return Ok(Value::Null);
    };
    let i = SWATCH_NAMES.iter().position(|n| *n == name).ok_or_else(|| format!("there is no color {name}"))?;
    if w.marks.text_sel.get_untracked().is_none() {
        return Err("no text is selected in a line".into());
    }
    if cx.flag("everywhere").unwrap_or(false) { w.mark_everywhere(Some(i)) } else { w.mark_here(Some(i)) }
    Ok(Value::Null)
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
    ]
}
