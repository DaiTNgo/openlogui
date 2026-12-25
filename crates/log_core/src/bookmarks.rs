//! The data Undo restores in the app: Bookmarks, Markers, Text Highlights and the `Kept` value that holds them.

use crate::marker::{TextMarker, add_marker_by};
use crate::palette::HighlightColor;
use crate::text_highlight::TextHighlight;
use std::path::PathBuf;
use std::sync::Arc;

/// Splits sorted rows into runs of rows next to each other.
pub fn runs(rows: &[usize]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    for &r in rows {
        match out.last_mut() {
            Some(run) if *run.last().unwrap() + 1 == r => run.push(r),
            _ => out.push(vec![r]),
        }
    }
    out
}

/// A value its copies share until one of them changes it (copy on write):
/// a copy costs nothing, and two copies of one value are equal at once,
/// unread. What reads a part of [`Kept`] that a change left alone (a
/// Bookmark's lines when its note is typed) sees it unchanged in O(1).
#[derive(Debug, Default)]
pub struct Shared<T>(Arc<T>);

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Shared(Arc::clone(&self.0))
    }
}

impl<T: PartialEq> PartialEq for Shared<T> {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.0, &o.0) || *self.0 == *o.0
    }
}

impl<T> std::ops::Deref for Shared<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

/// Changing it copies the value first while another copy holds it.
impl<T: Clone> std::ops::DerefMut for Shared<T> {
    fn deref_mut(&mut self) -> &mut T {
        Arc::make_mut(&mut self.0)
    }
}

impl<T> From<T> for Shared<T> {
    fn from(v: T) -> Self {
        Shared(Arc::new(v))
    }
}

impl<T> Shared<T> {
    /// Whether `o` is a copy of this very value (not only an equal one).
    pub fn same(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.0, &o.0)
    }
}

impl<'a, A> IntoIterator for &'a Shared<Vec<A>> {
    type Item = &'a A;
    type IntoIter = std::slice::Iter<'a, A>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<A> FromIterator<A> for Shared<Vec<A>> {
    fn from_iter<I: IntoIterator<Item = A>>(it: I) -> Self {
        Shared(Arc::new(it.into_iter().collect()))
    }
}

/// Lines kept by hand in one Log Space, with a note.
#[derive(Clone, PartialEq, Debug)]
pub struct Bookmark {
    pub id: u64,
    pub space: u64,
    /// Rows of the space's view, sorted, no repeats: the lines still held.
    /// Shared by its copies: typing a note copies none of them.
    pub rows: Shared<Vec<usize>>,
    pub note: String,
    /// The Bookmarks list of the Bottom View it is in (the first is 1).
    pub list: u32,
    /// Lines of a Live Log Space that left its Live Window: no longer held,
    /// kept where they were (the card says so; nothing copies them).
    pub gone: Shared<Vec<Gone>>,
    /// The agent that made it (its card names it); None: the user.
    pub by: Option<String>,
}

/// A line of a Bookmark that left the Live Window: its file (place in the
/// Live Log Space and name), its place among every line that file held,
/// and the number it showed with when it was last held.
#[derive(Clone, PartialEq, Debug)]
pub struct Gone {
    pub file: usize,
    pub seq: i64,
    pub line: usize,
    pub name: String,
}

impl Bookmark {
    /// A Bookmark of `rows` (sorted, no repeats) in list `list`, made by
    /// `by` (an agent's name; None: the user).
    pub fn new(id: u64, space: u64, rows: Vec<usize>, note: String, list: u32, by: Option<String>) -> Self {
        Bookmark { id, space, rows: rows.into(), note, list, gone: Default::default(), by }
    }

    /// Its lines, held or not.
    pub fn len(&self) -> usize {
        self.rows.len() + self.gone.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// The Markers of one row of one space.
#[derive(Clone, PartialEq, Debug)]
pub struct RowMarks {
    pub space: u64,
    pub row: usize,
    pub marks: Vec<TextMarker>,
}

/// Everything Undo restores: Bookmarks (and which one + and B add to),
/// Markers and Text Highlights.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Kept {
    pub bookmarks: Vec<Bookmark>,
    pub next_id: u64,
    /// "+ Add lines": the Bookmark that + and B add to while set.
    pub target: Option<u64>,
    /// The Bookmark made or changed last: ⇧B adds to it.
    pub last: Option<u64>,
    /// Shared by its copies: the row lookup of Markers ([`Marks::row_marks`])
    /// is built again only when they change, not for a Bookmark or a Text
    /// Highlight.
    pub markers: Shared<Vec<RowMarks>>,
    pub highlights: Vec<TextHighlight>,
    /// The swatch M paints with: the one used last.
    pub color: usize,
}

impl Kept {
    /// Bookmark `id` goes to list `list`, at place `index` among that
    /// list's Bookmarks (from 0; none or past the end: last). Where it
    /// already is, it only moves within the list. Returns false (and changes
    /// nothing) when there is no such Bookmark or it would stay where it is.
    pub fn place_bookmark(&mut self, id: u64, list: u32, index: Option<usize>) -> bool {
        let Some(from) = self.bookmarks.iter().position(|b| b.id == id) else { return false };
        let before = self.bookmarks.clone();
        let mut b = self.bookmarks.remove(from);
        b.list = list;
        let at = index.and_then(|i| self.bookmarks.iter().enumerate().filter(|(_, x)| x.list == list).nth(i).map(|(at, _)| at)).unwrap_or(self.bookmarks.len());
        self.bookmarks.insert(at, b);
        self.bookmarks != before
    }

