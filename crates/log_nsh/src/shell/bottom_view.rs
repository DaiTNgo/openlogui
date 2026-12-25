//! What the Bottom View draws (window furniture: its tab rows hold the tabs of Focus, Bookmarks, Patterns, the Terminal, the Inspector and OpenTelemetry): each column's tab row (every tab a grip that
//! drags its group), the open groups, the drag's preview layers and a
//! group's own window.

use crate::kit::colors;
use crate::kit::tokens::AppTheme;
use super::tab_strip::{Edges, NoDrag, Shield, TabStrip};
use nsh_icon_lucide::Lucide;
use crate::bottom::{
    DropKind, FpTab, KINDS, MoveTo, Rect, Slot, absent_text, active, bottom_h, bottom_splitter, bottom_touch, cols, column_splitter, drag_left, drag_over, drop_group, drop_lift, edge_bands_but, focus_part, hide, id_of, idx, in_sight, key_of,
    lift, measure_soon, move_to, name_of, no_split_cols, open_in, open_on, place_items, present, presence, slot,
};
use crate::ws::*;
use nsh_core::element::desktop::MenuItem;
use nsh_core::prelude::*;
use crate::marks::bookmarks::{LIST_NAME_MAX, cancel_rename, close_list, close_other_lists, close_unused_lists, commit_rename, list_name, new_list, open_list, start_rename, to_tidy};
use crate::kit::*;
use nsh_base::theme;
use nsh_core::element::desktop::{popup_menu_at, window as app_window};
use nsh_core::{Cursor, TouchEvent};
use std::rc::Rc;

/// The name on list `n`'s tab: its name, or the field while it is renamed.
fn list_label(w: Ws, n: u32, open: bool, lit: impl Fn() -> bool + Copy + 'static) -> View {
    let id = if n == 1 { "fp-bookmarks".to_string() } else { format!("fp-bookmarks-{n}") };
    view().flex_row().items_center().min_w(px(0.0)).child(dynamic(move || {
        w.marks.names().with(|_| ());
        let name = tab_text(ui(list_name(w, n)), open, lit).test_id(&format!("{id}-name"));
        if w.marks.renaming().get() != Some(n) {
            return view().min_w(px(0.0)).child(name);
        }
        let always = KeyOptions { when: nsh_core::keymap::When::Always, ..KeyOptions::default() };
        on_key_with("escape", always, move |_| cancel_rename(w));
        let field = element_ref();
        set_timeout(std::time::Duration::from_millis(30), move || field.focus());
        let t = w.marks.rename_field();
        // Not a kit field: it lies over the name (kept in place, unseen), as wide as it:
        // renaming never widens the tab and moves nothing after it.
        view().min_w(px(0.0)).relative().child(name.opacity(0.0)).child(
            crate::kit::text_input()
                .absolute()
                .left(px(-sp::XS))
                .right(px(-sp::XS))
                .top(px(-sp::XXS))
                .h(px(size::BTN_XS))
                .px_1()
                .rounded_sm()
                .border_1()
                .border_color(theme().primary_border())
                .text_xs()
                .label("List name")
                .drag_value(DragValue::new(NoDrag))
                .value(t)
                .on_change(move |s: &str| t.set(s.chars().take(LIST_NAME_MAX).collect()))
                .on_submit(move |_: &str| commit_rename(w))
                .element_ref(&field)
                .test_id(&format!("{id}-rename")),
        )
    }))
}

/// A press on list `n`'s tab: opens it; a double click edits its name.
fn press_list(w: Ws, n: u32, e: &PressEvent, open: impl Fn()) {
    if e.clicks == 2 {
        start_rename(w, n);
    } else if e.clicks < 2 {
        open();
    }
}

/// The place icon pressed: the places menu. It resizes and moves nothing by
/// itself. Made under the root, so the tab row drawn anew (a Live Log Space
/// that reconnects) does not drop what its items do.
fn place_menu(w: Ws, k: FpTab, at: Point<Points>) {
    w.root.run(|| {
        let _ = popup_menu_at(place_items(w, k, || {}), at);
    });
}

fn hide_label(k: FpTab) -> &'static str {
    match k {
        FpTab::Terminal => "Close Terminal",
        FpTab::Otel => "Hide OpenTelemetry",
        _ => "Hide Inspector",
    }
}

fn list_menu(w: Ws, n: u32, at: Point<Points>) {
    let one = w.marks.lists().with_untracked(|v| v.len() < 2);
    let mut items = vec![MenuItem::new("Rename…").on_select(move || start_rename(w, n)), MenuItem::separator()];
    items.extend(place_items(w, FpTab::Bookmarks, move || crate::marks::bookmarks::select_list(w, n)));
    items.push(MenuItem::separator());
    items.push(MenuItem::new("Close list").disabled(one).on_select(move || close_list(w, n)));
    items.push(MenuItem::new("Close other lists").disabled(one).on_select(move || {
        close_other_lists(w, n);
    }));
    items.push(MenuItem::new("Close unused lists").disabled(to_tidy(w).is_empty()).on_select(move || {
        close_unused_lists(w);
    }));
    let _ = popup_menu_at(items, at);
}

