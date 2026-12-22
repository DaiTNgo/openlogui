//! Row Order of a Live Log Space, and rebuilding it.

use log_core::row_order::RowOrder;
use std::collections::BTreeMap;
use super::pump::rows_now;
use super::pump::tick_space;
use super::state::with_space;
use crate::ws::*;
use nsh_core::prelude::*;

/// The Row Order the Live Log Space `id` opens with: the one kept with it
/// (`SpaceEntry::row_order`), else Received. A new space may be given another
/// by the environment variable named in [`log_core::row_order::ENV_LIVE_ORDER`]
/// (tests that read a merged timeline set Time with it).
pub(crate) fn kept_row_order(w: Ws, id: u64) -> RowOrder {
    let kept = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).and_then(|e| e.row_order));
    kept.filter(|o| o.allowed(true)).unwrap_or_else(log_core::row_order::live_default)
}

/// The order the user listed the files of the Live Log Space `id` in
/// (`SpaceEntry::file_order`); empty: as they are held.
pub(crate) fn kept_file_order(w: Ws, id: u64) -> Vec<usize> {
    w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| e.file_order.clone()).unwrap_or_default())
}

/// The Live Log Space `id` is ordered by `order` from now on: its rows are
/// built again at once, from the order the lines came in or by time or file.
/// The line at the top of the view and the selected line stay (`keep_place`
/// maps the selection by the row key; the top row is found again here and
/// the list scrolled to it); with Follow on the view goes to the newest row
/// of the new order. `false` when it is no Live Log Space here, or it cannot
/// have `order`.
pub(crate) fn switch_row_order(w: Ws, id: u64, order: RowOrder) -> bool {
    // The line at the top of the Main View: by its key, which no order changes.
    let following = w.live.at_end.get_untracked();
    let main = w.file.with_untracked(|f| f.as_ref().is_some_and(|f| f.id == id && f.part.is_none()));
    let top = w
        .live
        .view_rows
        .get_untracked()
        .filter(|_| main && !following)
        .and_then(|(top, _)| w.file.with_untracked(|f| f.as_ref().and_then(|f| f.space.row_key(top))));
    let Some(changed) = with_space(id, |ls| ls.set_row_order(order)) else { return false };
    if !changed {
        return true;
    }
    tick_space(w, id, true);
    // A File View shows its file in the file's own order: nothing moved there.
    if !main {
        return true;
    }
    // Rows were not added: what the build says is new below the view is not.
    w.live.unseen.set(0);
    if following {
        w.list.scroll_to_end(false);
        return true;
    }
    if let Some(key) = top {
        let found = w.file.with_untracked(|f| f.as_ref().filter(|f| f.id == id && f.part.is_none()).map(|f| rows_now(&f.space, [(key, usize::MAX)].into())));
        if let Some(n) = found.and_then(|rows| rows.get(&key).copied()).filter(|&n| n != usize::MAX) {
            w.list.scroll_to_index(n as u32, percentage(0.0), px(0.0), false);
        }
    }
    true
}

/// Builds the Live Log Space `id` again now with what it holds (its files were put in another order).
pub(crate) fn rebuild_now(w: Ws, id: u64) {
    let listed = kept_file_order(w, id);
    if with_space(id, |ls| {
        ls.set_listed(listed);
        ls.force_rebuild()
    })
    .is_some()
    {
        tick_space(w, id, true);
    }
}

/// The Clock Offsets and the switch of the Live Log Space `id` go in its
/// entry, which is saved (`SpaceEntry::clock_offsets`, `raw_time`).
pub(super) fn keep_clock(w: Ws, id: u64, offsets: Option<BTreeMap<String, i64>>, raw: Option<bool>) {
    crate::spaces::update_entries(w, |v| {
        if let Some(e) = v.iter_mut().find(|e| e.id == id) {
            if let Some(offsets) = offsets {
                e.clock_offsets = offsets;
            }
            if let Some(raw) = raw {
                e.raw_time = raw;
            }
        }
    });
}
