//! The rows of the Patterns list and how they are ordered and narrowed
//! (design D4, D9, change `line-patterns`): pure, so it is tested without a
//! window.

use super::counts::Counted;
use super::drain::PatternId;
use super::recount::Recount;
use super::table::{PatternTable, level_rank};
use crate::model::LogLevel;

/// What the row of "Other messages" says in place of a template.
pub const OTHER_TEXT: &str = "Other messages";

/// One row of the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: PatternId,
    /// The template as the list shows it, every wildcard `∅`.
    pub text: String,
    pub counted: Counted,
    /// The highest LEVEL among the pattern's lines.
    pub level: Option<LogLevel>,
    /// The times of its first and last counted line (seconds).
    pub first_time: Option<f64>,
    pub last_time: Option<f64>,
    /// Whether Hide pattern is offered: not for "Other messages", and not for
    /// a pattern whose lines all come before the first timestamp.
    pub hideable: bool,
}

/// The rows of a recount, in id order, "Other messages" last. `time_of` gives
/// the time of a view row.
pub fn items(table: &PatternTable, recount: &Recount, time_of: &dyn Fn(usize) -> Option<f64>) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::with_capacity(recount.patterns.len() + 1);
    for (id, counted) in &recount.patterns {
        let (Some(t), Some(s)) = (table.template(*id), table.stats(*id)) else { continue };
        out.push(Item {
            id: *id,
            text: t.text(),
            counted: counted.clone(),
            level: s.level,
            first_time: counted.first.and_then(time_of),
            last_time: counted.last.and_then(time_of),
            hideable: s.hideable(),
        });
    }
    if let (Some(counted), Some(s)) = (&recount.other, table.stats(PatternId::OTHER)) {
        out.push(Item {
            id: PatternId::OTHER,
            text: OTHER_TEXT.to_string(),
            counted: counted.clone(),
            level: s.level,
            first_time: counted.first.and_then(time_of),
            last_time: counted.last.and_then(time_of),
            hideable: false,
        });
    }
    out
}

/// What a click on a header sorts by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sort {
    /// Most lines first.
    #[default]
    Count,
    /// Highest level first, then most lines.
    Level,
    /// The pattern that started last first ("what started late").
    First,
    /// The pattern that was seen last first ("what is still happening").
    Last,
}

/// What narrows the list.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Narrow {
    /// Find in patterns: contained in the text, case-folded.
    pub find: String,
    /// New since this time (seconds): patterns first seen at or after it are
    /// New; with `only_new` the list keeps only them.
    pub since: Option<f64>,
    pub only_new: bool,
    /// Level: only patterns whose highest LEVEL is one of these; empty: all of
    /// them. `Unknown` stands for the patterns with no known level.
    pub levels: Vec<LogLevel>,
}

/// Whether the pattern is New under `since`.
pub fn is_new(item: &Item, since: Option<f64>) -> bool {
    matches!((since, item.first_time), (Some(s), Some(t)) if t >= s)
}

/// The positions in `items` of the rows to show, in order.
pub fn arrange(items: &[Item], sort: Sort, narrow: &Narrow) -> Vec<usize> {
    let find = narrow.find.trim().to_lowercase();
    let mut shown: Vec<usize> = (0..items.len())
        .filter(|&i| {
            let it = &items[i];
            // Only new without a time (another Log Space, say) narrows nothing.
            (find.is_empty() || it.text.to_lowercase().contains(&find))
                && (!narrow.only_new || narrow.since.is_none() || is_new(it, narrow.since))
                && (narrow.levels.is_empty() || narrow.levels.contains(&it.level.unwrap_or(LogLevel::Unknown)))
        })
        .collect();
    let by_count = |a: &Item, b: &Item| b.counted.count.cmp(&a.counted.count).then(a.id.cmp(&b.id));
    // Times, newest first; a pattern with no time last.
    let newest = |a: Option<f64>, b: Option<f64>| match (a, b) {
        (Some(x), Some(y)) => y.total_cmp(&x),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    };
    shown.sort_by(|&i, &j| {
        let (a, b) = (&items[i], &items[j]);
        match sort {
            Sort::Count => by_count(a, b),
            Sort::Level => {
                let rank = |it: &Item| it.level.map_or(0, level_rank);
                rank(b).cmp(&rank(a)).then_with(|| by_count(a, b))
            }
            Sort::First => newest(a.first_time, b.first_time).then_with(|| by_count(a, b)),
            Sort::Last => newest(a.last_time, b.last_time).then_with(|| by_count(a, b)),
        }
    });
    shown
}

/// The ids of `order` (positions in `items`), in that order.
pub fn ids_of(items: &[Item], order: &[usize]) -> Vec<PatternId> {
    order.iter().filter_map(|&i| items.get(i)).map(|i| i.id).collect()
}

