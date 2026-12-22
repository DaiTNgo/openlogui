//! The one writer of Bookmarks: keep, add, move, remove, note, export.

use crate::spaces::SharedSpace;
use crate::ws::Ws;
use std::path::PathBuf;
use nsh_core::element::desktop::{MenuItem, popup_menu_at};
use nsh_core::prelude::*;
use super::{Bookmark, Kept, bookmarks_markdown_in, export_names, merge_rows, move_to_items, range_in};
use log_core::files::disk::write_off_ui;

/// The view the rows count in: a space merged, or one of its files alone
/// (its rows are numbered on their own, so it keeps its own marks).
pub(crate) fn space_id(w: Ws) -> Option<u64> {
    // Through `build`: a Live batch does not change it.
    w.build.with(|b| b.map(|b| b.key))
}

/// The Bookmarks of the shown space, in their order.
pub fn bookmarks(w: Ws) -> Vec<Bookmark> {
    let Some(id) = space_id(w) else { return Vec::new() };
    let list = w.marks.list().get();
    w.marks.kept().with(|k| k.bookmarks.iter().filter(|b| b.space == id && b.list == list).cloned().collect())
}

/// Whether row `n` of the shown space is in a Bookmark.
pub fn in_bookmark(w: Ws, n: usize) -> bool {
    let Some(id) = space_id(w) else { return false };
    w.marks.kept().with(|k| k.bookmarks.iter().any(|b| b.space == id && b.rows.binary_search(&n).is_ok()))
}

/// The place (1-based) of Bookmark `id` among the shown space's.
pub fn bookmark_number(w: Ws, id: u64) -> Option<usize> {
    bookmarks(w).iter().position(|b| b.id == id).map(|i| i + 1)
}

/// Keeps a copy of what Undo restores, changes it, and says so with Undo.
pub fn change_kept(w: Ws, toast: impl Into<String>, f: impl FnOnce(&mut Kept)) {
    let before = w.marks.kept().get();
    let mut after = before.clone();
    f(&mut after);
    if after == before {
        return;
    }
    w.marks.kept.set(after);
    w.did(toast.into(), crate::marks::Undo::Marks(before));
}

/// What B and the gutter's + act on: the selected lines when `n` is one
/// of them (or none is given), else `n` alone.
pub(super) fn lines_for(w: Ws, n: Option<usize>) -> Vec<usize> {
    let sel = w.marks.lines().get();
    match n {
        Some(n) if !sel.contains(&n) => vec![n],
        _ if !sel.is_empty() => sel,
        Some(n) => vec![n],
        None => w.selected.get().map(|n| vec![n]).unwrap_or_default(),
    }
}

/// B (or the gutter's +): bookmarks the lines; each run of lines next to
/// each other is one Bookmark. While "+ Add lines" is on, they go into
/// that Bookmark instead.
pub fn bookmark_lines(w: Ws, n: Option<usize>) {
    let rows = lines_for(w, n);
    let Some(space) = space_id(w) else { return };
    if rows.is_empty() {
        return;
    }
    let target = w.marks.kept().with(|k| k.target.filter(|t| k.bookmarks.iter().any(|b| b.id == *t && b.space == space)));
    match target {
        Some(t) => add_to_bookmark(w, t, rows),
        None => {
            // Lines selected in a Focus Tab get its Search and Filter as their note.
            let note = crate::spaces::tab_note::note_for(w, &rows);
            let list = w.marks.list().get_untracked();
            change_kept(w, "Bookmarked", |k| {
                k.bookmark_runs(space, &rows, &note, list, None);
            });
            w.marks.lines.set(Vec::new());
        }
    }
}

/// ⇧B: adds the lines to the Bookmark made or changed last.
pub fn add_to_last(w: Ws) {
    let Some(space) = space_id(w) else { return };
    let last = w.marks.kept().with(|k| k.last.filter(|l| k.bookmarks.iter().any(|b| b.id == *l && b.space == space)));
    match last {
        Some(id) => add_to_bookmark(w, id, lines_for(w, None)),
        None => bookmark_lines(w, None),
    }
}