// ----- the parts -------------------------------------------------------------------------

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

fn act_btn(w: Ws, path: nsh_icon::Icon, label: impl Into<SharedString>, id: String, press: impl Fn(Ws, Point<Points>) + 'static) -> View {
    ibtn(path, label, id).on_press_at(move |at| press(w, at))
}

/// The place icon of group `k` in the Bottom View: it opens the places
/// menu. A group is dragged by its tabs (`grip`), not by this.
fn place_btn(w: Ws, k: FpTab) -> View {
    act_btn(w, Lucide::Move, PLACE_TIP, format!("{}-place", id_of(k)), move |w, at| place_menu(w, k, at))
}

/// The native drag preview follows the pointer without a window-wide touch
/// overlay.  A quick click never shows it: NSH cancels the press only when a
/// drag has crossed its activation threshold.
fn drag_preview(k: FpTab) -> View {
    drag_card(ui(name_of(k)).text_color(theme().foreground).font_weight(FontWeight::SEMIBOLD))
}

const PLACE_TIP: &str = "Move: split, move to another column or a window (or drag a tab)";

/// How long a press on a tab lasts before its group is held up.
const LIFT_MS: f32 = 350.0;

/// A tab of group `k` made a grip of the whole group: dragging it carries
/// `k` (a quick press still opens it), and a long press holds the group up
/// at once (`lift`), before the pointer moves.
fn grip(w: Ws, k: FpTab, t: View) -> View {
    t.drag_value(DragValue::new(k))
        .drag_preview(drag_preview(k))
        .long_press_delay(LIFT_MS)
        .on_long_press(move |e: &PressEvent| lift(w, k, e.page_position.x.0, e.page_position.y.0))
        .on_press_up(move || drop_lift(w))
}

/// Group `k` is held up or dragged (read where it is drawn, never by a tab row being built).
fn held(w: Ws, k: FpTab) -> bool {
    w.bottom.lifted().with(|l| l.map(|(g, _, _)| g)) == Some(k) || w.bottom.dragged().get() == Some(k)
}

/// The buttons of group `k`, inside its box after its last tab:
/// Focus [+][copy][place], Bookmarks [+][export][place], the Terminal
/// [place], the Inspector Pretty and [place].
fn actions(w: Ws, k: FpTab) -> View {
    let id = id_of(k);
    let mut v = view().flex_row().items_center().gap_0p5().pl_1p5().pr_1().flex_shrink_0().test_id(&format!("bv-actions-{id}"));
    match k {
        FpTab::Focus => {
            v = v
                .child(act_btn(w, Lucide::Plus, w.palette.named("New Focus Tab", log_core::keymap::Command::NewFocusTab), "new-focus-tab".into(), |w, _| crate::focus::tabs::new_tab(w)))
                // Its other actions are in the tab's right-click menu.
                .child(act_btn(w, Lucide::Copy, w.palette.named("Copy the lines of this Focus Tab", log_core::keymap::Command::CopyFocusLines), "fp-copy".into(), |w, _| crate::focus::tabs::copy_lines(w)));
        }
        FpTab::Bookmarks => {
            // Export is always there (dimmed and inert while the list is
            // empty), so the list filling or emptying never moves the row.
            let some = move || !crate::marks::actions::bookmarks(w).is_empty();
            let export = ibtn(Lucide::FileOutput, "Export…", "bm-export").disabled(move || !some()).on_press_at(move |_| crate::marks::actions::export_bookmarks(w));
            v = v.child(act_btn(w, Lucide::Plus, "New Bookmarks", "new-bookmarks".into(), |w, _| new_list(w))).child(view().flex_row().flex_shrink_0().test_id("bm-actions").child(export));
        }
        FpTab::Terminal | FpTab::Otel | FpTab::Patterns => {}
        FpTab::Inspector => {
            // Pretty: how the JSON of a line shows, before the place button.
            v = v.child(crate::inspector::pretty_switch(w));
        }
    }
    v.child(place_btn(w, k))
}

/// The tab row's height, and its tabs' (the row less its top inset).
const ROW_H: f32 = size::BOTTOM_ROW_H;
const TAB_H: f32 = size::BOTTOM_TAB_H;
/// The widest a tab of the row grows before its name is cut short: one of a kind.
const TAB_MAX_W: f32 = 200.0;

/// The gap between two boxes of a strip.
const ROW_GAP: f32 = sp::SM;

/// The strip a group's box sits on: its boxes stand on its bottom line.
fn strip() -> View {
    view().h(px(ROW_H)).flex_none().flex_row().items_end().gap(px(ROW_GAP)).px_2().bg(theme().sidebar).border_b(px(1.0)).border_color(theme().border)
}

