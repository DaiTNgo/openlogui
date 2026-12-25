//! The tab bar: the tabs of Log Spaces and File Views (`Ws::tabs`: a Log
//! Space and each of its files shown alone have tabs of their own), the
//! user's first, then each Agent Group (ADR-0025): its chip (name, colour,
//! busy mark; a press folds or unfolds it, its menu has Follow agent and
//! Close group) and, unfolded, its Agent Tabs; then one tab per page. ✕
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
//! Nothing on the bar changes width on hover, when a group's agent starts
//! or ends a call, or when a tab's sign comes or goes: the × of an Agent
//! Tab, the chip's busy mark and the sign slot keep their room.

use nsh_icon_lucide::Lucide;
use crate::kit::colors;
use crate::spaces::agent_groups::{AgentGroup, GROUPS_MAX, group_colors};
use crate::kit::*;
use nsh_base::{TabElement, tab as base_tab, tabs as base_tabs, theme};
use crate::spaces::entry::TabRef;
use crate::kit::overlay::tip;
use crate::ws::*;
use nsh_core::element::desktop::{MenuItem, popup_menu};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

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
/// The band of an Agent Group's colour along the top of its chip and
/// Agent Tabs, drawing them together. One of a kind.
const GROUP_BAND_H: f32 = 2.0;

/// Keeps the shown tab in sight of the tab strip.
#[derive(Clone, Default)]
struct InSight {
    /// The shown tab, when it is drawn.
    tab: Rc<RefCell<Option<nsh_core::element::ElementRef>>>,
    /// The strip's width when it was last laid out.
    width: Rc<Cell<f32>>,
}

impl InSight {
    /// A ref for the shown tab, being drawn now.
    fn target(&self) -> nsh_core::element::ElementRef {
        let r = element_ref();
        *self.tab.borrow_mut() = Some(r.clone());
        r
    }

    /// Scrolls the strip to the shown tab on the next tick, once the tabs
    /// are drawn again with the new shown tab.
    fn reveal_soon(&self) {
        let tab = self.tab.clone();
        set_timeout(Duration::from_millis(16), move || {
            if let Some(r) = tab.borrow().as_ref() {
                r.reveal(nsh_core::RevealOptions::default().horizontal(nsh_core::ScrollAlignment::Nearest).vertical(nsh_core::ScrollAlignment::Nearest).animated(false));
            }
        });
    }

    /// The strip was laid out `width` wide. A new width (a dock, the window,
    /// the status note beside it) can cut the shown tab off: back to it.
    fn strip_width(&self, width: f32) {
        if (self.width.replace(width) - width).abs() > 0.5 {
            self.reveal_soon();
        }
    }
}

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
                                Some(p) => e.loaded.as_ref().and_then(|sp| sp.files.get(p).map(|f| f.name.clone())).or_else(|| e.names.get(p).cloned()).unwrap_or_default(),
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
    let over: Over = signal(None);
    view()
        .relative()
        // A tab under the pointer by a close may never hear it leave: leaving the bar does.
        .on_mouse_leave(move |_: &MouseEvent| over.set(None))
        .h(px(size::TAB_BAR_H))
        .flex_none()
        .flex_row()
        .items_stretch()
        .bg(theme().muted)
        .border_b(px(1.0))
        .border_color(theme().border)
        .test_id("tabbar")
        .child(dynamic(move || tabs_row(w, names, &sight, over)))
        .child(dynamic(move || {
            let Some(pct) = w.load_pct.get() else {
                return view().absolute().pointer_events(PointerEvents::None);
            };
            crate::kit::loading_bar("loading-bar", pct, 6, false, "Loading")
        }))
}

