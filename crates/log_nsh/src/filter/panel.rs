//! The Filter panel of the right dock: the Time Range, a row per column, "+ Filter by column"; and the status bar's chip while the
//! Filter has conditions on and its panel is not showing. Drawn here because this folder writes the state (R12);
//! `shell/right_dock.rs` keeps the dock and calls [`filter_panel`]. The widgets the Scope and Columns panels share are `pub(crate)` here.

use crate::kit::row_focus::Held;
use nsh_base::{accordion, accordion_header, accordion_item, accordion_panel, accordion_trigger, theme};
use nsh_icon_lucide::Lucide;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use crate::filter::compute::{ViewFilter, time_ok};
use log_core::filter::ValueState;
use log_core::highlight::MESSAGE_COLUMN;
use nsh_core::element::input;

/// What the panel needs from `view/`, which is above this folder: the dock passes it in.
#[derive(Clone, Copy)]
pub(crate) struct Up {
    /// The Filter of the View the window shows.
    pub shown: fn(Ws) -> ViewFilter,
    /// Whether a condition on this column matches nothing here (shown dimmed).
    pub column_gone: fn(Ws, &str) -> bool,
}

/// Where the names in the dock's lists start: a Filter column's (after its
/// chevron and gap), the Time label, the Columns' names (inside their
/// `sp::SM` margin), and what an open Filter column shows under its name.
pub(crate) const NAME_X: f32 = 29.0;
/// The + of "Filter by column": 2 pt right of the chevrons above it, so the
/// thinner glyph reads in line with them (its own).
const ADD_X: f32 = 15.0;
/// The Time Range row: its 22 pt fields with 3 pt above and below.
const TIME_ROW_H: f32 = 28.0;
/// Room for "Time" (12 pt) before the From field.
const TIME_LABEL_W: f32 = 42.0;
/// Tallest value list inside one Filter column island (~8.5 rows, so the
/// ninth peeks when more wait below; shorter lists shrink to fit).
pub(crate) const COLUMN_VALUES_MAX_H: f32 = size::BTN_SM * 8.5;

/// Whether a value's box is marked, and its color and mark: empty (off), ticked in accent (shows its rows), or
/// crossed in grey (hides them). A press steps through the three. For a row's checkbox.
pub(crate) fn value_mark(state: ValueState) -> Tick {
    match state {
        ValueState::Off => (false, theme().primary, Lucide::Check),
        ValueState::Show => (true, theme().primary, Lucide::Check),
        ValueState::Hide => (true, theme().muted_foreground, Lucide::X),
    }
}

