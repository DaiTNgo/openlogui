//! Which columns of the Patterns list a log has anything for, and the line that says why one is not
//! there (ticket patterns-ux/08). A column that has appeared stays; one is missing only once a Scan is
//! done and no pattern has had it.

use super::*;
use std::collections::HashSet;

/// Below this width of the list, with the details beside it, First and Last are not drawn.
const ENDS_MIN_W: f32 = 660.0;
/// The lines read to find whether another Log Format would read a time or a level.
const SAMPLE: usize = 200;

/// What the patterns of one model have had so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Found {
    /// The model it is about (0: none yet).
    model: usize,
    level: bool,
    time: bool,
    /// A count of a finished Scan had patterns.
    done: bool,
}

impl Found {
    /// With the patterns of one more count of `model`; `complete`: its Scan had ended.
    pub(super) fn with(self, model: usize, items: &[Item], complete: bool) -> Found {
        let had = if self.model == model { self } else { Found { model, ..Found::default() } };
        Found {
            model,
            level: had.level || items.iter().any(|i| i.level.is_some_and(|l| l != log_core::model::LogLevel::Unknown)),
            time: had.time || items.iter().any(|i| i.first_time.is_some() || i.last_time.is_some()),
            done: had.done || (complete && !items.is_empty()),
        }
    }
}

/// What is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Columns {
    /// The log has levels: the Level column, its sort and the level control.
    pub level: bool,
    /// The log has times: their sorts, New since, and When by time.
    pub time: bool,
    /// The First and Last columns: the log has times and the list the width.
    pub ends: bool,
    /// The When column: the list has the width for all of it, or no details beside it that show the chart.
    pub when: bool,
}

/// `list_w`: the list's own width while the details are beside it, else `None`. `pattern_w`: what the widest
/// pattern takes. Beside the details a When that would be cut at the list's edge is not drawn: they show the
/// chart of the chosen pattern, larger.
pub(super) fn decide(found: Found, list_w: Option<f32>, pattern_w: f32) -> Columns {
    let level = found.level || !found.done;
    let time = found.time || !found.done;
    let all = Columns { level, time, ends: time && list_w.is_none_or(|w| w >= ENDS_MIN_W), when: true };
    Columns { when: list_w.is_none_or(|w| super::list::row_w(all, pattern_w) <= w), ..all }
}

/// What the line says; `None` while nothing is missing.
pub(super) fn missing_text(c: Columns) -> Option<&'static str> {
    match (c.time, c.level) {
        (false, false) => Some("These lines have no time or level of their own."),
        (false, true) => Some("These lines have no time of their own."),
        (true, false) => Some("These lines have no level of their own."),
        (true, true) => None,
    }
}

/// Keeps `Tab::found` up to date, and lets go of a sort or a narrowing whose column is gone: it must not
/// order or hide patterns with nothing on screen to say so. Call once, under the group's body.
pub(super) fn follow(tab: Tab) {
    effect(move || {
        let next = tab.snap.with(|s| s.as_ref().map(|s| untracked(|| tab.found.get()).with(s.model, &s.items, s.complete)));
        if let Some(next) = next {
            if untracked(|| tab.found.get()) != next {
                tab.found.set(next);
            }
        }
    });
    effect(move || {
        let c = tab.cols.get();
        untracked(|| {
            let sort = tab.sort.get();
            if (!c.level && sort == Sort::Level) || (!c.time && matches!(sort, Sort::First | Sort::Last)) {
                tab.sort.set(Sort::Count);
            }
            if !c.level && !tab.levels.with(Vec::is_empty) {
                tab.levels.set(Vec::new());
            }
            if !c.time && !tab.since.with(String::is_empty) {
                tab.only_new.set(false);
                tab.since.set(String::new());
            }
        });
    });
}

thread_local! {
    /// The Log Spaces (their keys) whose line was closed, for the run.
    static CLOSED: RefCell<HashSet<u64>> = RefCell::new(HashSet::new());
}