/// B (⇧B: `to_last`) for a View not on screen (an Agent Tab in the
/// background): `rows` of its Log Space `space` (a `SharedSpace::key`)
/// become Bookmarks, one per run of lines, by `by`; or join the one
/// made or changed last there. The window's gutter lines and "+ Add
/// lines" are the user's: left as they are.
pub fn bookmark_rows_in(w: Ws, space: u64, rows: &[usize], to_last: bool, by: Option<&str>) {
    if rows.is_empty() {
        return;
    }
    let last = if to_last { w.marks.kept().with_untracked(|k| k.last.filter(|l| k.bookmarks.iter().any(|b| b.id == *l && b.space == space))) } else { None };
    match last {
        Some(id) => change_kept(w, "Added to a bookmark", |k| {
            if let Some(b) = k.bookmarks.iter_mut().find(|b| b.id == id) {
                merge_rows(&mut b.rows, rows);
            }
            k.last = Some(id);
        }),
        None => {
            let list = w.marks.list().get_untracked();
            change_kept(w, "Bookmarked", |k| {
                k.bookmark_runs(space, rows, "", list, by);
            });
        }
    }
}

pub fn add_to_bookmark(w: Ws, id: u64, rows: Vec<usize>) {
    if rows.is_empty() {
        return;
    }
    add_rows_to_bookmark(w, id, &rows);
    w.marks.lines.set(Vec::new());
}

/// `rows` join Bookmark `id` (it becomes the one ⇧B adds to), with an
/// Undo; the gutter's lines stay as they are.
pub fn add_rows_to_bookmark(w: Ws, id: u64, rows: &[usize]) {
    let n = bookmark_number(w, id).unwrap_or(0);
    change_kept(w, format!("Added to bookmark {n}"), |k| {
        if let Some(b) = k.bookmarks.iter_mut().find(|b| b.id == id) {
            merge_rows(&mut b.rows, rows);
        }
        k.last = Some(id);
    });
}

pub fn remove_bookmark(w: Ws, id: u64) {
    change_kept(w, "Bookmark removed", |k| {
        k.bookmarks.retain(|b| b.id != id);
        if k.target == Some(id) {
            k.target = None;
        }
        if k.last == Some(id) {
            k.last = k.bookmarks.last().map(|b| b.id);
        }
    });
}

/// Sets the rows of Bookmark `id` (a line taken out, lines added around
/// it); with no line left, held or not, it goes.
pub fn set_bookmark_rows(w: Ws, id: u64, rows: Vec<usize>) {
    if rows.is_empty() && w.marks.kept().with_untracked(|k| k.bookmarks.iter().find(|b| b.id == id).is_none_or(|b| b.gone.is_empty())) {
        return remove_bookmark(w, id);
    }
    change_kept(w, "Bookmark changed", |k| {
        if let Some(b) = k.bookmarks.iter_mut().find(|b| b.id == id) {
            b.rows = rows.into();
        }
    });
}

/// × on a line no longer held: it leaves Bookmark `id` (which goes with no line left).
pub fn remove_gone_line(w: Ws, id: u64, file: usize, seq: i64) {
    let last = w.marks.kept().with_untracked(|k| k.bookmarks.iter().find(|b| b.id == id).is_some_and(|b| b.len() == 1 && b.gone.iter().any(|g| g.file == file && g.seq == seq)));
    if last {
        return remove_bookmark(w, id);
    }
    change_kept(w, "Bookmark changed", |k| {
        if let Some(b) = k.bookmarks.iter_mut().find(|b| b.id == id) {
            b.gone.retain(|g| !(g.file == file && g.seq == seq));
        }
    });
}

/// "Move to ▸": Bookmark `id` goes to the end of list `to`, with its
/// lines and note; Target and the Bookmark used last stay.
pub fn move_to_list(w: Ws, id: u64, to: u32) {
    let name = crate::marks::bookmarks::list_name(w, to);
    change_kept(w, format!("Moved to {name}"), |k| {
        let Some(at) = k.bookmarks.iter().position(|b| b.id == id && b.list != to) else { return };
        let mut b = k.bookmarks.remove(at);
        b.list = to;
        k.bookmarks.push(b);
    });
}