/// A value's text: muted while it hides its rows.
pub(crate) fn value_color(state: ValueState) -> AdaptiveColor {
    if state == ValueState::Hide { theme().muted_foreground } else { theme().foreground }
}
/// The Filter panel: the Time Range, a row per column, "+ Filter by column".
/// No counts: how many lines pass is read in the Focus Tab's Find bar.
pub(crate) fn filter_panel(w: Ws, merged: Memo<bool>, up: Up) -> View {
    let fh = w.filter;
    let (time_from, time_to) = (fh.time_from, fh.time_to);
    // SOURCE means something only while several files show merged.
    let keys = computed(move || fh.shown.get().into_iter().filter(|k| k != "source" || merged.get()).collect::<Vec<String>>());
    // The × of a column island: focus goes to the next island's × when it removes the focused one.
    let rf = crate::kit::row_focus::RowFocus::new(move || keys.get());
    // Not a `field`: its edge also shows that a time is set.
    let time_field = |placeholder: &'static str, sig: Signal<String>, id: &'static str| {
        input()
            .flex_1()
            .h(px(size::BTN_SM))
            .px_1p5()
            .rounded_md()
            .border_1()
            .border_color(move || {
                let t = sig.get();
                if !time_ok(&t) { theme().destructive } else if t.trim().is_empty() { theme().border } else { theme().ring }
            })
            .bg(theme().background)
            .font_family(crate::kit::mono_family())
            .text_xs()
            .placeholder(placeholder)
            .value(sig)
            .on_change(move |s: &str| sig.set(s.to_string()))
            .test_id(&id)
    };
    // "paused" while the Filter is paused and has a condition, nothing otherwise:
    // the panel shows actions, not hints.
    let summary = move || {
        SharedString::from(if fh.active(w) > 0 && fh.paused() {
            "paused"
        } else {
            ""
        })
    };
    // "Clear all", while the Filter has a condition or a Time Range: every condition goes, with an Undo.
    let clear_all = dynamic(move || {
        if fh.active(w) == 0 {
            return view();
        }
        link_btn("Clear all", "filter-clear-all").on_press(move || fh.clear_all(w, (up.shown)(w)))
    });
    // Pause / Resume, while the Filter has a condition: every line goes to the Bottom View, the conditions are kept.
    let pause = dynamic(move || {
        if fh.active(w) == 0 {
            return view();
        }
        let paused = fh.paused();
        ibtn(if paused { Lucide::Play } else { Lucide::Pause }, if paused { "Resume Filter" } else { "Pause Filter — every line goes to the Bottom View, conditions are kept" }, "filter-pause")
            .checked(paused)
            .no_tip()
            .on_press(move || fh.set_paused(!fh.paused()))
            .ml_1()
    });
    view()
        .child(panel_head(Panel::Filter.label(), summary, Some(view().flex_row().items_center().child(clear_all).child(pause))))
        // What the Filter does and does not: only the Focus below (the Scope decides which lines are kept).
        .child(note_line(log_core::scope::FILTER_HINT, NoteTone::Hint).mx_3().mt_1p5().test_id("filter-hint"))
        .child(
            view()
                .mt_1()
                .h(px(TIME_ROW_H))
                .label("Any time form a log line has, such as 10:30, 2026-12-08 10:30:00 or -15m")
                .flex_row()
                .items_center()
                .gap_1p5()
                .pl(px(NAME_X))
                .pr_2()
                .child(ui("Time").w(px(TIME_LABEL_W)).text_xs().text_color(theme().foreground))
                .child(time_field("from", time_from, "time-from"))
                .child(ui("–").text_color(theme().ghost()))
                .child(time_field("to", time_to, "time-to"))
                // × while From or To has something: empties both, with an Undo.
                // Empty, its room stays, so the fields keep their width while typing.
                .child(dynamic(move || {
                    if time_from.get().trim().is_empty() && time_to.get().trim().is_empty() {
                        return view().w(px(size::BTN_XS)).h(px(size::BTN_XS)).flex_none();
                    }
                    ibtn(Lucide::X, "Clear the Time Range", "time-clear")
                        .size(BtnSize::Xs)
                        .icon_size(size::ICON_XS)
                        .no_tip()
                        .on_press(move || fh.clear_time(w, (up.shown)(w)))
                })),
        )
        // An island per column, kept by its key: a Live batch changes neither
        // `shown` nor `merged`, so the islands stay, with their "Find or add value" field.
        .child(view().child(each(keys, |k: &String| k.clone(), move |k, _| untracked(|| column_row(w, k.get_untracked(), up, &rf)))))
        .child(patterns_card(w, up))
        .child(
            view()
                .mt_1()
                .h(px(size::ROW_H))
                .flex_row()
                .items_center()
                .gap_1p5()
                .pl(px(ADD_X))
                .cursor_pointer()
                .test_id("filter-by-column")
                .on_press(move || fh.adding.set(!fh.adding.get_untracked()))
                .child(icon(Lucide::Plus, size::ICON_XS).text_color(theme().primary))
                .child(ui("Filter by column").text_xs().text_color(theme().primary)),
        )
        .child(when(move || fh.adding.get(), move || {
            dynamic(move || {
                let shown = fh.shown.get();
                let mut menu = view().mx_2p5().mb_2().py_1().rounded_md().border_1().border_color(theme().border).bg(theme().background).test_id("filter-pick");
                let cols: Vec<_> = w.hl.columns().get().into_iter().filter(|c| !shown.contains(&c.key)).collect();
                let message_left = !shown.iter().any(|k| k == MESSAGE_COLUMN);
                if cols.is_empty() && !message_left {
                    return view();
                }
                for c in cols {
                    let key = c.key.clone();
                    // The column's name only; dimmed on one that cannot be filtered (why: in its tooltip).
                    let mut item = view()
                        .h(px(size::BTN))
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .px_2p5()
                        .test_id(&format!("fpick-{key}"))
                        .child(mono(c.name.clone()).flex_1().text_color(if c.overflow { theme().ghost() } else { theme().foreground }));
                    if c.overflow {
                        const WHY: &str = "Too many values to filter (at most 1000). Search for it instead.";
                        // Not added: says why, in the tooltip and when picked.
                        item = item.label(WHY).on_press(move || w.say(WHY.to_string()));
                    } else {
                        item = item.cursor_pointer().hover_bg().on_press(move || {
                            let mut v = fh.shown.get_untracked();
                            v.push(key.clone());
                            fh.shown.set(v);
                            let mut o = fh.open.get_untracked();
                            o.push(key.clone());
                            fh.open.set(o);
                            fh.adding.set(false);
                        });
                    }
                    menu = menu.child(item);
                }
                // Message, last: a card with no values to list, only texts typed by hand (contains, any case).
                if message_left {
                    menu = menu.child(
                        view()
                            .h(px(size::BTN))
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .px_2p5()
                            .cursor_pointer()
                            .hover_bg()
                            .label("Lines whose message contains a text you type")
                            .test_id(&format!("fpick-{MESSAGE_COLUMN}"))
                            .on_press(move || {
                                fh.show_message_card();
                                fh.adding.set(false);
                            })
                            .child(mono("Message").flex_1().text_color(theme().foreground)),
                    );
                }
                menu
            })
        }))
}

