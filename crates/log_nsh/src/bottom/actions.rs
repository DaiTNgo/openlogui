//! What the Bottom View does: what shows where, open, hide, toggle, move a group between columns.

use crate::ws::*;
use super::layout::{KINDS, MAX_COLS, N_GROUPS, Slot, idx, name_of};
use nsh_core::element::desktop::MenuItem;
use nsh_core::prelude::*;
use super::dnd::share_widths;
use super::layout::FpTab;
use super::layout::Layout;

// ----- what shows where --------------------------------------------------------------

/// The Terminal group is there only on a Live Log Space that follows a
/// Device, the OpenTelemetry group only on one with telemetry; the others
/// always. They read signals set apart, not the shown space: a Live batch
/// does not run again what reads it (`cols`, `active`, the open tab's body).
pub fn present(w: Ws, k: FpTab) -> bool {
    match k {
        FpTab::Terminal => crate::live::console::has_terminal(w),
        FpTab::Otel => w.bottom.otel_here.get(),
        _ => true,
    }
}

/// What is said when group `k` is asked for where it is not there.
pub(crate) fn absent_text(k: FpTab) -> &'static str {
    if k == FpTab::Otel { crate::otel::traces::NO_TELEMETRY } else { crate::terminal::NO_DEVICE }
}

/// Keeps `otel_here` right: looked at again only when another Log Space
/// shows, its lineage changes, or its first line comes (a Live one starts empty).
pub(super) fn watch_telemetry(w: Ws) {
    let seen = std::cell::Cell::new(None::<Option<(u64, u64, bool)>>);
    effect(move || {
        let key = w.file.with(|f| f.as_ref().map(|f| (f.id, f.space.lineage(), f.space.len() > 0)));
        if seen.replace(Some(key)) == Some(key) {
            return;
        }
        untracked(|| {
            let here = w.file.with(|f| f.as_ref().is_some_and(|f| crate::otel::has_telemetry(&f.space)));
            if w.bottom.otel_here.get() != here {
                w.bottom.otel_here.set(here);
            }
        });
    });
}

/// Which groups are there, by `idx`.
pub(crate) fn presence(w: Ws) -> [bool; N_GROUPS] {
    KINDS.map(|k| present(w, k))
}

/// Where group `k` sits (tracked: the arrangement only).
pub fn slot(w: Ws, k: FpTab) -> Slot {
    w.bottom.arrangement.with(|a| a.0[idx(k)])
}

/// The open group of column `c` (tracked).
pub fn open_in(w: Ws, c: usize) -> FpTab {
    w.bottom.opens.with(|o| o[c.min(MAX_COLS - 1)])
}

/// Group `k` sits in a column of the Bottom View (not in a window of its own).
pub fn in_column(w: Ws, k: FpTab) -> bool {
    slot(w, k).col().is_some()
}

/// Group `k` is the open one of its column.
pub fn is_open(w: Ws, k: FpTab) -> bool {
    slot(w, k).col().is_some_and(|c| open_in(w, c) == k)
}

/// The open group of the column the user works in (the MCP state reads it).
pub fn open_group(w: Ws) -> Option<FpTab> {
    active(w)
}

/// Whether group `k` is in sight now, wherever it sits.
pub fn in_sight(w: Ws, k: FpTab) -> bool {
    present(w, k)
        && match slot(w, k) {
            Slot::Col(_) => w.focus_open.get() && is_open(w, k),
            Slot::Window => true,
        }
}

/// The columns drawn, left to right: each one's index in the layout and
/// its groups there (a column of absent groups only is not drawn).
pub(crate) fn cols(w: Ws) -> Vec<(usize, Vec<FpTab>)> {
    let _ = w.bottom.arrangement.get();
    let l = w.bottom.layout.get_untracked();
    (0..l.n_cols())
        .map(|c| (c, l.column(c).into_iter().filter(|&k| present(w, k)).collect::<Vec<_>>()))
        .filter(|(_, g)| !g.is_empty())
        .collect()
}

/// The open group of the column the user works in, the one whose open tab
/// is lit (tracked): the column of the group last pressed in or opened,
/// else the first column drawn. None while nothing shows.
pub fn active(w: Ws) -> Option<FpTab> {
    let f = w.bottom.focused.get();
    let drawn = cols(w);
    let c = slot(w, f).col().filter(|&c| present(w, f) && drawn.iter().any(|d| d.0 == c)).or_else(|| drawn.first().map(|d| d.0))?;
    let o = open_in(w, c);
    present(w, o).then_some(o)
}