/// The tabs, the chips, the pages' tabs and the status note, then (an
/// Agent Tab showing) "Apply to my view" at the end. Tracked.
fn tabs_row(w: Ws, names: Memo<Vec<String>>, sight: &InSight, over: Over) -> View {
    let Ws { tabs, status, .. } = w;
    // A tab is current only while no page shows over it.
    let shown = if w.page.with(|p| p.is_some()) { None } else { crate::spaces::show::shown_tab_tracked(w) };
    let groups = w.groups.list().get();
    let colors = group_colors(&crate::kit::tokens::Palette::now());
    let all: Vec<(usize, TabRef)> = tabs.get().into_iter().enumerate().collect();
    let names = names.get();
    let name_of = |i: usize| names.get(i).cloned().unwrap_or_default();
    // The reveal target of the shown tab, when it is drawn (none while its chip folds it).
    *sight.tab.borrow_mut() = None;
    let reveal_for = |i: usize| -> Option<nsh_core::element::ElementRef> {
        if shown != Some(i) {
            return None;
        }
        Some(sight.target())
    };
    // Sized to its tabs (`flex_none`): the scroll view around it clips and scrolls them.
    let mut row = view().flex_row().items_stretch().h_full().flex_none();
    // The user's tabs.
    for (i, t) in all.iter().filter(|(_, t)| t.is_user()) {
        row = row.child(log_tab(w, *i, *t, name_of(*i), shown == Some(*i), None, reveal_for(*i)));
    }
    // Each Agent Group: its chip, then its Agent Tabs unless folded.
    for g in &groups {
        let color = colors[g.color % GROUPS_MAX];
        let mine: Vec<&(usize, TabRef)> = all.iter().filter(|(_, t)| t.group == Some(g.id)).collect();
        // Folded over the tab that shows: the chip stands for it.
        let lit = !g.open && mine.iter().any(|(i, _)| shown == Some(*i));
        row = row.child(group_chip(w, g, mine.len(), color, lit));
        if g.open {
            for (at, (i, t)) in mine.iter().enumerate() {
                let agent = AgentTab { color: AdaptiveColor::from(rgb(color)), over, next: mine.get(at + 1).map(|(_, t)| t.view) };
                row = row.child(log_tab(w, *i, *t, name_of(*i), shown == Some(*i), Some(agent), reveal_for(*i)));
            }
        }
    }
    // An Agent Tab whose group is not in the table (made without one, as a test does): no chip.
    for (i, t) in all.iter().filter(|(_, t)| t.group.is_some_and(|g| !groups.iter().any(|x| x.id == g))) {
        row = row.child(log_tab(w, *i, *t, name_of(*i), shown == Some(*i), Some(AgentTab { color: theme().ghost(), over, next: None }), reveal_for(*i)));
    }
    // Then one tab per open page (Settings, a Log Format, a Device).
    let current = w.page.get();
    for p in w.pages.get() {
        let on = current.as_ref() == Some(&p);
        let (show, close) = (p.clone(), p.clone());
        // A Compare tab is named by its two Runs, and carries the Compare sign.
        let name = match &p {
            Page::Compare(id) => crate::compare::label(w, *id),
            other => other.label(),
        };
        let mut tab = view()
            .flex_row()
            .items_center()
            .gap_1p5()
            .pl_3()
            .pr_2()
            .flex_none()
            .cursor_pointer()
            .bg(if on { theme().background } else { theme().muted })
            .border_r(px(1.0))
            .border_color(theme().border)
            .test_id(&format!("tab-{}", p.test_id()));
        if on {
            tab = tab.element_ref(&sight.target());
        }
        if matches!(p, Page::Compare(_)) {
            tab = tab.child(icon(Lucide::GitCompare, size::ICON_SM).text_color(if on { theme().foreground } else { theme().muted_foreground }));
        }
        let middle = p.clone();
        tab = middle_closes(tab, move || crate::shell::page::close_page(w, &middle));
        // `Tab` carries the press and the selected state; the view inside, the look and test id.
        row = row.child(
            base_tab()
                .selected(on)
                .flex_row()
                .items_stretch()
                .flex_none()
                .on_press(move |_: &()| {
                    crate::spaces::agent_groups::follow_off(w);
                    crate::ws::show_page(w, show.clone())
                })
                .child(
                    tab.child(ui(name).max_w(px(TAB_NAME_MAX_W)).truncate().text_color(if on { theme().foreground } else { theme().muted_foreground }))
                        .child(close_and_ask(w, &p, close_box("Close", format!("close-tab-{}", p.test_id()), move || crate::shell::page::close_page(w, &close)))),
                ),
        );
    }
    let msg = status.get();
    let loading = w.load_pct.get();
    // The tabs scroll sideways when they are wider than the bar; the status and "Apply to my view" stay put.
    // `Tabs` is the tab list (one stop of the keyboard, arrows/Home/End move between tabs, no indicator); the scroll view around it scrolls it.
    let list = base_tabs().orientation(Some(nsh_core::geometry::Axis::Horizontal)).accessibility_label("Tabs").flex_row().items_stretch().h_full().flex_none().child(row);
    let on_width = sight.clone();
    let strip = scroll().horizontal().scrollbar(false).flex_shrink(1.0).min_w(px(0.0)).h_full().test_id("tabbar-scroll").on_layout(move |b: &Bounds<Points>| on_width.strip_width(b.size.width.0)).child(list);
    let mut bar = view().flex_1().min_w(px(0.0)).flex_row().items_stretch().child(strip);
    if (!msg.is_empty() && msg != "No Log Space") || loading.is_some() {
        let mut status_slot = view().flex_none().flex_row().items_center().gap_1p5().px_3();
        if loading.is_some() {
            status_slot = status_slot.child(
                dot(theme().primary, size::DOT_SM),
            );
        }
        if !msg.is_empty() && msg != "No Log Space" {
            status_slot = status_slot.child(
                ui(msg.clone())
                    .text_xs()
                    .text_color(if loading.is_some() { theme().muted_foreground } else { theme().faint() })
                    .test_id("tabbar-status"),
            );
        }
        if let Some(pct) = loading.filter(|&p| p > 0 && !msg.ends_with('%')) {
            status_slot = status_slot.child(
                mono(format!("{pct}%"))
                    .text_xs()
                    .text_color(theme().primary),
            );
        }
        bar = bar.child(status_slot);
    }
    // An Agent Tab shows: its view can go to the user's tab.
    if let Some(view_id) = shown.and_then(|i| all.get(i)).filter(|(_, t)| !t.is_user()).map(|(_, t)| t.view) {
        bar = bar.child(spacer()).child(
            view().flex_none().flex_row().items_center().px_2().tooltip(tip("Copy this Agent Tab's Filter, Time Range, Search and columns to your tab of this Log Space")).child(link_btn("Apply to my view", "apply-to-my-view").on_press(move || crate::view::agent_groups::apply_to_my_view(w, view_id))),
        );
    }
    bar
}

