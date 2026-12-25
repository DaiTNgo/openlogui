//! The Bookmarks tab of the Focus Pane: a card per Bookmark (number, a note
//! to type, file : lines, time and Δt, × to remove, ⋮⋮ to reorder; a right
//! click offers "Move to ▸" another list and "Remove bookmark"), its lines
//! as stored, whatever columns show (a click on one goes to it in the view
//! and the Inspector; a line that left the Live Window shows dimmed as "no
//! longer held"), "↑ More above / ↓ More below", a "⋯" row for the lines in
//! between, which a click shows; and the blue "Adding to" strip while "+ Add
//! lines" is on.

use nsh_base::theme;
use nsh_icon_lucide::Lucide;
use crate::bottom::FpTab;
use log_core::files::config_file::{esc, unesc};
use crate::kit::*;
use crate::kit::Appearance;
use crate::marks::Bookmark;
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use nsh_core::keyboard::KeyEvent;
use std::path::PathBuf;

/// The note in the "Adding to" strip is cut short past this: one of a kind.
const STRIP_NOTE_MAX_W: f32 = 260.0;
/// A card line's number column (and the inset of the rows under it that
/// line up with its text): one of a kind, room for "1 284 902" in `text_xs()`.
pub(crate) const LINE_NO_W: f32 = 56.0;
/// A narrow card's note row starts under the note's place in a wide head
/// (after ⋮⋮ and the number): one of a kind.
pub(crate) const NOTE_INSET: f32 = 42.0;
/// The "⋯" row between lines of a card: one of a kind, lower than a line.
pub(crate) const GAP_ROW_H: f32 = size::LINE_XS;
/// The empty list's hint lines up with a card's text: one of a kind.
/// "+ Add lines" / "Adding here" (and "+ Add" / "Adding" on a narrow card)
/// keep one width, so toggling the target moves nothing beside them.
const TARGET_W: f32 = 92.0;
const TARGET_W_NARROW: f32 = 64.0;
/// What the target strip says of the two ways to add.
const TARGET_HOW: &str = "— + in the gutter and B add here";

/// "Adding to 2 · note — + in the gutter and B add here  Done  Esc", while a
/// card's "+ Add lines" is on (over the top of the Main View's rows, of the
/// Focus Tab and of the Bookmarks tab). It lies over what is there, out of
/// the flow: turning it on or off moves no row, card or button. The caller
/// places it in the box whose top it covers.
pub fn target_strip(w: Ws, id: &'static str) -> impl IntoElement {
    when(move || crate::marks::actions::target(w).is_some(), move || {
        let note = move || crate::marks::actions::target(w).and_then(|t| crate::marks::actions::bookmarks(w).into_iter().find(|b| b.id == t)).map(|b| b.note).unwrap_or_default();
        view()
            .absolute()
            .top(px(0.0))
            .left(px(0.0))
            .right(px(0.0))
            .z_index(1)
            .h(px(size::SMALL_BAR_H))
            .flex_none()
            .flex_row()
            .items_center()
            .gap_2()
            .px_3()
            .bg(theme().primary_soft())
            .border_b(px(1.0))
            .border_color(theme().ring)
            .test_id(id)
            .child(icon(Lucide::Plus, size::ICON_SM).text_color(theme().primary))
            .child(ui("Adding to").flex_none().text_xs().text_color(theme().fg_2()))
            .child(ui(move || SharedString::from(crate::marks::actions::target(w).and_then(|t| crate::marks::actions::bookmark_number(w, t)).map_or(String::new(), |n| n.to_string()))).flex_none().text_xs().font_weight(FontWeight::BOLD).text_color(theme().primary))
            .child(ui(move || SharedString::from(note())).max_w(px(STRIP_NOTE_MAX_W)).flex_shrink(1.0).min_w(px(0.0)).truncate().text_xs().text_color(theme().fg_2()))
            // The first to give way in a narrow column: it has only the room left over, and is cut there.
            .child(
                view()
                    .flex_1()
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .tooltip(crate::kit::overlay::tip_wrapped(TARGET_HOW))
                    .child(note_line(TARGET_HOW, NoteTone::Hint).test_id(&format!("{id}-how"))),
            )
            .child(btn("Done", format!("{id}-done")).size(BtnSize::Xs).primary(true).on_press(move || crate::marks::actions::end_target(w)))
            .child(key_hint("Esc"))
    })
}

// ----- the cards, a row of a virtual list per part --------------------------------
// A card is drawn as consecutive rows of one virtual list (its head, each of
// its lines, its "⋯" gaps, "↑ More above" / "↓ More below" and its bottom
// edge), each with the card's sides: a Bookmark of thousands of lines
// ("Bookmark All Lines") makes only the rows in sight. The rows are worked
// out from the Bookmarks with no line read ([`items`]).

/// The card a row belongs to: its Bookmark, its number (1-based) and
/// whether "+ Add lines" is on for it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Card {
    pub id: u64,
    pub k: usize,
    pub target: bool,
}

