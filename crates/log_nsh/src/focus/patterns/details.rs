//! The details of the chosen pattern, beside the list (ticket patterns-ux/03): its whole text, what can
//! be done with it, its chart, and the values behind its wildcards.
//!
//! The details show the chosen pattern while `Tab::open` is true. The values are read [`READ_WAIT`] after
//! the pattern last changed, and do not move by themselves: "Read again" reads the lines that came since.
//! What a press must not destroy (the scroll, the ×, the keyboard's place) is made once; the rest is a
//! region of its own, made again only when what it says changes.

use super::*;
use log_core::pattern::slots::{ValueKind, group_order, slot_names};
use log_core::pattern::values::{SlotValues, TOP, ValueCount};
use nsh_icon_lucide::Lucide;
use std::sync::atomic::{AtomicBool, Ordering};

/// How long the pattern must stay the chosen one before its lines are read.
const READ_WAIT: Duration = Duration::from_millis(150);
/// The details' usual share of the group's width, and the widest that gets.
pub(super) const DETAILS_W: f32 = 0.44;
pub(super) const DETAILS_MAX_W: f32 = 520.0; // token-ok: the widest the details grow beside the list
/// Values listed for a varied wildcard.
const SHOWN: usize = 5;
/// The wait for a wildcard's part to be laid out before it is scrolled to.
const REVEAL_WAIT: Duration = Duration::from_millis(30);
const HIDE_OFF: &str = "Lines before the first time are always kept, and this pattern has no others";

thread_local! {
    /// Stops the reading under way, if any.
    static READING: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
}

/// The values read for one pattern.
pub(super) struct ValuesView {
    id: PatternId,
    /// `Tab::again` when they were asked for.
    turn: u64,
    /// The pattern's template then: Focus on a value fixes one of its wildcards.
    template: Template,
    values: Values,
}

/// What the head and the buttons of the details say.
#[derive(Clone, PartialEq)]
struct About {
    id: PatternId,
    text: String,
    /// `None` for "Other messages", which is no pattern.
    template: Option<Template>,
    hideable: bool,
}

/// `id` becomes the chosen pattern; the wildcard marked in another one is let go.
pub(super) fn select(tab: Tab, id: PatternId) {
    if tab.chosen.get_untracked() != Some(id) {
        tab.marked.set(None);
        tab.chosen.set(Some(id));
    }
}

/// Shows the details of `id`; the keyboard goes to the list.
pub(super) fn open_details(tab: Tab, id: PatternId) {
    select(tab, id);
    tab.open.set(true);
    tab.list_ref.focus();
}

/// Marks wildcard `slot` (from 0) and scrolls the details to it, also when it is marked already.
pub(super) fn mark(tab: Tab, slot: usize) {
    let turn = tab.marked.get_untracked().map_or(0, |(_, t)| t) + 1;
    tab.marked.set(Some((slot, turn)));
}

/// × and Esc: the details close and the keyboard is back in the list.
pub(super) fn close_details(tab: Tab) {
    tab.open.set(false);
    tab.list_ref.focus();
}

/// After a press in the details: they take the keyboard if the press left it to nothing (a pointer's press
/// does), so that Esc closes them. One who is in the list or on a control of the details keeps it.
fn take_keys(tab: Tab) {
    // Not for an element to come: for the platform to say where the press put the focus (`in_details`, `focused`).
    set_timeout(REVEAL_WAIT, move || {
        if tab.open.get_untracked() && !tab.in_details.get_untracked() && !tab.focused.get_untracked() {
            tab.details_ref.focus();
        }
    });
}

pub(super) fn stop_reading() {
    if let Some(stop) = READING.with(|r| r.borrow_mut().take()) {
        stop.store(true, Ordering::Relaxed);
    }
}