/// The Patterns card: the patterns the Focus is on (Focus on pattern in the
/// Patterns group), one line each, never cut (the row scrolls sideways, the
/// tooltip has the whole text), each with a × that stops focusing on it.
/// Not there while there is none: patterns are not typed by hand.
fn patterns_card(w: Ws, up: Up) -> View {
    let fh = w.filter;
    view().child(dynamic(move || {
        let patterns = fh.filter.with(|f| f.patterns.clone());
        pattern_card("filter", "Stop focusing on this pattern", patterns, move |p| crate::filter::compute::stop_focusing(w, (up.shown)(w), p))
    }))
}

/// A card of patterns, one line each, never cut (the row scrolls sideways, the
/// tooltip has the whole text), each with a × that runs `remove` on it. Nothing
/// while `patterns` is empty. Test ids `{prefix}-patterns`, `{prefix}-pattern-{i}`
/// and `{prefix}-pattern-remove-{i}`.
pub(crate) fn pattern_card(prefix: &str, remove_label: &'static str, patterns: Vec<log_core::pattern::template::Template>, remove: impl Fn(&log_core::pattern::template::Template) + Clone + 'static) -> View {
    if patterns.is_empty() {
        return view();
    }
    let mut card = view().mt_1().flex_col().test_id(&format!("{prefix}-patterns")).child(
        ui("Patterns").pl(px(NAME_X)).pt_1().text_xs().text_color(theme().foreground),
    );
    for (i, p) in patterns.into_iter().enumerate() {
        let text = p.text();
        let remove = remove.clone();
        card = card.child(
            view()
                .h(px(size::BTN))
                .flex_row()
                .items_center()
                .gap_1p5()
                .pl(px(NAME_X))
                .pr_2()
                .label(text.clone())
                .test_id(&format!("{prefix}-pattern-{i}"))
                .child(
                    scroll()
                        .horizontal()
                        .scrollbar(false)
                        .flex_1()
                        .min_w(px(0.0))
                        .child(mono(text).text_xs().text_color(theme().muted_foreground).flex_none()),
                )
                .child(
                    ibtn(Lucide::X, remove_label, format!("{prefix}-pattern-remove-{i}"))
                        .size(BtnSize::Xs)
                        .icon_size(size::ICON_XS)
                        .no_tip()
                        .on_press(move || remove(&p)),
                ),
        );
    }
    card
}