/// The room the "All tabs" button takes in a box.
const ALL_W: f32 = size::BTN_SM + sp::XS;

/// The box of group `k` in a strip, square-cornered, empty.
fn box_frame(w: Ws, k: FpTab) -> View {
    view()
        .flex_row()
        .items_stretch()
        .relative()
        .h(px(TAB_H))
        .border_t(px(1.0))
        .border_l(px(1.0))
        .border_r(px(1.0))
        .border_color(theme().border)
        .bg(theme().sidebar)
        // Slid along the tab row while a drag there shows a new order (read here only: nothing is built again).
        .left(move || px(w.bottom.rail_dx_of(k)))
        // Dimmed while held up or dragged: it stays where it is until the drop.
        .opacity(move || if held(w, k) { alpha::DISABLED } else { 1.0 })
        .test_id(&format!("bv-group-{}", id_of(k)))
}

/// The box of the open group `k`: its tabs side by side, split by rules as tall as the box, then
/// "All tabs" while some are cut off, then its buttons after one more rule. Nothing in it appears on
/// hover, so the row never shifts under the pointer. The tabs scroll inside the box, which gives way down to one
/// tab and its buttons. `open_all`: the menu of all its tabs.
fn group_box(w: Ws, k: FpTab, tabs: Vec<View>, strip: &TabStrip, acts: Option<Rc<dyn Fn() -> View>>, show_acts: impl Fn() -> bool + 'static, open_all: impl Fn(Point<Points>) + Clone + 'static) -> View {
    let mut inner = view().flex_row().items_stretch().h_full().flex_shrink_0();
    for (i, t) in tabs.into_iter().enumerate() {
        if i > 0 {
            inner = inner.child(rule());
        }
        inner = inner.child(t);
    }
    let (on_all, on_view, on_scroll, on_tail, more) = (strip.clone(), strip.clone(), strip.clone(), strip.tail_w, strip.more);
    let held = strip.held;
    let inner = inner.min_w(move || px(held.get())).on_layout(move |b: &Bounds<Points>| on_all.all_tabs(b.size.width.0));
    let at = strip.scroll_ref();
    let tabs = scroll()
        .horizontal()
        .scrollbar(false)
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .test_id(&format!("bv-strip-{}", id_of(k)))
        .element_ref(&at)
        .on_layout(move |b: &Bounds<Points>| on_view.viewed(b.size.width.0))
        .on_scroll(move |e: &ScrollEvent| on_scroll.scrolled(e.offset.x.0))
        .child(inner);
    let mut tail = view().flex_row().items_stretch().flex_shrink_0().on_layout(move |b: &Bounds<Points>| on_tail.set(b.size.width.0));
    if let Some(name) = all_name(k) {
        tail = tail.child(when(move || more.get(), move || {
            let open_all = open_all.clone();
            view()
                .w(px(ALL_W))
                .flex_none()
                .items_center()
                .justify_center()
                .child(ibtn(Lucide::ChevronDown, name, format!("bv-all-{}", id_of(k))).on_press_at(open_all))
        }));
    }
    if let Some(a) = acts {
        tail = tail.child(when(show_acts, move || view().flex_row().items_stretch().flex_shrink_0().child(rule()).child(a())));
    }
    let least = strip.clone();
    let width = Rc::new(std::cell::Cell::new(0.0f32));
    let wheel = at;
    box_frame(w, k)
        .flex_shrink(1.0)
        .min_w(move || px(least.open_least()))
        // Wider or narrower with no change of layout: a drop is weighed against the boxes as they are.
        .on_layout(move |b: &Bounds<Points>| {
            if (width.replace(b.size.width.0) - b.size.width.0).abs() > 0.5 {
                measure_soon(w);
            }
        })
        .on_wheel(move |e: &nsh_core::WheelEvent| wheel_along(wheel, e))
        .child(view().flex_shrink(1.0).min_w(px(0.0)).h_full().relative().child(tabs).child(fades(&strip.edges)))
        .child(tail)
}

/// The points one notch of a mouse wheel scrolls a row of tabs.
const NOTCH: f32 = 40.0;

/// A mouse wheel turned up or down over a row of tabs scrolls it sideways (a sideways one does by itself).
fn wheel_along(row: nsh_core::element::ElementRef, e: &nsh_core::WheelEvent) {
    let d = e.delta.points(Points(NOTCH));
    if d.y.0.abs() > d.x.0.abs() {
        row.scroll_by(point(d.y, Points(0.0)));
    }
}

/// The two faded edges of a row of tabs, each while tabs are cut off behind it; over the row, whose parent holds both.
fn fades(edges: &Edges) -> View {
    let cut = edges.cut;
    view()
        .absolute()
        .left(px(0.0))
        .right(px(0.0))
        .top(px(0.0))
        .bottom(px(0.0))
        .pointer_events(PointerEvents::None)
        .child(when(move || cut.get().0, || edge_fade(false, theme().sidebar)))
        .child(when(move || cut.get().1, || edge_fade(true, theme().sidebar)))
}

