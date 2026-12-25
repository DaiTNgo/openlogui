//! What the Bottom View draws (window furniture): its columns, each a tab row (`bottom_tabs.rs`) over its open group,
//! the drag's preview layers and a group's own window.

use super::bottom_tabs::{drag_preview, head, tab_row};
use crate::bottom::{
    DropKind, FpTab, KINDS, MoveTo, Rect, Slot, absent_text, bottom_h, bottom_splitter, bottom_touch, cols, column_splitter, drag_left, drag_over, drop_group, edge_bands_but, id_of, in_sight, key_of,
    move_to, name_of, no_split_cols, open_in, present, presence, slot,
};
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_base::theme;
use nsh_core::element::desktop::window as app_window;
use nsh_core::prelude::*;
use nsh_core::{Cursor, TouchEvent};

/// What part `k` shows, in whatever place.
fn body(w: Ws, k: FpTab) -> View {
    match k {
        FpTab::Focus => crate::view::focus_lines::focus_tab(w),
        FpTab::Bookmarks => crate::marks::bookmarks::bookmarks_tab(w),
        FpTab::Patterns => crate::focus::patterns::body(w, |w| crate::view::actions::shown_view(w).into()),
        FpTab::Terminal => crate::live::console::body(w),
        FpTab::Inspector => crate::inspector::body(w),
        FpTab::Otel => crate::otel::traces::body(w, |w| in_sight(w, FpTab::Otel))
    }
}

/// The first size of a part's own window: one of a kind, room for a
/// Focus Tab's rows or the Terminal's prompt and some lines.
const OWN_WINDOW_W: f32 = 560.0;
const OWN_WINDOW_H: f32 = 320.0;

/// The gap around the Bottom View's islands and between them (while there are two columns or more).
const GAP: f32 = sp::SM;

/// A column of the Bottom View on the ground of what it shows; an island
/// (edged, rounded) while `split`, there being two columns or more.
fn island(split: bool) -> View {
    let v = view().flex_col().bg(theme().background).overflow_hidden();
    if split { v.border_1().border_color(theme().border).rounded_lg() } else { v }
}

/// The Bottom View: its top edge resizes it; its columns side by side, each
/// a tab row over its open group, the last one filling the rest.
pub fn bottom_view(w: Ws) -> impl IntoElement {
    when(move || w.focus_open.get(), move || {
        // Islands only while there are two columns or more: then each is
        // one, on the window's own ground, a gap between them and around them.
        let split = computed(move || cols(w).len() > 1);
        let (frame, insert) = drop_zone(w);
        let (proxy, bands, grabbing) = lift_layers(w);
        view()
            .flex_none()
            .relative()
            .h(move || px(bottom_h(w)))
            .bg(move || if split.get() { theme().well() } else { theme().background })
            .p(move || px(if split.get() { GAP } else { 0.0 }))
            .border_t(px(1.0))
            .border_color(theme().border)
            .flex_col()
            .test_id("focus")
            .element_ref(&w.bottom.view_ref())
            .can_drop(|value: &DragValue| value.downcast_ref::<FpTab>().is_some())
            .on_drag_over(move |event: &DragEvent| {
                if let Some(&group) = event.value.downcast_ref::<FpTab>() {
                    drag_over(w, group, event.position.x.0, event.position.y.0);
                }
            })
            .on_drag_leave(move |_: &DragEvent| drag_left(w))
            .on_drop(move |event: &DragEvent| {
                if let Some(&group) = event.value.downcast_ref::<FpTab>() {
                    drop_group(w, group, event.position.x.0, event.position.y.0);
                }
            })
            .on_touch(move |e: &TouchEvent| bottom_touch(w, e))
            .child(view().flex_1().min_h(px(0.0)).flex_row().child(dynamic(move || {
                let drawn = cols(w);
                untracked(|| {
                    let n = drawn.len();
                    let mut row = view().flex_1().min_w(px(0.0)).overflow_hidden().flex_row().gap(px(GAP));
                    for (i, (c, _)) in drawn.iter().enumerate() {
                        row = row.child(column(w, *c, i == 0, i + 1 == n, n > 1));
                    }
                    row
                })
            })))
            // Over the columns: a lone column's tab row starts at the very top and would take the press.
            .child(bottom_splitter(w))
            .child(bands)
            .child(frame)
            .child(insert)
            .child(proxy)
            .child(grabbing)
    })
}

