//! The list of patterns: its titles, rows, `∅` chips, sparklines and the patterns the Scope hides.

use super::*;
use super::columns::Columns;
use super::peek;

// ----- the list --------------------------------------------------------------------------

/// The least width of the Pattern column.
const PATTERN_MIN_W: f32 = 160.0;
const COUNT_W: f32 = 104.0;
const LEVEL_W: f32 = 64.0;
const TIME_W: f32 = 72.0;
const WHEN_W: f32 = SPARK as f32 * 3.0 + 4.0;
/// A `∅` chip: its two paddings.
const CHIP_PAD: f32 = 3.0;

/// The width a pattern's text takes in one line, chips included.
fn text_w(text: &str) -> f32 {
    let cells = log_core::text_metrics::text_cells(text) as f32;
    cells * crate::kit::data_font::ui_char_w() + text.matches(WILD).count() as f32 * 2.0 * CHIP_PAD + 8.0
}

/// The width "k of n" takes after the text of a pattern of `count` lines, whatever k is, with the gap before it.
fn place_w(count: usize) -> f32 {
    let n = grouped(count).chars().count();
    (2 * n + " of ".len()) as f32 * crate::kit::data_font::ui_char_w() + sp::SM
}

/// What the widest pattern and what a row says after it take. Tracked.
pub(super) fn pattern_w(snap: Signal<Option<ByPtr<Snapshot>>>, open: bool, new: bool) -> f32 {
    let place = |i: &Item| if open { 0.0 } else { place_w(i.counted.count) };
    let widest = snap.with(|s| s.as_ref().map_or(0.0, |s| s.items.iter().map(|i| text_w(&i.text) + place(i)).fold(0.0, f32::max)));
    if new { widest + NEW_W } else { widest }
}

/// The width of a row with the columns `c`, all of each.
pub(super) fn row_w(c: Columns, pattern_w: f32) -> f32 {
    let (level, level_gap) = if c.level { (LEVEL_W, 1.0) } else { (0.0, 0.0) };
    let (ends, end_gaps) = if c.ends { (2.0 * TIME_W, 2.0) } else { (0.0, 0.0) };
    let (when, when_gap) = if c.when { (WHEN_W, 1.0) } else { (0.0, 0.0) };
    COUNT_W + level + pattern_w.max(PATTERN_MIN_W) + ends + when + (1.0 + level_gap + end_gaps + when_gap) * sp::SM + 2.0 * sp::MD
}

/// The width "New" takes after a pattern's text, with the gap before it.
const NEW_W: f32 = 40.0;

/// Takes the list's order as the sort says it now (and holds it, if the pointer is over the list).
pub(super) fn resort(tab: Tab, fresh: Memo<Rc<Vec<usize>>>) {
    let ids = tab.snap.with_untracked(|s| s.as_ref().map(|s| ordering::ids_of(&s.items, &fresh.get_untracked())).unwrap_or_default());
    // An empty list has no order to hold: it would differ from every later one.
    tab.held.set((tab.pointer.get_untracked() && !ids.is_empty()).then_some(ids));
}

