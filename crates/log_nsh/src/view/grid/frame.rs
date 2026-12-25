//! The frame around the rows: scroll bars, column rules and the width of the content.

use log_core::view_cols::{ViewCol};
use crate::kit::*;
use nsh_base::theme;
use crate::ws::*;
use nsh_core::prelude::*;
use crate::view::grid::column_header;

/// The parts of a frame that tell the Main View's from a Focus Tab's: the
/// test ids and the bar's label.
#[derive(Clone, Copy)]
pub(crate) struct FrameIds {
    /// The view that scrolls sideways ("hscroll" / "fp-hscroll").
    pub hscroll: &'static str,
    /// The Column Header ("columns" / "fp-columns").
    pub columns: &'static str,
    /// The horizontal bar ("hbar" / "fp-hbar") and what it is for.
    pub hbar: &'static str,
    pub hbar_label: &'static str,
    /// The box that holds the rows and the rules, if it has an id.
    pub rows: Option<&'static str>,
    /// Whose sideways scroll and Column Resize guide line this is.
    pub pane: crate::view::columns::Pane,
}

/// What a list of rows sits in, in both views: a view that scrolls sideways
/// (`hscroll`, `hscroll_w` its width) with the Column Header and, under it,
/// the rows (`list`) with the columns' rules over them (`rows_h` tall), as
/// wide as the columns (`content_width`), and the horizontal bar over its
/// bottom. The overview ruler and the vertical bar are beside it, not in it.
pub(crate) fn frame(w: Ws, ids: FrameIds, hscroll: ElementRef, hscroll_w: Signal<f32>, rows_h: impl Fn() -> f32 + 'static, list: impl IntoElement) -> View {
    // The header and the rows scroll sideways together (MESSAGE as wide as
    // the widest one); the bar shows while scrolling, over the rows' bottom
    // (no column is pinned).
    let rows = view().flex_1().min_h(px(0.0)).relative();
    let rows = match ids.rows {
        Some(id) => rows.test_id(id),
        None => rows,
    };
    view()
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .relative()
        .child(
            scroll()
                .horizontal()
                .scrollbar(false)
                .element_ref(&hscroll)
                .flex_1()
                .min_h(px(0.0))
                .on_layout(move |b: &Bounds<Points>| {
                    // A window drag lays this out every frame: under half a pixel decides nothing (`hbar_room`, `settled`).
                    let v = b.size.width.0;
                    if (hscroll_w.get_untracked() - v).abs() > 0.5 {
                        hscroll_w.set(v);
                    }
                })
                .on_scroll(move |e: &ScrollEvent| crate::view::columns::scrolled(ids.pane, e.offset.x.0))
                .test_id(ids.hscroll)
                .child(
                    view()
                        .w(move || Length::from(px(content_width(w))))
                        .min_w(relative(1.0))
                        .h_full()
                        .relative()
                        .child({
                            // The layout as a memo: a Live batch (it reads `file`) leaves the header as it is.
                            let head = computed(move || (crate::view::actions::view_cols(w), crate::view::actions::cols_hidden(w)));
                            dynamic(move || {
                                let (cols, hidden) = head.get();
                                column_header(w, &cols, hidden, ids.columns)
                            })
                        })
                        // The columns' rules, once for all rows, over them (after them).
                        .child(rows.child(list).child(col_rules(w, rows_h)))
                        // The guide line of a Column Resize Handle held, over the header and the rows.
                        .child(crate::view::columns::guide(ids.pane)),
                ),
        )
        .child(bar(hscroll, nsh_core::geometry::Axis::Horizontal, ids.hbar, ids.hbar_label))
        .child(line_note(w, matches!(ids.pane, crate::view::columns::Pane::Bottom)))
}

/// What is said at the current line of the list (M with no text selected), under its row. It floats, and goes with
/// another line, a text selected or a scroll; its keys take it away in `palette::keys`.
fn line_note(w: Ws, bottom: bool) -> View {
    let row = w.current_row[usize::from(bottom)];
    let here = computed(move || w.marks.line_note().with(|n| n.as_ref().filter(|(b, _)| *b == bottom).map(|(_, t)| t.clone())));
    view().absolute().child(when(move || here.with(|n| n.is_some()), move || {
        let at = (w.selected.get_untracked(), w.marks.text_sel().with_untracked(|s| s.is_some()));
        effect(move || {
            if (w.selected.get(), w.marks.text_sel().with(|s| s.is_some())) != at {
                w.marks.line_note_gone();
            }
        });
        // The row's place, looked at only while the note shows: nothing listens to the scroll itself.
        let first = signal(None::<f32>);
        set_interval(MOVED_CHECK, move || {
            spawn(async move {
                let y = row.measure().await.map(|m| m.page.y.0);
                match (first.get_untracked(), y) {
                    (None, Some(y)) => first.set(Some(y)),
                    (Some(was), Some(y)) if (was - y).abs() < 1.0 => {}
                    _ => w.marks.line_note_gone(),
                }
            });
        });
        crate::kit::overlay::note_at(&row, nsh_core::overlay::Placement::Bottom, nsh_core::overlay::Align::Start, "line-note", here.get_untracked().unwrap_or_default(), None, move || w.marks.line_note_gone())
    }))
}
/// How often the row under a note is looked at.
const MOVED_CHECK: std::time::Duration = std::time::Duration::from_millis(100);