/// What a row of the Bookmarks tab shows of its card.
#[derive(Clone, PartialEq, Debug)]
pub enum Part {
    /// The head: number, note, file : lines, time, + Add lines, ×. `shape`
    /// (lines held, first and last, lines gone) draws it again when they change.
    Head { shape: (usize, Option<usize>, Option<usize>, usize) },
    /// A line that left the Live Window.
    Gone { file: usize, seq: i64, line: usize, can_x: bool },
    Above,
    /// A line held (`dim`: one of a gap opened, shown but not kept).
    Line { row: usize, dim: bool, can_x: bool },
    /// "⋯": lines of the same file left out before row `row` (the `i`th line).
    Gap { i: usize, row: usize },
    Below,
    /// The card's bottom edge.
    End,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Item {
    pub card: Card,
    pub part: Part,
}

/// Whether the rows between `prev` and `row` (both out) hold a line of the
/// card's file (`in_file`): with one file, whether there is any row between
/// them, in O(1); else the first such row ends the look. No row is collected.
pub fn gap_has_lines(prev: usize, row: usize, one_file: bool, in_file: impl Fn(usize) -> bool) -> bool {
    row > prev + 1 && (one_file || (prev + 1..row).any(in_file))
}

/// The rows of the Bookmarks tab for `list` (the shown space's Bookmarks,
/// in order): `target` is the Bookmark + and B add to, `open` the gaps
/// opened, `file_of` the file of a row (`one_file`: the view has one).
pub fn items<'a>(list: impl IntoIterator<Item = &'a Bookmark>, target: Option<u64>, open: &[(u64, usize)], one_file: bool, file_of: impl Fn(usize) -> Option<usize>) -> Vec<Item> {
    let mut out = Vec::new();
    for (i, b) in list.into_iter().enumerate() {
        let card = Card { id: b.id, k: i + 1, target: target == Some(b.id) };
        let mut push = |part: Part| out.push(Item { card, part });
        push(Part::Head { shape: (b.rows.len(), b.rows.first().copied(), b.rows.last().copied(), b.gone.len()) });
        // Lines that left the Live Window were its oldest: first.
        for g in &b.gone {
            push(Part::Gone { file: g.file, seq: g.seq, line: g.line, can_x: b.len() > 1 });
        }
        if !b.rows.is_empty() {
            push(Part::Above);
        }
        let first_file = b.rows.first().and_then(|&r| file_of(r));
        let in_file = |r: usize| file_of(r) == first_file;
        let can_x = b.len() > 1;
        for (i, &row) in b.rows.iter().enumerate() {
            if i > 0 {
                let prev = b.rows[i - 1];
                if gap_has_lines(prev, row, one_file, in_file) {
                    if open.contains(&(b.id, row)) {
                        for r in (prev + 1..row).filter(|&r| one_file || in_file(r)) {
                            push(Part::Line { row: r, dim: true, can_x: false });
                        }
                    } else {
                        push(Part::Gap { i, row });
                    }
                }
            }
            push(Part::Line { row, dim: false, can_x });
        }
        if !b.rows.is_empty() {
            push(Part::Below);
        }
        push(Part::End);
    }
    out
}

/// The rows of Bookmark `id` now (read when a button is pressed).
fn rows_of(w: Ws, id: u64) -> Vec<usize> {
    w.marks.kept().with_untracked(|k| k.bookmarks.iter().find(|b| b.id == id).map(|b| b.rows.to_vec())).unwrap_or_default()
}

/// One line of a card: its number in the file and its stored text (whole,
/// whatever columns show). A click on it goes to it in the view; × takes it
/// out of the Bookmark. `dim` is a line in a gap, shown but not kept.
fn card_line(w: Ws, c: Card, row: usize, dim: bool, can_x: bool) -> View {
    // Untracked: the row's `dynamic` tracks `build`, so a Live batch that only
    // adds rows at the end does not make the line again (its `when(can_x)` too).
    let Some(sp) = w.file.get_untracked() else { return view() };
    let (line, _) = sp.space.raw(row).unwrap_or_default();
    let num = sp.space.line_in_file(row).unwrap_or(row + 1);
    // The records of a line share its number: each row is named apart.
    let name = sp.space.record_number(row).map_or_else(|| num.to_string(), |(n, _)| format!("{num}-{n}"));
    let paint = crate::marks::markers::paint_of(w, row, &line);
    let (id, k) = (c.id, c.k);
    view()
        .h(px(size::BTN_XS))
        .flex_row()
        .items_center()
        .opacity(if dim { alpha::DISABLED } else { 1.0 })
        .cursor_pointer()
        .hover_soft()
        .test_id(&format!("bm-{k}-line-{name}"))
        .on_press(move || crate::spaces::show::show_line(w, row))
        .child(mono(grouped(num)).w(px(LINE_NO_W)).pr_2p5().text_right().text_xs().text_color(theme().ghost()))
        .child(view().flex_1().min_w(px(0.0)).overflow_hidden().child(crate::marks::painted(&line, crate::kit::data_font::size(), &paint).truncate()))
        .child(when(move || can_x, move || {
            remove_btn("Remove this line from the bookmark", format!("bm-{k}-x-{name}"))
                .icon_color(theme().faint())
                .in_row()
                .on_press(move || crate::marks::actions::set_bookmark_rows(w, id, rows_of(w, id).into_iter().filter(|&r| r != row).collect()))
        }))
}