pub(super) fn table_view(w: Ws, tab: Tab, shown: Memo<Rc<Vec<usize>>>, fresh: Memo<Rc<Vec<usize>>>, stale: Memo<bool>) -> View {
    // As wide as the widest pattern and what a row says after it: the text is never cut, the list scrolls
    // sideways. Every row has the room for its place, chosen or not, so choosing one moves nothing.
    let content_w = computed(move || row_w(tab.cols.get(), pattern_w(tab.snap, tab.open.get(), tab.since_at.get().is_some())));
    // Titles and rows take the same `Tab::cols`, so they stay under each other.
    let titles = view().flex_none().flex_col().child(dynamic(move || {
        let c = tab.cols.get();
        untracked(|| titles(tab, c))
    }));
    let list = nsh_core::element::list(move || shown.with(|v| v.len()), move |at| {
        let i = at.index();
        let last: RefCell<Option<Item>> = RefCell::new(None);
        let item = computed(move || {
            // The row whose chip shows its card stays as it is: a Live recount would draw it again.
            if let Some(peeked) = tab.peek.get() {
                if let Some(held) = last.borrow().as_ref().filter(|it| it.id == peeked) {
                    return Some(held.clone());
                }
            }
            let order = shown.get();
            let pos = *order.get(i)?;
            let now = tab.snap.with(|s| s.as_ref().and_then(|s| s.items.get(pos).cloned()));
            *last.borrow_mut() = now.clone();
            now
        });
        view().child(dynamic(move || match item.get() {
            Some(it) => {
                let new = ordering::is_new(&it, tab.since_at.get());
                let cols = tab.cols.get();
                untracked(|| pattern_row(w, tab, i, it, new, cols))
            }
            None => view(),
        }))
    })
    .estimated_item_size(px(size::text_h(size::ROW_H)))
    .empty(dynamic(move || {
        let text = if tab.model.get().is_none() {
            "Nothing to count yet."
        } else if tab.snap.get().is_none() {
            "Counting…"
        } else {
            empty_why(tab)
        };
        empty_state(text, NoteTone::Hint, "patterns-empty", vec![])
    }))
    .flex_1()
    .min_h(px(0.0));
    // The chip is inside what the pointer is over, so it can be reached without the order moving.
    // It comes after the list: NSH draws a later sibling over an earlier one, absolute or not.
    let chip = when(move || stale.get(), move || {
        view().absolute().top(px(size::text_h(size::ROW_H) + 4.0)).right_2p5().child(
            btn("Re-sort", "patterns-resort")
                .size(BtnSize::Xs)
                .tone(BtnTone::Accent)
                .name("The list has changed under the pointer: sort it again")
                .on_press(move || resort(tab, fresh)),
        )
    });
    view().flex_1().min_h(px(0.0)).min_w(px(0.0)).relative()
        .on_mouse_enter(move |_: &MouseEvent| {
            tab.pointer.set(true);
            resort(tab, fresh);
        })
        .on_mouse_leave(move |_: &MouseEvent| {
            tab.pointer.set(false);
            tab.held.set(None);
        })
        .child(
        scroll().horizontal().flex_1().min_h(px(0.0)).child(
            view()
                .w(move || Length::from(px(content_w.get())))
                .min_w(relative(1.0))
                .h_full()
                .flex_col()
                .focusable(true)
                .element_ref(&tab.list_ref)
                .on_focus(move || tab.focused.set(true))
                .on_blur(move || tab.focused.set(false))
                .test_id("patterns-list")
                .child(titles)
                .child(list),
        ),
    )
    .child(chip)
}

fn titles(tab: Tab, c: Columns) -> View {
    let mut row = titles_row().child(sort_title(tab.sort, "Lines", Some(Sort::Count), Some(COUNT_W), "patterns-sort-count"));
    if c.level {
        row = row.child(sort_title(tab.sort, "Level", Some(Sort::Level), Some(LEVEL_W), "patterns-sort-level"));
    }
    row = row.child(view().flex_1().min_w(px(PATTERN_MIN_W)).child(ui("Pattern").text_xs().text_color(theme().muted_foreground)));
    if c.ends {
        row = row
            .child(sort_title(tab.sort, "First", Some(Sort::First), Some(TIME_W), "patterns-sort-first"))
            .child(sort_title(tab.sort, "Last", Some(Sort::Last), Some(TIME_W), "patterns-sort-last"));
    }
    // Without times the columns of the chart are by line number, and say so.
    if !c.when {
        return row;
    }
    row.child(sort_title(tab.sort, if c.time { "When" } else { "When, by line" }, None, Some(WHEN_W), "patterns-col-when").test_id("patterns-col-when"))
}

