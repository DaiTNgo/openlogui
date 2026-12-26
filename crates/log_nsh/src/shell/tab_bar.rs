//! The tab bar: the user's tabs first, those of Log Spaces and File Views
//! (`Ws::tabs`: a Log Space and each of its files shown alone have tabs of
//! their own) and one per page, dragged into any order (`tab_order`); then
//! each Agent Group (ADR-0025): its chip (name, colour, busy mark; a press
//! folds or unfolds it, its menu has Follow agent and Close group) and,
//! unfolded, its Agent Tabs. ✕
//! closes a tab (an Agent Tab's while the pointer is on it), and so does a
//! middle click on it; its Log Space
//! stays in the sidebar. A tab is one of a kind by its Log Space, file and
//! Agent Group (`TabRef`). While an Agent Tab shows, "Apply to my view"
//! sits at the bar's end.
//!
//! Left of each tab's name, one sign at most (live-tab-watch decision 5):
//! the Watch eye of a tab that reads while another shows (with its new
//! ERRORs in red), else the New Lines Sign of a Live tab left whose files
//! changed, else the Live dot of the Live tab shown; without one, the
//! tab's mark.
//!
//! A tab whose files are being read has a loading bar along its bottom edge (`spaces::reads`); the
//! bar under the whole strip is for a read that has no tab yet (a new Log Space).
//!
//! Nothing on the bar changes width on hover, when a group's agent starts
//! or ends a call, or when a tab's sign comes or goes: the × of an Agent
//! Tab, the chip's busy mark and the sign slot keep their room.
//!
//! Native Shell ends a drag when its source is taken out of the tree, so the
//! user's tabs are drawn on their own (`user_tabs`): the status line, a
//! loading percent or an agent at work never draws them again.

use nsh_icon_lucide::Lucide;
use crate::kit::colors;
use crate::spaces::agent_groups::{AgentGroup, GROUPS_MAX, group_colors};
use crate::kit::*;
use nsh_base::{TabElement, tab as base_tab, tabs as base_tabs, theme};
use crate::spaces::entry::{SpaceEntry, TabRef};
use crate::kit::overlay::{tip, tip_live};
use crate::ws::*;
use nsh_core::element::desktop::MenuItem;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use super::tab_drag::{self, Hand, draggable, drop_place};
use super::tab_order::{self, DropAt};
use super::tab_strip::{InSight, NoDrag};
use std::rc::Rc;

/// The widest a tab's name gets before it is cut: a long name truncates
/// instead of widening its tab. One of a kind (only tabs have it).
const TAB_NAME_MAX_W: f32 = 180.0;
/// The widest an Agent Group's name gets on its chip. One of a kind.
const CHIP_NAME_MAX_W: f32 = 140.0;
/// A File View tab's file icon: a little under `size::ICON_SM`, so it is no
/// taller than the 7 pt dot of a Log Space tab next to it. One of a kind.
const TAB_FILE_ICON: f32 = 11.0;
/// The × of a tab: smaller than `size::ICON_XS`, light next to the name. One of a kind.
const TAB_CLOSE_ICON: f32 = 8.0;
/// What the Preview Tab says of itself.
const PREVIEW_TIP: &str = "Preview: the next thing you open from the sidebar takes this tab. Double-click to keep it.";
/// The band of an Agent Group's colour along the top of its chip and
/// Agent Tabs, drawing them together. One of a kind.
const GROUP_BAND_H: f32 = 2.0;

/// The group a tab's box follows: `nsh_base::Tab` around it has the focus and the press, the box has the look.
const TAB: &str = "tab-bar-tab";

/// The Agent Tab the pointer is on, by its View. Made outside the `dynamic` that
/// draws the tabs: drawn anew under a pointer at rest, a tab keeps its ×.
type Over = Signal<Option<ViewId>>;

/// What an Agent Tab has that a user's tab has not.
struct AgentTab {
    /// Its group's colour (its dot and band).
    color: AdaptiveColor,
    over: Over,
    /// The Agent Tab after it in its group: it slides into its place when it closes.
    next: Option<ViewId>,
}

/// The name of a File View of `e`'s file `p`, on its tab and in the title bar.
pub(super) fn file_name(e: &SpaceEntry, p: usize) -> String {
    e.loaded.as_ref().and_then(|sp| sp.files.get(p).map(|f| f.name.clone())).or_else(|| e.names.get(p).cloned()).unwrap_or_default()
}

/// The name of a page, on its tab and in the title bar: a Compare's is its two Runs. Tracked.
pub(super) fn page_name(w: Ws, p: &Page) -> String {
    match p {
        Page::Compare(id) => crate::compare::label(w, *id),
        other => other.label(),
    }
}

/// One of the user's tabs as it is drawn.
#[derive(Clone, PartialEq)]
enum UserTab {
    /// At this place in `Ws::tabs`, its name, and whether it is the Preview Tab.
    Log(usize, TabRef, String, bool),
    /// Its name, and whether it is the Preview Tab.
    Page(Page, String, bool),
}

