//! The Filter panel of the right dock: the Time Range and a card per column; and the status bar's chip while the
//! Filter has conditions on and its panel is not showing. Drawn here because this folder writes the state (R12);
//! `shell/right_dock.rs` keeps the dock and calls [`filter_panel`]. The widgets the Scope and Columns panels share are `pub(crate)` here.

use crate::filter::columns::{ColumnCards, column_cards};
use crate::filter::values::{ListState, Press, value_list};
use nsh_base::theme;
use nsh_icon_lucide::Lucide;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use std::rc::Rc;
use crate::kit::tokens::AppTheme;
use crate::filter::compute::{ViewFilter, time_ok};

/// What the panel needs from `view/`, which is above this folder: the dock passes it in.
#[derive(Clone, Copy)]
pub(crate) struct Up {
    /// The Filter of the View the window shows.
    pub shown: fn(Ws) -> ViewFilter,
    /// Whether a condition on this column matches nothing here (shown dimmed).
    pub column_gone: fn(Ws, &str) -> bool,
}

/// The Filter panel: the Time Range and a card per Filterable Column.
/// No counts of lines: how many pass is read in the Focus Tab's Find bar.
pub(crate) fn filter_panel(w: Ws, merged: Memo<bool>, up: Up) -> View {
    let fh = w.filter;
    let (time_from, time_to) = (fh.time_from, fh.time_to);
    let columns = column_cards(
        w,
        ColumnCards {
            prefix: "f",
            open: fh.open,
            conditions: Rc::new(move || fh.filter.with(|f| f.columns.iter().filter(|c| c.is_active()).map(|c| (c.condition.column.clone(), c.condition_count())).collect())),
            // SOURCE means something only while several files show merged.
            source: Rc::new(move || merged.get()),
            held: Rc::new(move || fh.paused()),
            gone: up.column_gone,
            clear: Rc::new(move |key, name| crate::filter::compute::clear_column(w, (up.shown)(w), key, name)),
            values: Rc::new(move |key| values(w, key)),
        },
    );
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
        link_btn("Clear all", "filter-clear-all").flush().on_press(move || fh.clear_all(w, (up.shown)(w)))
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
        .child(panel_head_hinted(Panel::Filter.label(), log_core::scope::FILTER_HINT, "filter-head", summary, None, Some(view().flex_row().items_center().child(clear_all).child(pause))))
        .child(
            dock_body()
                .child(
                    view()
                        .in_dock()
                        .h(px(size::text_h(size::ROW_H)))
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
                .child(columns)
                .child(patterns_card(w, up)),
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