/// Why no row shows: what was typed, the level, or New since.
fn empty_why(tab: Tab) -> &'static str {
    let narrow = narrow_of(tab);
    let typed = !narrow.find.trim().is_empty();
    let level = !narrow.levels.is_empty();
    let new = narrow.only_new && narrow.since.is_some();
    // Whether rows come back when one narrowing is taken away.
    let back = |without: Narrow| tab.snap.with(|s| s.as_ref().is_some_and(|s| !ordering::arrange(&s.items, Sort::Count, &without).is_empty()));
    if !typed && !level && !new {
        "No pattern in the counted lines."
    } else if level && back(Narrow { levels: Vec::new(), ..narrow.clone() }) {
        "No pattern has the chosen level."
    } else if new && back(Narrow { only_new: false, ..narrow.clone() }) {
        "No pattern is new since that time."
    } else if typed && !level && !new {
        "No pattern matches what you typed."
    } else if level && !typed && !new {
        "No pattern has the chosen level."
    } else if new && !typed && !level {
        "No pattern is new since that time."
    } else {
        "No pattern matches what is chosen: what you typed, the level or New since."
    }
}

/// The `∅` of a pattern's text: pressed, it shows what that wildcard covers; `marked` while the details
/// are on it.
pub(super) fn wildcard_chip(id: String, marked: impl Fn() -> bool + Clone + 'static, press: impl Fn() + 'static) -> View {
    let ink = marked.clone();
    pressable()
        .px(px(CHIP_PAD))
        .rounded_md()
        .bg(move || if marked() { theme().primary_soft() } else { theme().accent })
        .label("Show the values behind this ∅")
        .test_id(&id)
        .on_press(press)
        .child(mono(WILD.to_string()).text_xs().text_color(move || if ink() { theme().primary } else { theme().muted_foreground }))
}

/// The pattern's text with its `∅` as chips. Pressing the `k`-th chip (0-based,
/// as the wildcards of the template are numbered) calls `open(k)`; the chip is
/// `patterns-chip-{row}-{k}`, with its card ([`peek::with_card`]) for pattern `id`.
fn chip_text(w: Ws, tab: Tab, id: PatternId, text: &str, row: usize, open: impl Fn(usize) + Clone + 'static) -> View {
    let mut v = view().flex_row().items_center().flex_none().w(px(text_w(text)));
    for (n, part) in text.split(WILD).enumerate() {
        if n > 0 {
            let (k, open) = (n - 1, open.clone());
            let chip = wildcard_chip(format!("patterns-chip-{row}-{k}"), || false, move || open(k));
            v = v.child(peek::with_card(w, tab, id, k, chip));
        }
        if !part.is_empty() {
            // A space at the end of a text takes no width: before a chip the next view stands off by it.
            let text = mono(part.to_string()).text_xs();
            v = v.child(if part.ends_with(' ') { text.mr(px(crate::kit::data_font::ui_char_w())) } else { text });
        }
    }
    v
}

/// The 32 columns of a pattern: a row's, or `large`, across the details.
pub(super) fn spark(bars: [f32; SPARK], large: bool) -> View {
    let (height, full) = if large { (size::ROW_H, size::ROW_H - 2.0) } else { (size::ROW_H - 8.0, size::ROW_H - 10.0) };
    let mut v = view().flex_row().items_end().flex_none().h(px(height)).gap(px(1.0));
    v = if large { v.w_full() } else { v.w(px(WHEN_W)) };
    for b in bars {
        let h = if b <= 0.0 { 0.0 } else { (b * full).max(2.0) };
        let bar = view().h(px(h)).bg(theme().primary);
        v = v.child(if large { bar.flex_1() } else { bar.w(px(sp::XXS)) });
    }
    v
}