pub fn tab_bar(w: Ws) -> View {
    let Ws { spaces, tabs, .. } = w;
    // Each tab's name, in `Ws::tabs` order, as a memo: a Live batch writes
    // `spaces` (the counts of its Log Space), not a name, so the tabs are not
    // drawn again for it (signal-placement 07). A File View's tab is its file's name.
    let names = computed(move || {
        tabs.with(|ts| {
            spaces.with(|v| {
                ts.iter()
                    .map(|t| {
                        v.iter()
                            .find(|e| e.id == t.space)
                            .map(|e| match t.part {
                                None => e.name.clone(),
                                Some(p) => file_name(e, p),
                            })
                            .unwrap_or_default()
                    })
                    .collect::<Vec<String>>()
            })
        })
    });
    // The shown tab, a Log Space's or a page's, kept whole in sight of the
    // strip: each time the user shows a tab (`tab_reveal`, `page`) and each
    // time the strip changes width (`tabs_row`). A rebuild of the tabs alone
    // does not move the strip, so a scroll the user made by hand stays until then.
    let sight = InSight::default();
    effect({
        let sight = sight.clone();
        move || {
            w.tab_reveal.get();
            w.page.with(|_| ());
            sight.reveal_soon();
        }
    });
    // A tab is current only while no page shows over it.
    let shown = computed(move || if w.page.with(|p| p.is_some()) { None } else { crate::spaces::show::shown_tab_tracked(w) });
    let users = computed(move || {
        let names = names.get();
        let preview = w.preview.tab().get();
        tabs.with(|ts| {
            drawn_strip(w)
                .into_iter()
                .filter_map(|s| match s {
                    StripTab::Log(..) => tab_order::place_of(ts, &s).map(|i| UserTab::Log(i, ts[i], names.get(i).cloned().unwrap_or_default(), preview.as_ref() == Some(&s))),
                    StripTab::Page(p) => {
                        let name = page_name(w, &p);
                        {
                            let on = preview.as_ref() == Some(&StripTab::Page(p.clone()));
                            Some(UserTab::Page(p, name, on))
                        }
                    }
                })
                .collect::<Vec<_>>()
        })
    });
    // Of the user's tabs only: an agent that goes from one Agent Tab to another does not change it.
    let user_shown = computed(move || shown.get().filter(|&i| tabs.with(|v| v.get(i).is_some_and(|t| t.is_user()))));
    let over: Over = signal(None);
    let hand = tab_drag::hand();
    // The tabs scroll sideways when they are wider than the bar; the status and "Apply to my view" stay put.
    // `Tabs` is the tab list (one stop of the keyboard, arrows/Home/End move between tabs, no indicator); the scroll view around it scrolls it.
    // Sized to its tabs (`flex_none`): the scroll view clips them.
    let (in_users, in_groups, on_width) = (sight.clone(), sight.clone(), sight);
    let list = base_tabs()
        .orientation(Some(nsh_core::geometry::Axis::Horizontal))
        .accessibility_label("Tabs")
        .flex_row()
        .items_stretch()
        .h_full()
        .flex_none()
        .child(dynamic(move || user_tabs(w, users, user_shown, &in_users, hand)))
        .child(dynamic(move || agent_tabs(w, names, shown, &in_groups, over)));
    let strip = scroll().horizontal().scrollbar(false).flex_shrink(1.0).min_w(px(0.0)).h_full().test_id("tabbar-scroll").on_layout(move |b: &Bounds<Points>| on_width.strip_width(b.size.width.0)).child(list);
    let bar = view()
        .relative()
        // A tab under the pointer by a close may never hear it leave: leaving the bar does.
        .on_mouse_leave(move |_: &MouseEvent| over.set(None))
        .h(px(size::text_h(size::TAB_BAR_H)))
        .flex_none()
        .flex_row()
        .items_stretch()
        .bg(theme().muted)
        .border_b(px(1.0))
        .border_color(theme().border)
        .test_id("tabbar");
    // Past the last of the user's tabs (the empty bar, an Agent Group): a drop goes after it.
    drop_place(w, hand, bar, move |_| untracked(|| drawn_strip(w)).pop().map(|last| DropAt { to: last, after: true }))
        .child(view().flex_1().min_w(px(0.0)).flex_row().items_stretch().child(strip).child(dynamic(move || status_note(w))).child(dynamic(move || apply_note(w, shown))))
        .child(dynamic(move || {
            // The tabs being read each have a bar of their own (`reading_bar`).
            let Some(pct) = w.load_pct.get().filter(|_| !crate::spaces::reads::all_on_tabs(w)) else {
                return view().absolute().pointer_events(PointerEvents::None);
            };
            crate::kit::loading_bar("loading-bar", pct, 6, false, "Loading")
        }))
        .child(tab_drag::grabbing(hand))
}