/// Column `c` of the Bottom View: its tab row over its open group's body.
/// `first`: it holds the chips of the groups in a window of their own.
/// `last`: it fills the rest of the row and has no splitter; any other is
/// as wide as its own width (narrower when the row runs out of room) with
/// its splitter on its right edge. `split`: an island among others.
fn column(w: Ws, c: usize, first: bool, last: bool, split: bool) -> View {
    let least = move || px(w.bottom.layout().with(|l| l.min_col_width(c, untracked(|| presence(w)))));
    let mut v = view().relative().element_ref(&w.bottom.col_ref(c)).test_id(&format!("bv-col-{c}"));
    v = if last { v.flex_1().min_w(least) } else { v.flex_shrink(1.0).min_w(least).w(move || px(w.bottom.layout().with(|l| l.width(c)))) };
    let body_of = view().flex_1().min_h(px(0.0)).child(dynamic(move || {
        let k = open_in(w, c);
        let ok = present(w, k) && slot(w, k).col() == Some(c);
        untracked(|| if ok { body(w, k) } else { view() })
    }));
    v = v.child(island(split).flex_1().min_h(px(0.0)).min_w(px(0.0)).child(tab_row(w, c, first)).child(body_of));
    if last {
        return v;
    }
    // Its middle is the gap's middle.
    v.child(column_splitter(w, c).right(px(-(GAP + HANDLE_W) / 2.0)))
}

/// Where a drop would put the dragged group, while the drag is over such a
/// place: an accent frame over what it would take, saying what the drop
/// does, and on a tab row where it would go in. Outside the columns built
/// from the layout, so showing it builds nothing again (the place icon
/// being dragged stays); it takes no touches.
fn drop_zone(w: Ws) -> (impl IntoElement, impl IntoElement) {
    let rel = move |r: Rect| w.bottom.shown_at().get().map(|s| Rect { x: r.x - s.x, y: r.y - s.y, ..r });
    let zone = computed(move || w.bottom.plan().with(|p| p.and_then(|p| p.zone)).and_then(rel));
    let line = computed(move || w.bottom.plan().with(|p| p.and_then(|p| p.line)).and_then(rel));
    let label = computed(move || w.bottom.plan().with(|p| p.map_or("", |p| p.kind.label())));
    let at = move |m: Memo<Option<Rect>>, f: fn(Rect) -> f32| move || px(m.with(|z| z.map_or(0.0, f)));
    let frame = when(move || zone.with(|z| z.is_some()), move || {
            view()
                .absolute()
                .left(at(zone, |r| r.x))
                .top(at(zone, |r| r.y))
                .w(at(zone, |r| r.w))
                .h(at(zone, |r| r.h))
                .border_2()
                .border_color(theme().primary)
                .rounded_lg()
                .bg(theme().primary.opacity(0x22 as f32 / 255.0))
                .items_center()
                .justify_center()
                .pointer_events(PointerEvents::None)
                .test_id("bv-drop-zone")
                // A join has no word: the frame and the insertion line are enough.
                .child(when(move || !label.with(|l| l.is_empty()), move || {
                    view()
                        .px_2p5()
                        .py_1()
                        .rounded_full()
                        .bg(theme().primary)
                        .test_id("bv-drop-label")
                        .child(ui(move || SharedString::from(label.get())).font_weight(FontWeight::SEMIBOLD).text_color(theme().background))
                }))
    });
    let insert = when(move || line.with(|z| z.is_some()), move || {
            view()
                .absolute()
                .left(at(line, |r| r.x))
                .top(at(line, |r| r.y))
                .w(at(line, |r| r.w))
                .h(at(line, |r| r.h))
                .rounded_xs()
                .bg(theme().primary)
                .pointer_events(PointerEvents::None)
                .test_id("bv-drop-line")
    });
    (frame, insert)
}