/// What the "All tabs" button of group `k` is called; None for a group of one tab.
fn all_name(k: FpTab) -> Option<&'static str> {
    match k {
        FpTab::Focus => Some("All Focus Tabs"),
        FpTab::Bookmarks => Some("All Bookmarks lists"),
        _ => None,
    }
}

/// The longest Focus Find the menu of all Focus Tabs shows.
const MENU_FIND_MAX: usize = 40;

/// The menu of all the tabs of group `k`, in their order, the open one ticked: a list with its count of
/// Bookmarks in this Log Space, a Focus Tab with its Focus Find. `own`: from the group's own window, where a pick
/// leaves the Bottom View as it is.
fn all_menu(w: Ws, k: FpTab, own: bool, at: Point<Points>) {
    let items: Vec<MenuItem> = untracked(|| match k {
        FpTab::Focus => {
            let active = w.fp.active().get();
            let find_of = |i: usize, t: &log_core::focus_tab::FTab| if i == active { w.fp.find().get() } else { t.find.clone() };
            w.fp.tabs().get().iter().enumerate().map(|(i, t)| {
                let find = find_of(i, t).trim().to_string();
                let cut = if find.chars().count() > MENU_FIND_MAX { format!("{}…", find.chars().take(MENU_FIND_MAX).collect::<String>()) } else { find };
                let name = crate::focus::tabs::tab_name(t.number);
                MenuItem::new(if cut.is_empty() { name } else { format!("{name}   {cut}") }).checked(i == active).on_select(move || {
                    if own {
                        focus_part(w, k);
                        crate::focus::tabs::switch_tab(w, i);
                    } else {
                        crate::focus::tabs::open_tab(w, i);
                    }
                })
            }).collect()
        }
        FpTab::Bookmarks => {
            let (list, space) = (w.marks.list().get(), crate::marks::actions::space_id(w));
            let count = |n: u32| w.marks.kept().with(|m| m.bookmarks.iter().filter(|b| b.list == n && Some(b.space) == space).count());
            w.marks.lists().get().into_iter().map(|n| {
                MenuItem::new(format!("{}   {}", list_name(w, n), fmt_count(count(n)))).checked(n == list).on_select(move || {
                    if own {
                        focus_part(w, k);
                        crate::marks::bookmarks::select_list(w, n);
                    } else {
                        open_list(w, n);
                    }
                })
            }).collect()
        }
        _ => Vec::new(),
    });
    w.root.run(|| {
        let _ = popup_menu_at(items, at);
    });
}

/// What the tab of group `k` says of it, folded or its only one (read where it is drawn).
fn tip_of(w: Ws, k: FpTab) -> String {
    match k {
        FpTab::Focus => {
            let (n, open) = w.fp.tabs().with(|v| (v.len(), v.get(w.fp.active().get()).map_or(1, |t| t.number)));
            format!("Focus Tab: {n} {}, {} open", if n == 1 { "tab" } else { "tabs" }, crate::focus::tabs::tab_name(open))
        }
        FpTab::Bookmarks => {
            w.marks.names().with(|_| ());
            let n = w.marks.lists().with(|v| v.len());
            format!("Bookmarks: {n} {}, {} open", if n == 1 { "list" } else { "lists" }, list_name(w, w.marks.list().get()))
        }
        FpTab::Terminal => format!("{} — / commands and ! on the Device", w.palette.named("Terminal", log_core::keymap::Command::ToggleTerminal)),
        FpTab::Otel => "OpenTelemetry — the traces of this Log Space, and their spans' lines".to_string(),
        FpTab::Patterns => "Patterns — the kinds of message in this Log Space, and how often each comes".to_string(),
        FpTab::Inspector => format!("{} — the current line exactly as stored", w.palette.named("Inspector", log_core::keymap::Command::ToggleInspector)),
    }
}

/// The tab of group `k` that has its name: its only one, or all a folded group shows. A press opens the group
/// on the tab that was open in it last.
fn name_tab(w: Ws, k: FpTab, open: bool, lit: impl Fn() -> bool + Copy + 'static, over: Over, shield: Shield, c: usize) -> View {
    let t = tab(ui(name_of(k)), format!("bv-tab-{}", id_of(k)), open, lit, over, None)
        .label(move || SharedString::from(tip_of(w, k)))
        .on_press(move |e: &PressEvent| {
            if !open {
                shield.raise(e, w.bottom.bar_at().get_untracked()[c].map(|r| (r.x, r.y)));
            }
            open_on(w, k);
        })
        .on_context_menu(move |e: &ContextMenuEvent| place_menu(w, k, e.page_position));
    let t = match k {
        FpTab::Terminal => terminal_tip(w, t),
        FpTab::Focus | FpTab::Bookmarks => t.tooltip(crate::kit::overlay::tip_wrapped(move || SharedString::from(tip_of(w, k)))),
        _ => t,
    };
    grip(w, k, t)
}