/// The line over the list: what the lines do not have, "Choose log format…" when another Log Format
/// would read it, and ×.
pub(super) fn line(w: Ws, tab: Tab) -> View {
    let closed = signal(0u64);
    let offer = signal(false);
    // What the line is about: the Log Space, its build and what is missing.
    let about = computed(move || {
        let _ = closed.get();
        let (key, lineage) = w.file.with(|f| f.as_ref().map(|f| (f.key(), f.space.lineage())))?;
        if CLOSED.with(|c| c.borrow().contains(&key)) {
            return None;
        }
        // Not about the patterns of the Log Space shown before this one.
        let model = tab.model.with(|m| m.as_ref().map(|m| Rc::as_ptr(&m.0) as usize))?;
        let c = tab.cols.get();
        (tab.found.get().model == model && missing_text(c).is_some()).then_some((key, lineage, c.time, c.level))
    });
    effect(move || {
        let about = about.get();
        untracked(|| {
            offer.set(false);
            let Some((key, lineage, time, level)) = about else { return };
            let Some(sp) = w.file.get() else { return };
            // A file with the OpenTelemetry tab is never offered another format: it could lose the tab.
            if crate::otel::has_telemetry(&sp.space) {
                return;
            }
            let space = sp.space.clone();
            let current = space.reading.format.as_ref().map(|f| f.id.clone());
            spawn(async move {
                let found = blocking(move || {
                    let sample: Vec<String> = (0..space.len().min(SAMPLE)).filter_map(|r| space.raw(r).map(|(l, _)| l)).collect();
                    log_core::formats::other_format_reads(&crate::formats::library(), current.as_deref(), &sample, !time, !level)
                })
                .await;
                let still = w.file.with_untracked(|f| f.as_ref().is_some_and(|f| f.key() == key && f.space.lineage() == lineage));
                if still && found.is_ok_and(|f| f) {
                    offer.set(true);
                }
            });
        });
    });
    view().flex_none().flex_col().child(dynamic(move || {
        let Some((key, _, time, level)) = about.get() else { return view() };
        let Some(text) = missing_text(Columns { level, time, ends: time, when: true }) else { return view() };
        let choose = view().flex_none().child(when(
            move || offer.get(),
            move || link_btn("Choose log format…", "patterns-missing-format").on_press(move || crate::live::format_apply::choose_shown_format(w)),
        ));
        let close = remove_btn("Close this line", "patterns-missing-close").on_press(move || {
            CLOSED.with(|c| c.borrow_mut().insert(key));
            closed.update(|n| *n += 1);
        });
        view().flex_col().px_2().pb_1().child(message_bar(MessageIntent::Info, text, "patterns-missing", vec![choose, close]))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use log_core::model::LogLevel;
    use log_core::pattern::counts::Counted;

    fn item(level: LogLevel, time: Option<f64>) -> Item {
        Item { id: PatternId(0), text: String::new(), counted: Counted::default(), level: Some(level), first_time: time, last_time: time, hideable: true }
    }

    fn shown(found: Found) -> (bool, bool, bool) {
        let c = decide(found, None, 0.0);
        (c.level, c.time, c.ends)
    }

    #[test]
    fn nothing_is_missing_until_a_scan_is_done() {
        let f = Found::default().with(1, &[item(LogLevel::Unknown, None)], false);
        assert_eq!(shown(f), (true, true, true));
        assert_eq!(shown(f.with(1, &[item(LogLevel::Unknown, None)], true)), (false, false, false));
    }

    #[test]
    fn a_count_with_no_pattern_decides_nothing() {
        assert_eq!(shown(Found::default().with(1, &[], true)), (true, true, true));
    }

    #[test]
    fn only_what_is_missing_goes_and_it_can_come_back_to_stay() {
        let f = Found::default().with(1, &[item(LogLevel::Info, None)], true);
        assert_eq!(shown(f), (true, false, false));
        assert_eq!(missing_text(decide(f, None, 0.0)), Some("These lines have no time of their own."));
        // A Live Log Space gets a time later; a later count without one keeps the column.
        let f = f.with(1, &[item(LogLevel::Info, Some(1.0))], false).with(1, &[item(LogLevel::Unknown, None)], true);
        assert_eq!(shown(f), (true, true, true));
        assert_eq!(missing_text(decide(f, None, 0.0)), None);
    }

    #[test]
    fn another_model_starts_again() {
        let f = Found::default().with(1, &[item(LogLevel::Info, Some(1.0))], true).with(2, &[item(LogLevel::Unknown, None)], true);
        assert_eq!(shown(f), (false, false, false));
        assert_eq!(missing_text(decide(f, None, 0.0)), Some("These lines have no time or level of their own."));
    }

    #[test]
    fn first_and_last_leave_a_list_narrower_than_660_beside_the_details() {
        let f = Found::default().with(1, &[item(LogLevel::Info, Some(1.0))], true);
        assert!(!decide(f, Some(659.0), 0.0).ends && decide(f, Some(660.0), 0.0).ends && decide(f, None, 0.0).ends);
        assert!(decide(f, Some(400.0), 0.0).time);
    }

    #[test]
    fn when_leaves_a_list_that_would_cut_it_beside_the_details() {
        let f = Found::default().with(1, &[item(LogLevel::Info, Some(1.0))], true);
        let all = super::super::list::row_w(Columns { ends: false, ..decide(f, None, 0.0) }, 200.0);
        assert!(all < ENDS_MIN_W, "{all}");
        assert!(decide(f, Some(all), 200.0).when && !decide(f, Some(all - 1.0), 200.0).when);
        // Under the details, and with none, the list scrolls to it.
        assert!(decide(f, None, 5000.0).when);
    }
}
