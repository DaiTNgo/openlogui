//! The Filter panel of the right dock: the Time Range, a row per column, "+ Filter by column"; and the status bar's chip while the
//! Filter has conditions on and its panel is not showing. Drawn here because this folder writes the state (R12);
//! `shell/right_dock.rs` keeps the dock and calls [`filter_panel`]. The widgets the Scope and Columns panels share are `pub(crate)` here.

use crate::filter::values::{ListState, Press, value_list};
use nsh_base::theme;
use nsh_icon_lucide::Lucide;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use std::rc::Rc;
use crate::kit::tokens::AppTheme;
use crate::filter::compute::{ViewFilter, time_ok};
use log_core::highlight::MESSAGE_COLUMN;

/// What the panel needs from `view/`, which is above this folder: the dock passes it in.
#[derive(Clone, Copy)]
pub(crate) struct Up {
    /// The Filter of the View the window shows.
    pub shown: fn(Ws) -> ViewFilter,
    /// Whether a condition on this column matches nothing here (shown dimmed).
    pub column_gone: fn(Ws, &str) -> bool,
}

/// The Filter panel: the Time Range, a row per column, "+ Filter by column".
/// No counts of lines: how many pass is read in the Focus Tab's Find bar.
pub(crate) fn filter_panel(w: Ws, merged: Memo<bool>, up: Up) -> View {
    let fh = w.filter;
    let (time_from, time_to) = (fh.time_from, fh.time_to);
    // SOURCE means something only while several files show merged.
    let keys = computed(move || fh.shown.get().into_iter().filter(|k| k != "source" || merged.get()).collect::<Vec<String>>());
    // The × of a column island: focus goes to the next island's × when it removes the focused one.
    let rf = crate::kit::row_focus::RowFocus::new(move || keys.get());
    let time_field = |placeholder: &'static str, sig: Signal<String>, id: &'static str| {
        field()
            .sized(FieldSize::Small)
            .error_when(move || !time_ok(&sig.get()))
            .border_color(move || { let t = sig.get(); if !time_ok(&t) { theme().error_edge() } else if t.trim().is_empty() { theme().border } else { theme().ring } }) // style-ok: the lit edge says a time is set
            .flex_1()
            .placeholder(placeholder)
            .value(sig)
            .on_change(move |s: &str| sig.set(s.to_string()))
            .test_id(id)
    };
    // How many conditions are on (never how many lines pass), and "paused" while they are kept but not applied.
    let summary = move || on_count(fh.active(w), fh.paused().then_some("paused"));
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
        // The name says what the Filter does and does not: only the Focus below (the Scope decides which lines are kept).
        .child(panel_head_hinted(Panel::Filter.label(), log_core::scope::FILTER_HINT, "filter-head", summary, Some(view().flex_row().items_center().child(clear_all).child(pause))))
        .child(
            dock_body()
                .child(
                    view()
                        .in_dock()
                        .h(px(size::ROW_H))
                        .test_id("time-row")
                        .label("Any time form a log line has, such as 10:30, 2026-12-08 10:30:00 or -15m")
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .child(ui("Time").flex_none().text_xs().text_color(theme().foreground))
                        .child(time_field("from", time_from, "time-from"))
                        .child(ui("–").text_color(theme().ghost()))
                        .child(time_field("to", time_to, "time-to"))
                        // × while From or To has something: empties both, with an Undo.
                        // Empty, its room stays, so the fields keep their width while typing.
                        .child(dynamic(move || {
                            if time_from.get().trim().is_empty() && time_to.get().trim().is_empty() {
                                return view().w(px(size::BTN_XS)).h(px(size::BTN_XS)).flex_none();
                            }
                            remove_btn("Clear the Time Range", "time-clear")
                                .on_press(move || fh.clear_time(w, (up.shown)(w)))
                        })),
                )
                // An island per column, kept by its key: a Live batch changes neither
                // `shown` nor `merged`, so the islands stay, with their "Find or add value" field.
                .child(view().child(each(keys, |k: &String| k.clone(), move |k, _| untracked(|| column_row(w, k.get_untracked(), up, &rf)))))
                .child(patterns_card(w, up))
                .child(
                    list_row("filter-by-column")
                        .rounded()
                        .on_press(move || fh.adding.set(!fh.adding.get_untracked()))
                        .in_dock()
                        .child(icon(Lucide::Plus, size::ICON_XS).text_color(theme().primary))
                        .child(ui("Filter by column").text_color(theme().primary)),
                )
                .child(when(move || fh.adding.get(), move || {
                    dynamic(move || {
                        let shown = fh.shown.get();
                        let mut menu = compact_card().in_dock().test_id("filter-pick");
                        let cols: Vec<_> = w.hl.columns().get().into_iter().filter(|c| !shown.contains(&c.key)).collect();
                        let message_left = !shown.iter().any(|k| k == MESSAGE_COLUMN);
                        if cols.is_empty() && !message_left {
                            return view();
                        }
                        for c in cols {
                            let key = c.key.clone();
                            // The column's name only; dimmed on one that cannot be filtered (why: in its tooltip).
                            let item = list_row(format!("fpick-{key}"));
                            let text = mono(c.name.clone()).flex_1().text_color(if c.overflow { theme().ghost() } else { theme().foreground });
                            let item = if c.overflow {
                                const WHY: &str = "Too many values to filter (at most 1000). Search for it instead.";
                                // Not added: says why, in the tooltip and when picked.
                                item.inert().face().label(WHY).on_press(move || w.say(WHY.to_string()))
                            } else {
                                item.on_press(move || {
                                    let mut v = fh.shown.get_untracked();
                                    v.push(key.clone());
                                    fh.shown.set(v);
                                    let mut o = fh.open.get_untracked();
                                    o.push(key.clone());
                                    fh.open.set(o);
                                    fh.adding.set(false);
                                })
                            }
                            .child(text);
                            menu = menu.child(item);
                        }
                        // Message, last: a card with no values to list, only texts typed by hand (contains, any case).
                        if message_left {
                            menu = menu.child(
                                list_row(format!("fpick-{MESSAGE_COLUMN}"))
                                    .on_press(move || {
                                        fh.show_message_card();
                                        fh.adding.set(false);
                                    })
                                    .label("Lines whose message contains a text you type")
                                    .child(mono("Message").flex_1().text_color(theme().foreground)),
                            );
                        }
                        menu
                    })
                }))
        )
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
    let mut card = compact_card().in_dock();
    for (i, p) in patterns.into_iter().enumerate() {
        let text = p.text();
        let remove = remove.clone();
        card = card.child(
            list_row(format!("{prefix}-pattern-{i}"))
                .inert()
                .face()
                .label(text.clone())
                .child(
                    scroll()
                        .horizontal()
                        .scrollbar(false)
                        .flex_1()
                        .min_w(px(0.0))
                        .child(mono(text).text_xs().text_color(theme().muted_foreground).flex_none()),
                )
                .child(remove_btn(remove_label, format!("{prefix}-pattern-remove-{i}")).on_press(move || remove(&p))),
        );
    }
    view().test_id(&format!("{prefix}-patterns")).child(cap("Patterns").in_dock()).child(card)
}

