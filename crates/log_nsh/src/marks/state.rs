//! The `Marks` handle on `Ws`: signals of selection, hover and what is kept.

use log_core::marker::TextMarker;
use log_core::text_highlight::{HighlightMatcher, TextHighlight, add_text_highlight};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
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
    pub kept: Signal<Kept>,
    /// The cell under the pointer, read when the Line Menu opens.
    pub cell: Signal<Option<HoverCell>>,
    /// Lines selected in the gutter (rows of the shown space), sorted.
    pub lines: Signal<Vec<usize>>,
    /// Where a Shift-click range starts.
    pub anchor: Signal<Option<usize>>,
    /// The row a gutter drag started on and where (y in the window), while the button is down.
    pub drag: Signal<Option<(usize, f32)>>,
    /// The row whose gutter the mouse is over (it shows +).
    pub hover: Signal<Option<usize>>,
    /// The text selected in a line, to paint (none when it is not in one line).
    pub text_sel: Signal<Option<TextSel>>,
    /// Any text selected in a cell or the Inspector, and where (what ⌘C copies).
    pub sel_text: Signal<Option<(String, String)>>,
    /// What the Selection Menu offers for `text_sel`.
    pub menu: Memo<TextMenu>,
    /// The gaps opened in Bookmark cards: (Bookmark, the row after the gap).
    pub open_gaps: Signal<Vec<(u64, usize)>>,
    /// The Bookmark whose ⋮⋮ is held, to reorder.
    pub card_drag: Signal<Option<u64>>,
    /// Text Highlights switched off in the Highlights panel (by key): kept, not painted.
    pub hl_off: Signal<Vec<String>>,
    /// The Text Highlights switched on, compiled once: again only when they
    /// or their switches change, not for each row drawn.
    pub hl_on: Memo<OnHighlights>,
    /// Each row's Markers by space and row: found at once, not looked for.
    pub row_marks: Memo<RowMarkIndex>,
    /// The Bookmarks lists (their numbers, the first is 1) and the open one.
    pub(in crate::marks) lists: Signal<Vec<u32>>,
    pub(in crate::marks) list: Signal<u32>,
    /// The names given to lists (a list not here has its default name).
    pub(in crate::marks) names: Signal<Vec<(u32, String)>>,
    /// The list whose tab name is being edited in place.
    pub(in crate::marks) renaming: Signal<Option<u32>>,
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
            sel_text: signal(None),
            menu: computed(move || text_sel.with(|s| s.as_ref().map(|s| kept.with(|k| text_menu_of(k, s)))).unwrap_or_default()),
            open_gaps: signal(Vec::new()),
            card_drag: signal(None),
            hl_off,
            hl_on: computed(move || OnHighlights::of(hl_list.get())),
            row_marks: computed(move || markers.with(|m| row_mark_index(m))),
            lists: signal(vec![1]),
            list: signal(1),
            names: signal(Vec::new()),
            renaming: signal(None),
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