fn pattern_row(w: Ws, tab: Tab, i: usize, it: Item, new: bool, cols: Columns) -> View {
    let id = it.id;
    let total = tab.snap.with_untracked(|s| s.as_ref().map_or(0, |s| s.total));
    let chosen = move || tab.chosen.get() == Some(id);
    let tip = it.text.clone();
    let menu_item = it.clone();
    // Its first line as stored, read when the pointer first comes over the row (not for every row of the
    // list) and shown whole in the tooltip: the row keeps its height, nothing in it is cut.
    let first_row = it.counted.first;
    let first_line: Signal<Option<String>> = signal(None);
    let fallback = it.text.clone();
    let tooltip = crate::kit::overlay::tip_bubble().max_w(px(720.0)).child(view().test_id("patterns-first-line").child(dynamic(move || {  // token-ok: the widest the tooltip grows
        let text = first_line.get().unwrap_or_else(|| fallback.clone());
        mono(text).text_xs().text_color(theme().background)
    })));
    let count = view()
        .w(px(COUNT_W))
        .flex_none()
        .flex_row()
        .gap_1()
        .items_center()
        .child(mono(grouped(it.counted.count)).text_xs())
        .child(mono(share(it.counted.count, total)).text_xs().text_color(theme().faint()));
    // Open, the details say it.
    let place = dynamic(move || match (chosen() && !tab.open.get()).then(|| place_text(w, tab, id)).flatten() {
        Some(t) => view().flex_none().child(mono(t).text_xs().text_color(theme().primary)).test_id("patterns-place"),
        None => view(),
    });
    let mut row = list_row(format!("patterns-row-{i}"))
        .selected(chosen)
        .face()
        .px_2().gap_1p5() // style-ok: the columns stand under `titles_row`, which has these insets
        .w_full()
        .label(tip)
        .on_press(move || choose(w, tab, id))
        .on_context_menu(move |e: &ContextMenuEvent| row_menu(w, tab, &menu_item, e.page_position))
        .on_mouse_enter(move |_: &MouseEvent| {
            if first_line.with_untracked(|l| l.is_some()) {
                return;
            }
            let line = first_row.and_then(|r| w.file.with_untracked(|f| f.as_ref().and_then(|f| f.space.raw(r))));
            first_line.set(line.map(|(l, _)| l.trim_end().to_string()));
        })
        .tooltip(tooltip)
        .child(count);
    if cols.level {
        row = row.child(mono(level_text(it.level)).w(px(LEVEL_W)).flex_none().text_xs().text_color(level_color(it.level)));
    }
    row = row.child(
            view()
                .flex_1()
                .min_w(px(PATTERN_MIN_W))
                .flex_row()
                .items_center()
                .gap_1p5()
                .child(chip_text(w, tab, id, &it.text, i, move |k| {
                    choose(w, tab, id);
                    mark(tab, k);
                }))
                .child(when(move || new, move || {
                    chip("New", theme().primary, theme().primary_soft()).test_id(&format!("patterns-new-{i}"))
                }))
                .child(place),
        );
    if cols.ends {
        row = row
            .child(mono(clock(it.first_time)).w(px(TIME_W)).flex_none().text_xs())
            .child(mono(clock(it.last_time)).w(px(TIME_W)).flex_none().text_xs());
    }
    if cols.when { row.child(spark(it.counted.bars(), false)) } else { row }
}


/// Hidden by the Scope (n): the patterns Hide pattern put in the Scope, folded, each with Show again. They
/// show no count: their lines are not kept.
pub(super) fn hidden_section(w: Ws) -> View {
    let open = signal(false);
    view().flex_none().child(dynamic(move || {
        let Some(id) = w.file.with(|f| f.as_ref().map(|f| f.id)) else { return view() };
        let patterns = crate::live::scope::scope_tracked(w, id).patterns;
        if patterns.is_empty() {
            return view();
        }
        let head = link_btn(format!("Hidden by the Scope ({})", patterns.len()), "patterns-hidden").folds(open).on_press(move || open.update(|o| *o = !*o));
        let mut list = view();
        {
            for (i, p) in patterns.into_iter().enumerate() {
                let (text, again) = (p.text(), p.clone());
                let said = crate::live::scope::short(&text);
                list = list.child(
                    list_row(format!("patterns-hidden-{i}"))
                        .inert()
                        .face()
                        .label(text.clone())
                        .child(scroll().horizontal().scrollbar(false).flex_1().min_w(px(0.0)).child(mono(text).text_xs().text_color(theme().muted_foreground).flex_none()))
                        .child(link_btn("Show again", format!("patterns-hidden-show-{i}")).on_press(move || {
                            let (a, said) = (again.clone(), said.clone());
                            crate::live::scope::change(w, id, move |s| { s.show_pattern_again(&a); }, move |_| format!("Showing again: {said}"));
                        })),
                );
            }
        }
        // The nsh-base `Collapsible` holds the fold (its content is in the tree only while open).
        view().flex_col().border_t(px(1.0)).border_color(theme().line_soft()).px_2().py_1().child(collapsible().open(open).content(list).child(head))
    }))
}