/// Keeps the values those of the pattern the details show. Call once, under the group's body.
pub(super) fn follow(w: Ws, tab: Tab) {
    all_values::follow(w, tab);
    let wanted = computed(move || {
        let id = if tab.open.get() { tab.chosen.get() } else { None };
        let counted = id.is_some_and(|id| tab.snap.with(|s| s.as_ref().is_some_and(|s| s.items.iter().any(|i| i.id == id))));
        (id, counted, tab.again.get())
    });
    effect(move || {
        let (id, counted, turn) = wanted.get();
        untracked(|| {
            // Read already: a recount that loses the pattern and finds it again keeps them.
            if tab.values.with(|v| v.as_ref().is_some_and(|v| Some(v.id) == id && v.turn == turn)) {
                return;
            }
            stop_reading();
            // Read again keeps what is shown until the new values are there.
            if tab.values.with(|v| v.as_ref().is_some_and(|v| Some(v.id) != id)) {
                tab.values.set(None);
            }
            if let Some(id) = id.filter(|_| counted) {
                set_timeout(READ_WAIT, move || read_now(w, tab, id, turn));
            }
        });
    });
    cleanup(stop_reading);
    // Another pattern is read from its top.
    let chosen = computed(move || tab.chosen.get());
    effect(move || {
        let _ = chosen.get();
        tab.scroller.scroll_to(nsh_core::geometry::point(Points(0.0), Points(0.0)), false);
    });
}

/// Reads the values of `id`'s wildcards from its counted lines (at most 100 000), in the background.
fn read_now(w: Ws, tab: Tab, id: PatternId, turn: u64) {
    if !tab.open.get_untracked() || tab.chosen.get_untracked() != Some(id) {
        return;
    }
    let (Some(sp), Some(m)) = (w.file.get_untracked(), tab.model.get_untracked()) else { return };
    let Some(template) = m.table.read().template(id).cloned() else { return };
    if template.slots().is_empty() {
        return;
    }
    let Some(walk) = walk_of(tab, id) else { return };
    let of = walk.len();
    if of == 0 {
        return;
    }
    stop_reading();
    // Read for a chip's card or here before, from these lines: not read again.
    if let Some(values) = super::peek::cached(tab, id, &template) {
        tab.values.set(Some(ByPtr(Rc::new(ValuesView { id, turn, template, values }))));
        return;
    }
    let Some(lines) = super::peek::counted_now(tab) else { return };
    let stop = Arc::new(AtomicBool::new(false));
    READING.with(|r| *r.borrow_mut() = Some(stop.clone()));
    let space = sp.space.clone();
    spawn(async move {
        let (t, flag) = (template.clone(), stop.clone());
        let Ok(values) = blocking(move || tally_values(&space, t, &walk, of, Some(flag))).await else { return };
        // Stopped: another pattern is shown now.
        if !stop.load(Ordering::Relaxed) {
            super::peek::keep(tab, lines, id, &template, &values);
            tab.values.set(Some(ByPtr(Rc::new(ValuesView { id, turn, template, values }))));
        }
    });
}

/// The values of `template`'s wildcards over the lines of `walk` (the pattern's counted lines), `of` of
/// them. `stop` set while it reads ends the read: what it returns then is of no use.
pub(super) fn tally_values(space: &crate::spaces::timeline::Space, template: Template, walk: &Walk, of: usize, stop: Option<Arc<AtomicBool>>) -> Values {
    tally_top(space, template, walk, of, stop, TOP)
}

/// [`tally_values`] with the `limit` most frequent values of each wildcard.
pub(super) fn tally_top(space: &crate::spaces::timeline::Space, template: Template, walk: &Walk, of: usize, stop: Option<Arc<AtomicBool>>, limit: usize) -> Values {
    let mut t = ValueTally::new(template);
    space.with_rows(|rows, _| {
        use log_core::rows::Rows;
        let mut pos = 0;
        while !t.is_full() {
            if stop.as_ref().is_some_and(|s| s.load(Ordering::Relaxed)) {
                break;
            }
            let Some(row) = walk.row_at(pos) else { break };
            pos += 1;
            if let Some(e) = rows.get(row) {
                t.add(e.payload());
            }
        }
    });
    t.finish_top(of, limit)
}

// ----- the pane ------------------------------------------------------------------------------

