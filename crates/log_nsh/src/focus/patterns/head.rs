//! The head of the Patterns group, one row that wraps: Find, the summary, level, sort, New since,
//! Main View | Focus.

use super::*;
use crate::kit::overlay::{menu_list, menu_popup_style, menu_row, menu_sep, popover_at};
use log_core::model::LogLevel;
use nsh_base::menu;
use nsh_core::overlay::{Align, Placement};

// ----- level -----------------------------------------------------------------------------

/// The levels the list can be narrowed to, worst first (`Unknown`: no level).
const LEVELS: [(LogLevel, &str, &str); 7] = [
    (LogLevel::Fatal, "Fatal", "patterns-level-fatal"),
    (LogLevel::Error, "Error", "patterns-level-error"),
    (LogLevel::Warn, "Warn", "patterns-level-warn"),
    (LogLevel::Info, "Info", "patterns-level-info"),
    (LogLevel::Debug, "Debug", "patterns-level-debug"),
    (LogLevel::Verbose, "Verbose", "patterns-level-verbose"),
    (LogLevel::Unknown, "No level", "patterns-level-none"),
];

/// What the level trigger says: "All levels", one or two names, else how many.
fn level_names(chosen: &[LogLevel]) -> String {
    let names: Vec<&str> = LEVELS.iter().filter(|(l, ..)| chosen.contains(l)).map(|&(_, name, _)| name).collect();
    match names.len() {
        0 => "All levels".to_string(),
        1 | 2 => names.join(", "),
        n => format!("{n} levels"),
    }
}

fn level_menu(tab: Tab) -> View {
    let mut items = vec![segment(None, "All levels", "patterns-level-all")];
    items.extend(LEVELS.iter().map(|&(level, name, id)| segment(Some(level), name, id)));
    dropdown("Level", "patterns-level", items)
        .size(FieldSize::Small)
        .checked_by(move |v| tab.levels.with(|l| v.map_or(l.is_empty(), |v| l.contains(&v))))
        .shows(move || SharedString::from(tab.levels.with(|l| level_names(l))))
        .on_change(move |v: Option<LogLevel>| {
            tab.levels.update(|l| match v {
                None => l.clear(),
                Some(v) if l.contains(&v) => l.retain(|x| *x != v),
                Some(v) => l.push(v),
            })
        })
}

/// The sorts the log has something for.
fn sort_menu(tab: Tab, level: bool, time: bool) -> View {
    let mut items = vec![segment(Sort::Count, "Most lines", "patterns-sortby-count")];
    if level {
        items.push(segment(Sort::Level, "Worst level", "patterns-sortby-level"));
    }
    if time {
        items.push(segment(Sort::First, "Newest first", "patterns-sortby-first"));
        items.push(segment(Sort::Last, "Last seen", "patterns-sortby-last"));
    }
    dropdown("Sort", "patterns-sort", items).size(FieldSize::Small).value(tab.sort).on_change(move |s| tab.sort.set(s))
}

// ----- New since -------------------------------------------------------------------------

/// Sets New since to a time that was read: Only new goes on with it. An empty one clears both.
fn set_since(tab: Tab, typed: String) {
    let on = !typed.trim().is_empty();
    tab.only_new.set(on);
    tab.since.set(typed);
}

/// Whether what is typed is a time this log reads (empty is fine).
pub(super) fn since_reads(w: Ws, typed: &str) -> bool {
    typed.trim().is_empty()
        || (crate::filter::compute::time_ok(typed) && w.file.with_untracked(|f| f.as_ref().and_then(|f| read_since(typed, &f.space))).is_some())
}

/// The time of the last Break of Live Log Space `sp`, when it has one.
pub(super) fn last_break(w: Ws, sp: &SharedSpace) -> Option<f64> {
    (crate::live::is_live(w, sp.id) && sp.part.is_none())
        .then(|| w.live.info().with_untracked(|m| m.get(&sp.id).and_then(|i| i.breaks.keys().next_back().copied())))
        .flatten()
        .and_then(|row| own_time(&sp.space, row, false))
}

