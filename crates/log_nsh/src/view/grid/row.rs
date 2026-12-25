//! One row of the grid: its cells, painted text and colors.

use log_core::view_cols::{ViewCol};
use crate::kit::colors;
use crate::files::reading::{Cell, ParsedRow, ParsedRowColors};
use crate::live::OutsideScope;
use std::borrow::Cow;
use crate::kit::*;
use crate::kit::tokens::{Palette, AppTheme};
use nsh_base::theme;
use crate::search::{Compiled, Finds, painted_marked, painted_message};
use crate::marks::CellAt;
use crate::ws::*;
use nsh_core::prelude::*;
use std::sync::Arc;
use crate::view::grid::Gutter;
use crate::view::grid::GutterState;
use crate::view::grid::LATE_MARK;
use crate::view::grid::gutter;
use crate::view::grid::gutter_number;
use crate::view::grid::late_tip;
use crate::view::grid::list::RowId;

/// A column's cell: the painted text itself is the cell (one view, not a view
/// around a text), `w` wide, a value too long for it cut at its edge with "…".
/// The row's `items_center` centres it.
pub(crate) fn cell(body: Text, w: f32) -> Text {
    body.w(px(w)).flex_none().px_2().overflow_hidden().truncate()
}

/// The MESSAGE cell: the painted text itself, as wide as its text (never
/// stretched over the row). The renderer draws a text into a picture as wide
/// as its view: stretched to the widest MESSAGE of the file (100,000 points
/// for one long line), every row cost tens of MB however short its own text.
/// What the "+2" before the MESSAGE of an OTLP line says: the message is one record's.
fn more_tip(more: u32) -> String {
    let (records, them) = if more == 1 { ("record", "it") } else { ("records", "them") };
    format!("{more} more {records} in this line: the Inspector shows {them}")
}

pub(crate) fn message_cell(body: Text) -> Text {
    body.flex_none().px_2()
}

/// Markers and Text Highlights of a cell: `paint` (bytes of the stored
/// line, colors) in bytes of the cell's text, which is `len` long at `at`.
pub(crate) fn cell_paint(paint: &[(std::ops::Range<usize>, u32)], at: Option<usize>, len: usize) -> Vec<(std::ops::Range<usize>, u32)> {
    let Some(at) = at else { return Vec::new() };
    paint.iter().filter(|(r, _)| r.end > at && r.start < at + len).map(|(r, c)| (r.start.max(at) - at..r.end.min(at + len) - at, *c)).collect()
}

/// A cell whose text can be selected, inside it only: to copy it (⌘C), or
/// paint it (M, H, the Selection Menu a right click on it opens). `shown`
/// is at `at` of row `n`'s stored line; `name` tells the row's cells apart.
/// The handler keeps where the text is, not a copy of it: it is read when a
/// selection comes, not each time the row is bound. `body` (a `cell`) is the
/// selectable area itself, so a selection stays in it.
pub(crate) fn text_cell(body: Text, w: Ws, n: usize, name: Cow<'static, str>, shown: CellText, at: CellAt) -> Text {
    body.selectable(true).selection_menu(move || crate::marks::markers::text_menu(w)).on_text_selection_change(move |e: &TextSelectionEvent| crate::marks::markers::text_selected(w, n, &name, shown.text(), at, &e.text, e.start))
}

/// What a selectable cell shows, as its selection handler finds it again:
/// shared with the row (its stored line, its file's name), not copied.
#[derive(Clone, Debug)]
pub(crate) enum CellText {
    /// A cell of the row whose stored line is the `Text`.
    Of(log_core::text::Text, Cell),
    /// Not text of the line: the file's name (SOURCE).
    Name(Arc<str>),
}

impl CellText {
    /// `c`, a cell of `r`.
    pub(crate) fn of(r: &ParsedRow, c: &Cell) -> Self {
        CellText::Of(r.raw.clone(), c.clone())
    }

    /// The whole stored line of `r` (a stack trace line's MESSAGE).
    pub(crate) fn line(r: &ParsedRow) -> Self {
        CellText::Of(r.raw.clone(), Cell::Line { at: 0, len: r.raw.len() as u32 })
    }

