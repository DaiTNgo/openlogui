//! Where the details are: beside the list, with a splitter, in a group wide enough, under it in a
//! narrower one (ticket patterns-ux/04). The widths, the one kept for the whole app, and the splitter.

use super::Tab;
use super::details::{DETAILS_MAX_W, DETAILS_W};
use crate::kit::*;
use log_core::files::config_file::ConfigFile;
use nsh_core::prelude::*;

/// The least width of the group that takes the details beside the list.
const BESIDE_W: f32 = 660.0;
/// The least the list and the details keep beside each other.
const LIST_MIN: f32 = 360.0;
const DETAILS_MIN: f32 = 300.0;
/// Under the list, the details' share of the height, and the rows of the list that stay in sight however
/// low the group is.
pub(super) const BELOW_MAX: f32 = 0.58;
const ROWS_KEPT: f32 = 3.0;
/// The group's width before it is measured: one with the details beside the list.
pub(super) const UNMEASURED_W: f32 = 1200.0;

pub(super) fn is_beside(width: f32) -> bool {
    width >= BESIDE_W
}

/// How narrow and how wide the details may be beside the list in a group `width` wide.
fn range(width: f32) -> (f32, f32) {
    (DETAILS_MIN, (width - LIST_MIN).max(DETAILS_MIN))
}

/// The details' width in a group `width` wide: the one kept, else their share of it, narrowed or
/// widened to what fits. The one kept is not changed by this.
pub(super) fn details_w(width: f32, kept: Option<f32>) -> f32 {
    let (lo, hi) = range(width);
    kept.unwrap_or_else(|| (width * DETAILS_W).min(DETAILS_MAX_W)).clamp(lo, hi)
}

/// Where the pointer, `dx` from where it took the splitter, puts details that were `start` wide: the
/// splitter is on their left edge, so they grow as it goes left.
fn dragged(start: f32, dx: f32, (lo, hi): (f32, f32)) -> f32 {
    (start - dx).clamp(lo, hi)
}

/// The least height of the list while the details are under it: its titles, some rows, and the fold of the
/// patterns the Scope hides if there is one.
pub(super) fn list_min_h(under: bool, hidden: bool) -> f32 {
    match (under, hidden) {
        (false, _) => 0.0,
        (true, false) => (ROWS_KEPT + 1.0) * size::text_h(size::ROW_H) + sp::XXS,
        (true, true) => (ROWS_KEPT + 2.0) * size::text_h(size::ROW_H) + sp::SM,
    }
}

/// The config file the details' width is kept in, for the whole app: a number on a line of its own.
fn file() -> ConfigFile {
    ConfigFile::named("patterns.tsv", "Patterns width").lines(|line| line.trim().parse::<f32>().is_ok())
}

fn from_text(text: &str) -> Option<f32> {
    text.lines().find_map(|line| line.trim().parse::<f32>().ok()).filter(|v| v.is_finite() && *v > 0.0)
}

/// The width kept from before.
pub(super) fn load() -> Option<f32> {
    from_text(&file().text())
}

/// Keeps `v` (`None`: the usual width).
fn keep(tab: Tab, v: Option<f32>) {
    if tab.kept.get_untracked() != v {
        tab.kept.set(v);
        file().save(&v.map_or(String::new(), |v| format!("{v}\n")));
    }
}

/// The splitter on the details' left edge. Make it only while they are beside the list.
pub(super) fn splitter(tab: Tab) -> View {
    let drag = split_drag(
        tab.split,
        tab.guide,
        move || {
            let width = tab.width.get_untracked();
            (range(width), details_w(width, tab.kept.get_untracked()))
        },
        |range, start, dx| dragged(start, dx, range),
        move |_, v| keep(tab, Some(v)),
    );
    split_strip(&drag, move || keep(tab, None))
        .left(move || Length::from(px(tab.width.get() - details_w(tab.width.get(), tab.kept.get()) - HANDLE_W / 2.0)))
        .label("Drag to resize the pattern's details; double-click for their usual width")
        .test_id("patterns-split")
}

/// While the splitter is held: the line where the details would start, with the width it stands for.
pub(super) fn guide(tab: Tab) -> impl IntoElement {
    when(move || tab.split.get().is_some(), move || {
        guide_line("patterns-split-guide", move || tab.width.get() - tab.guide.get(), size::text_h(size::ROW_H) + sp::SM, move || tab.guide.get())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beside_from_660() {
        assert!(!is_beside(360.0) && !is_beside(659.0) && is_beside(660.0) && is_beside(1200.0));
    }

    #[test]
    fn the_usual_width_is_a_share_of_the_group_within_the_minimums() {
        assert_eq!(details_w(660.0, None), 300.0);
        assert_eq!(details_w(1000.0, None), 440.0);
        assert_eq!(details_w(2000.0, None), 520.0);
    }

    #[test]
    fn a_kept_width_is_narrowed_to_what_fits() {
        assert_eq!(details_w(1200.0, Some(700.0)), 700.0);
        assert_eq!(details_w(800.0, Some(700.0)), 440.0);
        assert_eq!(details_w(660.0, Some(700.0)), 300.0);
        assert_eq!(details_w(1200.0, Some(100.0)), 300.0);
    }

    #[test]
    fn a_drag_stops_at_the_minimums() {
        let r = range(1200.0);
        assert_eq!(dragged(500.0, -100.0, r), 600.0);
        assert_eq!(dragged(500.0, -5000.0, r), 840.0);
        assert_eq!(dragged(500.0, 5000.0, r), 300.0);
    }

    #[test]
    fn the_kept_width_reads_back() {
        assert_eq!(from_text("420\n"), Some(420.0));
        assert_eq!(from_text(""), None);
        assert_eq!(from_text("wide"), None);
        assert_eq!(from_text("-3"), None);
        // A line of a newer version stays after it, and is no width.
        assert_eq!(from_text("420\nlist\t300\n"), Some(420.0));
        assert_eq!(from_text("list\t300\n"), None);
    }
}
