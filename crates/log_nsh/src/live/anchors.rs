//! Bookmarks anchored to rows across a build.

use super::held::LiveSpace;
use crate::ws::*;

/// A Bookmark of a Live Log Space taken out of the rows of a build: its
/// File View (by the file's place now; None for the Log Space), each line
/// as (file now, place among every line that file held, number shown), and
/// its lines no longer held. `part` is `Err` when its file was removed.
#[derive(Clone)]
pub(super) struct Anchored {
    pub(super) id: u64,
    pub(super) part: Result<Option<usize>, ()>,
    pub(super) lines: Vec<(usize, i64, usize)>,
    pub(super) gone: Vec<log_core::bookmarks::Gone>,
    /// Rows `..stand` do not move in the build: those of the Bookmark stay
    /// (`stay`), and `lines` are looked for from there on.
    stand: usize,
    stay: Vec<usize>,
}

/// Before a build: the lines of the Bookmarks of Live Log Space `id`, by
/// what stays the same while rows move (the last build's rows are theirs).
pub(super) fn anchor_bookmarks(w: Ws, id: u64, ls: &LiveSpace) -> Vec<Anchored> {
    anchor_from(w, id, ls, 0)
}

/// [`anchor_bookmarks`] for a build that keeps rows `..stand` of the Log Space
/// (`LiveSpace::rows_stand`): a Bookmark of the Log Space with no row from there
/// on is left as it is. A File View's rows are its file's: all are anchored.
pub(super) fn anchor_from(w: Ws, id: u64, ls: &LiveSpace, stand: usize) -> Vec<Anchored> {
    w.marks.kept().with_untracked(|k| {
        k.bookmarks
            .iter()
            .filter(|b| b.space >> 16 == id)
            .filter_map(|b| {
                let part = match (b.space & 0xffff) as usize {
                    0 => Ok(None),
                    p => ls.file_now(p - 1).map(Some).ok_or(()),
                };
                let old = match b.space & 0xffff {
                    0 => None,
                    p => Some(p as usize - 1),
                };
                let stand = if old.is_none() { stand } else { 0 };
                let (stay, moved): (Vec<usize>, Vec<usize>) = b.rows.iter().copied().partition(|&r| r < stand);
                if stand > 0 && moved.is_empty() {
                    return None;
                }
                let lines = moved.iter().filter_map(|&r| ls.line_at(r, old)).collect();
                let gone = b.gone.iter().filter_map(|g| Some(log_core::bookmarks::Gone { file: ls.same_file(g.file)?, ..g.clone() })).collect();
                Some(Anchored { id: b.id, part, lines, gone, stand, stay })
            })
            .collect()
    })
}

/// After a build: each Bookmark's lines still held are its rows again; one
/// that left the Live Window stays as no longer held; one of a removed file
/// leaves it, and a Bookmark left with no line at all goes. Returns what
/// Undo keeps, when that changed.
pub(super) fn follow_bookmarks(w: Ws, id: u64, ls: &LiveSpace, anchored: Vec<Anchored>, held: bool) -> Option<log_core::bookmarks::Kept> {
    if anchored.is_empty() {
        return None;
    }
    let mut kept = w.marks.kept().get_untracked();
    let before = kept.clone();
    // The rows of every line of the Log Space's Bookmarks, found in one pass.
    let merged: Vec<(usize, i64)> = anchored.iter().filter(|a| held && matches!(a.part, Ok(None))).flat_map(|a| a.lines.iter().map(|&(i, seq, _)| (i, seq))).collect();
    let from = anchored.iter().filter(|a| matches!(a.part, Ok(None))).map(|a| a.stand).min().unwrap_or(0);
    let found = ls.rows_held_from(&merged, from);
    for a in anchored {
        let Some(at) = kept.bookmarks.iter().position(|b| b.id == a.id) else { continue };
        let Ok(part) = a.part else {
            kept.bookmarks.remove(at);
            continue;
        };
        let mut rows = if held { a.stay } else { Vec::new() };
        let mut gone = Vec::new();
        let name = |i: usize| ls.files.get(i).map(|f| f.name.clone()).unwrap_or_default();
        for (i, seq, line) in a.lines {
            let row = match part {
                None => found.get(&(i, seq)).copied(),
                Some(_) => ls.row_held(i, seq, part),
            };
            match row.filter(|_| held) {
                Some(r) => rows.push(r),
                None => gone.push(log_core::bookmarks::Gone { file: i, seq, line, name: name(i) }),
            }
        }
        // A line no longer held stays so (a line read back by Load more, or
        // one of the same place after the Log Space opened again, is not it for sure).
        gone.extend(a.gone);
        rows.sort_unstable();
        rows.dedup();
        gone.sort_by_key(|g| (g.file, g.seq));
        gone.dedup_by_key(|g| (g.file, g.seq));
        let b = &mut kept.bookmarks[at];
        b.space = id << 16 | part.map_or(0, |p| p as u64 + 1);
        b.rows = rows.into();
        b.gone = gone.into();
        if b.is_empty() {
            kept.bookmarks.remove(at);
        }
    }
    for t in [&mut kept.target, &mut kept.last] {
        if t.is_some_and(|x| !kept.bookmarks.iter().any(|b| b.id == x)) {
            *t = None;
        }
    }
    (kept != before).then_some(kept)
}
