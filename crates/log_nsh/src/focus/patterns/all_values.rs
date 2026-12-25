//! All the values of one wildcard (ticket patterns-ux/09): "Show all n" in the details lists up to
//! [`MAX_VALUES`] of them, most frequent first, over the details, with "Find in values" and a way back.
//!
//! The details read 10 values a wildcard. The list reads the lines again, for its own wildcard only and
//! only while it is open: a pattern can have many wildcards with long values, and keeping 1 000 of each
//! for every pattern chosen would hold them for a list that is rarely opened. It has its own stop flag,
//! and does not touch the details' values.

use super::*;
use log_core::pattern::values::{MAX_VALUES, SlotValues};
use nsh_icon_lucide::Lucide;
use std::sync::atomic::{AtomicBool, Ordering};

thread_local! {
    /// Stops the reading for the list, if one is under way.
    static READING_ALL: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
}

/// The wildcard whose values are all listed.
#[derive(Clone, PartialEq)]
pub(super) struct Open {
    pub(super) id: PatternId,
    /// From 0.
    pub(super) slot: usize,
    pub(super) name: String,
    /// The pattern's template the details read their values with: `slot` is a wildcard of it.
    pub(super) template: Template,
}

/// What was read for the list.
pub(super) struct Read {
    id: PatternId,
    slot: usize,
    /// `Tab::again` when it was asked for.
    turn: u64,
    values: SlotValues,
    /// Lines read, and the lines the pattern had.
    read: usize,
    of: usize,
}

/// "Show all n".
pub(super) fn open(tab: Tab, of: Open) {
    tab.all_find.set(String::new());
    tab.all.set(Some(of));
}

/// Back to the details, at the place they were.
pub(super) fn back(tab: Tab) {
    // While "Find in values" still has the keyboard: once the field is gone, the details cannot take it.
    tab.details_ref.focus();
    tab.all.set(None);
}

fn stop_reading() {
    if let Some(stop) = READING_ALL.with(|r| r.borrow_mut().take()) {
        stop.store(true, Ordering::Relaxed);
    }
}

/// Reads the list's values while it is open; closes it when the details close or show another pattern,
/// and keeps nothing of it then. Call once, under the group's body.
pub(super) fn follow(w: Ws, tab: Tab) {
    let wanted = computed(move || (tab.all.get(), tab.open.get(), tab.chosen.get(), tab.again.get()));
    effect(move || {
        let (all, open, chosen, turn) = wanted.get();
        untracked(|| match all.filter(|a| open && chosen == Some(a.id)) {
            Some(a) => read_now(w, tab, a, turn),
            None => {
                stop_reading();
                if tab.all.with_untracked(Option::is_some) {
                    tab.all.set(None);
                }
                if tab.all_read.with_untracked(Option::is_some) {
                    tab.all_read.set(None);
                }
            }
        });
    });
    cleanup(stop_reading);
}

/// Reads the values of one wildcard from the pattern's counted lines, in the background.
fn read_now(w: Ws, tab: Tab, a: Open, turn: u64) {
    let (id, slot) = (a.id, a.slot);
    if tab.all_read.with_untracked(|r| r.as_ref().is_some_and(|r| r.id == id && r.slot == slot && r.turn == turn)) {
        return;
    }
    stop_reading();
    // "Read again" after the pattern's wildcards changed: the numbers may name other ones now.
    if tab.all_read.with_untracked(Option::is_some) {
        let model = tab.model.get_untracked();
        let changed = model.as_ref().is_some_and(|m| m.table.read().template(id).is_some_and(|t| *t != a.template));
        if changed {
            back(tab);
            return;
        }
    }
    let Some(sp) = w.file.get_untracked() else { return };
    let Some(walk) = walk_of(tab, id) else { return };
    let of = walk.len();
    let stop = Arc::new(AtomicBool::new(false));
    READING_ALL.with(|r| *r.borrow_mut() = Some(stop.clone()));
    let space = sp.space.clone();
    let template = a.template;
    spawn(async move {
        let flag = stop.clone();
        let Ok(mut all) = blocking(move || tally_top(&space, template, &walk, of, Some(flag), MAX_VALUES)).await else { return };
        // Stopped: the list is closed, or reads again.
        if stop.load(Ordering::Relaxed) || slot >= all.slots.len() {
            return;
        }
        let values = all.slots.swap_remove(slot);
        tab.all_read.set(Some(ByPtr(Rc::new(Read { id, slot, turn, values, read: all.read, of: all.of }))));
    });
}