pub(super) fn pane(w: Ws, tab: Tab) -> View {
    let item = computed(move || {
        let id = tab.chosen.get()?;
        tab.snap.with(|s| s.as_ref().and_then(|s| s.items.iter().find(|i| i.id == id).cloned()))
    });
    // A pattern a recount no longer counts is still shown: the table has its text.
    let about = computed(move || {
        let id = tab.chosen.get()?;
        let _ = tab.rev.get();
        let model = tab.model.get();
        let (template, kept) = model.map_or((None, false), |m| {
            let t = m.table.read();
            (t.template(id).cloned(), t.stats(id).is_some_and(|s| s.hideable()))
        });
        let (text, hideable) = match item.get() {
            Some(i) => (i.text, i.hideable),
            None => (template.as_ref()?.text(), kept),
        };
        Some(About { id, text, template, hideable })
    });
    let title = view()
        .flex_row()
        .items_start()
        .gap_1p5()
        .child(view().flex_1().min_w(px(0.0)).child(dynamic(move || match about.get() {
            Some(a) => untracked(|| whole_text(tab, &a.text)),
            None => view().child(note("This pattern is no longer here.", NoteTone::Hint)),
        })))
        .child(ibtn(Lucide::X, "Close details", "patterns-details-close").size(BtnSize::Xs).on_press(move || close_details(tab)));
    let actions = dynamic(move || match about.get() {
        Some(a) => untracked(|| actions(w, tab, a)),
        None => view(),
    });
    let chart = dynamic(move || {
        let it = item.get();
        let timed = tab.cols.get().time;
        untracked(|| chart(w, it, timed))
    });
    // The pattern has lines the values were not read from, or says more wildcards than they were read for.
    let newer = computed(move || {
        let (Some(v), Some(a)) = (tab.values.get(), about.get()) else { return false };
        v.id == a.id && (item.get().is_some_and(|i| i.counted.count > v.values.of) || a.template.as_ref().is_some_and(|t| *t != v.template))
    });
    let again = when(move || newer.get(), move || {
        view().flex_row().child(link_btn("Read again", "patterns-values-again").name("Read the values again: the pattern has lines since").on_press(move || tab.again.update(|n| *n += 1)))
    });
    let has_values = computed(move || item.get().is_some());
    let wildcards = dynamic(move || {
        let (Some(a), values) = (about.get(), tab.values.get()) else { return view() };
        let Some(template) = &a.template else { return view() };
        if template.slots().is_empty() {
            return view().child(note("This pattern has no ∅: every line says the same.", NoteTone::Hint));
        }
        match values.filter(|v| v.id == a.id) {
            Some(v) => untracked(|| wildcards(w, tab, v)),
            None if has_values.get() => view().child(note_line("Reading the lines…", NoteTone::Hint).test_id("patterns-values-reading")),
            None => view(),
        }
    });
    // All the values of a wildcard take the pane's height. The details stay under them, unseen, so that
    // they keep their scroll, and there are no two vertical scrolls one in the other.
    let listing = move || tab.all.with(Option::is_some);
    let all = when(listing, move || all_values::list_view(w, tab));
    view()
        .relative()
        .min_h(px(0.0))
        .flex_col()
        // Beside the list, or under it: the same views either way, so nothing is read or made again.
        .style_with(move |s| {
            if tab.beside.get() {
                s.flex_none().w(px(layout::details_w(tab.width.get(), tab.kept.get()))).border_l(px(1.0))
            } else {
                s.flex_shrink_1().h(relative(layout::BELOW_MAX)).border_t(px(1.0))
            }
        })
        .border_color(theme().line_soft())
        .element_ref(&tab.details_ref)
        .focusable(true)
        .test_id("patterns-details")
        .child(
            scroll()
                .element_ref(&tab.scroller)
                .style_when(listing, |s| s.invisible())
                .flex_1()
                .min_h(px(0.0))
                .child(view().flex_col().gap_2().px_2p5().py_2().child(title).child(actions).child(chart).child(again).child(wildcards)),
        )
        .child(all)
}

/// The pattern's whole text, wrapped, never cut; each `∅` is a chip that marks its wildcard.
///
/// A long word (a JSON object, a path) goes on the next line too: a text wraps at spaces only, so it is drawn in
/// [`pieces`].
fn whole_text(tab: Tab, text: &str) -> View {
    let mut all = view().flex_row().flex_wrap().items_center().gap_1p5().test_id("patterns-details-text");
    let mut k = 0;
    for word in text.split(' ') {
        let mut v = view().flex_row().flex_wrap().items_center().min_w(px(0.0)).max_w(relative(1.0));
        for (n, part) in word.split(WILD).enumerate() {
            if n > 0 {
                let slot = k;
                k += 1;
                let marked = move || tab.marked.get().is_some_and(|(s, _)| s == slot);
                v = v.child(wildcard_chip(format!("patterns-details-chip-{slot}"), marked, move || { mark(tab, slot); take_keys(tab); }));
            }
            for piece in pieces(part) {
                v = v.child(mono(piece.to_string()).text_xs());
            }
        }
        all = all.child(v);
    }
    all
}

