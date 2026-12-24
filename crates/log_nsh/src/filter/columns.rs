//! The cards of the Filterable Columns, the same in the Filter panel and in the Scope panel: which columns are
//! listed and in what order, and a folded card for each. The two differ only in the conditions they read and write
//! ([`ColumnCards`]).

use crate::kit::*;
use crate::ws::*;
use log_core::filter_index::MAX_DISTINCT;
use log_core::highlight::MESSAGE_COLUMN;
use log_core::hl_rule::ColInfo;
use log_core::scope::SOURCE_COLUMN;
use nsh_core::prelude::*;
use std::rc::Rc;

/// What tells the two panels' cards apart.
pub(crate) struct ColumnCards {
    /// Before each test id: `f` the Filter, `s` the Scope.
    pub prefix: &'static str,
    /// The keys of the open cards.
    pub open: Signal<Vec<String>>,
    /// Each column with conditions on, and how many (tracked).
    pub conditions: Rc<dyn Fn() -> Vec<(String, usize)>>,
    /// Whether SOURCE has a card (tracked).
    pub source: Rc<dyn Fn() -> bool>,
    /// The conditions are kept but not applied now (tracked).
    pub held: Rc<dyn Fn() -> bool>,
    /// Whether a condition on this column matches nothing here (tracked): shown dimmed.
    pub gone: fn(Ws, &str) -> bool,
    /// The × of a card: every condition on the column (its key, its name) goes, with an Undo.
    pub clear: Rc<dyn Fn(&str, &str)>,
    /// What an open card holds.
    pub values: Rc<dyn Fn(String) -> View>,
}

/// The columns with a card, as (key, name): the detected ones in their order, then those that only have a condition
/// (the Log Format has them no more, or every value is hidden), Message last and always.
fn listed(cols: &[ColInfo], set: &[(String, usize)], source: bool) -> Vec<(String, String)> {
    let own = |key: &str| key != MESSAGE_COLUMN && (key != SOURCE_COLUMN || source);
    let mut out: Vec<(String, String)> = cols.iter().filter(|c| own(&c.key)).map(|c| (c.key.clone(), c.name.clone())).collect();
    for (key, _) in set {
        if own(key) && !cols.iter().any(|c| c.key == *key) {
            out.push((key.clone(), key.to_uppercase()));
        }
    }
    out.push((MESSAGE_COLUMN.to_string(), "Message".to_string()));
    out
}

/// A folded card per column. Kept by key and name: a Live batch changes neither, so a card stays, with the keyboard
/// focus and what is typed in it.
pub(crate) fn column_cards(w: Ws, cards: ColumnCards) -> View {
    let ColumnCards { prefix, open, conditions, source, held, gone, clear, values } = cards;
    let conditions = computed(move || conditions());
    let cols = computed(move || {
        if w.shown_key.get().is_none() {
            return Vec::new();
        }
        let source = source();
        w.hl.columns().with(|cols| conditions.with(|set| listed(cols, set, source)))
    });
    view().child(each(move || cols.get(), |c: &(String, String)| c.clone(), move |c: ReadSignal<(String, String)>, _| {
        let (key, name) = c.get_untracked();
        let (k_on, k_many, k_gone, k_clear, k_body) = (key.clone(), key.clone(), key.clone(), key.clone(), key.clone());
        let on = computed(move || conditions.with(|v| v.iter().find(|(k, _)| *k == k_on).map_or(0, |(_, n)| *n)));
        // More values than can be listed: nothing to open, but for the conditions it has already.
        let locked = computed(move || on.get() == 0 && w.hl.columns().with(|v| v.iter().any(|c| c.key == k_many && c.overflow)));
        let (held, clear, values) = (held.clone(), clear.clone(), values.clone());
        let (head_name, said) = (name.clone(), format!("Clear {name}"));
        accordion_card(key.clone(), move || head_name.clone(), open)
            .ids(format!("{prefix}island-{key}"), format!("{prefix}col-{key}"))
            .conditions(move || on.get(), move || held())
            .clear(said, format!("{prefix}clear-{key}"), move || clear(&k_clear, &name))
            .locked(
                move || locked.get(),
                format!("over {MAX_DISTINCT} values"),
                format!("Too many values to filter (at most {MAX_DISTINCT}). Search for it instead."),
                move |why| w.say(why.to_string()),
            )
            .dim_when(move || gone(w, &k_gone))
            .body(move || values(k_body.clone()))
            .in_dock()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn col(key: &str, overflow: bool) -> ColInfo {
        ColInfo { key: key.into(), name: key.to_uppercase(), values: Vec::new(), overflow, lines: 1 }
    }

    fn keys(cols: &[ColInfo], set: &[&str], source: bool) -> Vec<String> {
        let set: Vec<_> = set.iter().map(|k| (k.to_string(), 1)).collect();
        listed(cols, &set, source).into_iter().map(|(k, _)| k).collect()
    }

    #[test]
    fn columns_keep_their_order_a_big_one_too_and_message_is_last() {
        let cols = [col("source", false), col("level", false), col("req", true), col("message", false), col("svc", false)];
        assert_eq!(keys(&cols, &[], false), ["level", "req", "svc", "message"]);
        assert_eq!(keys(&cols, &["message", "svc"], true), ["source", "level", "req", "svc", "message"]);
        // A plain text log: only its messages.
        assert_eq!(keys(&[], &[], false), ["message"]);
    }

    #[test]
    fn a_condition_on_a_column_there_is_no_more_keeps_its_card() {
        assert_eq!(keys(&[col("level", false)], &["module", "source"], false), ["level", "module", "message"]);
    }
}