/// The user's tabs, of Log Spaces and pages, in their order. `shown`: the one shown, None while an Agent Tab or a page is. Tracked.
fn user_tabs(w: Ws, users: Memo<Vec<UserTab>>, shown: Memo<Option<usize>>, sight: &InSight, hand: Hand) -> View {
    // Drawn again (a tab opened or closed), the tab dragged is gone, and the drag with it.
    cleanup(move || tab_drag::let_go(hand));
    let (at, page) = (shown.get(), w.page.get());
    // While an Agent Tab shows, `agent_tabs` says where.
    if page.is_some() || w.shown.with_untracked(|v| v.is_user()) {
        sight.clear();
    }
    let mut row = view().flex_row().items_stretch().h_full().flex_none();
    for t in users.get() {
        row = row.child(match t {
            UserTab::Log(i, t, name, preview) => {
                let on = at == Some(i);
                log_tab(w, i, t, name, on, Kind::User(hand, preview), on.then(|| sight.target()))
            }
            UserTab::Page(p, name, preview) => {
                let on = page.as_ref() == Some(&p);
                page_tab(w, p, name, on, (hand, preview), on.then(|| sight.target()))
            }
        });
    }
    row
}

/// The chips of the Agent Groups and their Agent Tabs. Tracked.
fn agent_tabs(w: Ws, names: Memo<Vec<String>>, shown: Memo<Option<usize>>, sight: &InSight, over: Over) -> View {
    let shown = shown.get();
    let groups = w.groups.list().get();
    let colors = group_colors(&crate::kit::tokens::Palette::now());
    let all: Vec<(usize, TabRef)> = w.tabs.get().into_iter().enumerate().filter(|(_, t)| !t.is_user()).collect();
    let names = names.get();
    let name_of = |i: usize| names.get(i).cloned().unwrap_or_default();
    // The reveal target, when one of these shows and is drawn (none while its chip folds it).
    if all.iter().any(|(i, _)| shown == Some(*i)) {
        sight.clear();
    }
    let tab = |i: usize, t: TabRef, agent: AgentTab| {
        let on = shown == Some(i);
        log_tab(w, i, t, name_of(i), on, Kind::Agent(agent), on.then(|| sight.target()))
    };
    let mut row = view().flex_row().items_stretch().h_full().flex_none();
    // Each Agent Group: its chip, then its Agent Tabs unless folded.
    for g in &groups {
        let color = colors[g.color % GROUPS_MAX];
        let mine: Vec<&(usize, TabRef)> = all.iter().filter(|(_, t)| t.group == Some(g.id)).collect();
        // Folded over the tab that shows: the chip stands for it.
        let lit = !g.open && mine.iter().any(|(i, _)| shown == Some(*i));
        row = row.child(group_chip(w, g, mine.len(), color, lit));
        if g.open {
            for (at, (i, t)) in mine.iter().enumerate() {
                row = row.child(tab(*i, *t, AgentTab { color: AdaptiveColor::from(rgb(color)), over, next: mine.get(at + 1).map(|(_, t)| t.view) }));
            }
        }
    }
    // An Agent Tab whose group is not in the table (made without one, as a test does): no chip.
    for (i, t) in all.iter().filter(|(_, t)| t.group.is_some_and(|g| !groups.iter().any(|x| x.id == g))) {
        row = row.child(tab(*i, *t, AgentTab { color: theme().ghost(), over, next: None }));
    }
    row
}

/// The status line after the tabs, with a loading percent. Tracked.
fn status_note(w: Ws) -> View {
    let msg = w.status.get();
    let loading = w.load_pct.get();
    let says = !msg.is_empty() && msg != "No Log Space";
    if !says && loading.is_none() {
        return view().flex_none();
    }
    let mut slot = view().flex_none().flex_row().items_center().gap_1p5().px_3();
    if loading.is_some() {
        slot = slot.child(dot(theme().primary, size::DOT_SM));
    }
    if says {
        slot = slot.child(
            ui(msg.clone())
                .text_xs()
                .text_color(if loading.is_some() { theme().muted_foreground } else { theme().faint() })
                .test_id("tabbar-status"),
        );
    }
    if let Some(pct) = loading.filter(|&p| p > 0 && !msg.ends_with('%')) {
        slot = slot.child(mono(format!("{pct}%")).text_xs().text_color(theme().primary));
    }
    slot
}

/// "Apply to my view" at the bar's end while an Agent Tab shows: its view can go to the user's tab. Tracked.
fn apply_note(w: Ws, shown: Memo<Option<usize>>) -> View {
    let Some(view_id) = shown.get().and_then(|i| w.tabs.with(|v| v.get(i).copied())).filter(|t| !t.is_user()).map(|t| t.view) else {
        return view().flex_none();
    };
    view().flex_grow(1.0).flex_shrink_0().flex_row().justify_end().child(
        view().flex_none().flex_row().items_center().px_2().tooltip(tip("Copy this Agent Tab's Filter, Time Range, Search and columns to your tab of this Log Space")).child(link_btn("Apply to my view", "apply-to-my-view").on_press(move || crate::view::agent_groups::apply_to_my_view(w, view_id))),
    )
}