    pub(crate) fn text(&self) -> &str {
        match self {
            CellText::Of(raw, c) => c.text(raw),
            CellText::Name(s) => s,
        }
    }
}

/// Where a cell is in the stored line: known from the split, else found.
pub(crate) fn at_or(known: Option<usize>, last: bool) -> CellAt {
    match known {
        Some(at) => CellAt::At(at),
        None if last => CellAt::FindLast,
        None => CellAt::Find,
    }
}

/// What a Focus Tab line needs on top of a Main View line (`parsed_row`'s
/// `pane`): its place in the list apart from its line, the pane's gutter
/// (ids `fp-`), and the tab's Find, painted over Search's Matches. The ids and cell names a
/// Focus line has are `fp-` ones (tests and selections rely on them).
#[derive(Clone, Copy)]
pub(crate) struct PaneRow<'a> {
    /// The place of the line in the pane's list.
    pub at: usize,
    pub gutter: Gutter,
    pub find: Option<&'a Compiled>,
    /// The line holds the find ↑↓ stands on.
    pub find_here: bool,
}

/// A row; `hl` is the Search whose Matches are painted in its cells. Each
/// cell's text can be selected (`text_cell`), with its Markers painted.
/// `pane`: the row of a Focus Tab (`PaneRow`), else of the Main View.
#[allow(clippy::too_many_arguments)]
pub(crate) fn parsed_row(w: Ws, n: usize, r: &ParsedRow, g: GutterState, layout: &[ViewCol], hl: Option<&Compiled>, look: Look, pane: Option<PaneRow<'_>>) -> View {
    let selected = g.current;
    let in_pane = pane.is_some();
    let cont = r.cont;
    // The Theme as a value: a row is built on the engine thread (and again when the Theme changes).
    let pal = Palette::now();
    let finds = match pane {
        Some(p) => Finds { find: p.find, here: p.find_here, named: true },
        None => Finds::default(),
    };
    // Markers and Text Highlights, in bytes of the stored line (read with
    // the row: nothing is read again to paint it).
    let raw = crate::marks::markers::has_paint(w).then_some(r.raw.as_str());
    let paint = raw.map(|raw| crate::marks::markers::paint_of(w, n, raw)).unwrap_or_default();
    let marks = |at: CellAt, shown: &str| cell_paint(&paint, raw.and_then(|raw| at.resolve(raw, shown)), shown.len());
    // What a cell is called in a selection: the pane's with `fp-`.
    let named = |name: Cow<'static, str>| -> Cow<'static, str> {
        if !in_pane {
            return name;
        }
        match &*name {
            "time" => "fp-time".into(),
            "source" => "fp-source".into(),
            "level" => "fp-level".into(),
            "module" => "fp-module".into(),
            "msg" => "fp-msg".into(),
            key => format!("fp-{key}").into(),
        }
    };
    // `bold`: the weight of the text, when the column sets one (LEVEL).
    let one = |width: f32, name: Cow<'static, str>, text: CellText, at: CellAt, color: u32, bold: Option<bool>| -> Text {
        if cont {
            return cell(mono("_").text_color(theme().ghost()), width);
        }
        let shown = text.text();
        let body = painted_marked(&pal, shown, color, hl, selected, || if in_pane { format!("fp-{}-{name}", n + 1) } else { format!("hit-{n}-{name}") }, &marks(at, shown), finds);
        let body = match bold {
            Some(true) => body.font_weight(FontWeight::SEMIBOLD),
            Some(false) => body.font_weight(FontWeight::NORMAL),
            None => body,
        };
        let id = || if in_pane { format!("fp-{name}-{}", n + 1) } else { format!("cell-{name}-{}", n + 1) };
        // What a right click on the row can hide in the Scope: this cell's column and value.
        let hide = (!matches!(&*name, "time" | "msg")).then(|| (name.to_string(), text.text().to_string()));
        let c = text_cell(cell(body, width).row_id(id), w, n, named(name), text, at);
        match hide {
            Some((key, value)) => c.on_mouse_enter(move |_: &MouseEvent| w.marks.hover_cell(Some(crate::marks::HoverCell { row: n, key: key.clone(), value: value.clone() }))),
            None => c,
        }
    };
    let wd = w.widths.get();
    // The gutter: the pane's shows the line's number in its file.
    let (number, gap) = gutter_number(w, n, in_pane);
    let lead = match pane {
        Some(p) => gutter(w, p.gutter, p.at, n, number, gap, if cont { None } else { r.marker }, g),
        None => gutter(w, Gutter::grid(w), n, n, number, gap, if cont { None } else { r.marker }, g),
    };
    let mut row = view()
        .h(px(look.row_h))
        .flex_row()
        .items_center()
        .bg(if selected { theme().selected() } else { theme().background })
        .hover(move |s| s.bg(colors::hovered(if selected { theme().selected() } else { theme().background })))
        .child(lead);
    for c in layout {
        row = row.child(match c {
            // A Device with a Clock Offset: the time moved by it, the offset beside it (not a stretch of the stored line).
            ViewCol::Time => {
                // A Late Line (its time is earlier than the newest above it, in a Row Order that is not
                // Time): the time muted, ↩ before it, and how late it is on hover. A Clock Offset is
                // never beside it: it applies in Time only, where there are no Late Lines.
                let late = w.file.with_untracked(|f| f.as_ref().and_then(|f| f.space.late(n)));
                let time = match (late, crate::live::ui::shifted_time(w, r)) {
                    (Some(secs), _) => {
                        let shown = format!("{LATE_MARK} {}", r.time.text(&r.raw));
                        one(wd.time, "time".into(), CellText::Name(shown.into()), CellAt::Outside, pal.faint(), None).tooltip(crate::kit::overlay::tip(late_tip(secs)))
                    }
                    (None, Some(shifted)) => one(wd.time, "time".into(), CellText::Name(shifted.into()), CellAt::Outside, pal.muted(), None),
                    (None, None) => one(wd.time, "time".into(), CellText::of(r, &r.time), at_or(r.time.at(), false), pal.muted(), None),
                };
                // An Arrival Time (when the app read the line, not a time written in it) is in italics.
                if r.arrival { time.italic() } else { time }
            }
            ViewCol::Source => {
                let c = if look.value_colors { value_color(&pal, &r.source) } else { pal.source() };
                one(wd.source, "source".into(), CellText::Name(r.source.clone()), CellAt::Outside, c, None)
            }
            ViewCol::Level => one(wd.level, "level".into(), CellText::of(r, &r.level), at_or(r.level.at(), false), r.level_rgb(&pal), Some(r.marker.is_some())),
            ViewCol::Module => {
                let c = if look.value_colors { value_color(&pal, r.tag()) } else { pal.syn_module() };
                one(wd.module, "module".into(), CellText::of(r, &r.tag), at_or(r.tag.at(), false), c, None)
            }
            ViewCol::Field(key) | ViewCol::Detected(key) => {
                // The row's own key (`&'static`) names it: nothing copied.
                let (name, text) = match r.fields.iter().find(|(k, _)| k == key) {
                    Some((k, c)) => (Cow::Borrowed(*k), CellText::of(r, c)),
                    None => (Cow::Owned(key.clone()), CellText::Of(r.raw.clone(), Cell::default())),
                };
                let at = at_or(r.field(key).1, false);
                let c = if look.value_colors { value_color(&pal, text.text()) } else { pal.fg2() };
                let cell = one(wd.det(key), name, text, at, c, None);
                // A Logcat line's `pid`: the name of its process on hover (said, not written into the cell).
                match key.as_str() {
                    "pid" if !cont => match crate::live::ui::process_name_of_row(w, r) {
                        Some(name) => cell.tooltip(crate::kit::overlay::tip(name)),
                        None => cell,
                    },
                    _ => cell,
                }
            }
        });
    }
    {
        // A stack trace line shows its whole stored text.
        let (text, at) = if cont { (CellText::line(r), CellAt::At(0)) } else { (CellText::of(r, &r.message), at_or(r.message.at(), true)) };
        let msg = text.text();
        // Syntax Color: worked out the first time the row is drawn, kept with it.
        let syn = match (look.syntax, cont) {
            (false, _) => Vec::new(),
            (true, true) => r.line_syntax(&pal),
            (true, false) => r.message_syntax(&pal),
        };
        let hit_id = || if in_pane { format!("fp-{}", n + 1) } else { format!("hit-{n}") };
        let id = || if in_pane { format!("fp-msg-{}", n + 1) } else { format!("msg-{}", n + 1) };
        // Before the message, where a long one does not push it out of sight.
        if !cont && r.more_records > 0 {
            let more = chip(format!("+{}", r.more_records), theme().muted_foreground, theme().muted)
                .label(more_tip(r.more_records))
                .tooltip(crate::kit::overlay::tip(more_tip(r.more_records)))
                .test_id(&if in_pane { format!("fp-more-{}", n + 1) } else { format!("more-{}", n + 1) });
            row = row.child(view().flex_none().pl_2().child(more));
        }
        if msg.len() <= crate::search::PIECES_AFTER {
            let body = painted_message(&pal, msg, crate::kit::data_font::size(), &syn, hl, selected, hit_id, &marks(at, msg), finds);
            // The pointer is on the MESSAGE: no column's value to hide from here.
            row = row.child(text_cell(message_cell(body).row_id(id), w, n, named("msg".into()), text, at).on_mouse_enter(move |_: &MouseEvent| w.marks.hover_cell(None)));
        } else {
            // A long MESSAGE, whole, in pieces side by side: only the pieces in sight are drawn
            // (`search::painted_pieces`). Each is selectable on its own, at its place in the line.
            let base = at.resolve(r.raw.as_str(), msg);
            let mut cell_v = view().flex_none().h_full().flex_row().items_center().px_2().row_id(id);
            for (range, body) in crate::search::painted_pieces(&pal, msg, crate::kit::data_font::size(), &syn, hl, selected, hit_id, &marks(at, msg), finds) {
                let (shown, place) = match base {
                    Some(b) => (CellText::Of(r.raw.clone(), Cell::Line { at: (b + range.start) as u32, len: range.len() as u32 }), CellAt::At(b + range.start)),
                    None => (CellText::Name(msg[range].into()), CellAt::Outside),
                };
                cell_v = cell_v.child(text_cell(body.flex_none(), w, n, named("msg".into()), shown, place));
            }
            row = row.child(cell_v);
        }
    }
    // A line held outside the Scope (kept after a narrowing until dropped): muted.
    if !in_pane && w.file.with_untracked(|f| f.as_ref().is_some_and(|f| f.space.outside_scope(n))) {
        row = row.opacity(alpha::DIM);
    }
    row
}