/// A line of a card that left the Live Window: the number it had and "no
/// longer held", dimmed; no click, no text to copy; × still takes it out.
fn gone_line(w: Ws, c: Card, file: usize, seq: i64, num: usize, can_x: bool) -> View {
    let (id, k) = (c.id, c.k);
    view()
        .h(px(size::BTN_XS))
        .flex_row()
        .items_center()
        .opacity(alpha::DISABLED)
        .test_id(&format!("bm-{k}-gone-{num}"))
        .child(mono(grouped(num)).w(px(LINE_NO_W)).pr_2p5().text_right().text_xs().text_color(theme().ghost()))
        .child(ui("no longer held").flex_1().text_xs().italic().text_color(theme().faint()))
        .child(when(move || can_x, move || {
            remove_btn("Remove this line from the bookmark", format!("bm-{k}-gone-x-{num}"))
                .icon_color(theme().faint())
                .in_row()
                .on_press(move || crate::marks::actions::remove_gone_line(w, id, file, seq))
        }))
}

/// "10:00:12 · 2.4 s": the time of the card's first line held, then the Δt
/// of its lines when two of them or more have a timestamp.
fn card_time(w: Ws, b: &Bookmark) -> String {
    w.file.with_untracked(|f| f.as_ref().map(|f| crate::marks::card_time_in(f, b))).unwrap_or_default()
}

/// The least width of a card whose head is one row.
pub(crate) const CARD_ONE_ROW_W: f32 = 520.0;

/// A card's head. Its note is bound to the Bookmark's (a memo): typing in
/// it, or ⌘Z, changes the field's text and draws nothing again.
fn card_head(w: Ws, c: Card, rf: &crate::kit::row_focus::RowFocus<u64>) -> View {
    let marks = w.marks;
    let Card { id, k, target: is_target } = c;
    let rf = rf.clone();
    let Some((file, lo, hi, time, by)) = marks.kept().with_untracked(|kept| {
        let b = kept.bookmarks.iter().find(|b| b.id == id)?;
        let (file, lo, hi) = crate::marks::actions::range_of(w, b);
        Some((file, lo, hi, card_time(w, b), b.by.clone()))
    }) else {
        return view();
    };
    let range = if hi != lo { format!(": {}–{}", grouped(lo), grouped(hi)) } else { format!(": {}", grouped(lo)) };
    let note = computed(move || marks.kept().with(|kept| kept.bookmarks.iter().find(|b| b.id == id).map(|b| b.note.clone()).unwrap_or_default()));

    // One row while the card is wide enough; narrower, the file, range and
    // time go to a row of their own, and the note to one under it. The file
    // is cut with "…"; the range and the time never are.
    let wide = signal(true);
    view()
        .border_b(px(1.0))
        .border_color(theme().line_soft())
        // Narrower than its one-row head needs: the head takes two rows.
        .on_layout(move |b: &Bounds<Points>| {
            let now = b.size.width.0 >= CARD_ONE_ROW_W;
            if wide.get_untracked() != now {
                wide.set(now);
            }
        })
        .child(dynamic(move || {
            let wide = wide.get();
            let (file, range, time, by) = (file.clone(), range.clone(), time.clone(), by.clone());
            untracked(|| {
                let grip = view()
                    .cursor_pointer()
                    .flex_shrink_0()
                    // Keyboard: Alt+↑ / Alt+↓ (Option on macOS) moves the card (marks/reorder.rs).
                    .focusable(true)
                    .on_key_down(move |e: &KeyEvent| {
                        let m = e.modifiers;
                        if let Some(step) = crate::marks::reorder::step_of(&e.key, m.alt, m.ctrl, m.shift, m.cmd) {
                            crate::marks::reorder::move_bookmark_by(w, id, step);
                        }
                    })
                    .label("Drag to reorder")
                    .test_id(&format!("bm-{k}-grip"))
                    .on_press_down(move || marks.card_drag.set(Some(id)))
                    .child(icon(Lucide::GripVertical, size::ICON_SM).text_color(theme().faint()));
                let grip = if marks.moved.get_untracked() == Some(id) {
                    let r = nsh_core::element::element_ref();
                    marks.moved_ref.set(Some(r));
                    grip.element_ref(&r)
                } else {
                    grip
                };
                let number = ui(k.to_string()).flex_shrink_0().text_xs().font_weight(FontWeight::BOLD).text_color(theme().primary);
                let note = bare_field()
                    .placeholder("Why these lines matter…")
                    .label("Note")
                    .value(move || note.get())
                    .on_change(move |s: &str| crate::marks::actions::set_note(w, id, s.to_string()))
                    .test_id(&format!("bm-{k}-note"));
                let place = view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .min_w(px(0.0))
                    .flex_shrink(1.0)
                    .overflow_hidden()
                    .child(
                        view()
                            .flex_row()
                            .min_w(px(0.0))
                            .flex_shrink(1.0)
                            .tooltip(crate::kit::overlay::tip_wrapped(file.clone()))
                            .child(mono(file).truncate().flex_shrink(1.0).min_w(px(0.0)).text_xs().text_color(theme().syn_ident()).test_id(&format!("bm-{k}-file"))),
                    )
                    .child(mono(range).flex_shrink_0().text_xs().text_color(theme().muted_foreground).test_id(&format!("bm-{k}-range")))
                    .child(mono(time).flex_shrink_0().text_xs().text_color(theme().faint()).test_id(&format!("bm-{k}-time")));
                // Made by an agent: its name, small and faint, cut first.
                let place = match by {
                    Some(agent) => place.child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .min_w(px(0.0))
                            .flex_shrink(1.0)
                            .label(format!("Made by {agent}"))
                            .test_id(&format!("bm-{k}-by"))
                            .child(icon(Lucide::Sparkles, size::ICON_XS).text_color(theme().faint()))
                            .child(ui(agent).truncate().min_w(px(0.0)).text_xs().text_color(theme().faint())),
                    ),
                    None => place,
                };
                let label = match (is_target, wide) {
                    (true, true) => "Adding here",
                    (true, false) => "Adding",
                    (false, true) => "+ Add lines",
                    (false, false) => "+ Add",
                };
                let target = btn(label, format!("bm-{k}-target"))
                    .size(BtnSize::Small)
                    .appearance(if is_target { Appearance::Primary } else { Appearance::Secondary })
                    .tone(BtnTone::Accent)
                    .min_w(if wide { TARGET_W } else { TARGET_W_NARROW })
                    .name("Make this the bookmark that + and B add to")
                    .on_press(move || crate::marks::actions::toggle_target(w, id))
                    .flex_shrink_0();
                let remove = ibtn(Lucide::X, "Remove bookmark", format!("bm-{k}-remove"))
                    .size(BtnSize::Medium)
                    .icon_size(size::ICON_SM)
                    .no_tip()
                    .row_focus(&rf, &id)
                    .on_press(move || crate::marks::actions::remove_bookmark(w, id));
                let row = || view().h(px(size::FIELD_H)).flex_row().items_center().gap_2().px_2();
                if wide {
                    row().child(grip).child(number).child(note).child(place).child(target).child(remove)
                } else {
                    view()
                        .child(row().child(grip).child(number).child(spacer()).child(target).child(remove))
                        .child(view().h(px(size::ROW_H)).flex_row().items_center().px_2().child(place.flex_1()))
                        .child(view().h(px(size::ROW_H)).flex_row().items_center().pl(px(NOTE_INSET)).pr_2().child(note))
                }
            })
        }))
}