/// The box every tab is drawn in (`on`: it shows). `reveal`: brings it into sight.
fn tab_box(on: bool, key: &str, reveal: Option<ElementRef>) -> View {
    let ground = if on { theme().background } else { theme().muted };
    let tab = view()
        .flex_row()
        .items_center()
        .gap_1p5()
        .pl_3()
        .pr_2()
        .flex_none()
        .relative()
        .bg(ground)
        .group_active_named(TAB, move |s| s.bg(colors::pressed(ground)))
        .group_focus_visible_named(TAB, focus_ring_inside)
        .border_r(px(1.0))
        .border_color(theme().border)
        .test_id(&format!("tab-{key}"));
    match reveal {
        Some(r) => tab.element_ref(&r),
        None => tab,
    }
}

/// The colour of a tab's name and of its sign.
fn tab_ink(on: bool) -> AdaptiveColor {
    if on { theme().foreground } else { theme().muted_foreground }
}

/// A tab's name, cut when it is long.
fn tab_name(name: &str, on: bool) -> Text {
    ui(name.to_string()).max_w(px(TAB_NAME_MAX_W)).truncate().text_color(tab_ink(on))
}

/// The tab of page `p` (Settings, a Log Format, a Device, a Terminal Command, a Compare), named `name`, showing (`on`) or not.
fn page_tab(w: Ws, p: Page, name: String, on: bool, (hand, preview): (Hand, bool), reveal: Option<ElementRef>) -> TabElement {
    let (show, key) = (p.clone(), p.test_id());
    let tab = page_box(w, &p, &name, on, preview, reveal);
    // `Tab` carries the press and the selected state; the view inside, the look and test id.
    base_tab()
        .group_named(TAB)
        .selected(on)
        .flex_row()
        .items_stretch()
        .flex_none()
        .on_press(move |_: &()| {
            let me = StripTab::Page(show.clone());
            if pressed_twice(w, &me, PressedOn::Tab) {
                keep_tab(w, &me);
            }
            crate::spaces::agent_groups::follow_off(w);
            crate::ws::show_page(w, show.clone())
        })
        .child(draggable(w, hand, tab, StripTab::Page(p), name, &key))
}

/// The one tab of the window `p` is in: its name, its menu, and the × that closes the tab.
pub(super) fn tab_in_window(w: Ws, p: &Page) -> View {
    page_box(w, p, &page_name(w, p), true, false, None)
}

/// The look, the menu and the × of the tab of page `p`, in the strip or in its window.
fn page_box(w: Ws, p: &Page, name: &str, on: bool, preview: bool, reveal: Option<ElementRef>) -> View {
    let (close, middle, menu, key) = (p.clone(), p.clone(), p.clone(), p.test_id());
    // In its window Close Tab's Shortcut closes the window, not the tab.
    let keys = (!untracked(|| w.windows.has(p))).then(|| w.palette.keymap());
    let mut tab = tab_box(on, &key, reveal).on_context_menu(move |_: &ContextMenuEvent| page_menu(w, &menu));
    // A Compare tab carries the Compare sign.
    if matches!(p, Page::Compare(_)) {
        tab = tab.child(icon(Lucide::GitCompare, size::ICON_SM).text_color(tab_ink(on)));
    }
    if preview {
        tab = tab.label(format!("{name} — preview")).tooltip(tip(PREVIEW_TIP));
    }
    tab = middle_closes(tab, move || crate::shell::page::close_page(w, &middle));
    tab.child(if preview { tab_name(name, on).italic() } else { tab_name(name, on) })
        .child(close_and_ask(w, p, close_box("Close", format!("close-tab-{key}"), keys, move || crate::shell::page::close_page(w, &close)).drag_value(DragValue::new(NoDrag))))
}

/// The × of the tab of `p`, and what is asked there: whether to cut the command a Device's Shell runs, or to delete the Device.
fn close_and_ask(w: Ws, p: &Page, close: View) -> View {
    let Page::Device(name) = p else { return close };
    let me = element_ref();
    let (asked, n) = (name.clone(), name.clone());
    // Delete Device… of the tab's menu asks here: its row in the dock may be out of sight.
    let delete = when(move || w.dev.deleting_tab.with(|x| x.as_deref() == Some(asked.as_str())), move || {
        crate::devices::delete_popover(w, &n, &me, move || w.dev.deleting_tab.set(None))
    });
    view().flex_none().element_ref(&me).child(close).child(crate::devices::ending_at(w, name, crate::devices::EndFrom::Tab, me)).child(delete)
}