/// The items of the New since menu, made at each opening.
fn since_items(w: Ws, tab: Tab, draft: Signal<String>, at_time: Signal<bool>) -> View {
    let Some(sp) = w.file.get_untracked() else { return view() };
    let live = crate::live::is_live(w, sp.id);
    let opened = tab.model.get().and_then(|m| m.opened_at);
    let last_break = last_break(w, &sp);
    let current = w.selected.get().and_then(|row| own_time(&sp.space, row, true));
    let from = move |time: Option<f64>| {
        move || {
            if let Some(t) = time {
                set_since(tab, full_time(t));
            }
        }
    };
    let mut list = view();
    // Only a Live Log Space has a moment its tab started reading.
    if live {
        list = list
            .child(menu_row("Since this tab was opened", "", false, false, "patterns-since-opened", from(opened)).disabled(opened.is_none()))
            .child(menu_row("Since the last Break", "", false, false, "patterns-since-break", from(last_break)).disabled(last_break.is_none()));
    }
    let set = !tab.since.get().is_empty();
    list = list
        .child(menu_row("Since the current line", "", false, false, "patterns-since-current", from(current)).disabled(current.is_none()))
        .child(menu_row("At a time…", "", false, false, "patterns-since-at", move || {
            draft.set(tab.since.get_untracked());
            at_time.set(true);
        }))
        .child(menu_sep());
    if set {
        let only = tab.only_new.get();
        let label = if only { "Show all, mark new" } else { "Only new" };
        list = list.child(menu_row(label, "", false, false, "patterns-only-new", move || tab.only_new.set(!only)));
    }
    list.child(menu_row("Clear", "", false, false, "patterns-since-reset", move || set_since(tab, String::new())).disabled(!set))
}

/// New since: a button with the menu of choices, × once it is set, and the field "At a time…" opens.
fn since_control(w: Ws, tab: Tab) -> View {
    // What the field holds: it becomes New since only when it reads as a time.
    let draft = signal(String::new());
    let at_time = signal(false);
    let anchor = element_ref();
    let said = move || match tab.since_at.get() {
        Some(t) => SharedString::from(format!("New since {}", clock(Some(t)))),
        None => SharedString::from("New since…"),
    };
    let trigger = btn(said, "patterns-since-menu").size(BtnSize::Small).name(said).face();
    let choose = menu()
        .placement(Placement::Bottom)
        .align(Align::Start)
        .offset(Points(sp::XS))
        .popup_style(menu_popup_style(size::NAME_W))
        .trigger(trigger)
        .child(menu_list("patterns-since-list").child(dynamic(move || since_items(w, tab, draft, at_time))));
    let clear = when(move || !tab.since.get().is_empty(), move || {
        remove_btn("Clear New since", "patterns-since-clear").on_press(move || set_since(tab, String::new()))
    });
    let card = when(move || at_time.get(), move || {
        let bad = move || !since_reads(w, &draft.get());
        let input = field()
            .sized(FieldSize::Small)
            .error_when(bad)
            .placeholder("10:05, -15m or a date")
            .label("New since: patterns first seen at or after this time are New")
            .auto_focus(true)
            .value(move || draft.get())
            .on_change(move |s: &str| {
                draft.set(s.to_string());
                if since_reads(w, s) {
                    set_since(tab, s.to_string());
                }
            })
            .test_id("patterns-since")
            .w_full();
        let why = message_slot("patterns-since", move || bad().then(|| "Not a time of this log".to_string()), || None);
        let card = popover_card(size::NAME_W).child(view().flex_col().gap_1().px_2().py_1().child(input).child(why));
        popover_at(&anchor, Placement::Bottom, Align::Start, sp::XS, move || at_time.set(false), card)
    });
    view()
        .flex_none()
        .flex_row()
        .items_center()
        .gap_1()
        .element_ref(&anchor)
        .child(choose)
        .child(clear)
        .child(view().absolute().child(card))
}