/// One row of the list: its part of the card, between the card's sides
/// (the head with its top edge, `End` with its bottom one). Every row of a
/// card is `bm-card-{k}`, takes the card's right click and its drag.
fn item_view(w: Ws, item: Item, rf: &crate::kit::row_focus::RowFocus<u64>) -> View {
    let marks = w.marks;
    let Item { card, part } = item;
    let Card { id, k, target } = card;
    let inner = match &part {
        Part::Head { .. } => card_head(w, card, rf),
        &Part::Gone { file, seq, line, can_x } => gone_line(w, card, file, seq, line, can_x),
        Part::Above => view().flex_row().pl(px(LINE_NO_W)).child(link_btn("↑ More above", format!("bm-{k}-above")).on_press(move || {
            let rows = rows_of(w, id);
            if let Some(r) = rows.first().and_then(|&f| crate::marks::selection::neighbour(w, f, false)) {
                let mut v = rows;
                v.insert(0, r);
                crate::marks::actions::set_bookmark_rows(w, id, v);
            }
        })),
        &Part::Line { row, dim, can_x } => card_line(w, card, row, dim, can_x),
        &Part::Gap { i, row } => {
            let gaps = marks.open_gaps;
            pressable()
                .h(px(GAP_ROW_H))
                .pl(px(LINE_NO_W))
                .justify_center()
                .label("Show the lines in between")
                .test_id(&format!("bm-{k}-gap-{i}"))
                .on_press(move || gaps.update(|v| v.push((id, row))))
                .child(mono("⋯").text_xs().text_color(theme().faint()))
        }
        Part::Below => view().flex_row().pl(px(LINE_NO_W)).child(link_btn("↓ More below", format!("bm-{k}-below")).on_press(move || {
            let rows = rows_of(w, id);
            if let Some(r) = rows.last().and_then(|&l| crate::marks::selection::neighbour(w, l, true)) {
                let mut v = rows;
                v.push(r);
                crate::marks::actions::set_bookmark_rows(w, id, v);
            }
        })),
        Part::End => view().h_0p5(),
    };
    let v = view()
        .flex_none()
        .mx_3()
        .border_l(px(1.0))
        .border_r(px(1.0))
        .border_color(if target { theme().primary } else { theme().cell_line() })
        .bg(theme().background)
        .test_id(&format!("bm-card-{k}"))
        .on_context_menu(move |e: &ContextMenuEvent| crate::marks::actions::card_menu(w, id, e.page_position))
        // Holding ⋮⋮ of another card and coming over this one moves that card here.
        .on_mouse_enter(move |e: &MouseEvent| {
            if let Some(from) = marks.card_drag.get() {
                if e.pressed_button.is_some() {
                    crate::marks::actions::move_bookmark(w, from, id);
                } else {
                    marks.card_drag.set(None);
                }
            }
        })
        .on_mouse_up(move |_: &MouseEvent| marks.card_drag.set(None))
        .child(inner);
    match part {
        Part::Head { .. } => v.mt_2().border_t(px(1.0)).rounded_md(),
        Part::End => v.border_b(px(1.0)).rounded_md(),
        _ => v,
    }
}