/// What shows while a group is held up by a long press or dragged, outside
/// the columns built from the layout (showing it builds no tab again, so
/// the tab pressed stays the drag's source); none takes a touch's place in
/// a drop. `proxy`: the group's name at the pointer while it is held and
/// has not moved (the same view as Native Shell's preview, anchored the
/// same way, so it takes over without a jump). `bands`: each column's edge
/// bands, faint, where a drop makes a new column. `grabbing`: the closed
/// hand over the Bottom View while the drag is on it.
fn lift_layers(w: Ws) -> (impl IntoElement, impl IntoElement, impl IntoElement) {
    let b = w.bottom;
    let held = computed(move || b.lifted().with(|l| l.is_some()) || b.dragged().with(|d| d.is_some()));
    let rel = move |r: Rect| b.shown_at().get().map(|s| Rect { x: r.x - s.x, y: r.y - s.y, ..r });
    let proxy = dynamic(move || {
        let Some((k, x, y)) = b.lifted().get() else { return view() };
        let at = b.shown_at().get_untracked().map_or((x, y), |s| (x - s.x, y - s.y));
        untracked(|| drag_preview(k).absolute().left(px(at.0)).top(px(at.1)).pointer_events(PointerEvents::None).test_id("bv-lift-proxy"))
    });
    // Over a tab row the drop joins it: no band says anything there.
    let joining = computed(move || b.plan().with(|p| p.is_some_and(|p| p.kind == DropKind::Join)));
    let bands = dynamic(move || {
        if !held.get() || joining.get() {
            return view();
        }
        let Some(k) = b.lifted().with(|l| l.map(|(g, _, _)| g)).or_else(|| b.dragged().get()) else { return view() };
        let skip = no_split_cols(w, k);
        let rects: Vec<(usize, Rect, Rect)> =
            edge_bands_but(&b.col_at().get(), &b.bar_at().get(), &skip).into_iter().filter_map(|(c, l, r)| Some((c, rel(l)?, rel(r)?))).collect();
        untracked(|| {
            let mut v = view().absolute().left(px(0.0)).top(px(0.0)).w(px(0.0)).h(px(0.0)).pointer_events(PointerEvents::None);
            for (c, left, right) in rects {
                for (r, side) in [(left, "left"), (right, "right")] {
                    v = v.child(
                        view()
                            .absolute()
                            .left(px(r.x + 2.0))
                            .top(px(r.y + 2.0))
                            .w(px((r.w - 4.0).max(0.0)))
                            .h(px((r.h - 4.0).max(0.0)))
                            .border(px(1.0))
                            .border_dashed()
                            .border_color(theme().border)
                            .rounded_lg()
                            .pointer_events(PointerEvents::None)
                            .test_id(&format!("bv-edge-{c}-{side}")),
                    );
                }
            }
            v
        })
    });
    // The closed hand needs a view of its own over the Bottom View: a drop
    // is found by the destinations' frames, not by what is under the
    // pointer, so it takes nothing from the drag.
    let grabbing = when(move || b.dragged().with(|d| d.is_some()), move || {
        view().absolute().left(px(0.0)).right(px(0.0)).top(px(0.0)).bottom(px(0.0)).cursor(Cursor::Grabbing).test_id("bv-grabbing")
    });
    (proxy, bands, grabbing)
}

/// A window of its own for each part in that place (titled with its name
/// only). Closing the window brings the part back as a tab. The Terminal's
/// stays while a Log Space without a Device shows, and says so.
pub fn windows(w: Ws) -> impl IntoElement {
    let mut v = view().absolute().w(px(0.0)).h(px(0.0));
    for k in KINDS {
        v = v.child(
            app_window()
                .id(format!("bottom-{}", key_of(k)))
                // A Focus Tab's window says what it lists: Search (and its Find with the Find Filter on).
                .title(move || if k == FpTab::Focus { crate::focus::tabs::open_window_title(w) } else { name_of(k).to_string() })
                .default_size(size(px(OWN_WINDOW_W), px(OWN_WINDOW_H)))
                .restore_bounds(true)
                .open(move || slot(w, k) == Slot::Window)
                .on_open_change(move |_| move_to(w, k, MoveTo::First))
                .content(move || {
                    // Built again for a new Theme, like the main window.
                    view().flex_1().relative().child(dynamic(move || {
                        crate::kit::tokens::track();
                        untracked(move || {
                            let v = view().flex_1().bg(theme().background).text_color(theme().foreground).test_id(&format!("window-{}", id_of(k)));
                            if !matches!(k, FpTab::Terminal | FpTab::Otel) {
                                // A Focus Tab's lines take the keys that move a line here too.
                                let v = v.child(head(w, k)).child(body(w, k));
                                return if k == FpTab::Focus { v.child(crate::view::focus_window_keys(w)) } else { v };
                            }
                            v.child(when(move || present(w, k), move || view().flex_1().min_h(px(0.0)).child(head(w, k)).child(body(w, k))))
                                .child(when(move || !present(w, k), move || empty_state(absent_text(k), NoteTone::Hint, &format!("window-{}-none", id_of(k)), vec![])))
                        })
                    }))
                    .child(drag_cursor())
                }),
        );
    }
    v
}