/// A tab's × box (`label` for screen readers), always there.
/// `keys`: the tab is one Close Tab closes, and the tooltip says its Shortcut.
pub(super) fn close_box(label: &'static str, id: String, keys: Option<ReadSignal<log_core::keymap::Keymap>>, press: impl Fn() + 'static) -> View {
    let b = ibtn(Lucide::X, label, id).box_size(size::BADGE_H).icon_size(TAB_CLOSE_ICON).icon_color(theme().faint()).in_row();
    match keys {
        Some(keys) => b.command(keys, log_core::keymap::Command::CloseTab),
        None => b.no_tip(),
    }
    .on_press(press)
}

/// `tab` closed by a middle click, as by its ×. Back and forward are not it.
pub(super) fn middle_closes(tab: View, close: impl Fn() + 'static) -> View {
    tab.on_aux_click(move |e: &AuxClickEvent| {
        if e.button == AuxClickButton::Middle {
            close();
        }
    })
}

/// Whose tab [`log_tab`] draws.
enum Kind {
    /// The user's: it can be dragged; whether it is the Preview Tab.
    User(Hand, bool),
    /// An Agent Tab: × only while the pointer is on it, its room kept.
    Agent(AgentTab),
}

/// The tab `t` (at `i` in `Ws::tabs`), named `name`, showing (`on`) or not.
fn log_tab(w: Ws, i: usize, t: TabRef, name: String, on: bool, kind: Kind, reveal: Option<ElementRef>) -> TabElement {
    let (id, part) = (t.space, t.part);
    let key = match (t.group, part) {
        (Some(_), _) => format!("v{}", t.view.0),
        (None, None) => id.to_string(),
        (None, Some(p)) => format!("{id}-{p}"),
    };
    let mark = match &kind {
        Kind::Agent(a) => a.color,
        Kind::User(..) if on => theme().primary,
        Kind::User(..) => theme().ghost(),
    };
    let preview = matches!(kind, Kind::User(_, true));
    let user = matches!(kind, Kind::User(..));
    let mut tab = tab_box(on, &key, reveal).on_context_menu(move |_: &ContextMenuEvent| tab_menu(w, i));
    // One sign at most, in a slot of one size whatever it shows.
    let sign = computed(move || sign_of(w, &t, on));
    tab = tab.child(sign_slot(sign, part, mark, &key)).child(if preview { tab_name(&name, on).italic() } else { tab_name(&name, on) }).child(reading_bar(w, t, &name, &key));
    if preview {
        tab = tab.label(format!("{name} — preview")).tooltip(tip(PREVIEW_TIP));
    }
    // A tab of a Live Log Space says what its sign shows: it reads while
    // another shows (with its new ERRORs), or its files have new lines.
    if w.spaces.with_untracked(|v| v.iter().any(|e| e.id == id && e.kind == crate::spaces::entry::SpaceKind::Live)) {
        let says = name.clone();
        tab = tab.label(move || SharedString::from(tab_says(&says, sign.get())));
    }
    let close_id = format!("close-tab-{key}");
    let close: Rc<dyn Fn()> = match &kind {
        Kind::User(..) => Rc::new(move || crate::view::tabs::close_tab(w, i)),
        // The next tab shows its × at once, so tabs close one after another with the pointer at rest.
        Kind::Agent(a) => {
            let (over, next) = (a.over, a.next);
            Rc::new(move || {
                crate::view::tabs::close_tab(w, i);
                over.set(next);
            })
        }
    };
    let middle = close.clone();
    let inner = match kind {
        Kind::User(hand, _) => draggable(w, hand, tab.child(close_box("Close Tab", close_id, Some(w.palette.keymap()), move || close()).drag_value(DragValue::new(NoDrag))), tab_order::key_of(&t), name, &key),
        Kind::Agent(AgentTab { color, over, .. }) => {
            let me = Some(t.view);
            tab = tab
                .on_mouse_enter(move |_: &MouseEvent| over.set(me))
                .on_mouse_leave(move |_: &MouseEvent| {
                    if over.get_untracked() == me {
                        over.set(None);
                    }
                })
                .child(band(color));
            // × while the pointer is on it; its room is kept, so nothing moves.
            tab.child(view().w(px(size::BADGE_H)).h(px(size::BADGE_H)).flex_none().child(when(
                move || over.get() == me,
                move || {
                    let (close_id, close) = (close_id.clone(), close.clone());
                    close_box("Close Agent Tab", close_id, Some(w.palette.keymap()), move || close())
                },
            )))
        }
    };
    let inner = middle_closes(inner, move || middle());
    // `Tab` carries the press (also reported when an arrow key moves the focus to it) and the
    // selected state; `nsh_base::Tab` forwards no context menu, tooltip, element ref or test id,
    // so the view inside keeps them, with the look.
    base_tab()
        .group_named(TAB)
        .selected(on)
        .flex_row()
        .items_stretch()
        .flex_none()
        .on_press(move |_: &()| {
            let me = tab_order::key_of(&t);
            if user && pressed_twice(w, &me, PressedOn::Tab) {
                keep_tab(w, &me);
            }
            // Back from a page to the tab it covered: keep its line and scroll.
            if crate::spaces::show::shown_tab(w) == Some(i) {
                w.page.set(None);
            } else {
                // The user goes elsewhere: no group leads the window any more.
                crate::spaces::agent_groups::follow_off(w);
                crate::view::tabs::activate_tab(w, i);
            }
        })
        .child(inner)
}