/// What the rows of the tab are worked out from: the Bookmarks shown,
/// without their notes (their lines shared, not copied), and the one + and
/// B add to. Typing a note leaves it equal, found so in O(Bookmarks).
#[derive(Clone, PartialEq, Default)]
struct Shown {
    target: Option<u64>,
    list: Vec<Bookmark>,
}

/// Bookmark `b` without its note: a copy of what its card's rows show.
fn without_note(b: &Bookmark) -> Bookmark {
    Bookmark { rows: b.rows.clone(), gone: b.gone.clone(), note: String::new(), by: b.by.clone(), ..*b }
}

/// The tab's body: the cards, or how to make one; a virtual list of their
/// rows ([`items`], a memo of [`Shown`]: a note typed leaves that equal, so
/// the rows are neither worked out nor compared again, and nothing is drawn
/// again; a line added draws the rows that changed).
pub fn bookmarks_tab(w: Ws) -> View {
    let marks = w.marks;
    let shown = computed(move || {
        let Some(space) = crate::marks::actions::space_id(w) else { return Shown::default() };
        let list = w.marks.list().get();
        marks.kept().with(|k| Shown {
            target: k.target,
            list: k.bookmarks.iter().filter(|b| b.space == space && b.list == list).map(without_note).collect(),
        })
    });
    // Focus goes to a neighbor card's × when the focused card is removed (the card's own order).
    let rf = crate::kit::row_focus::RowFocus::new(move || shown.with(|s| s.list.iter().map(|b| b.id).collect()));
    let rows = computed(move || {
        let open = marks.open_gaps.get();
        // `build`, not `file`: a Live batch only adds rows at the end, and the rows
        // this reads (their files) stay as they were.
        let _ = w.build.get();
        let sp = w.file.get_untracked();
        let one_file = sp.as_ref().is_some_and(|f| f.space.files.len() == 1);
        let file_of = |r: usize| sp.as_ref().and_then(|f| f.space.place(r)).map(|(g, _)| g);
        shown.with(|s| items(&s.list, s.target, &open, one_file, file_of))
    });
    let list = nsh_core::element::list(move || rows.with(Vec::len), move |at| {
        let rf = rf.clone();
        let item = computed(move || rows.with(|v| v.get(at.index()).cloned()));
        view().child(dynamic(move || match item.get() {
            Some(item) => {
                // The cards read the file untracked (`card_head`, `card_line`): this is
                // what makes them again, and only when the Log Space is replaced, not
                // for a Live batch, which would take the Note field's caret.
                let _ = w.build.get();
                item_view(w, item, &rf)
            }
            None => view(),
        }))
    })
    .estimated_item_size(px(size::BTN_XS))
    .content_padding_bottom(px(sp::LG))
    .empty(empty_state("Hover a line and press + in its gutter. For several lines, select them in the gutter and press B.", NoteTone::Hint, "bm-empty", vec![]))
    .flex_1()
    .min_h(px(0.0));
    view().flex_1().min_h(px(0.0)).relative().test_id("bookmarks").child(target_strip(w, "fp-target-strip")).child(list)
}

// ----- the Bookmarks lists -------------------------------------------------------------
// The lists are tabs of the Bottom View (their signals are on `w.bottom`);
// opening, adding, closing and renaming them, and `bottom_tabs.tsv`, are here.

/// What `bottom_tabs.tsv` keeps: the Bookmarks lists, the open one, and
/// the names given to them.
#[derive(Clone, PartialEq, Debug)]
pub struct Tabs {
    pub lists: Vec<u32>,
    pub list: u32,
    pub names: Vec<(u32, String)>,
}

/// The longest name of a Bookmarks list.
pub const LIST_NAME_MAX: usize = 40;

impl Tabs {
    pub fn to_text(&self) -> String {
        let lists: Vec<String> = self.lists.iter().map(u32::to_string).collect();
        let mut s = format!("lists\t{}\nlist\t{}\n", lists.join(" "), self.list);
        for (n, name) in self.names.iter().filter(|(n, _)| self.lists.contains(n)) {
            s += &format!("name\t{n}\t{}\n", esc(name));
        }
        s
    }

    /// What `to_text` wrote; `None` when it holds no list (keep the
    /// defaults). The `tab` and `active` lines of an older file (its Focus
    /// Tabs) are passed over.
    pub fn from_text(text: &str) -> Option<Self> {
        let mut t = Tabs { lists: Vec::new(), list: 1, names: Vec::new() };
        let mut any = false;
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            match f.as_slice() {
                ["lists", v] => {
                    any = true;
                    t.lists = v.split(' ').filter_map(|x| x.parse().ok()).filter(|&n| n > 0).collect();
                }
                ["list", n] => t.list = n.parse().unwrap_or(1),
                ["name", n, name] => {
                    let name = unesc(name);
                    if let (Ok(n), false) = (n.parse::<u32>(), name.trim().is_empty()) {
                        t.names.retain(|(m, _)| *m != n);
                        t.names.push((n, name));
                    }
                }
                _ => {}
            }
        }
        if !any {
            return None;
        }
        t.lists.sort_unstable();
        t.lists.dedup();
        if t.lists.is_empty() {
            t.lists.push(1);
        }
        if !t.lists.contains(&t.list) {
            t.list = t.lists[0];
        }
        let lists = t.lists.clone();
        t.names.retain(|(n, _)| lists.contains(n));
        Some(t)
    }
}