/// A value, whole: it wraps at its spaces, and a long word of it in [`pieces`].
pub(super) fn long_text(text: &str, ink: AdaptiveColor) -> View {
    let row = view().flex_row().min_w(px(0.0)).max_w(relative(1.0));
    if text.split(' ').all(|word| word.chars().count() <= PIECE) {
        return row.child(mono(text.to_string()).whitespace_normal().min_w(px(0.0)).text_xs().text_color(ink));
    }
    let mut row = row.flex_wrap().items_center();
    let words = text.split(' ').count();
    for (i, word) in text.split(' ').enumerate() {
        let mut cut = pieces(word);
        if cut.is_empty() {
            cut.push("");
        }
        let last = cut.len() - 1;
        for (k, piece) in cut.into_iter().enumerate() {
            let piece = mono(piece.to_string()).text_xs().text_color(ink);
            row = row.child(if k == last && i + 1 < words { piece.mr(px(crate::kit::data_font::ui_char_w())) } else { piece });
        }
    }
    row
}

/// `part` cut where a line may break: right after a punctuation mark when there is one, and no piece longer than
/// [`PIECE`], which the narrowest details have room for.
fn pieces(part: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = part;
    while let Some((end, _)) = rest.char_indices().nth(PIECE) {
        let mark = rest[..end].char_indices().rev().find(|(_, c)| c.is_ascii_punctuation() && !matches!(c, '"' | '{' | '[' | '('));
        let (head, tail) = rest.split_at(mark.map_or(end, |(at, c)| at + c.len_utf8()));
        out.push(head);
        rest = tail;
    }
    if !rest.is_empty() {
        out.push(rest);
    }
    out
}

/// The most characters of a word drawn as one piece.
const PIECE: usize = 24;

/// Focus on pattern, Hide pattern, the line before and after, and "k of n".
fn actions(w: Ws, tab: Tab, a: About) -> View {
    let mut row = view().flex_row().flex_wrap().items_center().gap_1p5();
    let id = a.id;
    if let Some(t) = a.template {
        let (is, t_focus, text) = (t.clone(), t.clone(), a.text.clone());
        let on = move || (tab.shown)(w).filter.with(|f| f.focuses_on(&is));
        let label = move || SharedString::from(if on() { "Stop focusing" } else { "Focus on pattern" });
        row = row.child(btn(label, "patterns-details-focus").size(BtnSize::Small).on_press(move || {
            let to = !(tab.shown)(w).filter.with_untracked(|f| f.focuses_on(&t_focus));
            let short: String = text.chars().take(60).collect();
            let said = if to { format!("Focus on pattern: {short}") } else { format!("Stopped focusing on: {short}") };
            focus_on(w, tab, &t_focus, to, said, true);
            take_keys(tab);
        }));
        let (t_hide, text) = (t, a.text);
        let mut hide = btn("Hide pattern", "patterns-details-hide").size(BtnSize::Small).disabled(!a.hideable);
        if !a.hideable {
            hide = hide.long_tip(HIDE_OFF);
        }
        row = row.child(hide.on_press(move || {
            hide_pattern(w, &t_hide, &text);
            close_details(tab);
        }));
    }
    row.child(ibtn(Lucide::ArrowUp, "Previous line of this pattern", "patterns-details-prev").tip(crate::kit::with_key("Previous line of this pattern", &crate::kit::key_label("shift+n"))).on_press(move || { step(w, tab, false); take_keys(tab); }))
        .child(ibtn(Lucide::ArrowDown, "Next line of this pattern", "patterns-details-next").tip(crate::kit::with_key("Next line of this pattern", &crate::kit::key_label("n"))).on_press(move || { step(w, tab, true); take_keys(tab); }))
        .child(dynamic(move || {
            // A recount moves the lines counted.
            tab.snap.with(|_| ());
            match place_text(w, tab, id) {
                Some(t) => view().child(mono(t).text_xs().text_color(theme().muted_foreground).test_id("patterns-details-place")),
                None => view(),
            }
        }))
}

/// The number the file has for view row `row`.
fn line_number(w: Ws, row: usize) -> usize {
    w.file.with_untracked(|f| f.as_ref().and_then(|f| if f.space.file_numbered() { f.space.numbering(row) } else { None })).map_or(row + 1, |(n, _)| n)
}