/// The rule between two tabs of a box, and before its buttons: as tall as
/// the box and of its edge's color, so a box reads as cells.
fn rule() -> View {
    view().w(px(1.0)).flex_none().bg(theme().border)
}

/// A tab of the row: its name, × on hover when its group has two tabs or more.
fn tab(label: Text, id: String, open: bool, lit: impl Fn() -> bool + Copy + 'static, over: Over, close: Close) -> View {
    tab_of(tab_text(label, open, lit), id, open, lit, over, close)
}

/// The tab the pointer is on, by its id. Made outside the `dynamic` that draws
/// the tabs: drawn anew under a pointer at rest, a tab keeps its ×.
type Over = Signal<Option<String>>;

/// Closes a tab by `close`; `next`, the tab after it, slides under the pointer
/// and shows its × at once, so tabs close one after another with the pointer at rest.
fn close_to(over: Over, strip: &TabStrip, next: Option<String>, close: impl Fn() + 'static) -> Box<dyn Fn()> {
    let strip = strip.clone();
    Box::new(move || {
        strip.hold();
        close();
        over.set(next.clone());
    })
}

fn focus_id(number: u32) -> String {
    format!("focus-tab-{number}")
}

fn list_id(n: u32) -> String {
    if n == 1 { "fp-bookmarks".to_string() } else { format!("fp-bookmarks-{n}") }
}

/// The × of the Bookmarks list at `i` of `lists`: none while it is alone.
fn list_close(w: Ws, lists: &[u32], i: usize, over: Over, strip: &TabStrip) -> Close {
    let n = lists[i];
    let next = lists.get(i + 1).map(|&m| list_id(m));
    Some((lists.len() > 1).then(|| (format!("bm-list-{n}-close"), close_to(over, strip, next, move || close_list(w, n)))))
}

/// A tab's × slot: `None` for a tab that never closes (Terminal,
/// Inspector); `Some(None)` for one that could but is alone in its group (its
/// room kept, nothing in it, so a second tab made or closed never changes
/// its width); `Some(Some((id, close)))` for × on hover.
type Close = Option<Option<(String, Box<dyn Fn()>)>>;

/// A tab's name as it shows: dark on the open tab while its group is the
/// part the user works in, muted otherwise. One weight for every tab, so
/// opening another never changes a tab's width.
fn tab_text(label: Text, open: bool, lit: impl Fn() -> bool + 'static) -> Text {
    label.truncate().text_color(move || if open && lit() { theme().foreground } else { theme().muted_foreground })
}

/// A tab of a box around `label` (its name, or a field for it), full
/// height. `open`: the open tab of its group, on the ground of what it
/// shows and over the strip's line, so it joins it. `lit` (tracked): its
/// group is the part the user works in (read where it is drawn, so a
/// change does not draw the row anew). `close`: × while the pointer is on
/// it (`over`), its room kept while hidden (see [`Close`]); a middle click closes it too.
fn tab_of(label: impl IntoElement + 'static, id: String, open: bool, lit: impl Fn() -> bool + Copy + 'static, over: Over, close: Close) -> View {
    let lit_id = id.clone();
    let (enter_id, leave_id, over_id) = (id.clone(), id.clone(), id.clone());
    let mut t = view()
        .flex_row()
        .items_center()
        .gap_1()
        .pl_3()
        .when(close.is_some(), |v| v.pr_1p5())
        .when(close.is_none(), |v| v.pr_3())
        .max_w(px(TAB_MAX_W))
        .flex_shrink_0()
        .cursor_pointer()
        .relative()
        .test_id(&id)
        .on_mouse_enter(move |_: &MouseEvent| over.set(Some(enter_id.clone())))
        .on_mouse_leave(move |_: &MouseEvent| {
            if over.with_untracked(|o| o.as_ref() == Some(&leave_id)) {
                over.set(None);
            }
        })
        .child(label)
        // Marks the open tab of the part the user works in (nothing to see: its name is dark).
        .child(when(move || open && lit(), move || view().test_id(&format!("{lit_id}-lit")).absolute().left(px(0.0)).bottom(px(0.0)).w(px(1.0)).h(px(1.0))));
    let close = match close {
        Some(c) => {
            // Its room is kept while alone or hidden: never a shift.
            t = t.child(view().w(px(size::BADGE_H)).h(px(size::BADGE_H)).flex_none().test_id(&format!("{id}-slot")));
            c
        }
        None => None,
    };
    // The open tab: the ground of what it shows, over the strip's line. Another: a
    // shade darker under the pointer (lighter on a dark Theme), square like the tab.
    t = if open { t.bg(theme().background).mb(px(-1.0)) } else { t.hover(|s| s.bg(colors::hovered(theme().sidebar))) }; // token-ok: -1 lays the open tab over the strip's 1 pt line
    if let Some((cid, f)) = close {
        // Its room is kept while hidden: the pointer coming on never shifts the row.
        let f = Rc::new(f);
        let middle = f.clone();
        t = crate::shell::tab_bar::middle_closes(t, move || middle());
        t = t.child(view().absolute().right_1p5().top(px(0.0)).bottom(px(0.0)).w(px(size::BADGE_H)).justify_center().child(when(move || over.with(|o| o.as_ref() == Some(&over_id)), move || {
            let f = f.clone();
            crate::shell::tab_bar::close_box("Close tab", cid.clone(), move || f()).drag_value(DragValue::new(NoDrag))
        })));
    }
    t
}