/// Group `k`'s column is the one the user works in now.
pub fn focus_part(w: Ws, k: FpTab) {
    if w.bottom.focused.get_untracked() != k {
        w.bottom.focused.set(k);
    }
}

/// Each column's open group made right: one of its own that is there.
pub(super) fn fix_open(w: Ws) {
    let _ = w.bottom.arrangement.get();
    let l = w.bottom.layout.get_untracked();
    let opens = w.bottom.opens.get();
    let mut fixed = opens;
    for c in 0..l.n_cols() {
        let col = l.column(c);
        if !(col.contains(&opens[c]) && present(w, opens[c])) {
            if let Some(&k) = col.iter().find(|&&k| present(w, k)) {
                fixed[c] = k;
            }
        }
    }
    if fixed != opens {
        untracked(|| w.bottom.layout.update(|l| l.open = fixed));
    }
}

/// Group `k` becomes the open one of its column (a press on its tab).
pub(crate) fn show(w: Ws, k: FpTab) {
    if !is_open(w, k) && slot(w, k).col().is_some() {
        w.bottom.layout.update(|l| *l = l.opened(k));
    }
}

/// The Bottom View shows or hides, as it is (its columns stay).
pub fn set_open(w: Ws, on: bool) {
    w.bottom.open.set(on);
}

/// Group `k` was asked for where it is not there: says why at the edge of the Bottom View, where it would open
/// (`shell::absent_note`). In the status bar when an agent asked, or a page hides that edge.
pub(super) fn say_absent(w: Ws, k: FpTab) {
    if crate::ws::agent_acts() || w.page.with_untracked(|p| p.is_some()) {
        w.say(absent_text(k).to_string());
    } else {
        w.bottom.absent.set(Some(k));
    }
}

/// Shows the Bottom View on group `k` (⇧⌘F, ⇧⌘B, ⌃`, ⌘I, a tab's press).
pub fn open_on(w: Ws, k: FpTab) {
    if !present(w, k) {
        match k {
            // Why, and "Choose a Reader Plugin…" (spec `otel-viewer`).
            FpTab::Otel => crate::otel::traces::say_no_telemetry(w),
            FpTab::Terminal => say_absent(w, k),
            _ => {}
        }
        return;
    }
    w.bottom.open.set(true);
    if slot(w, k).col().is_some() {
        show(w, k);
        focus_part(w, k);
        w.bottom.reveal(k);
    }
    if k == FpTab::Terminal {
        crate::live::console::show(w);
        crate::live::console::focus(w);
    }
}

/// ⌘J and the status bar's button: hides or shows the Bottom View, at any
/// time; hidden, it keeps its columns. It does not show by itself after
/// that in this opening of the Log Space.
pub fn toggle(w: Ws) {
    w.bottom.auto_done.set(true);
    w.bottom.open.set(!w.focus_open.get_untracked());
}

/// What Search and the Filter are now: whether Search is set, and how many Filter conditions there are.
fn search_and_filter(w: Ws) -> (bool, usize) {
    (w.search.query().with(|q| !q.trim().is_empty()), w.filter.filter().with(|f| f.active_count()))
}

/// Puts back a Log Space's view (`put`, which sets its Search and Filter),
/// then whether its Bottom View shows and showed by itself: what `put` sets
/// does not count as the user's first Search or Filter.
pub fn restore(w: Ws, shown: bool, auto_done: bool, put: impl FnOnce()) {
    w.bottom.restoring.set(true);
    put();
    w.bottom.open.set(shown);
    w.bottom.auto_done.set(auto_done);
    w.bottom.seen.set(untracked(|| search_and_filter(w)));
    w.bottom.restoring.set(false);
}

/// The first Search (empty to set) or Filter condition added in this
/// opening of the Log Space shows the Bottom View on the Focus Tab, once.
pub(super) fn auto_show(w: Ws) {
    effect(move || {
        let now = search_and_filter(w);
        untracked(|| {
            let before = w.bottom.seen.get();
            w.bottom.seen.set(now);
            if w.bottom.restoring.get() || w.bottom.auto_done.get() || w.file.with(|f| f.is_none()) {
                return;
            }
            if (now.0 && !before.0) || now.1 > before.1 {
                w.bottom.auto_done.set(true);
                if !w.focus_open.get() {
                    open_on(w, FpTab::Focus);
                }
            }
        });
    });
}