/// The list's chart, larger, between the first and the last time (line numbers where lines have none).
fn chart(w: Ws, item: Option<Item>, timed: bool) -> View {
    let Some(it) = item else {
        return view().child(note("No line of this pattern is counted now.", NoteTone::Hint).test_id("patterns-details-none"));
    };
    // The date once is enough, and not here: with it the two ends take two lines from the values.
    let day = |t: Option<f64>| t.map(|t| (t / 86_400.0).floor());
    let same_day = day(it.first_time) == day(it.last_time);
    let end = |time: Option<f64>, row: Option<usize>| time.map(|t| if same_day { clock(Some(t)) } else { full_time(t) }).or_else(|| row.map(|r| format!("line {}", grouped(line_number(w, r))))).unwrap_or_default();
    let said = |t: String| mono(t).text_xs().text_color(theme().muted_foreground);
    let mut chart = view()
        .flex_col()
        .gap_0p5()
        .test_id("patterns-details-chart")
        .child(spark(it.counted.bars(), true))
        .child(view().flex_row().flex_wrap().justify_between().gap_1p5().child(said(format!("first {}", end(it.first_time, it.counted.first)))).child(said(format!("last {}", end(it.last_time, it.counted.last)))));
    if !timed {
        chart = chart.child(note("By line number: these lines have no times.", NoteTone::Hint).test_id("patterns-details-by-line"));
    }
    chart
}

// ----- the wildcards -------------------------------------------------------------------------

/// The wildcards in their groups: the varied ones with their values, then those that say nothing apart.
fn wildcards(w: Ws, tab: Tab, v: ByPtr<ValuesView>) -> View {
    let names = slot_names(&v.template);
    let mut body = view().flex_col().gap_1p5().test_id("patterns-values");
    for n in group_order(&v.values.slots) {
        let slot = &v.values.slots[n];
        let name = names.get(n).cloned().unwrap_or_default();
        let part = match slot.kind {
            ValueKind::Varied => varied(w, tab, v.id, &v.template, n, name, slot),
            ValueKind::Same | ValueKind::Different => one_line(tab, n, name, slot),
        };
        // A chip pressed marks its wildcard and scrolls to it.
        let at = element_ref();
        effect(move || {
            if tab.marked.get().is_some_and(|(s, _)| s == n) {
                set_timeout(REVEAL_WAIT, move || at.reveal(nsh_core::RevealOptions::default().vertical(nsh_core::ScrollAlignment::Nearest).animated(false)));
            }
        });
        body = body.child(part.element_ref(&at).test_id(&format!("patterns-values-slot-{n}")));
    }
    if v.values.read < v.values.of {
        body = body.child(note(format!("from the first {} of {} lines", grouped(v.values.read), grouped(v.values.of)), NoteTone::Hint));
    }
    body
}

/// A wildcard's name and `∅n`, primary while its chip marks it.
fn wildcard_title(tab: Tab, n: usize, name: String) -> View {
    view()
        .flex_row()
        .items_center()
        .gap_1p5()
        .child(
            ui(name)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || if tab.marked.get().is_some_and(|(s, _)| s == n) { theme().primary } else { theme().foreground }),
        )
        .child(mono(format!("{WILD}{}", n + 1)).text_xs().text_color(theme().faint()))
}

/// "always 502", or "different on every line, first …".
fn one_line(tab: Tab, n: usize, name: String, slot: &SlotValues) -> View {
    let (says, value) = match slot.kind {
        ValueKind::Different => ("different on every line, first", slot.first.clone()),
        _ if slot.total == 0 => ("no value read", String::new()),
        _ => ("always", slot.first.clone()),
    };
    view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_1p5()
        .child(wildcard_title(tab, n, name))
        .child(ui(says).text_color(theme().muted_foreground))
        .child(long_text(&value, theme().foreground).test_id(&format!("patterns-values-only-{n}")))
}

