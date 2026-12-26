//! The `Marks` handle on `Ws`: signals of selection, hover and what is kept.

use log_core::marker::TextMarker;
use log_core::text_highlight::{HighlightMatcher, TextHighlight, add_text_highlight};
use nsh_core::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;
use super::{Kept, RowMarks, TextMenu, swatch, text_menu_of};

/// Text selected in a cell or the Inspector: a row, and bytes of its stored text.
#[derive(Clone, PartialEq, Debug)]
pub struct TextSel {
    pub space: u64,
    pub row: usize,
    pub range: std::ops::Range<usize>,
    pub text: String,
    /// It is in a MESSAGE cell: its text can be hidden in the Scope.
    pub message: bool,
}

/// The cell the pointer was last over: what a right click on its row can
/// hide in the Scope ("Hide tag “chatty”").
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HoverCell {
    pub row: usize,
    /// The Filter column's key (`level`, `module`, `source`, a field).
    pub key: String,
    pub value: String,
}

#[derive(Clone, Copy)]
pub struct Marks {
    pub(in crate::marks) kept: Signal<Kept>,
    /// The cell under the pointer, read when the Line Menu opens.
    pub(in crate::marks) cell: Signal<Option<HoverCell>>,
    /// Lines selected in the gutter (rows of the shown space), sorted.
    pub(in crate::marks) lines: Signal<Vec<usize>>,
    /// Where a Shift-click range starts.
    pub(in crate::marks) anchor: Signal<Option<usize>>,
    /// The gutter drag, while the button is down.
    pub(in crate::marks) drag: Signal<Option<GutterDrag>>,
    /// The row whose gutter the mouse is over (it shows +).
    pub(in crate::marks) hover: Signal<Option<usize>>,
    /// The text selected in a line, to paint (none when it is not in one line).
    pub(in crate::marks) text_sel: Signal<Option<TextSel>>,
    /// Said at the current line (in the Bottom View: true) by [`Marks::say_at_line`].
    pub(in crate::marks) line_note: Signal<Option<(bool, String)>>,
    /// Any text selected in a cell or the Inspector, and where (what ⌘C copies).
    pub(in crate::marks) sel_text: Signal<Option<(String, String)>>,
    /// What the Selection Menu offers for `text_sel`.
    pub(in crate::marks) menu: Memo<TextMenu>,
    /// The gaps opened in Bookmark cards: (Bookmark, the row after the gap).
    pub(in crate::marks) open_gaps: Signal<Vec<(u64, usize)>>,
    /// The Bookmark whose ⋮⋮ is held, to reorder.
    pub(in crate::marks) card_drag: Signal<Option<u64>>,
    /// The Bookmark just moved by keyboard, and the ref its grip takes to get focus back.
    pub(in crate::marks) moved: Signal<Option<u64>>,
    // Made where the grip is built: `new` must not need the app's executor (the tests).
    pub(in crate::marks) moved_ref: Signal<Option<nsh_core::element::ElementRef>>,
    /// Text Highlights switched off in the Highlights panel (by key): kept, not painted.
    pub(in crate::marks) hl_off: Signal<Vec<String>>,
    /// The Text Highlights switched on, compiled once: again only when they
    /// or their switches change, not for each row drawn.
    pub(in crate::marks) hl_on: Memo<OnHighlights>,
    /// Each row's Markers by space and row: found at once, not looked for.
    pub(in crate::marks) row_marks: Memo<RowMarkIndex>,
    /// The Bookmarks lists (their numbers, the first is 1) and the open one.
    pub(in crate::marks) lists: Signal<Vec<u32>>,
    pub(in crate::marks) list: Signal<u32>,
    /// The names given to lists (a list not here has its default name).
    pub(in crate::marks) names: Signal<Vec<(u32, String)>>,
    /// The list whose tab name is being edited in place.
    pub(in crate::marks) renaming: Signal<Option<u32>>,
    /// What the list tab's name field holds while it is renamed.
    pub(in crate::marks) rename_text: Signal<String>,
}

/// The Text Highlights switched on and their matcher, compiled from them.
/// Two are the same when their Text Highlights are.
#[derive(Clone, Default)]
pub struct OnHighlights {
    pub list: Vec<TextHighlight>,
    pub matcher: Arc<HighlightMatcher>,
}

impl PartialEq for OnHighlights {
    fn eq(&self, o: &Self) -> bool {
        self.list == o.list
    }
}

impl OnHighlights {
    pub fn of(list: Vec<TextHighlight>) -> Self {
        let matcher = Arc::new(HighlightMatcher::new(&list));
        OnHighlights { list, matcher }
    }
}

