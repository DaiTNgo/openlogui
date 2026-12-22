//! The list of one column's Filter Values, the same in the Filter panel and in the Scope panel: "Find or add
//! value…" over one scroll area with "+ Add", the selected values ("Selected · n" and a line under them) and the
//! rest (ADR 0049). The two differ only in the state they read and write. Which rows come first and when they
//! move is `log_core::value_order`.

use crate::kit::*;
use crate::kit::row_focus::{Held, RowFocus};
use crate::kit::tokens::AppTheme;
use crate::ws::*;
use log_core::filter::{ColumnFilter, ValueState};
use log_core::highlight::MESSAGE_COLUMN;
use log_core::unicode_text::fold;
use log_core::value_order::{Item, Order, hold, sort};
use nsh_base::theme;
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// Tallest value list inside one column's card (~8.5 rows, so the ninth peeks when more wait below; shorter
/// lists shrink to fit).
const COLUMN_VALUES_MAX_H: f32 = size::BTN_SM * 8.5;

/// What the user did in a list: the panel writes it to its own conditions.
pub(crate) enum Press {
    /// A press on a Filter Value.
    Value(String),
    /// A press on a Custom Value.
    Custom(String),
    /// "+ Add" (or Enter) with this text.
    Add(String),
}

/// What tells the two panels' lists apart.
#[derive(Clone)]
pub(crate) struct ListState {
    /// Before each test id: `f` the Filter, `s` the Scope.
    pub prefix: &'static str,
    /// The conditions on the column (tracked).
    pub column: Rc<dyn Fn() -> Option<ColumnFilter>>,
    /// What is typed in the field when the card opens, and where each change of it is kept.
    pub find: String,
    pub on_find: Rc<dyn Fn(&str)>,
    pub press: Rc<dyn Fn(Press)>,
    /// A value that is detected no longer stays until the next sort. The Scope: a Static Log Space is read
    /// again under it, so a press would else move the pressed row. The Filter lets it go (CONTEXT, L12).
    pub keep_gone: bool,
}

/// A row of the list: whether it is a Custom Value, its folded value, and its text.
type Row = (bool, String, String);