// ----- the head --------------------------------------------------------------------------

/// "30 patterns in 1,000,000 lines", or "4 of 30 patterns" while something narrows the list.
fn summary_text(w: Ws, tab: Tab, fresh: Memo<Rc<Vec<usize>>>) -> String {
    let p = tab.progress.get();
    let Some(s) = tab.snap.get() else { return if tab.model.get().is_some() { "counting…".to_string() } else { String::new() } };
    let word = |n: usize, one: &str| format!("{} {one}{}", grouped(n), if n == 1 { "" } else { "s" });
    let narrow = narrow_of(tab);
    let narrowed = !narrow.find.trim().is_empty() || !narrow.levels.is_empty() || (narrow.only_new && narrow.since.is_some());
    let mut t = if narrowed {
        let shown = fresh.with(|f| f.len());
        format!("{} of {}", grouped(shown), word(s.patterns.max(shown), "pattern"))
    } else {
        format!("{} in {}", word(s.patterns, "pattern"), word(s.total, "line"))
    };
    if !p.done && p.error.is_none() && p.total > 0 {
        t += &format!(" · counting… {}%", (p.fraction() * 100.0) as u32);
    }
    if let Some(e) = &p.error {
        t += &format!(" · stopped: {e}");
    }
    if crate::live::is_paused(w) {
        t += " · paused";
    }
    t
}

const FIND: &str = "Find in patterns";

pub(super) fn head(w: Ws, tab: Tab, fresh: Memo<Rc<Vec<usize>>>) -> View {
    let find = field()
        .sized(FieldSize::Small)
        .placeholder(FIND)
        .label("Find in patterns: narrows this list only")
        .value(move || tab.find.get())
        .on_change(move |s: &str| tab.find.set(s.to_string()))
        .test_id("patterns-find")
        // At its narrowest it shows its placeholder whole: the row stays one with both docks open.
        .width(FIND.len() as f32 * crate::kit::data_font::ui_char_w() + 2.0 * sp::MD)
        .flex_grow(1.0);
    let summary = mono(move || SharedString::from(summary_text(w, tab, fresh)))
        .text_xs()
        .text_color(theme().muted_foreground)
        .whitespace_normal()
        .flex_shrink(1.0)
        .min_w(px(0.0))
        .test_id("patterns-summary");
    let over = segments("Count over", vec![segment(Over::Main, "Main View", "patterns-over-main"), segment(Over::Focus, "Focus", "patterns-over-focus")])
        .value(move || tab.over.get())
        .size(SegSize::Small)
        .on_change(move |o| set_over(w, tab, o))
        .flex_none();
    let notice = dynamic(move || {
        let s = tab.snap.get();
        let Some(s) = s else { return view() };
        let msg = if s.capped { Some(format!("Stopped at {} patterns: this log has too many distinct messages", grouped(MAX_PATTERNS))) } else { s.notice.map(str::to_string) };
        match msg {
            Some(m) => view().px_2().pb_1().child(note_line(m, NoteTone::Hint).test_id("patterns-notice")),
            None => view(),
        }
    });
    // Apart, so that the list getting narrower draws no control again.
    let level = computed(move || tab.cols.get().level);
    let time = computed(move || tab.cols.get().time);
    let sorts = view().flex_none().child(dynamic(move || {
        let (level, time) = (level.get(), time.get());
        untracked(|| sort_menu(tab, level, time))
    }));
    view()
        .flex_none()
        .flex_col()
        .child(
            view()
                .flex_none()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_1p5()
                .px_2()
                .py_1()
                .child(find)
                .child(summary)
                .child(when(move || level.get(), move || view().flex_none().child(level_menu(tab))))
                .child(sorts)
                .child(when(move || time.get(), move || since_control(w, tab)))
                .child(over),
        )
        .child(notice)
}