/// The order a Live list keeps while the pointer is over it: the patterns
/// that were there stay where they were, with their new numbers; a pattern
/// that is gone (or narrowed away) leaves; one that is new goes at the end,
/// in the order `fresh` has it. `fresh` is [`arrange`]'s positions.
pub fn hold(items: &[Item], fresh: &[usize], held: &[PatternId]) -> Vec<usize> {
    let at = |id: PatternId| fresh.iter().copied().find(|&i| items[i].id == id);
    let mut out: Vec<usize> = held.iter().filter_map(|&id| at(id)).collect();
    let mut seen: std::collections::HashSet<usize> = out.iter().copied().collect();
    out.extend(fresh.iter().copied().filter(|i| seen.insert(*i)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: u32, text: &str, count: usize, level: LogLevel, first: f64, last: f64) -> Item {
        Item {
            id: PatternId(id),
            text: text.to_string(),
            counted: Counted { count, ..Counted::default() },
            level: Some(level),
            first_time: Some(first),
            last_time: Some(last),
            hideable: true,
        }
    }

    fn sample() -> Vec<Item> {
        vec![
            item(0, "heartbeat ok seq ∅", 900, LogLevel::Info, 1.0, 100.0),
            item(1, "retry ∅/∅ after ∅", 40, LogLevel::Error, 10.0, 50.0),
            item(2, "Timeout talking to ∅", 40, LogLevel::Warn, 80.0, 90.0),
            item(3, "deploy finished", 1, LogLevel::Info, 95.0, 95.0),
        ]
    }

    fn ids(items: &[Item], v: &[usize]) -> Vec<u32> {
        v.iter().map(|&i| items[i].id.0).collect()
    }

    #[test]
    fn the_default_order_is_by_count() {
        let s = sample();
        assert_eq!(ids(&s, &arrange(&s, Sort::Count, &Narrow::default())), [0, 1, 2, 3]);
    }

    #[test]
    fn level_puts_the_worst_first_then_the_biggest() {
        let s = sample();
        assert_eq!(ids(&s, &arrange(&s, Sort::Level, &Narrow::default())), [1, 2, 0, 3]);
    }

    #[test]
    fn first_puts_the_latest_start_first() {
        let s = sample();
        assert_eq!(ids(&s, &arrange(&s, Sort::First, &Narrow::default())), [3, 2, 1, 0]);
    }

    #[test]
    fn last_puts_what_is_still_happening_first() {
        let s = sample();
        assert_eq!(ids(&s, &arrange(&s, Sort::Last, &Narrow::default())), [0, 3, 2, 1]);
    }

    #[test]
    fn a_pattern_with_no_time_goes_last_when_sorting_by_time() {
        let mut s = sample();
        s[0].first_time = None;
        assert_eq!(ids(&s, &arrange(&s, Sort::First, &Narrow::default()))[3], 0);
    }

    #[test]
    fn find_narrows_by_text_ignoring_case() {
        let s = sample();
        let n = Narrow { find: "timeout".into(), ..Narrow::default() };
        assert_eq!(ids(&s, &arrange(&s, Sort::Count, &n)), [2]);
        let n = Narrow { find: "∅/∅".into(), ..Narrow::default() };
        assert_eq!(ids(&s, &arrange(&s, Sort::Count, &n)), [1]);
    }

    #[test]
    fn a_chosen_level_keeps_the_patterns_whose_highest_level_it_is() {
        let mut s = sample();
        let of = |levels: &[LogLevel]| Narrow { levels: levels.to_vec(), ..Narrow::default() };
        assert_eq!(ids(&s, &arrange(&s, Sort::Count, &of(&[LogLevel::Error]))), [1]);
        assert_eq!(ids(&s, &arrange(&s, Sort::Count, &of(&[LogLevel::Error, LogLevel::Warn]))), [1, 2]);
        assert_eq!(ids(&s, &arrange(&s, Sort::Count, &of(&[LogLevel::Fatal]))), [0u32; 0]);
        // With Find: both narrow.
        let n = Narrow { find: "retry".into(), ..of(&[LogLevel::Warn]) };
        assert_eq!(arrange(&s, Sort::Count, &n).len(), 0);
        // No level and Unknown are "Unknown": in All levels, and chosen by it only.
        s[0].level = None;
        s[3].level = Some(LogLevel::Unknown);
        assert_eq!(arrange(&s, Sort::Count, &of(&[])).len(), 4);
        assert_eq!(ids(&s, &arrange(&s, Sort::Count, &of(&[LogLevel::Info]))), [0u32; 0]);
        assert_eq!(ids(&s, &arrange(&s, Sort::Count, &of(&[LogLevel::Unknown]))), [0, 3]);
    }

    #[test]
    fn only_new_without_a_time_narrows_nothing() {
        let s = sample();
        let n = Narrow { only_new: true, ..Narrow::default() };
        assert_eq!(arrange(&s, Sort::Count, &n).len(), 4);
    }

    #[test]
    fn a_held_list_keeps_its_order_while_the_numbers_move() {
        let mut s = sample();
        let order = arrange(&s, Sort::Count, &Narrow::default());
        let held = ids_of(&s, &order);
        assert_eq!(held, [PatternId(0), PatternId(1), PatternId(2), PatternId(3)]);
        // The small ones overtake the big one, and a new pattern comes: the order holds, the new one is last.
        s[0].counted.count = 5;
        s[3].counted.count = 2000;
        s.push(item(4, "brand new", 3000, LogLevel::Info, 99.0, 99.0));
        let fresh = arrange(&s, Sort::Count, &Narrow::default());
        assert_eq!(ids(&s, &fresh), [4, 3, 1, 2, 0]);
        assert_eq!(ids(&s, &hold(&s, &fresh, &held)), [0, 1, 2, 3, 4]);
        // A pattern that went (here: narrowed away by Find) leaves the held order.
        let n = Narrow { find: "deploy".into(), ..Narrow::default() };
        let fresh = arrange(&s, Sort::Count, &n);
        assert_eq!(ids(&s, &hold(&s, &fresh, &held)), [3]);
    }

    #[test]
    fn only_new_keeps_patterns_first_seen_since() {
        let s = sample();
        let n = Narrow { since: Some(80.0), only_new: true, ..Narrow::default() };
        assert_eq!(ids(&s, &arrange(&s, Sort::Count, &n)), [2, 3]);
        assert!(is_new(&s[3], Some(95.0)));
        assert!(!is_new(&s[1], Some(95.0)));
        assert!(!is_new(&s[1], None));
        // Without Only new every pattern shows, New or not.
        let n = Narrow { since: Some(80.0), ..Narrow::default() };
        assert_eq!(arrange(&s, Sort::Count, &n).len(), 4);
    }
}