/// One column of the Filter as a bounded-height island: its header (name and ×
/// to remove it); expanded, a pinned "Find or add value" field over a
/// scrollable value list (`COLUMN_VALUES_MAX_H`) with "+ Add" and Custom Values
/// at the top, followed by every detected value most frequent first (no counts).
fn column_row(w: Ws, key: String, up: Up, rf: &crate::kit::row_focus::RowFocus<String>) -> View {
    let fh = w.filter;
    let k1 = key.clone();
    let k2 = key.clone();
    let k_name = key.clone();
    let island_id = format!("fisland-{key}");
    // Only the column's display name: `columns` updates row counts on every
    // Live batch, which must not remake the island header.
    let name = computed(move || w.hl.columns().with(|c| c.iter().find(|c| c.key == k_name).map_or_else(|| k_name.to_uppercase(), |i| i.name.clone())));
    let is_open = move || fh.open.with(|o| o.contains(&k1));
    let rf = rf.clone();
    let header = dynamic(move || {
        let key = k2.clone();
        let open = fh.open.with(|o| o.contains(&key));
        let k_rm = key.clone();
        // The press is the nsh-base `AccordionTrigger`'s: it reports the next open list to the Accordion below.
        let toggle = accordion_trigger()
            .flex_1()
            .min_w(px(0.0))
            .h(px(size::ROW_H))
            .flex_row()
            .items_center()
            .gap_1p5()
            .pl_2()
            .cursor_pointer()
            .accessibility_label(name.get())
            .test_id(&format!("fcol-{key}"))
            .child(icon(if open { Lucide::ChevronDown } else { Lucide::ChevronRight }, size::ICON_XS).text_color(theme().muted_foreground))
            .child(mono(name.get()).flex_1().min_w(px(0.0)).truncate().text_color(theme().foreground));
        let mut row = view()
            .h(px(size::ROW_H))
            .flex_row()
            .items_center()
            .gap_1()
            .pr_1()
            .hover_bg()
            // Its column is not in the Log Format any more: kept, matching nothing.
            .opacity({
                let key = key.clone();
                move || if (up.column_gone)(w, &key) { alpha::DIM } else { 1.0_f32 }
            })
            .child(toggle);
        if open {
            row = row.border_b(px(1.0)).border_color(theme().cell_line());
        }
        row.child(
            ibtn(Lucide::X, "Remove the column from the Filter", format!("fremove-{key}"))
                .size(BtnSize::Xs)
                .icon_size(size::ICON_XS)
                .in_row()
                .no_tip()
                .row_focus(&rf, &key)
                .on_press(move || {
                    let k = k_rm.clone();
                    fh.edit(|f| f.clear_column(&k));
                    fh.shown.set(fh.shown.get_untracked().into_iter().filter(|x| *x != k).collect());
                    fh.open.set(fh.open.get_untracked().into_iter().filter(|x| *x != k).collect());
                }),
        )
    });
    let k3 = key.clone();
    // The nsh-base `Accordion` (this island is one item; `fh.open` stays the app's list of open columns).
    let island = accordion()
        .multiple(true)
        .value(accordion_value(fh.open))
        .on_change(move |next: &Vec<SharedString>| fh.open.set(accordion_keys(next)))
        .child(
            accordion_item()
                .value(key.clone())
                .child(accordion_header().child(header))
                .child(accordion_panel().child(when(is_open, move || untracked(|| expanded(w, k3.clone()))))),
        );
    view()
        .mx_2p5()
        .mt_1p5()
        .rounded_md()
        .border_1()
        .border_color(theme().border)
        .bg(theme().background)
        .overflow_hidden()
        .test_id(&island_id)
        .child(island)
}