/// Focus Tab `i` of the row's `numbers`: its name, a funnel
/// while its Find Filter narrows it, and × on hover while there are two or
/// more (no key closes a Focus Tab: ⌘W is the Log Space's tab).
fn focus_tab(w: Ws, i: usize, numbers: &[u32], open: bool, lit: impl Fn() -> bool + Copy + 'static, over: Over, strip: &TabStrip) -> View {
    let number = numbers[i];
    let next = numbers.get(i + 1).map(|&n| focus_id(n));
    let funnel = when(move || crate::focus::tabs::narrows(w, i), move || {
        view().label("Find Filter is on").test_id(&format!("focus-tab-{number}-funnel")).child(icon(Lucide::Funnel, size::ICON_XS).text_color(theme().primary))
    });
    let close: Close = Some((numbers.len() > 1).then(|| (format!("focus-tab-{number}-close"), close_to(over, strip, next, move || crate::focus::tabs::close_tab(w, i)))));
    let name = tab_text(ui(crate::focus::tabs::tab_name(number)), open, lit);
    tab_of(view().flex_row().items_center().gap_1().min_w(px(0.0)).child(name).child(funnel), focus_id(number), open, lit, over, close)
}

/// The numbers of the Focus Tabs: what a row draws of them. A memo, so their Finds and a Live Log Space, which
/// write the tabs often, do not draw a row anew.
fn focus_numbers(w: Ws) -> Memo<Vec<u32>> {
    computed(move || w.fp.tabs().with(|v| v.iter().map(|t| t.number).collect()))
}

/// Tab `t`, the open one of its box: scrolled into sight, and the least the box shows.
fn in_strip(t: View, strip: &TabStrip) -> View {
    let open_w = strip.open_w;
    t.element_ref(&strip.sight.target()).on_layout(move |b: &Bounds<Points>| open_w.set(b.size.width.0))
}