/// The right-click menu of a card: "Move to ▸" (the other lists, by
/// name, while there are two or more), then "Remove bookmark".
pub fn card_menu(w: Ws, id: u64, at: Point<Points>) {
    let mut items = Vec::new();
    let moves: Vec<MenuItem> = move_to_items(&w.marks.lists().get_untracked(), w.marks.kept().with_untracked(|k| k.bookmarks.iter().find(|b| b.id == id).map(|b| b.list)).unwrap_or(1))
        .into_iter()
        .map(|n| MenuItem::new(crate::marks::bookmarks::list_name(w, n)).on_select(move || move_to_list(w, id, n)))
        .collect();
    if !moves.is_empty() {
        items.push(MenuItem::submenu("Move to", moves));
        items.push(MenuItem::separator());
    }
    items.push(MenuItem::new("Remove bookmark").on_select(move || remove_bookmark(w, id)));
    let _ = popup_menu_at(items, at);
}

/// The note is typed letter by letter: it changes without a toast; the
/// copy Undo restores is the one before the first letter.
pub fn set_note(w: Ws, id: u64, note: String) {
    w.marks.kept.update(|k| {
        if let Some(b) = k.bookmarks.iter_mut().find(|b| b.id == id) {
            b.note = note;
        }
    });
}

/// Moves Bookmark `id` to where Bookmark `to` is.
pub fn move_bookmark(w: Ws, id: u64, to: u64) {
    if id == to {
        return;
    }
    change_kept(w, "Bookmark moved", |k| {
        let (Some(from), Some(at)) = (k.bookmarks.iter().position(|b| b.id == id), k.bookmarks.iter().position(|b| b.id == to)) else { return };
        let b = k.bookmarks.remove(from);
        k.bookmarks.insert(at, b);
    });
}

/// Bookmark `id` to list `list` at place `index` of it (none: the end), with an Undo.
pub fn place_bookmark(w: Ws, id: u64, list: u32, index: Option<usize>) {
    let name = crate::marks::bookmarks::list_name(w, list);
    change_kept(w, format!("Moved to {name}"), |k| {
        k.place_bookmark(id, list, index);
    });
}

/// A note set at once (an agent's, not typed letter by letter), with an Undo.
pub fn set_note_undoable(w: Ws, id: u64, note: String) {
    change_kept(w, "Note changed", |k| {
        if let Some(b) = k.bookmarks.iter_mut().find(|b| b.id == id) {
            b.note = note;
        }
    });
}

/// "+ Add lines" is on for Bookmark `id` (none: off), not a toggle.
pub fn set_target(w: Ws, id: Option<u64>) {
    w.marks.kept.update(|k| k.target = id);
}

/// "+ Add lines" on a card: + and B add to it until Done or Esc.
pub fn toggle_target(w: Ws, id: u64) {
    w.marks.kept.update(|k| k.target = if k.target == Some(id) { None } else { Some(id) });
}

pub fn end_target(w: Ws) {
    if w.marks.kept().with(|k| k.target.is_some()) {
        w.marks.kept.update(|k| k.target = None);
    }
}

pub fn target(w: Ws) -> Option<u64> {
    let space = space_id(w)?;
    w.marks.kept().with(|k| k.target.filter(|t| k.bookmarks.iter().any(|b| b.id == *t && b.space == space)))
}


// ----- the Bookmarks tab's actions ----------------------------------------

/// A Bookmark's file and the file's line numbers (1-based) of its first
/// and last line (lines no longer held count by the number they had).
/// Reads `file` untracked: a card tracks `build` instead, so a Live batch
/// that only adds rows does not make it again.
pub fn range_of(w: Ws, b: &Bookmark) -> (String, usize, usize) {
    let Some(sp) = w.file.get_untracked() else { return (String::new(), 0, 0) };
    range_in(&sp, b)
}

/// The card's Δt: from the earliest to the latest timestamp of its lines
/// still held, with two of them or more.
/// Reads `file` untracked, like [`crate::marks::actions::range_of`].
pub fn bookmark_span(w: Ws, b: &Bookmark) -> Option<log_core::duration_fmt::Span> {
    w.file.with_untracked(|f| f.as_ref().and_then(|f| f.space.card_span(&b.rows)))
}