/// The body of column `key`'s card.
pub(crate) fn value_list(w: Ws, key: String, state: ListState) -> View {
    let ListState { prefix, column, find, on_find, press, keep_gone } = state;
    let q = signal(find);
    let column = computed(move || column());
    let k_vals = key.clone();
    // Only (display, folded), in frequency order: `columns` updates its counts on every Live batch, which must
    // not remake every row while the values and their order stay the same.
    let detected = computed(move || {
        w.hl.columns().with(|c| {
            c.iter()
                .find(|c| c.key == k_vals)
                .map(|i| i.values.iter().map(|(d, f, _)| (d.clone(), f.clone())).collect::<Vec<_>>())
                .unwrap_or_default()
        })
    });
    // How each value reads, kept for one that is detected no longer (hidden in the Scope, so its lines are gone).
    let names = Rc::new(RefCell::new(HashMap::<String, String>::new()));
    let n = names.clone();
    // Base order: Custom Values, the detected ones, then those that have a state and are not detected.
    let items = computed(move || {
        let column = column.get();
        let detected = detected.get();
        let mut names = n.borrow_mut();
        let mut out: Vec<Item> = column
            .iter()
            .flat_map(|c| c.customs())
            .map(|(t, state)| Item { key: fold(&t), shown: t, custom: true, state })
            .collect();
        let state_of = |folded: &str| column.as_ref().map_or(ValueState::Off, |c| c.value_state(folded));
        for (display, folded) in &detected {
            names.insert(folded.clone(), display.clone());
            out.push(Item { key: folded.clone(), shown: display.clone(), custom: false, state: state_of(folded) });
        }
        let listed: HashSet<&str> = detected.iter().map(|(_, f)| f.as_str()).collect();
        for folded in column.iter().flat_map(|c| c.condition.values.iter().chain(&c.hidden)) {
            if !listed.contains(folded.as_str()) {
                let shown = names.get(folded).cloned().unwrap_or_else(|| folded.clone());
                out.push(Item { key: folded.clone(), shown, custom: false, state: state_of(folded) });
            }
        }
        out
    });
    // Sorted when the card opens (this is built then), when the search text changes and when the Log Space
    // changes; held on every other change.
    let space = w.shown_key;
    let last = RefCell::new(None::<(Option<(u64, Option<usize>)>, String, Order)>);
    let ordered = computed(move || {
        let (space, search, mut items) = (space.get(), q.get(), items.get());
        let mut last = last.borrow_mut();
        let order = match &*last {
            Some((s, text, prev)) if *s == space && *text == search => {
                let here: HashSet<&str> = items.iter().filter(|i| !i.custom).map(|i| i.key.as_str()).collect();
                let gone: Vec<Item> = prev
                    .rows
                    .iter()
                    .filter(|(custom, k)| keep_gone && !custom && !here.contains(k.as_str()))
                    .map(|(_, k)| Item { key: k.clone(), shown: names.borrow().get(k).cloned().unwrap_or_else(|| k.clone()), custom: false, state: ValueState::Off })
                    .collect();
                items.extend(gone);
                hold(prev, &items, &search)
            }
            _ => sort(&items, &search),
        };
        *last = Some((space, search, order.clone()));
        let text: HashMap<(bool, &str), &str> = items.iter().map(|i| ((i.custom, i.key.as_str()), i.shown.as_str())).collect();
        let rows: Vec<Row> = order
            .rows
            .iter()
            .filter_map(|(custom, k)| text.get(&(*custom, k.as_str())).map(|t| (*custom, k.clone(), t.to_string())))
            .collect();
        (order.selected, rows)
    });
    let selected = computed(move || ordered.with(|(n, _)| *n));
    let top = computed(move || ordered.with(|(n, rows)| rows[..(*n).min(rows.len())].to_vec()));
    let rest = computed(move || ordered.with(|(n, rows)| rows[(*n).min(rows.len())..].to_vec()));
    // A Custom Value goes at its third press: focus then goes to the next row.
    let rf = RowFocus::new(move || ordered.with(|(_, rows)| rows.iter().map(|(c, k, _)| (*c, k.clone())).collect::<Vec<_>>()));

    let (k_add, f_add, p_add) = (key.clone(), on_find.clone(), press.clone());
    let add = move || {
        let t = q.get_untracked();
        if !t.trim().is_empty() {
            p_add(Press::Add(t));
            q.set(String::new());
            f_add("");
        }
    };
    let can_add = computed(move || {
        let typed = q.get().trim().to_lowercase();
        !typed.is_empty() && !items.with(|v| v.iter().any(|i| i.shown.to_lowercase() == typed))
    });
    let add_row = {
        let add = add.clone();
        dynamic(move || {
            if !can_add.get() {
                return view();
            }
            let add = add.clone();
            view().child(link_btn(format!("+ Add “{}”", q.get().trim()), format!("{prefix}add-{k_add}")).on_press(move || add()))
        })
    };

    // Each row is kept by its value and reads its own state: the pressed box keeps the keyboard focus
    // (ui-behaviors/06).
    let k_row = key.clone();
    let row = move |r: Row| {
        let (custom, folded, shown) = r;
        let held = rf.hold(&(custom, folded.clone()));
        let k = k_row.clone();
        let press = press.clone();
        if custom {
            let (t, t2) = (shown.clone(), shown.clone());
            let state = computed(move || column.with(|c| c.as_ref().and_then(|c| c.customs().into_iter().find(|(x, _)| *x == t)).map_or(ValueState::Off, |(_, s)| s)));
            value_row(state, format!("“{shown}”"), &format!("{prefix}custom-{k}-{shown}"), held, move || press(Press::Custom(t2.clone())))
        } else {
            let id = format!("{prefix}val-{k}-{folded}");
            let d = shown.clone();
            let state = computed(move || column.with(|c| c.as_ref().map_or(ValueState::Off, |c| c.value_state(&folded))));
            value_row(state, shown, &id, held, move || press(Press::Value(d.clone())))
        }
    };
    let row2 = row.clone();
    let top_rows = each(move || top.get(), |r: &Row| r.clone(), move |r: ReadSignal<Row>, _| row(r.get_untracked()));
    let rest_rows = each(move || rest.get(), |r: &Row| r.clone(), move |r: ReadSignal<Row>, _| row2(r.get_untracked()));
    // The group's label and the line under it, only while there is a group.
    let k_sel = key.clone();
    let label = dynamic(move || {
        let n = selected.get();
        if n == 0 {
            return view();
        }
        view().child(cap(format!("Selected · {n}")).ml_1p5().my_0p5().test_id(&format!("{prefix}sel-{k_sel}")))
    });
    let line = dynamic(move || if selected.get() == 0 { view() } else { view().child(hsep().my_1()) });

    // The Message card lists no values: its field only takes the texts to contain.
    let is_message = key == MESSAGE_COLUMN;
    view()
        .child(
            view().px_1p5().pt_1p5().pb_1().child(
                field()
                    .sized(FieldSize::Small)
                    .placeholder(if is_message { "Lines containing… (Enter)" } else { "Find or add value…" })
                    .label(if is_message { "Add a text the message contains" } else { "Find or add a value" })
                    .value(q)
                    .on_change(move |s: &str| {
                        q.set(s.to_string());
                        on_find(s);
                    })
                    .on_submit(move |_: &str| add())
                    .test_id(&format!("{prefix}find-{key}")),
            ),
        )
        .child(
            scroll()
                .max_h(px(COLUMN_VALUES_MAX_H))
                .test_id(&format!("{prefix}list-{key}"))
                .child(view().px_1p5().pb_1().child(add_row).child(label).child(top_rows).child(line).child(rest_rows)),
        )
}

/// Whether a value's box is marked, and its color and mark: empty (off), ticked in accent (shows its rows), or
/// crossed in grey (hides them). A press steps through the three. For a row's checkbox.
fn value_mark(state: ValueState) -> Tick {
    match state {
        ValueState::Off => (false, theme().primary, Lucide::Check),
        ValueState::Show => (true, theme().primary, Lucide::Check),
        ValueState::Hide => (true, theme().muted_foreground, Lucide::X),
    }
}

/// A value's row: its box and its text, muted while it hides its rows.
fn value_row(state: Memo<ValueState>, shown: String, id: &str, held: Held, press: impl Fn() + 'static) -> View {
    let text = mono(shown.clone()).flex_1().truncate().text_color(move || if state.get() == ValueState::Hide { theme().muted_foreground } else { theme().foreground });
    checkbox(shown, id)
        .checked(move || value_mark(state.get()).0)
        .indicator(move || {
            let (_, color, mark) = value_mark(state.get());
            (mark, color)
        })
        .held(Some(held))
        .label(text)
        .row(RowSize::Small)
        .on_change(move |_| press())
}
