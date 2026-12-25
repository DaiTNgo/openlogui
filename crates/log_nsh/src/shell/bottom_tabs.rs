//! The tab rows of the Bottom View: a column's (`tab_row`) and the head of a group's own window (`head`). Every tab of a
//! column is a grip that drags its group; a group left folds to its name; what a row scrolls to is `tab_strip.rs`.

use super::tab_strip::{Drawn, Edges, NoDrag, Shield, TabStrip, changed};
use crate::bottom::{
    FpTab, KINDS, MoveTo, Slot, active, drop_lift, focus_part, hide, id_of, idx, lift, measure_soon, move_to, name_of, open_in, open_on, place_items, presence, slot,
};
use crate::kit::colors;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::marks::LIST_NAME_MAX;
use crate::marks::actions::{can_tidy, cancel_rename, close_list, close_other_lists, close_unused_lists, commit_rename, list_name, list_rows, new_list, open_list, select_list, start_rename};
use crate::ws::*;
use nsh_base::theme;
use nsh_core::element::desktop::{MenuItem, popup_menu_at};
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;
use std::rc::Rc;

/// The name on list `n`'s tab: its name, or the field while it is renamed.
fn list_label(w: Ws, n: u32, open: bool, lit: impl Fn() -> bool + Copy + 'static) -> View {
    let id = list_id(n);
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

/// Hides group `k` from its own head; a group with a Command says its Shortcut.
fn hide_btn(w: Ws, k: FpTab, id: String) -> View {
    let b = ibtn(Lucide::EyeOff, hide_label(k), id);
    let b = match k {
        FpTab::Terminal => b.command(w.palette.keymap(), log_core::keymap::Command::ToggleTerminal),
        FpTab::Inspector => b.command(w.palette.keymap(), log_core::keymap::Command::ToggleInspector),
        _ => b,
    };
    b.on_press(move || hide(w, k))
}

fn list_menu(w: Ws, n: u32, at: Point<Points>) {
    let one = w.marks.lists().with_untracked(|v| v.len() < 2);
    let mut items = vec![MenuItem::new("Rename…").on_select(move || start_rename(w, n)), MenuItem::separator()];
    items.extend(place_items(w, FpTab::Bookmarks, move || select_list(w, n)));
    items.push(MenuItem::separator());
    items.push(MenuItem::new("Close list").disabled(one).on_select(move || {
        close_list(w, n);
    }));
    items.push(MenuItem::new("Close other lists").disabled(one).on_select(move || {
        close_other_lists(w, n);
    }));
    items.push(MenuItem::new("Close unused lists").disabled(!can_tidy(w)).on_select(move || {
        close_unused_lists(w);
    }));
    let _ = popup_menu_at(items, at);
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
pub(super) fn drag_preview(k: FpTab) -> View {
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

fn new_focus_btn(w: Ws) -> View {
    ibtn(Lucide::Plus, "New Focus Tab", "new-focus-tab").command(w.palette.keymap(), log_core::keymap::Command::NewFocusTab).on_press(move || crate::focus::tabs::new_tab(w))
}

fn new_list_btn(w: Ws) -> View {
    act_btn(w, Lucide::Plus, "New Bookmarks", "new-bookmarks".into(), |w, _| new_list(w))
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
                .child(new_focus_btn(w))
                // Its other actions are in the tab's right-click menu.
                .child(ibtn(Lucide::Copy, "Copy the lines of this Focus Tab", "fp-copy").command(w.palette.keymap(), log_core::keymap::Command::CopyFocusLines).on_press(move || crate::focus::tabs::copy_lines(w)));
        }
        FpTab::Bookmarks => {
            // Export is always there (dimmed and inert while the list is
            // empty), so the list filling or emptying never moves the row.
            let some = move || !crate::marks::actions::bookmarks(w).is_empty();
            let export = ibtn(Lucide::FileOutput, "Export…", "bm-export").disabled(move || !some()).on_press_at(move |_| crate::marks::actions::export_bookmarks(w));
            v = v.child(new_list_btn(w)).child(view().flex_row().flex_shrink_0().test_id("bm-actions").child(export));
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
fn ground() -> View {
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
    let inner = inner.on_layout(move |b: &Bounds<Points>| on_all.set_content(b.size.width.0));
    let at = strip.scroll_ref();
    let tabs = scroll()
        .horizontal()
        .scrollbar(false)
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .test_id(&format!("bv-strip-{}", id_of(k)))
        .element_ref(&at)
        .on_layout(move |b: &Bounds<Points>| on_view.set_view(b.size.width.0))
        .on_scroll(move |e: &ScrollEvent| on_scroll.edges.set_offset(e.offset.x.0))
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
    box_frame(w, k)
        .flex_shrink(1.0)
        .min_w(move || px(least.box_least()))
        // Wider or narrower with no change of layout: a drop is weighed against the boxes as they are.
        .on_layout(move |b: &Bounds<Points>| {
            if changed(&width, b.size.width.0) {
                measure_soon(w);
            }
        })
        .child(view().flex_shrink(1.0).min_w(px(0.0)).h_full().relative().child(tabs).child(fades(&strip.edges)))
        .child(tail)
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

/// The menu of all the tabs of group `k`, in their order, the open one ticked: a list with its count of
/// Bookmarks in this Log Space, a Focus Tab with its Focus Find. `own`: from the group's own window, where a pick
/// leaves the Bottom View as it is.
fn all_menu(w: Ws, k: FpTab, own: bool, at: Point<Points>) {
    let picked_here = move || {
        focus_part(w, k);
        w.bottom.reveal(k);
    };
    let items: Vec<MenuItem> = untracked(|| match k {
        FpTab::Focus => crate::focus::tabs::tab_rows(w).into_iter().enumerate().map(|(i, t)| {
            MenuItem::new(if t.find.is_empty() { t.name } else { format!("{}   {}", t.name, t.find) }).checked(t.open).on_select(move || {
                if own {
                    crate::focus::tabs::switch_tab(w, i);
                    picked_here();
                } else {
                    crate::focus::tabs::open_tab(w, i);
                }
            })
        }).collect(),
        FpTab::Bookmarks => list_rows(w).into_iter().map(|l| {
            MenuItem::new(format!("{}   {}", l.name, fmt_count(l.bookmarks))).checked(l.open).on_select(move || {
                if own {
                    select_list(w, l.n);
                    picked_here();
                } else {
                    open_list(w, l.n);
                }
            })
        }).collect(),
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
fn name_tab(w: Ws, k: FpTab, open: bool, lit: impl Fn() -> bool + Copy + 'static, strip: &TabStrip, shield: Shield) -> View {
    let t = tab(ui(name_of(k)), format!("bv-tab-{}", id_of(k)), open, lit, strip, None)
        .label(move || SharedString::from(tip_of(w, k)))
        .on_press(move |e: &PressEvent| {
            if !open {
                shield.raise(e);
            }
            open_on(w, k);
        })
        .on_context_menu(move |e: &ContextMenuEvent| place_menu(w, k, e.page_position));
    let t = match k {
        FpTab::Terminal => terminal_tip(w, t),
        FpTab::Focus | FpTab::Inspector => t.tooltip(crate::kit::overlay::tip_wrapped(move || SharedString::from(tip_of(w, k)))),
        FpTab::Bookmarks => t.tooltip(crate::kit::overlay::tip_wrapped(move || SharedString::from(w.palette.named(&tip_of(w, k), log_core::keymap::Command::ShowBookmarks)))),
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
fn tab(label: Text, id: String, open: bool, lit: impl Fn() -> bool + Copy + 'static, strip: &TabStrip, close: Close) -> View {
    tab_of(tab_text(label, open, lit), id, open, lit, strip, close)
}

fn focus_id(number: u32) -> String {
    format!("focus-tab-{number}")
}

fn list_id(n: u32) -> String {
    if n == 1 { "fp-bookmarks".to_string() } else { format!("fp-bookmarks-{n}") }
}

/// The × of the Bookmarks list `n` of `lists`: none while it is alone.
fn list_close(w: Ws, lists: &[u32], n: u32) -> Close {
    Some((lists.len() > 1).then(|| (format!("bm-list-{n}-close"), Box::new(move || {
        close_list(w, n);
    }) as Box<dyn Fn()>)))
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
/// it (`TabStrip::over`), its room kept while hidden (see [`Close`]); a middle click closes it too.
fn tab_of(label: impl IntoElement + 'static, id: String, open: bool, lit: impl Fn() -> bool + Copy + 'static, strip: &TabStrip, close: Close) -> View {
    let over = strip.over;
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
    // shade darker under the pointer (lighter on a dark Theme), square like the tab. Either is darker still while pressed.
    let ground = if open { theme().background } else { theme().sidebar };
    t = if open { t.bg(ground).mb(px(-1.0)) } else { t.hover(move |s| s.bg(colors::hovered(ground))) }; // token-ok: -1 lays the open tab over the strip's 1 pt line
    t = t.active(move |s| s.bg(colors::pressed(ground))).focus_visible(focus_ring_inside);
    if let Some((cid, f)) = close {
        // Its room is kept while hidden: the pointer coming on never shifts the row.
        let f = Rc::new(f);
        let middle = f.clone();
        t = crate::shell::tab_bar::middle_closes(t, move || middle());
        t = t.child(view().absolute().right_1p5().top(px(0.0)).bottom(px(0.0)).w(px(size::BADGE_H)).justify_center().child(when(move || over.with(|o| o.as_ref() == Some(&over_id)), move || {
            let f = f.clone();
            crate::shell::tab_bar::close_box("Close tab", cid.clone(), None, move || f()).drag_value(DragValue::new(NoDrag))
        })));
    }
    t
}

/// Focus Tab `i` of the row's `numbers`: its name, a funnel
/// while its Find Filter narrows it, and × on hover while there are two or
/// more (no key closes a Focus Tab: ⌘W is the Log Space's tab).
fn focus_tab(w: Ws, i: usize, numbers: &[u32], open: bool, lit: impl Fn() -> bool + Copy + 'static, strip: &TabStrip) -> View {
    let number = numbers[i];
    let funnel = when(move || crate::focus::tabs::narrows(w, i), move || {
        view().label("Find Filter is on").test_id(&format!("focus-tab-{number}-funnel")).child(icon(Lucide::Funnel, size::ICON_XS).text_color(theme().primary))
    });
    let close: Close = Some((numbers.len() > 1).then(|| (format!("focus-tab-{number}-close"), Box::new(move || crate::focus::tabs::close_tab(w, i)) as Box<dyn Fn()>)));
    let name = tab_text(ui(crate::focus::tabs::tab_name(number)), open, lit);
    tab_of(view().flex_row().items_center().gap_1().min_w(px(0.0)).child(name).child(funnel), focus_id(number), open, lit, strip, close)
}

/// The numbers of the Focus Tabs: what a row draws of them. A memo, so their Finds and a Live Log Space, which
/// write the tabs often, do not draw a row anew.
fn focus_numbers(w: Ws) -> Memo<Vec<u32>> {
    computed(move || w.fp.tabs().with(|v| v.iter().map(|t| t.number).collect()))
}

/// Where the tabs of an open group are.
#[derive(Clone, Copy)]
enum Place {
    /// In a column's tab row, under its shield: each is a grip of its group.
    Column(Shield),
    /// In the group's own window: the Bottom View stays as it is.
    Window,
}

impl Place {
    /// Tab `id` of group `k` is pressed by `e`.
    fn pressed(self, w: Ws, k: FpTab, strip: &TabStrip, id: &str, e: &PressEvent) {
        match self {
            Place::Column(shield) if strip.cuts(id) => shield.raise(e),
            Place::Column(_) => {}
            Place::Window => focus_part(w, k),
        }
    }
}

/// What a row draws of the open group `k` (tracked): its tabs and the open one. Only its own: a row is not drawn
/// anew when a folded group's tabs change, so a press on its buttons is never dropped half way.
fn drawn_of(w: Ws, k: FpTab, focus_numbers: Memo<Vec<u32>>) -> Drawn {
    match k {
        FpTab::Focus => {
            let (tabs, active) = (focus_numbers.get(), w.fp.active().get());
            Drawn { group: k, open: tabs.get(active).copied().unwrap_or(0), tabs }
        }
        FpTab::Bookmarks => Drawn { group: k, open: w.marks.list().get(), tabs: w.marks.lists().get() },
        FpTab::Terminal | FpTab::Inspector | FpTab::Otel | FpTab::Patterns => Drawn { group: k, open: 0, tabs: Vec::new() },
    }
}

/// The tabs of the open group `d`.
fn group_tabs(w: Ws, d: &Drawn, lit: impl Fn() -> bool + Copy + 'static, strip: &TabStrip, place: Place) -> Vec<View> {
    match d.group {
        FpTab::Focus => focus_tabs(w, d, lit, strip, place),
        FpTab::Bookmarks => list_tabs(w, d, lit, strip, place),
        FpTab::Terminal | FpTab::Inspector | FpTab::Otel | FpTab::Patterns => vec![lone_tab(w, d.group, lit, strip, place)],
    }
}

fn focus_tabs(w: Ws, d: &Drawn, lit: impl Fn() -> bool + Copy + 'static, strip: &TabStrip, place: Place) -> Vec<View> {
    let k = FpTab::Focus;
    let one = |(i, &number): (usize, &u32)| {
        let (id, open) = (focus_id(number), number == d.open);
        let (of, pressed) = (strip.clone(), id.clone());
        let t = focus_tab(w, i, &d.tabs, open, lit, strip).on_press(move |e: &PressEvent| {
            place.pressed(w, k, &of, &pressed, e);
            match place {
                Place::Column(_) => crate::focus::tabs::open_tab(w, i),
                Place::Window => crate::focus::tabs::switch_tab(w, i),
            }
        });
        let t = match place {
            Place::Column(_) => grip(w, k, t
                .label("Focus Tab — the lines passing Filter and Search, looked through with its own Find")
                .on_context_menu(move |e: &ContextMenuEvent| crate::focus::tabs::tab_menu(w, i, e.page_position))),
            Place::Window => t,
        };
        strip.tab(t, id, open)
    };
    d.tabs.iter().enumerate().map(one).collect()
}

fn list_tabs(w: Ws, d: &Drawn, lit: impl Fn() -> bool + Copy + 'static, strip: &TabStrip, place: Place) -> Vec<View> {
    let k = FpTab::Bookmarks;
    let one = |&n: &u32| {
        let (id, open) = (list_id(n), n == d.open);
        let (of, pressed) = (strip.clone(), id.clone());
        let t = tab_of(list_label(w, n, open, lit), id.clone(), open, lit, strip, list_close(w, &d.tabs, n))
            .on_press(move |e: &PressEvent| {
                place.pressed(w, k, &of, &pressed, e);
                press_list(w, n, e, || match place {
                    Place::Column(_) => open_list(w, n),
                    Place::Window => select_list(w, n),
                });
            })
            .on_context_menu(move |e: &ContextMenuEvent| list_menu(w, n, e.page_position));
        let t = match place {
            Place::Column(_) => grip(w, k, t.label("Bookmarks — lines kept by hand, with a note")),
            Place::Window => t,
        };
        strip.tab(t, id, open)
    };
    d.tabs.iter().map(one).collect()
}

/// The one tab of a group that has no more: its name.
fn lone_tab(w: Ws, k: FpTab, lit: impl Fn() -> bool + Copy + 'static, strip: &TabStrip, place: Place) -> View {
    let (id, t) = match place {
        Place::Column(shield) => (format!("bv-tab-{}", id_of(k)), name_tab(w, k, true, lit, strip, shield)),
        Place::Window => {
            let id = format!("{}-name", id_of(k));
            let t = tab(ui(name_of(k)), id.clone(), true, lit, strip, None).on_press(move || {
                focus_part(w, k);
                if k == FpTab::Terminal {
                    crate::live::console::focus(w);
                }
            });
            (id, if k == FpTab::Terminal { terminal_tip(w, t) } else { t })
        }
    };
    strip.tab(t, id, true)
}

/// The open tab of `strip` comes into sight when that is asked of a group it shows (`mine`): opened again, it may have
/// been scrolled away.
fn reveals_when_asked(w: Ws, strip: &TabStrip, mine: impl Fn(FpTab) -> bool + 'static) {
    let sight = strip.sight.clone();
    effect(move || {
        let (_, k) = w.bottom.revealed().get();
        if untracked(|| mine(k)) {
            sight.reveal_soon();
        }
    });
}

/// The tab row of column `c`: the box of its open group with its tabs and
/// buttons, a box with the name only for each other group there (a group left folds);
/// in the first column drawn, then a chip for each group away in a window of its own.
/// What does not fit scrolls sideways.
pub(super) fn tab_row(w: Ws, c: usize, first: bool) -> View {
    // The lit part is read by each tab where it is drawn: a press that
    // changes it must not draw the row anew and drop the tab being pressed.
    let lit_part = computed(move || active(w));
    // The open group of this column alone: another column's changes nothing here.
    let open_here = computed(move || open_in(w, c));
    let numbers = focus_numbers(w);
    let strip = TabStrip::new(ALL_W);
    let shield = Shield::new(w, c);
    reveals_when_asked(w, &strip, move |k| slot(w, k).col() == Some(c));
    let drawn = strip.clone();
    let row = dynamic(move || {
        let strip = &drawn;
        let _ = w.bottom.arrangement().get();
        let l = w.bottom.layout().get_untracked();
        let open = open_here.get();
        let shows = w.focus_open.get();
        let d = drawn_of(w, open, numbers);
        let pres = presence(w);
        strip.draw(d.clone());
        untracked(|| {
            let row_least = strip.clone();
            let mut v = view()
                .flex_row()
                .items_end()
                .gap(px(ROW_GAP))
                .h_full()
                .flex_shrink_0()
                .w(relative(1.0))
                // Narrower than its folded boxes and the least of the open one, the row scrolls.
                .min_w(move || px(row_least.row_least()));
            for k in l.column(c) {
                if !pres[idx(k)] {
                    continue;
                }
                let in_group = shows && k == open;
                // Its open tab's name is dark only while it is the part the user works in.
                let lit = move || in_group && lit_part.get() == Some(k);
                if !in_group {
                    let boxes = strip.clone();
                    let folded = box_frame(w, k).flex_shrink_0().child(name_tab(w, k, false, lit, strip, shield));
                    v = v.child(folded.on_layout(move |b: &Bounds<Points>| boxes.set_box(idx(k), b.size.width.0 + ROW_GAP)).element_ref(&w.bottom.group_ref(k)));
                    continue;
                }
                let group = group_tabs(w, &d, lit, strip, Place::Column(shield));
                let r = w.bottom.group_ref(k);
                strip.sight.set_outer(r);
                v = v.child(group_box(w, k, group, strip, Some(Rc::new(move || actions(w, k))), move || lit_part.get() == Some(k), move |at| all_menu(w, k, false, at)).element_ref(&r));
            }
            if first {
                for (i, k) in l.order.into_iter().enumerate() {
                    if l.slot(k) == Slot::Window && pres[idx(k)] {
                        let boxes = strip.clone();
                        v = v.child(
                            btn(format!("{} · own window", name_of(k)), format!("bv-chip-{}", id_of(k)))
                                .size(BtnSize::Small)
                                .icon(Lucide::AppWindow)
                                .name("In a window of its own — click to bring it back")
                                .on_press(move || move_to(w, k, MoveTo::First))
                                .self_center()
                                .flex_shrink_0()
                                .mt(px(-sp::XS))
                                .on_layout(move |b: &Bounds<Points>| boxes.set_box(KINDS.len() + i, b.size.width.0 + ROW_GAP)),
                        );
                    }
                }
            }
            let all = strip.row.clone();
            v.on_layout(move |b: &Bounds<Points>| all.set_content(b.size.width.0))
        })
    });
    let (on_view, on_scroll, sight) = (strip.row.clone(), strip.row.clone(), strip.sight.clone());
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
            on_view.set_view(b.size.width.0);
            if changed(&width, b.size.width.0) {
                sight.reveal_soon();
            }
        })
        .on_scroll(move |e: &ScrollEvent| {
            on_scroll.set_offset(e.offset.x.0);
            // The boxes moved: a drop is weighed against them as they are.
            measure_soon(w);
        })
        .child(row);
    hears_pointer(ground(), &strip)
        .test_id(&format!("bv-tabs-{c}"))
        .element_ref(&w.bottom.bar_ref(c))
        .relative()
        .child(view().flex_1().min_w(px(0.0)).h_full().relative().child(row).child(fades(&strip.row)))
        .child(shield.view())
}

/// The box of group `k` in its own window: its tabs, a press opens one
/// there; × on hover while there are two or more. The Terminal and the
/// Inspector have one tab: their name. The box holds only + (the window's
/// head has the rest); its open tab is always dark.
fn window_tabs(w: Ws, k: FpTab) -> View {
    let lit = move || true;
    let acts: Option<Rc<dyn Fn() -> View>> = match k {
        FpTab::Focus => Some(Rc::new(move || view().flex_row().items_center().px_1().child(new_focus_btn(w)))),
        FpTab::Bookmarks => Some(Rc::new(move || view().flex_row().items_center().px_1().child(new_list_btn(w)))),
        _ => None,
    };
    let numbers = focus_numbers(w);
    let strip = TabStrip::new(ALL_W);
    reveals_when_asked(w, &strip, move |asked| asked == k);
    let drawn = strip.clone();
    let row = dynamic(move || {
        let d = drawn_of(w, k, numbers);
        drawn.draw(d.clone());
        let acts = acts.clone();
        untracked(|| group_box(w, k, group_tabs(w, &d, lit, &drawn, Place::Window), &drawn, acts, lit, move |at| all_menu(w, k, true, at)))
    });
    hears_pointer(view().flex_1().min_w(px(0.0)).h_full().flex_row().items_end(), &strip).child(row)
}

/// `row`, telling `strip` where the pointer is on it. A tab under the pointer by a close may never hear it leave:
/// leaving the row does.
fn hears_pointer(row: View, strip: &TabStrip) -> View {
    let (moved, left) = (strip.clone(), strip.clone());
    row.on_mouse_move(move |e: &MouseEvent| moved.point_at(Some(e.page_position.x.0))).on_mouse_leave(move |_: &MouseEvent| left.point_at(None))
}

/// The head of a part's own window: its box, then the place icon and ×
/// (Inspector, Terminal) or Back to a tab.
pub(super) fn head(w: Ws, k: FpTab) -> View {
    let h = ground().gap_1p5().child(window_tabs(w, k));
    let buttons = view().flex_row().items_center().gap_0p5().self_center().mb(px(-sp::SM));
    let buttons = if matches!(k, FpTab::Inspector | FpTab::Terminal | FpTab::Otel) {
        // The places menu, and × that hides the part.
        let id = id_of(k);
        buttons
            .child(act_btn(w, Lucide::Move, PLACE_TIP, format!("{id}-head-place"), move |w, at| place_menu(w, k, at)))
            .child(hide_btn(w, k, format!("{id}-head-close")))
    } else {
        buttons.child(act_btn(w, Lucide::SquareSplitHorizontal, "Back to the Bottom View", format!("{}-to-tab", id_of(k)), move |w, _| move_to(w, k, MoveTo::First)))
    };
    h.child(buttons)
}

/// The Terminal's tab says where the lines it causes show: its tooltip (on hover and keyboard focus),
/// read by screen readers after its name.
fn terminal_tip(w: Ws, t: View) -> View {
    let said = move || SharedString::from(format!("Lines it causes in {} show in the view above", crate::spaces::show::space_name(w)));
    // The tooltip starts with the tab's name and its Shortcut.
    let tip = move || SharedString::from(format!("{} — {}", w.palette.named("Terminal", log_core::keymap::Command::ToggleTerminal), said()));
    t.accessibility_description(said).tooltip(crate::kit::overlay::tip_wrapped(tip))
}