/// The list, over the whole of the details' pane.
pub(super) fn list_view(w: Ws, tab: Tab) -> View {
    let Some(a) = tab.all.get_untracked() else { return view() };
    let a = Rc::new(a);
    let (id, slot) = (a.id, a.slot);
    // The places in the values read of those "Find in values" leaves.
    let hits = computed(move || {
        let needle = tab.all_find.get().to_lowercase();
        Rc::new(tab.all_read.with(|r| {
            r.as_ref().map_or_else(Vec::new, |r| r.values.values.iter().enumerate().filter(|(_, v)| v.text.to_lowercase().contains(&needle)).map(|(k, _)| k).collect::<Vec<_>>())
        }))
    });
    let title = view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_1p5()
        .child(ibtn(Lucide::ArrowLeft, "Back to the details", "patterns-all-back").size(BtnSize::Xs).on_press(move || back(tab)))
        .child(ui(a.name.clone()).font_weight(FontWeight::SEMIBOLD))
        .child(mono(format!("{WILD}{}", slot + 1)).text_xs().text_color(theme().faint()))
        .child(dynamic(move || {
            let distinct = tab.all_read.with(|r| r.as_ref().map(|r| r.values.distinct));
            match distinct {
                Some(n) => view().child(ui(format!("{} values", grouped(n))).text_color(theme().muted_foreground)),
                None => view(),
            }
        }));
    let find = field()
        .sized(FieldSize::Small)
        .placeholder("Find in values")
        .label("Find in values: narrows this list only")
        .value(move || tab.all_find.get())
        .on_change(move |s: &str| tab.all_find.set(s.to_string()))
        .auto_focus(true)
        .test_id("patterns-all-find");
    // What the list does not hold or could not read.
    let notes = dynamic(move || {
        let finding = !tab.all_find.get().is_empty();
        let Some((more, read, of)) = tab.all_read.with(|r| r.as_ref().map(|r| (r.values.more, r.read, r.of))) else { return view() };
        let mut v = view().flex_col();
        if more > 0 {
            let said = if finding { format!("+{} more values not listed: Find does not look in them", grouped(more)) } else { format!("+{} more values", grouped(more)) };
            v = v.child(note(said, NoteTone::Hint).test_id("patterns-all-more"));
        }
        if read < of {
            v = v.child(note(format!("from the first {} of {} lines", grouped(read), grouped(of)), NoteTone::Hint));
        }
        v
    });
    let newer = computed(move || {
        let Some(of) = tab.all_read.with(|r| r.as_ref().map(|r| r.of)) else { return false };
        tab.snap.with(|s| s.as_ref().is_some_and(|s| s.items.iter().any(|i| i.id == id && i.counted.count > of)))
    });
    let again = when(move || newer.get(), move || {
        view().flex_row().child(link_btn("Read again", "patterns-all-again").name("Read the values again: the pattern has lines since").on_press(move || tab.again.update(|n| *n += 1)))
    });
    let list = nsh_core::element::list(move || hits.with(|h| h.len()), move |at| {
        let item = computed(move || {
            let k = *hits.get().get(at.index())?;
            tab.all_read.with(|r| {
                let r = r.as_ref()?;
                Some((k, r.values.values.get(k)?.clone(), r.values.total))
            })
        });
        let a = a.clone();
        view().child(dynamic(move || match item.get() {
            Some((k, val, total)) => untracked(|| view().px_2p5().pb_0p5().child(value_row(w, tab, &a.template, (slot, k), &a.name, &val, total, "patterns-all-value"))),
            None => view(),
        }))
    })
    .estimated_item_size(px(size::text_h(size::BTN_SM)))
    .empty(dynamic(move || {
        let text = if tab.all_read.with(Option::is_none) {
            "Reading the lines…"
        } else if !tab.all_find.get().is_empty() {
            "No value listed matches what you typed."
        } else {
            "No line of this pattern is counted now."
        };
        empty_state(text, NoteTone::Hint, "patterns-all-empty", vec![])
    }))
    .flex_1()
    .min_h(px(0.0));
    view()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .flex_col()
        .bg(theme().background)
        .test_id("patterns-all")
        .child(view().flex_none().flex_col().gap_1p5().px_2p5().py_2().child(title).child(find).child(notes).child(again))
        .child(list)
}