/// The bar along the bottom edge of a tab whose files are being read: it takes no room, and only
/// its value changes as the read goes on.
fn reading_bar(w: Ws, t: TabRef, name: &str, key: &str) -> View {
    let pct = computed(move || crate::spaces::reads::tab_pct(w, &t));
    let reads = computed(move || pct.get().is_some());
    let (id, label) = (format!("tab-loading-{key}"), format!("Loading {name}"));
    view().absolute().top(px(0.0)).left(px(0.0)).right(px(0.0)).bottom(px(0.0)).pointer_events(PointerEvents::None).child(when(
        move || reads.get(),
        move || live_loading_bar(&id, move || pct.get().unwrap_or(0), 6, false, SharedString::from(label.clone())),
    ))
}

/// What a tab's sign slot shows: one sign at most, the first that holds
/// (live-tab-watch decision 5). A Compare tab's sign will come first, once
/// the `compare-runs` change has Compare tabs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sign {
    /// It reads while another tab shows (on Watch, or its Log Space follows
    /// a Remote Command), with the new ERRORs it has not shown.
    Watch(crate::live::Reason, u64),
    /// Its files changed since it was left (the New Lines Sign).
    NewLines,
    /// The tab shown, of a Live Log Space.
    Live,
}

/// The sign of tab `t` (`on`: it shows). Tracked.
fn sign_of(w: Ws, t: &TabRef, on: bool) -> Option<Sign> {
    // compare-runs: `Sign::Compare` for a Compare tab goes here, before Watch.
    if let Some(why) = crate::live::watch_of(w, t) {
        return Some(Sign::Watch(why, crate::live::new_errors(w, t)));
    }
    if !on && crate::live::has_new_lines(w, t.space) {
        return Some(Sign::NewLines);
    }
    if on && crate::live::is_live(w, t.space) {
        return Some(Sign::Live);
    }
    None
}

/// The tooltip of a tab's sign (empty for no sign).
fn sign_says(sign: Option<Sign>) -> String {
    let (says, n) = match sign {
        Some(Sign::Watch(crate::live::Reason::Command, n)) => ("Reads while its tab is open (Remote Command or Browser Console: they have no file to read again)", n),
        Some(Sign::Watch(crate::live::Reason::Terminal, n)) => ("Reads while its tab is open: a command runs in its Log Terminal, and its output has no file to read again", n),
        Some(Sign::Watch(_, n)) => ("On Watch — reads while another tab is shown", n),
        Some(Sign::NewLines) => ("New lines since you left this tab", 0),
        Some(Sign::Live) => ("Live — new lines come in as they are written", 0),
        None => ("", 0),
    };
    if n == 0 { says.to_string() } else { format!("{says} · {}", new_errors_text(n)) }
}

/// What a tab of a Live Log Space named `name` says to a screen reader.
fn tab_says(name: &str, sign: Option<Sign>) -> String {
    match sign {
        Some(Sign::Watch(why, n)) => {
            let how = match why {
                crate::live::Reason::Command => "reads while its tab is open (Remote Command or Browser Console)",
                crate::live::Reason::Terminal => "reads while its tab is open (a command runs in its Log Terminal)",
                _ => "on Watch",
            };
            match n {
                0 => format!("{name} — {how}"),
                n => format!("{name} — {how} · {}", new_errors_text(n)),
            }
        }
        Some(Sign::NewLines) => format!("{name} — new lines since you left this tab"),
        Some(Sign::Live) | None => name.to_string(),
    }
}

/// `3 new ERRORs`.
fn new_errors_text(n: u64) -> String {
    format!("{n} new {}", if n == 1 { "ERROR" } else { "ERRORs" })
}

/// The count on a Watch sign: `99+` past 99.
fn count_text(n: u64) -> String {
    if n > 99 { "99+".to_string() } else { n.to_string() }
}