/// The Markers of [`Kept`] by (space, row).
pub type RowMarkIndex = Arc<HashMap<(u64, usize), Vec<TextMarker>>>;

/// [`RowMarkIndex`] of `markers`; a row listed twice keeps its first.
pub fn row_mark_index(markers: &[RowMarks]) -> RowMarkIndex {
    let mut m = HashMap::with_capacity(markers.len());
    for r in markers {
        m.entry((r.space, r.row)).or_insert_with(|| r.marks.clone());
    }
    Arc::new(m)
}

/// The button held down in a gutter since a plain press. The row it started on
/// is the gutter's `anchor` (a Live batch moves that with its line).
#[derive(Clone, Copy, PartialEq)]
pub struct GutterDrag {
    /// Which drag: the task that follows one ends when another begins.
    pub id: u64,
    /// Where the button went down, and where the pointer is (y in the window).
    pub y0: f32,
    pub y: f32,
    /// The button is still down.
    pub held: bool,
    /// It selected a range: letting go is not a click on the row.
    pub moved: bool,
    /// nsh said the press was cancelled with the button still down: the drag asks where the mouse is itself.
    pub asks: bool,
}

/// What the gutter keeps while the pointer works it: where a range starts, the drag, the row hovered.
#[derive(Clone, Copy)]
pub struct GutterSignals {
    pub anchor: Signal<Option<usize>>,
    pub drag: Signal<Option<GutterDrag>>,
    pub hover: Signal<Option<usize>>,
}

impl Marks {
    /// The Bookmarks and Markers kept, and the Text Highlights.
    pub fn kept(self) -> ReadSignal<Kept> {
        self.kept.read_only()
    }
    /// The cell under the pointer.
    pub fn cell(self) -> ReadSignal<Option<HoverCell>> {
        self.cell.read_only()
    }
    /// Lines selected in the gutter, sorted.
    pub fn lines(self) -> ReadSignal<Vec<usize>> {
        self.lines.read_only()
    }
    /// Where a Shift-click range starts.
    pub fn anchor(self) -> ReadSignal<Option<usize>> {
        self.anchor.read_only()
    }
    /// The text selected in a line.
    pub fn line_note(self) -> ReadSignal<Option<(bool, String)>> {
        self.line_note.read_only()
    }

    /// The note at the current line goes: a key was pressed, the rows scrolled, another line is current.
    pub fn line_note_gone(self) {
        if self.line_note.with_untracked(|n| n.is_some()) {
            self.line_note.set(None);
        }
    }

    pub fn text_sel(self) -> ReadSignal<Option<TextSel>> {
        self.text_sel.read_only()
    }
    /// Any text selected in a cell or the Inspector.
    pub fn sel_text(self) -> ReadSignal<Option<(String, String)>> {
        self.sel_text.read_only()
    }
    /// What the Selection Menu offers.
    pub fn menu(self) -> Memo<TextMenu> {
        self.menu
    }
    /// Text Highlights switched off.
    pub fn hl_off(self) -> ReadSignal<Vec<String>> {
        self.hl_off.read_only()
    }
    /// The Text Highlights switched on, compiled.
    pub fn hl_on(self) -> Memo<OnHighlights> {
        self.hl_on
    }
    /// Each row's Markers.
    pub fn row_marks(self) -> Memo<RowMarkIndex> {
        self.row_marks
    }

    /// The handles the gutter of the Main View binds (its press, drag and hover write them).
    pub fn gutter(self) -> GutterSignals {
        GutterSignals { anchor: self.anchor, drag: self.drag, hover: self.hover }
    }