pub fn tabs_file() -> PathBuf {
    log_core::files::config_file::path("bottom_tabs.tsv")
}

/// The Bookmarks lists as they are now.
fn tabs_now(w: Ws) -> Tabs {
    Tabs { lists: w.marks.lists().get(), list: w.marks.list().get(), names: w.marks.names().get() }
}

/// The Palette's New Bookmarks (the same as + in the Bookmarks group).
pub fn add_command(w: Ws) {
    w.palette.add(crate::command::Command { log_only: true, ..crate::command::Command::window("bottom_view.new_bookmarks", "Bottom View", "New Bookmarks", new_list) });
}

/// Puts back what `bottom_tabs.tsv` kept.
fn load_tabs(w: Ws) {
    let Some(t) = log_core::fail::read_text(&tabs_file(), "bookmark tabs").and_then(|s| Tabs::from_text(&s)) else { return };
    w.marks.lists.set(t.lists);
    w.marks.list.set(t.list);
    w.marks.names.set(t.names);
}

/// The Bookmarks list `n` is the open one (the Bottom View stays as it is).
pub fn select_list(w: Ws, n: u32) {
    w.marks.list.set(n);
}

/// The Bookmarks list `n` opens (in its place).
pub fn open_list(w: Ws, n: u32) {
    w.marks.list.set(n);
    crate::bottom::open_on(w, FpTab::Bookmarks);
}

/// + in Bookmarks: a new, empty list at the end of the group. The open list, if it is still unused, is that list:
/// + pressed again makes no other.
pub fn new_list(w: Ws) {
    let open = w.marks.list().get_untracked();
    if unused_lists(w).contains(&open) {
        open_list(w, open);
        return;
    }
    let n = w.marks.lists().with_untracked(|v| v.iter().max().copied().unwrap_or(0)) + 1;
    w.marks.lists.update(|v| v.push(n));
    open_list(w, n);
}

/// The lists with no Bookmark in any Log Space, read now or kept, and no name given by the user. Not "empty
/// here": the lists are the whole app's, and one empty in the Log Space shown can hold another's Bookmarks.
fn unused_lists(w: Ws) -> Vec<u32> {
    let mut used: Vec<u32> = w.marks.kept().with_untracked(|k| k.bookmarks.iter().map(|b| b.list).collect());
    w.spaces.with_untracked(|v| used.extend(v.iter().flat_map(|e| e.bookmarks.iter().map(|b| b.list))));
    used.extend(super::kept::waiting_lists());
    w.marks.names().with_untracked(|v| used.extend(v.iter().map(|(n, _)| *n)));
    w.marks.lists().with_untracked(|v| v.iter().copied().filter(|n| !used.contains(n)).collect())
}

/// Close list (× of a list, while there are two or more): its Bookmarks
/// move, in their order, to the end of the first list left; none is
/// removed and nothing is asked. ⌘Z opens the list again with its name and
/// its Bookmarks.
pub fn close_list(w: Ws, n: u32) {
    let to = w.marks.lists().with_untracked(|v| v.iter().copied().find(|&x| x != n));
    if let Some(to) = to {
        close_lists(w, &[n], to);
    }
}

/// The lists "Close other lists" of list `n` closes.
pub fn others_of(w: Ws, n: u32) -> Vec<u32> {
    w.marks.lists().with_untracked(|v| v.iter().copied().filter(|&x| x != n).collect())
}

/// Close other lists: list `n` alone stays, with the Bookmarks of the others after its own. How many Bookmarks moved.
pub fn close_other_lists(w: Ws, n: u32) -> usize {
    close_lists(w, &others_of(w, n), n)
}

/// The lists "Close unused lists" closes: every unused one ([`unused_lists`]), but for the open one when no list is used.
pub fn to_tidy(w: Ws) -> Vec<u32> {
    let mut unused = unused_lists(w);
    if unused.len() == w.marks.lists().with_untracked(|v| v.len()) {
        let open = w.marks.list().get_untracked();
        unused.retain(|&n| n != open);
    }
    unused
}

/// Close unused lists: the lists closed.
pub fn close_unused_lists(w: Ws) -> Vec<u32> {
    let unused = to_tidy(w);
    let left = w.marks.lists().with_untracked(|v| v.iter().copied().find(|n| !unused.contains(n)));
    if let Some(to) = left {
        close_lists(w, &unused, to);
    }
    unused
}