/// The tab row of column `c`: the box of its open group with its tabs and
/// buttons, a box with the name only for each other group there (a group left folds);
/// in the first column drawn, then a chip for each group away in a window of its own.
/// What does not fit scrolls sideways.
fn tab_row(w: Ws, c: usize, first: bool) -> View {
    // The lit part is read by each tab where it is drawn: a press that
    // changes it must not draw the row anew and drop the tab being pressed.
    let lit_part = computed(move || active(w));
    // The open group of this column alone: another column's changes nothing here.
    let open_here = computed(move || open_in(w, c));
    let numbers = focus_numbers(w);
    let over: Over = signal(None);
    let strip_of = TabStrip::new(ALL_W);
    let shield = Shield::new();
    let shown = strip_of.clone();
    let row = dynamic(move || {
        let strip = &shown;
        let _ = w.bottom.arrangement().get();
        let l = w.bottom.layout().get_untracked();
        let open = open_here.get();
        let shows = w.focus_open.get();
        // Only what the open group shows: the row is not drawn anew when a folded
        // group's tabs change, so a press on its buttons is never dropped half way.
        let (tabs, active) = if open == FpTab::Focus { (numbers.get(), w.fp.active().get()) } else { (Vec::new(), 0) };
        let (lists, list) = if open == FpTab::Bookmarks { (w.marks.lists().get(), w.marks.list().get()) } else { (Vec::new(), 0) };
        let pres = presence(w);
        strip.drawn_anew((open, active as u32 + list, tabs.iter().chain(&lists).copied().collect()));
        untracked(|| {
            let least = strip.clone();
            let mut v = view()
                .flex_row()
                .items_end()
                .gap(px(ROW_GAP))
                .h_full()
                .flex_shrink_0()
                .w(relative(1.0))
                // Narrower than its folded boxes and the least of the open one, the row scrolls.
                .min_w(move || px(least.least()));
            for k in l.column(c) {
                if !pres[idx(k)] {
                    continue;
                }
                let in_group = shows && k == open;
                // Its open tab's name is dark only while it is the part the user works in.
                let lit = move || in_group && lit_part.get() == Some(k);
                if !in_group {
                    let part = strip.clone();
                    let folded = box_frame(w, k).flex_shrink_0().child(name_tab(w, k, false, lit, over, shield, c));
                    v = v.child(folded.on_layout(move |b: &Bounds<Points>| part.part(idx(k), b.size.width.0 + ROW_GAP)).element_ref(&w.bottom.group_ref(k)));
                    continue;
                }
                let mut group: Vec<View> = Vec::new();
                match k {
                    FpTab::Focus => {
                        for i in 0..tabs.len() {
                            let is_open = i == active;
                            let t = grip(w, k,
                                focus_tab(w, i, &tabs, is_open, lit, over, strip)
                                    .label("Focus Tab — the lines passing Filter and Search, looked through with its own Find")
                                    .on_press(move || crate::focus::tabs::open_tab(w, i))
                                    .on_context_menu(move |e: &ContextMenuEvent| crate::focus::tabs::tab_menu(w, i, e.page_position)),
                            );
                            group.push(if is_open { in_strip(t, strip) } else { t });
                        }
                    }
                    FpTab::Bookmarks => {
                        for (i, &n) in lists.iter().enumerate() {
                            let is_open = n == list;
                            let t = grip(w, k,
                                tab_of(list_label(w, n, is_open, lit), list_id(n), is_open, lit, over, list_close(w, &lists, i, over, strip))
                                    .label("Bookmarks — lines kept by hand, with a note")
                                    .on_press(move |e: &PressEvent| press_list(w, n, e, || open_list(w, n)))
                                    .on_context_menu(move |e: &ContextMenuEvent| list_menu(w, n, e.page_position)),
                            );
                            group.push(if is_open { in_strip(t, strip) } else { t });
                        }
                    }
                    FpTab::Terminal | FpTab::Inspector | FpTab::Otel | FpTab::Patterns => group.push(in_strip(name_tab(w, k, true, lit, over, shield, c), strip)),
                }
                let r = w.bottom.group_ref(k);
                strip.sight.within(r);
                v = v.child(group_box(w, k, group, strip, Some(Rc::new(move || actions(w, k))), move || lit_part.get() == Some(k), move |at| all_menu(w, k, false, at)).element_ref(&r));
            }
            if first {
                for (i, k) in l.order.into_iter().enumerate() {
                    if l.slot(k) == Slot::Window && pres[idx(k)] {
                        let part = strip.clone();
                        v = v.child(
                            btn(format!("{} · own window", name_of(k)), format!("bv-chip-{}", id_of(k)))
                                .size(BtnSize::Small)
                                .icon(Lucide::AppWindow)
                                .name("In a window of its own — click to bring it back")
                                .on_press(move || move_to(w, k, MoveTo::First))
                                .self_center()
                                .flex_shrink_0()
                                .mt(px(-sp::XS))
                                .on_layout(move |b: &Bounds<Points>| part.part(KINDS.len() + i, b.size.width.0 + ROW_GAP)),
                        );
                    }
                }
            }
            let all = strip.row.clone();
            v.on_layout(move |b: &Bounds<Points>| all.all_of(b.size.width.0))
        })
    });
    let (on_view, on_scroll, sight) = (strip_of.row.clone(), strip_of.row.clone(), strip_of.sight.clone());
    let at = element_ref();
    let width = std::cell::Cell::new(0.0f32);
    let row = scroll()
        .horizontal()
        .scrollbar(false)
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .test_id(&format!("bv-row-{c}"))
        .element_ref(&at)
        .on_layout(move |b: &Bounds<Points>| {
            on_view.viewed(b.size.width.0);
            if (width.replace(b.size.width.0) - b.size.width.0).abs() > 0.5 {
                sight.reveal_soon();
            }
        })
        .on_scroll(move |e: &ScrollEvent| {
            on_scroll.scrolled(e.offset.x.0);
            // The boxes moved: a drop is weighed against them as they are.
            measure_soon(w);
        })
        .child(row);
    // A tab under the pointer by a close may never hear it leave: leaving the row does.
    let left = strip_of.clone();
    strip()
        .on_mouse_leave(move |_: &MouseEvent| {
            over.set(None);
            left.release();
        })
        .test_id(&format!("bv-tabs-{c}"))
        .element_ref(&w.bottom.bar_ref(c))
        .relative()
        .child(view().flex_1().min_w(px(0.0)).h_full().relative().child(row).child(fades(&strip_of.row)))
        .child(shield.view())
}