/// The × of the tab of `p`, and what closing it asks: whether to cut the command a Device's Shell runs.
fn close_and_ask(w: Ws, p: &Page, close: View) -> View {
    let Page::Device(name) = p else { return close };
    let me = element_ref();
    view().flex_none().element_ref(&me).child(close).child(crate::devices::ending_at(w, name, crate::devices::EndFrom::Tab, me))
}

/// A tab's × box (`label` for screen readers), always there.
pub(super) fn close_box(label: &'static str, id: String, press: impl Fn() + 'static) -> View {
    ibtn(Lucide::X, label, id).box_size(size::BADGE_H).icon_size(TAB_CLOSE_ICON).icon_color(theme().faint()).in_row().no_tip().on_press(press)
}

/// `tab` closed by a middle click, as by its ×. Back and forward are not it.
pub(super) fn middle_closes(tab: View, close: impl Fn() + 'static) -> View {
    tab.on_aux_click(move |e: &AuxClickEvent| {
        if e.button == AuxClickButton::Middle {
            close();
        }
    })
}

/// The tab `t` (at `i` in `Ws::tabs`), named `name`, showing (`on`) or
/// not. `agent`: an Agent Tab (× only while the pointer is on it, its room
/// kept); None: the user's tab.
fn log_tab(w: Ws, i: usize, t: TabRef, name: String, on: bool, agent: Option<AgentTab>, reveal: Option<nsh_core::element::ElementRef>) -> TabElement {
    let (id, part) = (t.space, t.part);
    let key = match (t.group, part) {
        (Some(_), _) => format!("v{}", t.view.0),
        (None, None) => id.to_string(),
        (None, Some(p)) => format!("{id}-{p}"),
    };
    let mark = match &agent {
        Some(a) => a.color,
        None if on => theme().primary,
        None => theme().ghost(),
    };
    let mut tab = view()
        .flex_row()
        .items_center()
        .gap_1p5()
        .pl_3()
        .pr_2()
        .flex_none()
        .relative()
        .cursor_pointer()
        .bg(if on { theme().background } else { theme().muted })
        .border_r(px(1.0))
        .border_color(theme().border)
        .test_id(&format!("tab-{key}"))
        .on_context_menu(move |_: &ContextMenuEvent| tab_menu(w, i));
    if let Some(r) = &reveal {
        tab = tab.element_ref(r);
    }
    // One sign at most, in a slot of one size whatever it shows.
    let sign = computed(move || sign_of(w, &t, on));
    tab = tab.child(sign_slot(sign, part, mark, &key)).child(ui(name.clone()).max_w(px(TAB_NAME_MAX_W)).truncate().text_color(if on { theme().foreground } else { theme().muted_foreground }));
    // A tab of a Live Log Space says what its sign shows: it reads while
    // another shows (with its new ERRORs), or its files have new lines.
    if w.spaces.with_untracked(|v| v.iter().any(|e| e.id == id && e.kind == crate::spaces::entry::SpaceKind::Live)) {
        let says = name.clone();
        tab = tab.label(move || SharedString::from(tab_says(&says, sign.get())));
    }
    // A user's tab is dragged along the strip onto another user's tab: it
    // goes before or after that one, by which half the pointer is over
    // (`view::tabs::move_tab`). `over`: the side a drop would take, while a drag is over it.
    let over = signal(None::<bool>);
    if agent.is_none() {
        let me = (t.space, t.part);
        let drop_id = format!("tab-drop-{key}");
        tab = tab
            .drag_value(DragValue::new(TabDrag(t.space, t.part)))
            .drag_preview(drag_card(ui(name.clone()).text_color(theme().foreground)))
            .can_drop(|v: &DragValue| v.downcast_ref::<TabDrag>().is_some())
            .on_drag_over(move |ev: &DragEvent| {
                let after = after_half(ev);
                if over.get_untracked() != Some(after) {
                    over.set(Some(after));
                }
            })
            .on_drag_leave(move |_: &DragEvent| over.set(None))
            .on_drop(move |ev: &DragEvent| {
                over.set(None);
                let Some(&TabDrag(space, part)) = ev.value.downcast_ref::<TabDrag>() else { return };
                crate::view::tabs::move_tab(w, (space, part), me, after_half(ev));
            })
            .child(when(move || over.get().is_some(), move || drop_edge(over.get_untracked() == Some(true)).test_id(&drop_id)));
    }
    let close_id = format!("close-tab-{key}");
    let close: Rc<dyn Fn()> = match &agent {
        None => Rc::new(move || crate::view::tabs::close_tab(w, i)),
        // The next tab shows its × at once, so tabs close one after another with the pointer at rest.
        Some(a) => {
            let (over, next) = (a.over, a.next);
            Rc::new(move || {
                crate::view::tabs::close_tab(w, i);
                over.set(next);
            })
        }
    };
    let middle = close.clone();
    let inner = match agent {
        None => tab.child(close_box("Close Tab", close_id, move || close())),
        Some(AgentTab { color, over, .. }) => {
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
                    close_box("Close Agent Tab", close_id, move || close())
                },
            )))
        }
    };
    let inner = middle_closes(inner, move || middle());
    // `Tab` carries the press (also reported when an arrow key moves the focus to it) and the
    // selected state; `nsh_base::Tab` forwards no context menu, tooltip, element ref or test id,
    // so the view inside keeps them, with the look.
    base_tab()
        .selected(on)
        .flex_row()
        .items_stretch()
        .flex_none()
        .on_press(move |_: &()| {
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

/// What a dragged user's tab carries: its Log Space and file part (`TabRef` keys).
#[derive(Clone, Copy, Debug)]
struct TabDrag(u64, Option<usize>);

/// Whether the pointer of a drag over a tab is on its right half: the drop
/// goes after the tab, else before it.
fn after_half(ev: &DragEvent) -> bool {
    ev.position.x.0 > ev.size.width.0 / 2.0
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
    view().w(px(size::ICON_SM)).h(px(size::ICON_SM)).flex_none().relative().test_id(&format!("tab-sign-{key}")).child(dynamic(move || {
        let slot = || view().w(px(size::ICON_SM)).h(px(size::ICON_SM)).flex_none().relative().items_center().justify_center();
        let file = |color: AdaptiveColor| view().flex_none().child(icon(Lucide::File, TAB_FILE_ICON).text_color(color));
        match sign.get() {
            Some(Sign::Watch(why, n)) => {
                let says = match why {
                    crate::live::Reason::Command => "Reads while its tab is open (Remote Command or Browser Console: they have no file to read again)",
                    crate::live::Reason::Terminal => "Reads while its tab is open: a command runs in its Log Terminal, and its output has no file to read again",
                    _ => "On Watch — reads while another tab is shown",
                };
                let tip_text = if n == 0 { says.to_string() } else { format!("{says} · {}", new_errors_text(n)) };
                let mut v = slot().tooltip(tip(tip_text)).test_id(&format!("tab-watch-{key}")).child(icon(Lucide::Eye, size::ICON_SM).text_color(theme().primary));
                if n > 0 {
                    v = v.child(
                        view()
                            .absolute()
                            .top(px(-sp::SM))
                            .right(px(-sp::SM))
                            .min_w(px(size::ICON_SM))
                            .h(px(size::ICON_SM))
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
            Some(Sign::NewLines) => slot().tooltip(tip("New lines since you left this tab")).test_id(&format!("tab-new-lines-{key}")).child(dot(theme().primary, size::DOT)),
            Some(Sign::Live) => slot().tooltip(tip("Live — new lines come in as they are written")).test_id(&format!("tab-live-{key}")).child(match part {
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
/// Remote Command), then Close Tab and Close Other Tabs.
fn tab_menu(w: Ws, i: usize) {
    let Some(t) = w.tabs.with_untracked(|v| v.get(i).copied()) else { return };
    let mut items = Vec::new();
    if crate::live::can_watch(w, &t) {
        items.push(MenuItem::new("Watch").checked(t.watch).on_select(move || crate::live::toggle_watch(w, i)));
        items.push(MenuItem::separator());
    }
    // A Live Log Space with a file waiting to reconnect: try at once.
    if crate::live::can_reconnect(w, t.space) {
        let id = t.space;
        items.push(MenuItem::new("Reconnect").on_select(move || crate::live::retry_space(w, id)));
        items.push(MenuItem::separator());
    }
    items.push(MenuItem::new("Close Tab").on_select(move || crate::view::tabs::close_tab(w, i)));
    if t.is_user() {
        items.push(MenuItem::new("Compare…").on_select(move || crate::compare::picker::open(w, Some(t.space))));
        items.push(MenuItem::new("Close Other Tabs").on_select(move || crate::view::tabs::close_other_tabs(w, i)));
    }
    let _ = popup_menu(items);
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
    let says = format!("Agent Group {} · {} · {}", g.name, plural(count, "Agent Tab"), if busy { "working" } else { "idle" });
    view()
        .flex_row()
        .items_center()
        .gap_1p5()
        .pl_2p5()
        .pr_1()
        .flex_none()
        .relative()
        .cursor_pointer()
        .bg(if lit { theme().background } else { theme().muted })
        .hover(move |s| s.bg(colors::hovered(if lit { theme().background } else { theme().muted })))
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
    let _ = popup_menu(items);
}