/// One column of the Filter as a bounded-height island: its header (name and ×
/// to remove it); expanded, its value list (`values.rs`; no counts).
fn column_row(w: Ws, key: String, up: Up, rf: &crate::kit::row_focus::RowFocus<String>) -> View {
    let fh = w.filter;
    let k_name = key.clone();
    // Only the column's display name: `columns` updates row counts on every
    // Live batch, which must not remake the island header.
    let name = computed(move || w.hl.columns().with(|c| c.iter().find(|c| c.key == k_name).map_or_else(|| k_name.to_uppercase(), |i| i.name.clone())));
    let k_rm = key.clone();
    let remove = remove_btn("Remove the column from the Filter", format!("fremove-{key}"))
        .in_row()
        .row_focus(rf, &key)
        .on_press(move || {
            let k = k_rm.clone();
            fh.edit(|f| f.clear_column(&k));
            fh.shown.set(fh.shown.get_untracked().into_iter().filter(|x| *x != k).collect());
            fh.open.set(fh.open.get_untracked().into_iter().filter(|x| *x != k).collect());
        });
    let (k_gone, k_body) = (key.clone(), key.clone());
    let k_on = key.clone();
    let on = computed(move || fh.filter.with(|f| f.column(&k_on).map_or(0, |c| c.condition_count())));
    // `fh.open` stays the app's list of open columns.
    accordion_card(key.clone(), move || name.get(), fh.open)
        .ids(format!("fisland-{key}"), format!("fcol-{key}"))
        .action(remove)
        .conditions(move || on.get(), move || fh.paused())
        // Its column is not in the Log Format any more: kept, matching nothing.
        .dim_when(move || (up.column_gone)(w, &k_gone))
        .body(move || values(w, k_body.clone()))
        .in_dock()
}

/// The value list of column `key`, over the Filter's conditions.
fn values(w: Ws, key: String) -> View {
    let fh = w.filter;
    let (k_read, k_find, k_press) = (key.clone(), key.clone(), key.clone());
    let state = ListState {
        prefix: "f",
        keep_gone: false,
        column: Rc::new(move || fh.filter.with(|f| f.column(&k_read).cloned())),
        find: fh.find_of(&key),
        on_find: Rc::new(move |s: &str| fh.set_find(&k_find, s.to_string())),
        press: Rc::new(move |p: Press| {
            fh.edit(|f| match p {
                Press::Value(v) => f.cycle_value(&k_press, &v),
                Press::Custom(t) => f.cycle_custom(&k_press, &t),
                Press::Add(t) => {
                    f.add_custom(&k_press, &t);
                }
            })
        }),
    };
    value_list(w, key, state)
}