    /// A Log Space closed, a Live batch moved rows, a View was bound: the kept Bookmarks, Markers and Highlights are these.
    pub fn replace_kept(self, kept: Kept) {
        self.kept.set(kept);
    }
    /// Changes the kept Bookmarks, Markers and Highlights in place (an undo puts them back).
    pub fn edit_kept(self, f: impl FnOnce(&mut Kept)) {
        self.kept.update(f);
    }
    /// Selects these gutter lines (sorted).
    pub fn select_lines(self, rows: Vec<usize>) {
        self.lines.set(rows);
    }
    /// The Shift-click range now starts at `row`.
    pub fn set_anchor(self, row: Option<usize>) {
        self.anchor.set(row);
    }
    /// Changes the text selected in a line.
    pub fn edit_text_sel(self, f: impl FnOnce(&mut Option<TextSel>)) {
        self.text_sel.update(f);
    }
    /// The user selects these gutter lines (sorted): text selected before is no longer what ⌘C copies.
    pub fn pick_lines(self, rows: Vec<usize>) {
        if self.sel_text.with_untracked(Option::is_some) {
            self.clear_text_selection();
        }
        self.select_lines(rows);
    }
    /// The row of the text selected in a cell or the Inspector (`sel_text` names it "row:cell").
    pub(crate) fn sel_text_row(self) -> Option<usize> {
        self.sel_text.with_untracked(|s| s.as_ref()?.0.split_once(':')?.0.parse().ok())
    }
    /// The rows were numbered again: the text selected is in row `row` now; `None`: its line left.
    pub(crate) fn move_sel_text(self, row: Option<usize>) {
        let Some((from, text)) = self.sel_text.get_untracked() else { return };
        let moved = row.and_then(|n| Some((format!("{n}:{}", from.split_once(':')?.1), text)));
        if self.sel_text.with_untracked(|s| *s != moved) {
            self.sel_text.set(moved);
        }
    }
    /// The pointer is over this cell (None: over none).
    pub fn hover_cell(self, cell: Option<HoverCell>) {
        self.cell.set(cell);
    }
    /// Nothing is selected: no gutter lines, no text in a line.
    pub fn clear_selection(self) {
        self.lines.set(Vec::new());
        self.text_sel.set(None);
    }
    /// The Inspector's selection ended: no text selected in a cell or the Inspector, none in a line.
    pub fn clear_text_selection(self) {
        self.sel_text.set(None);
        self.text_sel.set(None);
    }
}

impl Marks {
    pub fn lists(self) -> ReadSignal<Vec<u32>> {
        self.lists.read_only()
    }

    pub fn list(self) -> ReadSignal<u32> {
        self.list.read_only()
    }

    pub fn names(self) -> ReadSignal<Vec<(u32, String)>> {
        self.names.read_only()
    }

    /// The text of the name field of the list being renamed (the field binds to it).
    pub fn rename_field(self) -> Signal<String> {
        self.rename_text
    }

    pub fn renaming(self) -> ReadSignal<Option<u32>> {
        self.renaming.read_only()
    }

    pub fn new() -> Self {
        let kept = signal(if crate::diagnostics::probe::paint_seeded() { probe_kept() } else { Kept { next_id: 1, ..Kept::default() } });
        let text_sel: Signal<Option<TextSel>> = signal(None);
        let hl_off: Signal<Vec<String>> = signal(Vec::new());
        // The ones switched on, then compiled from them: a change of the
        // Bookmarks or Markers (in `kept` too) compiles nothing.
        // The Markers alone: a copy of a shared value, unchanged (and equal
        // at once) when Bookmarks or Text Highlights change.
        let markers = computed(move || kept.with(|k| k.markers.clone()));
        let hl_list = computed(move || hl_off.with(|off| kept.with(|k| k.highlights.iter().filter(|h| !off.contains(&h.key())).cloned().collect::<Vec<_>>())));
        Marks {
            kept,
            cell: signal(None),
            lines: signal(Vec::new()),
            anchor: signal(None),
            drag: signal(None),
            hover: signal(None),
            text_sel,
            line_note: signal(None),
            sel_text: signal(None),
            menu: computed(move || text_sel.with(|s| s.as_ref().map(|s| kept.with(|k| text_menu_of(k, s)))).unwrap_or_default()),
            open_gaps: signal(Vec::new()),
            card_drag: signal(None),
            moved: signal(None),
            moved_ref: signal(None),
            hl_off,
            hl_on: computed(move || OnHighlights::of(hl_list.get())),
            row_marks: computed(move || markers.with(|m| row_mark_index(m))),
            lists: signal(vec![1]),
            list: signal(1),
            names: signal(Vec::new()),
            renaming: signal(None),
            rename_text: signal(String::new()),
        }
    }
}

/// What the frame probe starts with (`probe::seed_paint`): Text Highlights
/// found in most of its rows, and Markers on 5,000 rows of a space never
/// shown (each row looks them up).
fn probe_kept() -> Kept {
    let mut k = Kept { next_id: 1, ..Kept::default() };
    for (i, t) in ["took", "user=u1", "orders", "gateway", "id=4"].into_iter().enumerate() {
        add_text_highlight(&mut k.highlights, t, swatch(i));
    }
    k.markers = (0..5000).map(|row| RowMarks { space: u64::MAX, row, marks: vec![TextMarker { range: 0..4, color: swatch(0), by: None }] }).collect();
    k
}