fn expanded(w: Ws, key: String) -> View {
    let fh = w.filter;
    let q = signal(fh.find_of(&key));
    let k_find = key.clone();
    let k_add = key.clone();
    let k_list = key.clone();
    let k_vals = key.clone();
    // Only (display, folded), in frequency order: `columns` updates its counts
    // on every Live batch, which must not remake every value row while the values
    // and their order stay the same.
    let values = computed(move || {
        w.hl.columns().with(|c| {
            c.iter()
                .find(|c| c.key == k_vals)
                .map(|i| i.values.iter().map(|(d, f, _)| (d.clone(), f.clone())).collect::<Vec<_>>())
                .unwrap_or_default()
        })
    });
    let add = move || {
        let t = q.get_untracked();
        if !t.trim().is_empty() {
            fh.edit(|f| {
                f.add_custom(&k_add, &t);
            });
            q.set(String::new());
            fh.set_find(&k_add, String::new());
        }
    };
    let add2 = add.clone();
    // The rows stay while their ticks change (kept by value; each reads its own state): the box that was pressed
    // keeps the keyboard focus, so the next Tab goes on from it (ui-behaviors/06).
    let find = computed(move || q.get().trim().to_lowercase());
    let k_custom = key.clone();
    let custom = computed(move || fh.filter.with(|f| f.column(&k_custom).map_or(vec![], |c| c.customs().into_iter().map(|(t, _)| t).collect::<Vec<String>>())));
    let shown_custom = computed(move || find.with(|ql| custom.get().into_iter().filter(|t| ql.is_empty() || t.to_lowercase().contains(ql)).collect::<Vec<_>>()));
    let shown_values = computed(move || find.with(|ql| values.get().into_iter().filter(|v| ql.is_empty() || v.0.to_lowercase().contains(ql)).collect::<Vec<_>>()));
    let can_add = computed(move || find.with(|ql| !ql.is_empty() && !values.with(|v| v.iter().any(|v| v.0.to_lowercase() == *ql)) && !custom.with(|c| c.iter().any(|t| t.to_lowercase() == *ql))));
    let add_row = dynamic(move || {
        if !can_add.get() {
            return view();
        }
        let add = add2.clone();
        view().child(link_btn(format!("+ Add “{}”", q.get().trim()), format!("fadd-{k_list}")).on_press(move || add()))
    });
    // A custom value goes at its third press: focus then goes to the next one.
    let rf = crate::kit::row_focus::RowFocus::new(move || shown_custom.get());
    let k_row = key.clone();
    let custom_rows = each(move || shown_custom.get(), |t: &String| t.clone(), move |t: ReadSignal<String>, _| {
        let (t, k, k2) = (t.get_untracked(), k_row.clone(), k_row.clone());
        let t2 = t.clone();
        let t3 = t.clone();
        let state = computed(move || fh.filter.with(|f| f.column(&k2).and_then(|c| c.customs().into_iter().find(|(t, _)| *t == t3).map(|(_, s)| s)).unwrap_or(ValueState::Off)));
        value_row(state, format!("“{t}”"), &format!("fcustom-{k}-{t}"), Some(rf.hold(&t)), move || fh.edit(|f| f.cycle_custom(&k, &t2)))
    });
    let k_row = key.clone();
    let value_rows = each(move || shown_values.get(), |v: &(String, String)| v.1.clone(), move |v: ReadSignal<(String, String)>, _| {
        let ((display, folded), k, k2) = (v.get_untracked(), k_row.clone(), k_row.clone());
        let (d, id) = (display.clone(), format!("fval-{k}-{folded}"));
        let state = computed(move || fh.filter.with(|f| f.column(&k2).map_or(ValueState::Off, |c| c.value_state(&folded))));
        value_row(state, display, &id, None, move || fh.edit(|f| f.cycle_value(&k, &d)))
    });
    // The Message card lists no values: its field only takes the texts to contain.
    let is_message = key == MESSAGE_COLUMN;
    view()
        .child(
            view()
                .px_1p5()
                .pt_1p5()
                .pb_1()
                .child(
                    field_sm()
                        .placeholder(if is_message { "Lines containing… (Enter)" } else { "Find or add value…" })
                        .label(if is_message { "Add a text the message contains" } else { "Find or add a value" })
                        .value(q)
                        .on_change(move |s: &str| {
                            q.set(s.to_string());
                            fh.set_find(&k_find, s.to_string());
                        })
                        .on_submit(move |_: &str| add())
                        .test_id(&format!("ffind-{key}")),
                ),
        )
        .child(
            scroll()
                .max_h(px(COLUMN_VALUES_MAX_H))
                .test_id(&format!("flist-{key}"))
                .child(view().px_1p5().pb_1().child(add_row).child(custom_rows).child(value_rows)),
        )
}

/// The looks all value rows share.
pub(crate) fn value_row(state: Memo<ValueState>, shown: String, id: &str, held: Option<Held>, press: impl Fn() + 'static) -> View {
    let text = mono(shown.clone()).flex_1().truncate().text_color(move || value_color(state.get()));
    checkbox(shown, id)
        .checked(move || value_mark(state.get()).0)
        .indicator(move || {
            let (_, color, mark) = value_mark(state.get());
            (mark, color)
        })
        .held(held)
        .label(text)
        .on_change(move |_| press())
        .h(px(size::BTN_SM))
        .gap_1p5()
        .px_1()
        .rounded_md()
        .hover_bg()
}

/// In the status bar while the Filter has conditions on and its panel does not
/// show (the dock hidden, or another panel up): "Filter" or "Filter paused",
/// no number (its tooltip says the conditions); pressing it shows the Filter panel.
pub fn filter_chip(w: Ws) -> AnyElement {
    let Ws { filter: fh, side, panel, .. } = w;
    dynamic(move || {
        if fh.active(w) == 0 || (side.get() && panel.get() == Panel::Filter) {
            return view();
        }
        let desc = fh.describe(w);
        let paused = fh.paused();
        let c = if paused { theme().faint() } else { theme().primary };
        row_btn()
            .gap_1p5()
            .ml_2p5()
            .px_2()
            .py_0p5()
            .rounded_md()
            .label(if paused { format!("Filter is paused — open the Filter panel  {}", crate::kit::key_label("mod+alt+1")) } else { format!("Filter: {desc} — open the Filter panel  {}", crate::kit::key_label("mod+alt+1")) })
            .test_id("filter-chip")
            .on_press(move || {
                side.set(true);
                panel.set(Panel::Filter);
            })
            .child(icon(Lucide::Funnel, size::ICON_SM).text_color(c))
            .child(ui(if paused { "Filter paused" } else { "Filter" }).text_xs().text_color(c))
    })
}
