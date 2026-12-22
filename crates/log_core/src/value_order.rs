//! The order of a Filter or Scope column's values (ADR 0049): the selected
//! ones come first, and the order holds while the user works.

use std::collections::HashSet;

use crate::filter::ValueState;
use crate::unicode_text;

/// One value of a column, as the caller lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// The value in folded form; with `custom` it names the row.
    pub key: String,
    /// The text of the row, which the search is matched against.
    pub shown: String,
    pub custom: bool,
    pub state: ValueState,
}

/// The rows of a column in the order they are drawn.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Order {
    /// How many rows at the start of `rows` form the selected group.
    pub selected: usize,
    /// `(custom, key)` of each row.
    pub rows: Vec<(bool, String)>,
}

/// The order for a new sort: the values that match `search`, Show first, then
/// Hide, then the rest, each group in the order of `values`.
pub fn sort(values: &[Item], search: &str) -> Order {
    let mut items = matching(values, search);
    items.sort_by_key(|item| match item.state {
        ValueState::Show => 0,
        ValueState::Hide => 1,
        ValueState::Off => 2,
    });
    Order {
        selected: items
            .iter()
            .filter(|item| item.state != ValueState::Off)
            .count(),
        rows: items
            .into_iter()
            .map(|item| (item.custom, item.key.clone()))
            .collect(),
    }
}

/// The order between two sorts: the rows of `prev` that are still listed stay
/// where they are, whatever their state is now, and new values are added at
/// the end. The selected group is as of the last sort.
pub fn hold(prev: &Order, values: &[Item], search: &str) -> Order {
    let items = matching(values, search);
    let listed: HashSet<(bool, &str)> = items
        .iter()
        .map(|item| (item.custom, item.key.as_str()))
        .collect();
    let is_listed = |(custom, key): &&(bool, String)| listed.contains(&(*custom, key.as_str()));

    let selected = prev
        .rows
        .iter()
        .take(prev.selected)
        .filter(is_listed)
        .count();
    let mut rows: Vec<(bool, String)> = prev.rows.iter().filter(is_listed).cloned().collect();

    let held: HashSet<(bool, &str)> = prev
        .rows
        .iter()
        .map(|(custom, key)| (*custom, key.as_str()))
        .collect();
    rows.extend(
        items
            .iter()
            .filter(|item| !held.contains(&(item.custom, item.key.as_str())))
            .map(|item| (item.custom, item.key.clone())),
    );
    Order { selected, rows }
}

/// The values whose text contains the trimmed `search`, ignoring case; all of
/// them for an empty search.
fn matching<'a>(values: &'a [Item], search: &str) -> Vec<&'a Item> {
    let needle = unicode_text::fold(search.trim());
    values
        .iter()
        .filter(|item| needle.is_empty() || unicode_text::folded(&item.shown).contains(&needle))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ValueState::{Hide, Off, Show};

    fn item(shown: &str, state: ValueState) -> Item {
        Item {
            key: unicode_text::fold(shown),
            shown: shown.to_string(),
            custom: false,
            state,
        }
    }

    fn custom(shown: &str, state: ValueState) -> Item {
        Item {
            custom: true,
            ..item(shown, state)
        }
    }

    fn keys(order: &Order) -> Vec<&str> {
        order.rows.iter().map(|(_, key)| key.as_str()).collect()
    }

    #[test]
    fn no_selection_keeps_base_order() {
        let order = sort(&[item("c", Off), item("a", Off), item("b", Off)], "");
        assert_eq!(keys(&order), ["c", "a", "b"]);
        assert_eq!(order.selected, 0);
    }

    #[test]
    fn show_comes_before_hide_and_groups_keep_base_order() {
        let values = [
            item("a", Off),
            item("b", Hide),
            item("c", Show),
            item("d", Off),
            item("e", Hide),
            item("f", Show),
        ];
        let order = sort(&values, "");
        assert_eq!(keys(&order), ["c", "f", "b", "e", "a", "d"]);
        assert_eq!(order.selected, 4);
    }

    #[test]
    fn selected_custom_sits_in_its_group_and_off_custom_leads_the_rest() {
        let values = [
            custom("off", Off),
            custom("hidden", Hide),
            item("top", Off),
            item("shown", Show),
        ];
        let order = sort(&values, "");
        assert_eq!(keys(&order), ["shown", "hidden", "off", "top"]);
        assert_eq!(order.selected, 2);
        assert_eq!(order.rows[1], (true, "hidden".to_string()));
        assert_eq!(order.rows[2], (true, "off".to_string()));
    }

    #[test]
    fn search_keeps_matches_only() {
        let values = [
            item("Alpha", Off),
            item("beta", Show),
            item("ALPINE", Show),
            item("Ärger", Off),
        ];
        let order = sort(&values, "  aLp ");
        assert_eq!(keys(&order), ["alpine", "alpha"]);
        assert_eq!(order.selected, 1);
        assert_eq!(keys(&sort(&values, "äR")), ["ärger"]);
        assert_eq!(sort(&values, "   ").rows.len(), 4);
        assert_eq!(
            hold(&sort(&values, ""), &values, "alp"),
            Order {
                selected: 1,
                rows: vec![(false, "alpine".to_string()), (false, "alpha".to_string())],
            }
        );
    }

    #[test]
    fn hold_keeps_a_row_in_place_after_its_state_changes() {
        let prev = sort(&[item("a", Show), item("b", Off), item("c", Off)], "");
        let order = hold(
            &prev,
            &[item("a", Off), item("b", Off), item("c", Show)],
            "",
        );
        assert_eq!(order, prev);
        assert_eq!(order.selected, 1);
    }

    #[test]
    fn hold_appends_new_values() {
        let prev = sort(&[item("a", Off), item("b", Show)], "");
        let order = hold(
            &prev,
            &[
                custom("a", Show),
                item("new", Show),
                item("a", Off),
                item("b", Show),
            ],
            "",
        );
        assert_eq!(
            order.rows,
            [
                (false, "b".to_string()),
                (false, "a".to_string()),
                (true, "a".to_string()),
                (false, "new".to_string()),
            ]
        );
        assert_eq!(order.selected, 1);
    }

    #[test]
    fn hold_drops_gone_values() {
        let prev = sort(&[item("a", Show), item("b", Hide), item("c", Off)], "");
        let order = hold(&prev, &[item("b", Hide), item("c", Off)], "");
        assert_eq!(keys(&order), ["b", "c"]);
        assert_eq!(order.selected, 1);
    }

    #[test]
    fn hold_ignores_a_changed_base_order() {
        let prev = sort(&[item("a", Off), item("b", Off), item("c", Off)], "");
        let order = hold(&prev, &[item("c", Off), item("b", Off), item("a", Off)], "");
        assert_eq!(order, prev);
    }
}