    /// Bookmarks `rows` (sorted) of `space`: each run of rows next to each
    /// other is one Bookmark, with `note`, in list `list`, made by `by` (an
    /// agent's name; None: the user). The last one made is the one ⇧B adds
    /// to. Returns their ids.
    pub fn bookmark_runs(&mut self, space: u64, rows: &[usize], note: &str, list: u32, by: Option<&str>) -> Vec<u64> {
        let mut ids = Vec::new();
        for run in runs(rows) {
            let id = self.next_id;
            self.next_id += 1;
            self.bookmarks.push(Bookmark::new(id, space, run, note.to_string(), list, by.map(str::to_string)));
            self.last = Some(id);
            ids.push(id);
        }
        ids
    }

    /// Paints a Marker of `color` on `range` (bytes of the stored text) of
    /// row `row` of `space`, made by `by` (an agent's name; None: the user).
    /// Returns false (and changes nothing) for an empty range.
    pub fn mark(&mut self, space: u64, row: usize, range: std::ops::Range<usize>, color: HighlightColor, by: Option<String>) -> bool {
        if range.is_empty() {
            return false;
        }
        let at = match self.markers.iter().position(|m| m.space == space && m.row == row) {
            Some(i) => i,
            None => {
                self.markers.push(RowMarks { space, row, marks: Vec::new() });
                self.markers.len() - 1
            }
        };
        add_marker_by(&mut self.markers[at].marks, range, color, by)
    }
}

/// One Bookmark as kept: the files of the view it was made on, and its lines
/// as (place in `paths`, line in that file).
#[derive(Clone, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Saved {
    pub list: u32,
    pub note: String,
    pub paths: Vec<PathBuf>,
    pub lines: Vec<(usize, usize)>,
    /// Where each of `lines` is in its file, to find it again whatever rows the
    /// file is read as: the line's number (1-based, the lines the Scope dropped
    /// counted) and which record of it (None: the whole line). Empty: written
    /// before, and `lines` alone says.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub at: Vec<(usize, Option<u32>)>,
    /// Lines with no row now: (place in `paths`, line number, record). Record
    /// `Some(0)`: written before, the number is the old row plus one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lost: Vec<(usize, usize, Option<u32>)>,
    /// The agent that made it; None: the user (and files written before).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(lists: &[u32]) -> Kept {
        let mut k = Kept { next_id: 1, ..Kept::default() };
        for (i, &l) in lists.iter().enumerate() {
            k.bookmark_runs(1, &[i * 10], "", l, None);
        }
        k
    }

    fn order(k: &Kept) -> Vec<(u64, u32)> {
        k.bookmarks.iter().map(|b| (b.id, b.list)).collect()
    }

    #[test]
    fn a_bookmark_moves_to_the_end_of_another_list_or_to_a_place_in_it() {
        let mut k = kept(&[1, 2, 2]);
        assert!(k.place_bookmark(1, 2, None));
        assert_eq!(order(&k), vec![(2, 2), (3, 2), (1, 2)]);
        let mut k = kept(&[1, 2, 2]);
        assert!(k.place_bookmark(1, 2, Some(1)));
        assert_eq!(order(&k), vec![(2, 2), (1, 2), (3, 2)]);
    }

    #[test]
    fn a_bookmark_reorders_within_its_list_and_staying_put_changes_nothing() {
        let mut k = kept(&[1, 1, 1]);
        assert!(k.place_bookmark(3, 1, Some(0)));
        assert_eq!(order(&k), vec![(3, 1), (1, 1), (2, 1)]);
        assert!(!k.place_bookmark(3, 1, Some(0)));
        assert!(!k.place_bookmark(9, 1, None));
    }
}