/// The vertical bar of a list that has no overview ruler beside it (a Focus
/// Tab's): a strip as wide as the ruler would be, at the right edge of the
/// view it is placed in and under its Column Header, so the thumb is the
/// Main View's. `target` is the list; `id` is the bar's.
pub(crate) fn vbar_over(target: ElementRef, id: &str, label: &'static str) -> View {
    view()
        .absolute()
        .top(px(size::COL_HEADER_H))
        .bottom(px(0.0))
        .right(px(0.0))
        .w(px(size::RULER_W))
        .pointer_events(PointerEvents::BoxNone)
        .child(bar(target, nsh_core::geometry::Axis::Vertical, id, label))
}

/// The vertical rule of TIMESTAMP's right edge, drawn once over all of a view's
/// rows (not a border on each row). It lies over the rows, in the view that
/// scrolls sideways, so it goes with them, and takes no mouse; it follows its
/// column's place and width as they change, and shows only while the column does.
/// (The Gutter's edge is the Gutter's own border: an overlay would cover the
/// current line's accent edge.) It is `rows_h` tall (the rows it lies over), no
/// taller than its parent, so it ends with the last row of a short file.
pub(crate) fn col_rules(w: Ws, rows_h: impl Fn() -> f32 + 'static) -> View {
    // Where TIMESTAMP's right edge is: past the Gutter and the columns before it.
    let time_x = computed(move || {
        let cols = crate::view::actions::view_cols(w);
        let at = cols.iter().position(|c| *c == ViewCol::Time)?;
        Some(w.widths.with(|wd| wd.gutter + cols[..at].iter().map(|c| wd.of(c)).sum::<f32>() + wd.time - 1.0))
    });
    view()
        .absolute()
        .left(px(0.0))
        .right(px(0.0))
        .top(px(0.0))
        .h(move || Length::from(px(rows_h())))
        .max_h(relative(1.0))
        .pointer_events(PointerEvents::None)
        .test_id("col-rules")
        .child(when(move || time_x.get().is_some(), move || {
            view()
                .absolute()
                .left(move || Length::from(px(time_x.get().unwrap_or(0.0))))
                .top(px(0.0))
                .bottom(px(0.0))
                .w(px(1.0))
                .bg(move || theme().border)
                .test_id("col-rule-time")
        }))
}

/// How wide the Main View's header and rows are, to scroll sideways: the
/// columns shown, and MESSAGE as wide as the widest one, all of it (no
/// cap: every character of every row can be scrolled into view, and a
/// Match in it seen). Never less than the view: MESSAGE then fills it.
pub(crate) fn content_width(w: Ws) -> f32 {
    let wd = w.widths.get();
    let fixed = wd.gutter + crate::view::actions::view_cols(w).iter().map(|c| wd.of(c)).sum::<f32>();
    let widest = w.file.with(|f| f.as_ref().map_or(0, |f| f.space.widest_message())) as f32;
    // MESSAGE's padding (8 on each side), and a character to spare.
    // Room for the "+2" of a line of several records before it.
    let more = if w.file.with(|f| f.as_ref().is_some_and(|f| crate::otel::has_telemetry(&f.space))) { MORE_W } else { 0.0 };
    fixed + more + 2.0 * sp::MD + (widest + 1.0) * crate::kit::data_font::char_w()
}

/// The most the "+2" before a MESSAGE takes, its inset with it.
const MORE_W: f32 = 48.0;

/// A scroll bar of the Main View, over what it scrolls, in the app's look
/// (`kit::bars`): it shows while the view scrolls and while the pointer is
/// on it, then fades; its thumb is dragged, its track pressed. The vertical
/// one lies over the overview ruler (under the Column Header), its thumb as
/// wide as the ruler and see-through, so the marks stay in view, as Zed's
/// editor does; the horizontal one is a pill (8 pt thick) over the rows' bottom.
pub(crate) fn bar(target: ElementRef, axis: nsh_core::geometry::Axis, id: &str, label: &'static str) -> View {
    use crate::kit::bars;
    use nsh_core::geometry::Axis;
    let vertical = axis == Axis::Vertical;
    let thumb = if vertical {
        bars::ruler_thumb_class(&crate::kit::tokens::Palette::now())
    } else {
        bars::thumb_class(&crate::kit::tokens::Palette::now())
    };
    let bar = nsh_base::scrollbar()
        .scroll(target)
        .axis(axis)
        .mode(bars::MAIN_MODE)
        .motion(bars::motion())
        .min_thumb_length(px(bars::MIN_THUMB))
        .accessibility_label(label)
        .thumb_class(thumb)
        .size_full();
    let v = view().absolute().pointer_events(PointerEvents::BoxNone).test_id(id);
    let v = if vertical {
        v.top(px(0.0)).bottom(px(0.0)).left(px(1.0)).right(px(0.0)).py(px(1.0)).px(px(1.0))
    } else {
        v.left(px(0.0)).right(px(0.0)).bottom(px(0.0)).h(px(HBAR_H)).px(px(sp::XS)).py(px(sp::XXS))
    };
    v.child(bar)
}

/// How tall the horizontal bar is (`bar`): the room `hbar_room` leaves.
const HBAR_H: f32 = size::SCROLL_TRACK;

/// Room under the last row for the horizontal bar, while the rows are wider
/// than `view_w` (the sideways scroll view's width): scrolled to the end, the
/// last row lies above the bar, not under it, as Zed's editor leaves room
/// under its last line. None while nothing scrolls sideways.
pub(crate) fn hbar_room(w: Ws, view_w: Signal<f32>) -> View {
    // The width as a memo over its inputs (columns, widths, the widest line): a drag frame that moves
    // `view_w` only compares.
    let content = computed(move || content_width(w));
    let wide = computed(move || content.get() > view_w.get() + 0.5);
    view().flex_none().h(move || Length::from(px(if wide.get() { HBAR_H } else { 0.0 }))).test_id("hbar-room")
}