/// The slot left of a tab's name: its [`Sign`] when it has one, else its
/// mark (`mark`: a dot, or a File View's file icon, of that colour). One
/// size whatever it shows, so the tab never changes width when a sign
/// comes or goes; the Watch sign's count of new ERRORs lies over the eye's
/// corner and takes no room.
fn sign_slot(sign: Memo<Option<Sign>>, part: Option<usize>, mark: AdaptiveColor, key: &str) -> View {
    let key = key.to_string();
    // The slot takes the pointer and says the tooltip, what is drawn in it does not: on Windows a drag ends when
    // the view it began on is taken out, and the sign is drawn again with each new ERROR.
    let says = tip_live(move || SharedString::from(sign_says(sign.get()))).disabled(move || sign.get().is_none());
    view().w(px(size::ICON_SM)).h(px(size::ICON_SM)).flex_none().relative().test_id(&format!("tab-sign-{key}")).tooltip(says).child(dynamic(move || {
        let slot = || view().w(px(size::ICON_SM)).h(px(size::ICON_SM)).flex_none().relative().items_center().justify_center().pointer_events(PointerEvents::None);
        let file = |color: AdaptiveColor| view().flex_none().child(icon(Lucide::File, TAB_FILE_ICON).text_color(color));
        match sign.get() {
            Some(Sign::Watch(_, n)) => {
                let mut v = slot().test_id(&format!("tab-watch-{key}")).child(icon(Lucide::Eye, size::ICON_SM).text_color(theme().primary));
                if n > 0 {
                    v = v.child(
                        view()
                            .absolute()
                            .top(px(-sp::SM))
                            .right(px(-sp::SM))
                            .min_w(px(size::text_h(size::ICON_SM)))
                            .h(px(size::text_h(size::ICON_SM)))
                            .px_0p5()
                            .flex_row()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(theme().destructive)
                            .test_id(&format!("tab-errors-{key}"))
                            .child(ui(count_text(n)).text_xs().line_height(px(size::ICON_SM)).font_weight(FontWeight::SEMIBOLD).text_color(theme().background)),
                    );
                }
                v
            }
            Some(Sign::NewLines) => slot().test_id(&format!("tab-new-lines-{key}")).child(dot(theme().primary, size::DOT)),
            Some(Sign::Live) => slot().test_id(&format!("tab-live-{key}")).child(match part {
                None => dot(theme().ok_dot(), size::DOT),
                Some(_) => file(theme().ok_dot()),
            }),
            None => slot().child(match part {
                None => dot(mark, size::DOT),
                Some(_) => file(mark),
            }),
        }
    }))
}

/// The menu of tab `i`: Watch (a tab of a Live Log Space that follows no
/// Remote Command), then the closing ones and Compare…; an Agent Tab closes alone.
fn tab_menu(w: Ws, i: usize) {
    let Some(t) = w.tabs.with_untracked(|v| v.get(i).copied()) else { return };
    // Where the tab is when an item is picked: another one may have closed or moved meanwhile.
    let on_it = move |act: fn(Ws, usize)| {
        let is_it = |x: &TabRef| (x.space, x.part, x.view) == (t.space, t.part, t.view);
        if let Some(i) = w.tabs.with_untracked(|v| v.iter().position(is_it)) {
            act(w, i);
        }
    };
    let mut items = if t.is_user() { keep_items(w, &tab_order::key_of(&t)) } else { Vec::new() };
    if crate::live::can_watch(w, &t) {
        items.push(MenuItem::new("Watch").checked(t.watch).on_select(move || on_it(crate::live::toggle_watch)));
        items.push(MenuItem::separator());
    }
    // A Live Log Space with a file waiting to reconnect: try at once.
    if crate::live::can_reconnect(w, t.space) {
        let id = t.space;
        items.push(MenuItem::new("Reconnect").on_select(move || crate::live::retry_space(w, id)));
        items.push(MenuItem::separator());
    }
    if t.is_user() {
        items.extend(closing_items(w, tab_order::key_of(&t)));
        items.push(MenuItem::separator());
        items.push(MenuItem::new("Compare…").on_select(move || crate::compare::picker::open(w, Some(t.space))));
    } else {
        items.push(MenuItem::new(w.palette.named("Close Tab", log_core::keymap::Command::CloseTab)).on_select(move || on_it(crate::view::tabs::close_tab)));
    }
    let _ = crate::kit::overlay::native_menu(w.root, items, None);
}

/// The menu of the tab of page `p`: what its row in the dock offers (a Device, a Terminal Command), its window, then the closing ones.
fn page_menu(w: Ws, p: &Page) {
    let inside = untracked(|| w.windows.has(p));
    let mut items = keep_items(w, &StripTab::Page(p.clone()));
    let own = match p {
        Page::Device(n) => crate::devices::menu_items(w, n, w.dev.deleting_tab),
        Page::Command(n) => crate::commands::tab::menu_items(w, n),
        _ => Vec::new(),
    };
    if !own.is_empty() {
        items.extend(own);
        items.push(MenuItem::separator());
    }
    if inside {
        let p = p.clone();
        items.push(MenuItem::new("Back to Tab").on_select(move || back_to_tab(w, &p)));
        items.push(MenuItem::separator());
    } else if super::page_windows::can_move(p) {
        let p = p.clone();
        items.push(MenuItem::new(w.palette.named("Open in New Window", log_core::keymap::Command::MoveTabToWindow)).on_select(move || super::page_windows::open(w, &p)));
        items.push(MenuItem::separator());
    }
    let mut closing = closing_items(w, StripTab::Page(p.clone()));
    // The other tabs are not here.
    closing.truncate(if inside { 1 } else { closing.len() });
    items.extend(closing);
    let _ = crate::kit::overlay::native_menu(w.root, items, None);
}