/// The box of group `k` in its own window: its tabs, a press opens one
/// there; × on hover while there are two or more. The Terminal and the
/// Inspector have one tab: their name. The box holds only + (the window's
/// head has the rest); its open tab is always dark.
fn group_tabs(w: Ws, k: FpTab) -> View {
    let lit = move || true;
    let acts: Option<Rc<dyn Fn() -> View>> = match k {
        FpTab::Focus => Some(Rc::new(move || view().flex_row().items_center().px_1().child(act_btn(w, Lucide::Plus, w.palette.named("New Focus Tab", log_core::keymap::Command::NewFocusTab), "new-focus-tab".into(), |w, _| crate::focus::tabs::new_tab(w))))),
        FpTab::Bookmarks => Some(Rc::new(move || view().flex_row().items_center().px_1().child(act_btn(w, Lucide::Plus, "New Bookmarks", "new-bookmarks".into(), |w, _| new_list(w))))),
        _ => None,
    };
    let over: Over = signal(None);
    let numbers = focus_numbers(w);
    let strip = TabStrip::new(ALL_W);
    let left = strip.clone();
    let leave = move |_: &MouseEvent| {
        over.set(None);
        left.release();
    };
    view().flex_1().min_w(px(0.0)).h_full().flex_row().items_end().on_mouse_leave(leave).child(dynamic(move || {
        let mut tabs: Vec<View> = Vec::new();
        match k {
            FpTab::Terminal | FpTab::Inspector | FpTab::Otel | FpTab::Patterns => {
                strip.drawn_anew((k, 0, Vec::new()));
                let t = tab(ui(name_of(k)), format!("{}-name", id_of(k)), true, lit, over, None).on_press(move || {
                    focus_part(w, k);
                    if k == FpTab::Terminal {
                        crate::live::console::focus(w);
                    }
                });
                tabs.push(in_strip(if k == FpTab::Terminal { terminal_tip(w, t) } else { t }, &strip));
            }
            FpTab::Focus => {
                let all = numbers.get();
                let active = w.fp.active().get();
                strip.drawn_anew((k, active as u32, all.clone()));
                for i in 0..all.len() {
                    let open = i == active;
                    let t = focus_tab(w, i, &all, open, lit, over, &strip).on_press(move || {
                        focus_part(w, k);
                        crate::focus::tabs::switch_tab(w, i)
                    });
                    tabs.push(if open { in_strip(t, &strip) } else { t });
                }
            }
            FpTab::Bookmarks => {
                let lists = w.marks.lists().get();
                let list = w.marks.list().get();
                strip.drawn_anew((k, list, lists.clone()));
                for (i, &n) in lists.iter().enumerate() {
                    let open = n == list;
                    let t = tab_of(list_label(w, n, open, lit), list_id(n), open, lit, over, list_close(w, &lists, i, over, &strip)).on_press(move |e: &PressEvent| {
                        focus_part(w, k);
                        press_list(w, n, e, || crate::marks::bookmarks::select_list(w, n))
                    }).on_context_menu(move |e: &ContextMenuEvent| list_menu(w, n, e.page_position));
                    tabs.push(if open { in_strip(t, &strip) } else { t });
                }
            }
        }
        let acts = acts.clone();
        untracked(|| group_box(w, k, tabs, &strip, acts, lit, move |at| all_menu(w, k, true, at)))
    }))
}

/// The head of a part's own window: its box, then the place icon and ×
/// (Inspector, Terminal) or Back to a tab.
fn head(w: Ws, k: FpTab) -> View {
    let h = strip().gap_1p5().child(group_tabs(w, k));
    let buttons = view().flex_row().items_center().gap_0p5().self_center().mb(px(-sp::SM));
    let buttons = if matches!(k, FpTab::Inspector | FpTab::Terminal | FpTab::Otel) {
        // The places menu, and × that hides the part.
        let id = id_of(k);
        buttons
            .child(act_btn(w, Lucide::Move, PLACE_TIP, format!("{id}-head-place"), move |w, at| place_menu(w, k, at)))
            .child(act_btn(w, Lucide::EyeOff, hide_label(k), format!("{id}-head-close"), move |w, _| hide(w, k)))
    } else {
        buttons.child(act_btn(w, Lucide::SquareSplitHorizontal, "Back to the Bottom View", format!("{}-to-tab", id_of(k)), move |w, _| move_to(w, k, MoveTo::First)))
    };
    h.child(buttons)
}

/// The Terminal's tab says where the lines it causes show: its tooltip (on hover and keyboard focus),
/// read by screen readers after its name.
fn terminal_tip(w: Ws, t: View) -> View {
    let said = move || SharedString::from(format!("Lines it causes in {} show in the view above", crate::spaces::show::space_name(w)));
    t.accessibility_description(said).tooltip(crate::kit::overlay::tip_wrapped(said))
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

/// At the top edge of the Bottom View, shown or not: why the group just asked for (⌃`) is not there. It takes no room.
pub fn absent_note(w: Ws) -> View {
    let (me, absent) = (element_ref(), w.bottom.absent());
    // Its own line of the column, so it is right where the group would open.
    view().flex_none().h(px(0.0)).element_ref(&me).child(when(move || absent.get().is_some(), move || {
        let said = absent.get_untracked().map(absent_text).unwrap_or_default();
        crate::kit::overlay::note_at(&me, nsh_core::overlay::Placement::Top, nsh_core::overlay::Align::Start, "bv-absent", said, None, move || absent.set(None))
    }))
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
                                return v.child(head(w, k)).child(body(w, k));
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