/// How rows are drawn, from Settings: Density's row height and Syntax Color.
#[derive(Clone, Copy)]
pub(crate) struct Look {
    pub row_h: f32,
    pub syntax: bool,
    /// Value Colors: each value of MODULE and SOURCE in a color of its own.
    pub value_colors: bool,
}

impl Look {
    /// The Settings now (not tracked: a list reads them when it is built; `look_key` says when to build it again).
    pub(crate) fn now(w: Ws) -> Look {
        w.set.prefs().with_untracked(|p| Look { row_h: crate::view::grid::row_h(p), syntax: p.switch("syntaxColor"), value_colors: p.switch("valueColors") })
    }
}

/// Density, Syntax Color and Value Colors as a memo: a list built under a
/// `dynamic` that reads it is built again when one of them changes, in both
/// views (the Main View's rows and a Focus Tab's).
pub(crate) fn look_key(w: Ws) -> Memo<(u32, bool, bool)> {
    computed(move || w.set.prefs().with(|p| (crate::view::grid::row_h(p).to_bits(), p.switch("syntaxColor"), p.switch("valueColors"))))
}

/// Value Colors: the steady color of a value (`log_core::value_color`; the same text, the same color, every run).
pub(crate) fn value_color(p: &Palette, v: &str) -> u32 {
    let v = v.trim();
    if v.is_empty() || log_core::value_color::is_plain_value(v) {
        return p.fg2();
    }
    log_core::value_color::value_rgb(v, p.tone(), &LEVEL_HUES)
}

/// Hues a Value Color keeps away from (30° each side): the red of errors
/// (and the crimson next to it) and the amber of warnings, so that a MODULE
/// or SOURCE never reads as a level.
const LEVEL_HUES: [f32; 3] = [345.0, 3.0, 35.0];