/// Keep Tab on the Preview Tab, then a line; else none.
fn keep_items(w: Ws, t: &StripTab) -> Vec<MenuItem> {
    if w.preview.tab().with_untracked(|p| p.as_ref() != Some(t)) {
        return Vec::new();
    }
    let t = t.clone();
    vec![MenuItem::new("Keep Tab").on_select(move || keep_tab(w, &t)), MenuItem::separator()]
}

/// Close Tab, Close Other Tabs, Close All Tabs, on the user's tab `t`.
fn closing_items(w: Ws, t: StripTab) -> Vec<MenuItem> {
    let keep = t.clone();
    vec![
        MenuItem::new(w.palette.named("Close Tab", log_core::keymap::Command::CloseTab)).on_select(move || match &t {
            StripTab::Page(p) => crate::shell::page::close_page(w, p),
            log => {
                if let Some(i) = w.tabs.with_untracked(|v| tab_order::place_of(v, log)) {
                    crate::view::tabs::close_tab(w, i);
                }
            }
        }),
        MenuItem::new(w.palette.named("Close Other Tabs", log_core::keymap::Command::CloseOtherTabs)).on_select(move || super::close_many::close_others(w, &keep)),
        MenuItem::new("Close All Tabs").on_select(move || super::close_many::close_all(w)),
    ]
}

/// The band of an Agent Group's colour along the top of its chip or tab.
fn band(color: AdaptiveColor) -> View {
    view().absolute().top(px(0.0)).left(px(0.0)).right(px(0.0)).h(px(GROUP_BAND_H)).bg(color)
}

/// The chip of group `g` (with `count` Agent Tabs) in its colour: a press
/// folds or unfolds it, ⋯ or a right-click opens its menu. `lit`: folded
/// over the tab that shows. Its busy mark keeps its room, idle or not.
fn group_chip(w: Ws, g: &AgentGroup, count: usize, color: u32, lit: bool) -> View {
    let (id, n) = (g.id, g.id.0);
    let busy = g.busy > 0;
    let ground = if lit { theme().background } else { theme().muted };
    let says = format!("Agent Group {} · {} · {}", g.name, plural(count, "Agent Tab"), if busy { "working" } else { "idle" });
    view()
        .flex_row()
        .items_center()
        .gap_1p5()
        .pl_2p5()
        .pr_1()
        .flex_none()
        .relative()
        .bg(ground)
        .hover(move |s| s.bg(colors::hovered(ground)))
        .active(move |s| s.bg(colors::pressed(ground)))
        .focus_visible(focus_ring_inside)
        .border_r(px(1.0))
        .border_color(theme().border)
        .label(says.clone())
        .tooltip(tip(says))
        .test_id(&format!("group-{n}"))
        .on_press(move || crate::spaces::agent_groups::flip_group_open(w, id))
        .on_context_menu(move |_: &ContextMenuEvent| group_menu(w, id))
        .child(band(AdaptiveColor::from(rgb(color))))
        .child(icon(if g.open { Lucide::ChevronDown } else { Lucide::ChevronRight }, size::ICON_XS).text_color(theme().muted_foreground))
        .child(view().flex_none().child(icon(Lucide::Sparkles, size::ICON_SM).text_color(rgb(color))))
        .child(ui(g.name.clone()).max_w(px(CHIP_NAME_MAX_W)).truncate().text_color(theme().fg_2()))
        .child(busy_mark(n, busy, color))
        .child(
            more_btn("Agent Group menu", format!("group-menu-{n}")).box_size(size::BADGE_H).in_row().on_press(move || group_menu(w, id)),
        )
}

/// The chip's busy mark, always the same box: a dot of the group's colour
/// while a call of its agent runs, an empty ring while it is idle.
fn busy_mark(n: u32, busy: bool, color: u32) -> View {
    if busy {
        return dot(rgb(color), size::DOT).label("Working").test_id(&format!("group-{n}-busy"));
    }
    view().w(px(size::DOT)).h(px(size::DOT)).flex_none().rounded_full().border(px(1.0)).border_color(theme().ghost()).label("Idle").test_id(&format!("group-{n}-idle"))
}

/// The chip's menu: Follow agent (ticked while on), Close group.
fn group_menu(w: Ws, id: crate::ws::GroupId) {
    let Some(g) = crate::spaces::agent_groups::group(w, id) else { return };
    let follow = g.follow;
    let items = vec![MenuItem::new("Follow agent").checked(follow).on_select(move || crate::spaces::agent_groups::set_follow(w, id, !follow)), MenuItem::separator(), MenuItem::new("Close group").on_select(move || crate::view::agent_groups::close_group(w, id))];
    let _ = crate::kit::overlay::native_menu(w.root, items, None);
}