/// Closes the lists `gone`, their Bookmarks moved to the end of list `to`, with one Undo for all. How many moved.
fn close_lists(w: Ws, gone: &[u32], to: u32) -> usize {
    let lists = w.marks.lists().get_untracked();
    let rest: Vec<u32> = lists.iter().copied().filter(|x| !gone.contains(x)).collect();
    if rest.len() == lists.len() || !rest.contains(&to) {
        return 0;
    }
    let closed = lists.len() - rest.len();
    let undo = crate::marks::Undo::Lists { kept: w.marks.kept().get_untracked(), lists: lists.clone(), list: w.marks.list().get_untracked(), names: w.marks.names().get_untracked() };
    let to_name = list_name(w, to);
    let mut moved = 0;
    w.marks.kept.update(|k| {
        let (mut theirs, others): (Vec<_>, Vec<_>) = std::mem::take(&mut k.bookmarks).into_iter().partition(|b| gone.contains(&b.list));
        moved = theirs.len();
        for b in &mut theirs {
            b.list = to;
        }
        k.bookmarks = others;
        k.bookmarks.extend(theirs);
    });
    // The open list closed: where its Bookmarks went; with none to follow, the list after it, or before.
    let open = w.marks.list().get_untracked();
    if gone.contains(&open) {
        let beside = || {
            let at = lists.iter().position(|&n| n == open).unwrap_or(0);
            let left = |n: &&u32| !gone.contains(n);
            lists[at..].iter().find(left).or_else(|| lists[..at].iter().rev().find(left)).copied()
        };
        w.marks.list.set(if moved > 0 { to } else { beside().unwrap_or(to) });
    }
    w.marks.lists.set(rest);
    w.marks.names.update(|v| v.retain(|(m, _)| !gone.contains(m)));
    if w.marks.renaming().get_untracked().is_some_and(|n| gone.contains(&n)) {
        w.marks.renaming.set(None);
    }
    let what = if moved == 1 { "1 bookmark".to_string() } else { format!("{moved} bookmarks") };
    let text = match (closed, moved) {
        (1, 0) => "Bookmarks list closed".to_string(),
        (1, _) => format!("Moved {what} to {to_name}"),
        (n, 0) => format!("{n} Bookmarks lists closed"),
        (n, _) => format!("{n} Bookmarks lists closed, {what} moved to {to_name}"),
    };
    w.did(text, undo);
    moved
}

/// Undo of Close list: the lists, their names and the Bookmarks as they were.
pub fn put_lists_back(w: Ws, kept: crate::marks::Kept, lists: Vec<u32>, list: u32, names: Vec<(u32, String)>) {
    w.marks.kept.set(kept);
    w.marks.lists.set(lists);
    w.marks.names.set(names);
    w.marks.list.set(list);
}

/// The name of Bookmarks list `n`: the one given to it, else "Bookmarks"
/// (the first) or "Bookmarks N".
pub fn list_name(w: Ws, n: u32) -> String {
    w.marks.names().with_untracked(|v| v.iter().find(|(m, _)| *m == n).map(|(_, s)| s.clone())).unwrap_or_else(|| default_list_name(n))
}

pub fn default_list_name(n: u32) -> String {
    if n == 1 { "Bookmarks".to_string() } else { format!("Bookmarks {n}") }
}

/// A name as typed, kept: trimmed, at most [`LIST_NAME_MAX`] characters;
/// None when empty (the default name comes back).
pub fn clean_list_name(typed: &str) -> Option<String> {
    let t: String = typed.trim().chars().take(LIST_NAME_MAX).collect();
    let t = t.trim_end().to_string();
    (!t.is_empty()).then_some(t)
}

/// Double click on a list's tab name, or "Rename…": its name becomes a field.
pub fn start_rename(w: Ws, n: u32) {
    w.marks.rename_text.set(list_name(w, n));
    w.marks.renaming.set(Some(n));
}

/// Enter: the name typed is kept (empty: the default name).
pub fn commit_rename(w: Ws) {
    let Some(n) = w.marks.renaming().get_untracked() else { return };
    w.marks.renaming.set(None);
    rename_list(w, n, &w.marks.rename_text.get_untracked());
}

/// Bookmarks list `n` takes the name `typed` (cleaned; empty: its default
/// name again). Its name now.
pub fn rename_list(w: Ws, n: u32, typed: &str) -> String {
    let name = clean_list_name(typed);
    w.marks.names.update(|v| {
        v.retain(|(m, _)| *m != n);
        if let Some(name) = name {
            v.push((n, name));
        }
    });
    list_name(w, n)
}