/// Export…: the Bookmarks saved as `<name>.md`, the Markdown with every
/// note and the whole lines, beside the pictures of the list. The user
/// picks one name; its `.md` or `.png` is dropped ([`export_names`]), so
/// what is written never depends on the extension typed. The lines are
/// read and written off the UI thread (`write_off_ui`).
pub fn export_bookmarks(w: Ws) {
    if untracked(|| bookmarks(w)).is_empty() {
        return w.say("No bookmarks to export".into());
    }
    let name = format!("{}-bookmarks", crate::spaces::show::space_name(w));
    w.root.run(|| {
        spawn(async move {
            let dialog = nsh_core::file_dialog::SaveDialog::new().file_name(name).title("Export the bookmarks");
            if let Ok(Some(path)) = pick_save_path(dialog).await {
                let Some(sp) = w.file.get_untracked() else { return };
                let list = untracked(|| bookmarks(w));
                let title = crate::spaces::show::space_name(w);
                export_bookmarks_to(w, sp, list, title, path, true, true).await;
            }
        })
    });
}

/// [`export_bookmarks_to`], not waited for.
pub fn export_bookmarks_in_background(w: Ws, sp: SharedSpace, list: Vec<Bookmark>, title: String, picked: PathBuf, markdown: bool, png: bool) {
    w.root.run(|| {
        spawn(async move { export_bookmarks_to(w, sp, list, title, picked, markdown, png).await })
    });
}

/// Writes `list` (Bookmarks of `sp`) to `picked` (see [`export_names`]):
/// the Markdown when `markdown`, the pictures when `png` (the user's
/// Export… does both; an agent asks for one). Says how it went in the
/// status bar.
pub async fn export_bookmarks_to(w: Ws, sp: SharedSpace, list: Vec<Bookmark>, title: String, picked: PathBuf, markdown: bool, png: bool) {
    let names = export_names(&picked);
    // The pictures: laid out here (the text measurer and the Markers are
    // the UI thread's), drawn by the engine, written with the Markdown
    // off the UI thread. Where none can be drawn the Markdown is
    // written all the same, with no link to a picture.
    let space = sp.key();
    let pictures = if png {
        untracked(|| {
            let rows = crate::marks::export::rows(&sp, &list, |n, raw| crate::marks::markers::paint_in(w, space, n, raw));
            crate::marks::export::pictures(&rows, crate::marks::export::PICTURE_W, &|font, text| measure_text(font, text).0, &crate::kit::tokens::Palette::now())
        })
    } else {
        Vec::new()
    };
    let (pngs, no_picture) = match crate::marks::export::render(&pictures).await {
        Ok(pngs) => (pngs, None),
        Err(why) => (Vec::new(), Some(why)),
    };
    if !markdown && let Some(why) = &no_picture {
        log::warn!("export bookmarks: no picture: {why}");
        return w.say(format!("Could not draw the pictures ({why})"));
    }
    let count = pngs.len();
    let links: Vec<String> = (1..=count).filter(|_| markdown).filter_map(|i| names.image(i).file_name().map(|n| n.to_string_lossy().into_owned())).collect();
    let to = names.clone();
    let r = write_off_ui(move || {
        for (i, png) in pngs.iter().enumerate() {
            std::fs::write(to.image(i + 1), png)?;
        }
        if markdown {
            std::fs::write(&to.markdown, bookmarks_markdown_in(&sp, &list, &title, &links))?;
        }
        Ok(())
    })
    .await;
    let first = if markdown { names.markdown.clone() } else { names.image(1) };
    match r {
        Ok(()) => w.say(match no_picture {
            None => format!("Saved the bookmarks to {} with {}", first.display(), crate::kit::plural(count, "picture")),
            Some(why) => {
                log::warn!("export bookmarks: no picture: {why}");
                format!("Saved the bookmarks to {}; no picture could be drawn ({why})", first.display())
            }
        }),
        Err(e) => {
            log::warn!("export bookmarks failed: ({}): {}", first.display(), log_core::fail::describe(&e));
            w.say(format!("Could not save: {e}"));
        }
    }
}