/// Where a "Move" sends a group.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MoveTo {
    /// A new column just left of its own (right when true).
    Split(bool),
    /// Column `c`, at its end.
    Join(usize),
    /// The end of the first column.
    First,
    Window,
}

/// Moves group `k` and shows it there; a new column gives every column an equal share.
pub fn move_to(w: Ws, k: FpTab, to: MoveTo) {
    let before = w.bottom.layout.get_untracked();
    let from = before.col(k);
    let after = match to {
        MoveTo::Split(right) => match from {
            Some(c) => before.split(k, c, right),
            None => before.back(k).normalized(),
        },
        MoveTo::Join(c) => before.join(k, c, None),
        MoveTo::First => before.back(k),
        MoveTo::Window => before.to_window(k),
    };
    if after == before {
        return;
    }
    w.bottom.layout.set(after.opened(k));
    if to != MoveTo::Window {
        w.bottom.open.set(true);
        focus_part(w, k);
        if after.n_cols() != before.n_cols() {
            share_widths(w);
        }
    }
    if k == FpTab::Terminal {
        crate::live::console::show(w);
    }
}

/// Every group back in one column, at the first sizes; the Bottom View keeps showing or not.
pub fn reset(w: Ws) {
    w.bottom.layout.set(Layout::default());
    w.say("Panel layout reset".to_string());
}

/// The places menu of group `k` (its place icon, a right click on its tab):
/// Split Left and Split Right (dimmed while it is alone in its column),
/// Move to ▸ each other column (named by its groups), Open in new window.
/// `first` runs before a pick (a right click on a tab that is not open
/// makes it the one the pick moves).
pub fn place_items(w: Ws, k: FpTab, first: impl Fn() + Clone + 'static) -> Vec<MenuItem> {
    let drawn = untracked(|| cols(w));
    let own = untracked(|| slot(w, k).col());
    let alone = own.is_some_and(|c| drawn.iter().find(|d| d.0 == c).is_some_and(|d| d.1.len() <= 1));
    let item = |label: String, to: MoveTo, off: bool| {
        let first = first.clone();
        MenuItem::new(label).disabled(off).on_select(move || {
            first();
            move_to(w, k, to);
        })
    };
    let mut items = vec![item("Split Left".into(), MoveTo::Split(false), alone), item("Split Right".into(), MoveTo::Split(true), alone)];
    let others: Vec<MenuItem> = drawn
        .iter()
        .filter(|d| Some(d.0) != own)
        .map(|(c, groups)| item(groups.iter().map(|&g| name_of(g)).collect::<Vec<_>>().join(" · "), MoveTo::Join(*c), false))
        .collect();
    if !others.is_empty() {
        items.push(MenuItem::submenu("Move to", others));
    }
    items.push(item("Open in new window".into(), MoveTo::Window, false));
    items
}

/// Hide Inspector, Close Terminal: the group goes out of sight, into a
/// column (⌘I, ⌃` bring it back). Another group of its column opens; alone,
/// it joins the first other column without opening there; when no other
/// column is drawn, the Bottom View hides.
pub fn hide(w: Ws, k: FpTab) {
    let l = w.bottom.layout.get_untracked();
    if l.col(k).is_none() {
        w.bottom.layout.set(l.back(k));
    }
    let l = w.bottom.layout.get_untracked();
    let Some(c) = l.col(k) else { return };
    if l.open[c] != k {
        return;
    }
    let drawn = untracked(|| cols(w));
    if let Some(&o) = l.column(c).iter().find(|&&o| o != k && present(w, o)) {
        w.bottom.layout.update(|l| *l = l.opened(o));
    } else if let Some(&(other, _)) = drawn.iter().find(|d| d.0 != c) {
        let open = l.open[other];
        w.bottom.layout.update(|l| *l = l.join(k, other, None));
        // Its column went; the one it joined keeps its open group.
        let keep = w.bottom.layout.get_untracked();
        if let Some(j) = keep.col(open) {
            w.bottom.layout.update(|l| l.open[j] = open);
        }
    } else {
        w.bottom.open.set(false);
    }
}

/// ⌘I and ⌃`: the group shows, or hides when it is in sight.
pub(super) fn toggle_part(w: Ws, k: FpTab) {
    if in_sight(w, k) { hide(w, k) } else { open_on(w, k) }
}
