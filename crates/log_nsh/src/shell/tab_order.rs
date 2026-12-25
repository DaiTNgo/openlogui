//! The order of the user's tabs in the tab bar: those of Log Spaces and File Views (`Ws::tabs`) and those of
//! pages (`Ws::pages`) in one row, as the user dragged them (`Ws::tab_order`). Until a tab is dragged the Log
//! Spaces come first, then the pages.

use crate::spaces::entry::TabRef;
use crate::ws::*;
use nsh_core::prelude::*;

/// Once a tab was dragged, keeps the order of the tabs that are open: one that closes lets go of
/// its place, one that opens gets one.
pub fn install(w: Ws) {
    effect(move || {
        let strip = user_strip(w);
        if w.tab_order.with(|order| !order.is_empty() && *order != strip) {
            set_tab_order(w, strip);
        }
    });
}

/// Puts back the order of the last run (`order`, empty: no tab was dragged), once its tabs are back.
pub(super) fn restore(w: Ws, order: Vec<StripTab>) {
    if order.is_empty() {
        return;
    }
    batch(|| {
        set_tab_order(w, order);
        let strip = untracked(|| user_strip(w));
        sort_pages(w, &strip);
        set_tab_order(w, strip);
    });
}

/// `Ws::pages` (which agents are told, `get_state`) in the order of `strip`.
fn sort_pages(w: Ws, strip: &[StripTab]) {
    let mut pages = w.pages.get_untracked();
    pages.sort_by_key(|p| strip.iter().position(|t| matches!(t, StripTab::Page(q) if q == p)));
    if pages != w.pages.get_untracked() {
        w.pages.set(pages);
    }
}

/// The key of the user's tab `t`.
pub(super) fn key_of(t: &TabRef) -> StripTab {
    StripTab::Log(t.space, t.part)
}

/// Where the user's tab `s` is in `tabs` (`Ws::tabs`); None for a page's.
pub(super) fn place_of(tabs: &[TabRef], s: &StripTab) -> Option<usize> {
    tabs.iter().position(|t| t.is_user() && key_of(t) == *s)
}

/// The user's tabs, left to right. Tracked.
pub(super) fn user_strip(w: Ws) -> Vec<StripTab> {
    let logs: Vec<StripTab> = w.tabs.with(|v| v.iter().filter(|t| t.is_user()).map(key_of).collect());
    let pages: Vec<StripTab> = w.pages.with(|v| v.iter().cloned().map(StripTab::Page).collect());
    w.tab_order.with(|order| arrange(order, &logs, &pages))
}

/// `logs` and `pages` in the order kept (`order`). One it does not have yet: a Log Space's goes after the one
/// before it in `logs`, a page's to the end.
fn arrange(order: &[StripTab], logs: &[StripTab], pages: &[StripTab]) -> Vec<StripTab> {
    let mut out: Vec<StripTab> = order.iter().filter(|t| logs.contains(t) || pages.contains(t)).cloned().collect();
    for (i, t) in logs.iter().enumerate().filter(|(_, t)| !order.contains(t)) {
        let before = i.checked_sub(1).and_then(|p| out.iter().position(|o| *o == logs[p]));
        out.insert(before.map_or(0, |p| p + 1), t.clone());
    }
    out.extend(pages.iter().filter(|t| !order.contains(t)).cloned());
    out
}

/// Where a drop puts a tab: before, or after (`after`), the user's tab `to`.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct DropAt {
    pub(super) to: StripTab,
    pub(super) after: bool,
}

/// `strip` with `from` dropped at `at`. None when that changes nothing.
fn moved(strip: &[StripTab], from: &StripTab, at: &DropAt) -> Option<Vec<StripTab>> {
    let mut out: Vec<StripTab> = strip.iter().filter(|t| *t != from).cloned().collect();
    if out.len() == strip.len() {
        return None;
    }
    let to = out.iter().position(|t| *t == at.to)?;
    out.insert(if at.after { to + 1 } else { to }, from.clone());
    (out != strip).then_some(out)
}

/// Whether dropping `from` at `at` moves it.
pub(super) fn moves(w: Ws, from: &StripTab, at: &DropAt) -> bool {
    moved(&untracked(|| user_strip(w)), from, at).is_some()
}