/// Esc: the name stays as it was.
pub fn cancel_rename(w: Ws) {
    w.marks.renaming.set(None);
}
/// Puts back what `bottom_tabs.tsv` kept, then keeps the lists whenever they change.
pub fn keep_lists(w: Ws) {
    load_tabs(w);
    effect(move || {
        let text = tabs_now(w).to_text();
        log_core::files::config_file::write_to(&tabs_file(), &text);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_text_round_trip() {
        let t = Tabs { lists: vec![1, 2, 4], list: 4, names: vec![(2, "db\ttimeout".into())] };
        assert_eq!(Tabs::from_text(&t.to_text()), Some(t.clone()));
        // A name of a list not there is not kept.
        let t2 = Tabs { names: vec![(3, "gone".into())], ..t.clone() };
        assert!(Tabs::from_text(&t2.to_text()).unwrap().names.is_empty());
        // No Focus Tab is written.
        assert!(!t.to_text().contains("tab\t") && !t.to_text().contains("active"), "{}", t.to_text());
        // No list kept: the defaults stay.
        assert_eq!(Tabs::from_text(""), None);
        // An older file's Focus Tabs are passed over; a list not there opens the first.
        let t = Tabs::from_text("tab\t2\t0001\tq\t\nactive\t9\nlists\t3 2\nlist\t7\n").unwrap();
        assert_eq!((t.lists, t.list), (vec![2, 3], 2));
    }

    fn bm(id: u64, rows: Vec<usize>) -> Bookmark {
        Bookmark { id, space: 1, rows: rows.into(), note: String::new(), list: 1, gone: Default::default(), by: None }
    }

    fn parts(v: &[Item]) -> Vec<Part> {
        v.iter().map(|i| i.part.clone()).collect()
    }

    #[test]
    fn a_card_is_a_row_per_part_and_a_gap_shows_only_with_lines_of_its_file() {
        // One file: 2, 3, 6 — a gap before 6 (4–5), none between 2 and 3.
        let b = bm(7, vec![2, 3, 6]);
        let v = items([&b], Some(7), &[], true, |_| Some(0));
        let line = |row| Part::Line { row, dim: false, can_x: true };
        assert_eq!(parts(&v), vec![Part::Head { shape: (3, Some(2), Some(6), 0) }, Part::Above, line(2), line(3), Part::Gap { i: 2, row: 6 }, line(6), Part::Below, Part::End]);
        assert!(v.iter().all(|i| i.card == Card { id: 7, k: 1, target: true }));
        // Opened: the lines in between, dimmed, instead of "⋯".
        let v = items([&b], None, &[(7, 6)], true, |_| Some(0));
        let dim = |row| Part::Line { row, dim: true, can_x: false };
        assert_eq!(parts(&v)[4..6], [dim(4), dim(5)]);
        // Two files: the rows between that are of the other file make no gap.
        let other = |r: usize| Some(if r == 4 || r == 5 { 1 } else { 0 });
        assert!(!items([&b], None, &[], false, other).iter().any(|i| matches!(i.part, Part::Gap { .. })));
        let mixed = |r: usize| Some(if r == 4 { 1 } else { 0 });
        let v = items([&b], None, &[(7, 6)], false, mixed);
        assert_eq!(parts(&v)[4], dim(5));
    }

    /// Typing a note into a card of a Bookmark of many lines leaves what the
    /// rows are worked out from equal (its lines shared, not copied): the
    /// rows are not worked out again. A line taken out does.
    #[test]
    fn a_note_typed_works_out_no_row_again() {
        use std::cell::Cell;
        use std::rc::Rc;
        let rt = nsh_core::element::Runtime::default();
        let _in = rt.enter();
        let runs = Rc::new(Cell::new(0usize));
        let counted = runs.clone();
        let (_owner, (marks, rows)) = nsh_core::element::reactive::create_root(move || {
            let marks = crate::marks::Marks::new();
            let shown = computed(move || marks.kept().with(|k| Shown { target: k.target, list: k.bookmarks.iter().map(without_note).collect() }));
            let rows = computed(move || {
                counted.set(counted.get() + 1);
                shown.with(|s| items(&s.list, s.target, &[], true, |_| Some(0)))
            });
            (marks, rows)
        });
        marks.kept.update(|k| k.bookmarks.push(bm(1, (0..100_000).collect())));
        let before = marks.kept().with(|k| k.bookmarks[0].rows.clone());
        assert_eq!(rows.with(Vec::len), 100_000 + 4);
        let first = runs.get();
        for note in ["w", "wh", "why"] {
            marks.kept.update(|k| k.bookmarks[0].note = note.into());
            assert_eq!(rows.with(Vec::len), 100_000 + 4);
        }
        assert_eq!(runs.get(), first, "a note works out no row");
        assert!(marks.kept().with(|k| k.bookmarks[0].rows.same(&before)), "its lines are not copied");
        marks.kept.update(|k| {
            k.bookmarks[0].rows.pop();
        });
        assert_eq!(rows.with(Vec::len), 100_000 + 3);
        assert_eq!(runs.get(), first + 1);
    }

    #[test]
    fn a_bookmark_of_every_line_checks_its_gaps_in_constant_time() {
        // 200 000 lines next to each other: no gap, and no row between is looked at.
        let b = bm(1, (0..200_000).collect());
        let looked = std::cell::Cell::new(0usize);
        let v = items([&b], None, &[], false, |_| {
            looked.set(looked.get() + 1);
            Some(0)
        });
        assert_eq!(v.len(), 200_000 + 4);
        // `file_of` is asked once, for the first line's file: never for a row between.
        assert_eq!(looked.get(), 1);
        // One file: a gap of a million rows is known to hold lines without looking at one.
        assert!(gap_has_lines(0, 1_000_001, true, |_| unreachable!()));
        assert!(!gap_has_lines(5, 6, false, |_| unreachable!()));
        // Several files: the first row of the file ends the look.
        let n = std::cell::Cell::new(0);
        assert!(gap_has_lines(0, 1_000_000, false, |r| {
            n.set(n.get() + 1);
            r == 3
        }));
        assert_eq!(n.get(), 3);
    }

    #[test]
    fn a_list_name_is_trimmed_cut_at_40_and_empty_is_the_default() {
        assert_eq!(clean_list_name("  db timeout "), Some("db timeout".to_string()));
        assert_eq!(clean_list_name("   "), None);
        assert_eq!(clean_list_name(&"x".repeat(60)).map(|s| s.chars().count()), Some(LIST_NAME_MAX));
        assert_eq!(default_list_name(1), "Bookmarks");
        assert_eq!(default_list_name(3), "Bookmarks 3");
    }
}