/// The title, the [`SHOWN`] most frequent values, and "Show all n" when there are more.
fn varied(w: Ws, tab: Tab, v_id: PatternId, template: &Template, n: usize, name: String, slot: &SlotValues) -> View {
    let head = wildcard_title(tab, n, name.clone()).child(ui(format!("{} values", grouped(slot.distinct))).text_color(theme().muted_foreground));
    let mut col = view().flex_col().gap_0p5().child(head);
    for (k, val) in slot.values.iter().take(SHOWN).enumerate() {
        col = col.child(value_row(w, tab, template, (n, k), &name, val, slot.total, "patterns-value"));
    }
    if slot.distinct > SHOWN {
        let of = all_values::Open { id: v_id, slot: n, name, template: template.clone() };
        let button = link_btn(format!("Show all {}", grouped(slot.distinct)), format!("patterns-all-open-{n}")).on_press(move || all_values::open(tab, of.clone()));
        col = col.child(view().flex_row().child(button));
    }
    col
}

/// One value: its bar, count and share. Pressing it turns Focus on it on or off; one that cannot be
/// fixed in the template is not a button, and still has Copy value. Its test id is `{ids}-{n}-{k}`.
#[allow(clippy::too_many_arguments)]
pub(super) fn value_row(w: Ws, tab: Tab, template: &Template, (n, k): (usize, usize), name: &str, val: &ValueCount, total: usize, ids: &'static str) -> View {
    let fixed = val.fix.clone().and_then(|f| template.fixed(n, f));
    let of = format!("{name} = {}", cut_middle(&val.text, 60));
    let is = fixed.clone();
    let on = move || is.as_ref().is_some_and(|t| (tab.shown)(w).filter.with(|f| f.focuses_on(t)));
    let (said, shown) = (on.clone(), on.clone());
    let toggle = fixed.map(|t| {
        let of = of.clone();
        Rc::new(move || {
            let to = !(tab.shown)(w).filter.with_untracked(|f| f.focuses_on(&t));
            let words = if to { format!("Focus on {of}") } else { format!("Stopped focusing on {of}") };
            focus_on(w, tab, &t, to, words, true);
        }) as Rc<dyn Fn()>
    });
    let share_of = if total == 0 { 0.0 } else { val.count as f32 / total as f32 };
    let (copy, menu_toggle, menu_on) = (val.text.clone(), toggle.clone(), on.clone());
    let mut row = share_row(format!("{ids}-{n}-{k}"), share_of, on)
        .on_context_menu(move |e: &ContextMenuEvent| {
            let mut items = Vec::new();
            if let Some(toggle) = menu_toggle.clone() {
                let label = if untracked(|| menu_on()) { "Stop focusing on this value" } else { "Focus on this value" };
                items.push(MenuItem::new(label).on_select(move || toggle()));
            }
            let copy = copy.clone();
            items.push(MenuItem::new("Copy value").on_select(move || {
                let _ = set_clipboard_text(copy.clone());
            }));
            let _ = crate::kit::overlay::native_menu(w.root, items, Some(e.page_position));
        })
        .child(long_text(&val.text, theme().foreground).flex_1())
        .child(dynamic(move || match shown() {
            true => view().flex_none().child(ui("Focused").text_color(theme().primary).test_id(&format!("{ids}-on-{n}-{k}"))),
            false => view(),
        }))
        .child(mono(grouped(val.count)).text_xs().text_color(theme().muted_foreground))
        .child(mono(share(val.count, total)).text_xs().text_color(theme().faint()));
    let value = val.text.clone();
    match toggle {
        Some(toggle) => {
            let label = move || SharedString::from(format!("{} {of}", if said() { "Stop focusing on" } else { "Focus on" }));
            row = row
                .hover_bg()
                .focusable(true)
                .focus_visible(crate::kit::focus_ring_inside)
                .role(AccessibilityRole::Button)
                .label(label)
                .on_press(move || {
                    toggle();
                    take_keys(tab);
                });
        }
        None => row = row.label(value),
    }
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_word_is_cut_after_its_marks_and_loses_nothing() {
        assert_eq!(pieces(""), Vec::<&str>::new());
        assert_eq!(pieces("connection"), ["connection"]);
        assert_eq!(pieces(r#"{"service":"checkout","component":"payment"}"#), [r#"{"service":"checkout","#, r#""component":"payment"}"#]);
        assert_eq!(pieces("/srv/checkout/component/payment"), ["/srv/checkout/component/", "payment"]);
        let no_mark = "ệ".repeat(60);
        let cut = pieces(&no_mark);
        assert_eq!((cut.len(), cut.concat()), (3, no_mark.clone()));
    }
}