/// Moves the user's tab `from` to `at`. `Ws::tabs` (kept across
/// restarts) and `Ws::pages` follow the new order; Agent Tabs keep their places.
pub(super) fn move_tab(w: Ws, from: &StripTab, at: &DropAt) {
    let Some(order) = moved(&untracked(|| user_strip(w)), from, at) else { return };
    let place = |t: &StripTab| order.iter().position(|o| o == t);
    let tabs = w.tabs.get_untracked();
    let mut mine: Vec<TabRef> = tabs.iter().filter(|t| t.is_user()).copied().collect();
    mine.sort_by_key(|t| place(&key_of(t)));
    let mut mine = mine.into_iter();
    let sorted: Vec<TabRef> = tabs.iter().map(|t| if t.is_user() { mine.next().unwrap_or(*t) } else { *t }).collect();
    batch(|| {
        // Put somewhere by hand: it stays.
        keep_tab(w, from);
        if sorted != tabs {
            crate::spaces::set_tabs(w, sorted);
        }
        sort_pages(w, &order);
        set_tab_order(w, order);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(id: u64) -> StripTab {
        StripTab::Log(id, None)
    }

    fn page(n: &str) -> StripTab {
        StripTab::Page(Page::Device(n.into()))
    }

    fn dropped(strip: &[StripTab], from: StripTab, to: StripTab, after: bool) -> Option<Vec<StripTab>> {
        moved(strip, &from, &DropAt { to, after })
    }

    #[test]
    fn until_a_drag_the_pages_come_after_the_log_spaces() {
        assert_eq!(arrange(&[], &[log(1), log(2)], &[page("a"), page("b")]), [log(1), log(2), page("a"), page("b")]);
    }

    #[test]
    fn a_new_tab_leaves_the_dragged_order_as_it_is() {
        let order = [page("a"), log(2), log(1)];
        // A Log Space's goes after the last one, a page's to the end, a closed one is gone.
        assert_eq!(arrange(&order, &[log(2), log(1), log(3)], &[page("a"), page("b")]), [page("a"), log(2), log(1), log(3), page("b")]);
        assert_eq!(arrange(&order, &[log(1)], &[page("a")]), [page("a"), log(1)]);
    }

    #[test]
    fn a_closed_tab_lets_go_of_its_place() {
        // 2, 1, 3 as dragged: 1 closes, opens again after the last, then 4 opens.
        let kept = arrange(&[log(2), log(1), log(3)], &[log(2), log(3)], &[]);
        let kept = arrange(&kept, &[log(2), log(3), log(1)], &[]);
        assert_eq!(kept, [log(2), log(3), log(1)]);
        assert_eq!(arrange(&kept, &[log(2), log(3), log(1), log(4)], &[]), [log(2), log(3), log(1), log(4)]);
    }

    #[test]
    fn a_file_taken_out_leaves_the_file_views_in_their_places() {
        let part = |p| StripTab::Log(7, Some(p));
        let order = [part(1), page("a"), part(2), part(0), StripTab::Log(8, Some(2))];
        let kept: Vec<StripTab> = order.into_iter().filter_map(|t| t.without_file(7, 0)).collect();
        assert_eq!(kept, [part(0), page("a"), part(1), StripTab::Log(8, Some(2))]);
    }

    #[test]
    fn a_tab_goes_before_or_after_another_of_either_kind() {
        let strip = [log(1), log(2), page("a")];
        assert_eq!(dropped(&strip, page("a"), log(1), false), Some(vec![page("a"), log(1), log(2)]));
        assert_eq!(dropped(&strip, log(1), page("a"), true), Some(vec![log(2), page("a"), log(1)]));
    }

    #[test]
    fn a_drop_where_the_tab_is_changes_nothing() {
        let strip = [log(1), log(2), page("a")];
        assert_eq!(dropped(&strip, log(2), log(1), true), None);
        assert_eq!(dropped(&strip, log(2), page("a"), false), None);
        assert_eq!(dropped(&strip, log(2), log(2), true), None);
        // A tab closed meanwhile.
        assert_eq!(dropped(&strip, log(9), log(1), true), None);
    }
}
