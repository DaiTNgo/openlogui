//! Search History: the conditions used last in the view bar's Search field
//! and, apart, in the Focus Find field of the Bottom View.
//!
//! Each history keeps the 20 newest entries, newest first; an entry is the
//! text and the field's Regex switch. An entry is written when Enter (or
//! ⇧Enter) is pressed in the field or the field loses the keyboard focus,
//! and only when its text is not blank and is a valid Search (a valid regex
//! with Regex on); never while typing. Using an entry again moves it to the
//! top. Both histories are the app's (every Log Space, every Focus Tab) and
//! are kept in `history.tsv` in the config folder.
//!
//! The list opens from the clock icon in the field only (or the Keymap
//! commands "Search: Show History", "Focus Find: Show History"), below the
//! field: ↑↓ pick an entry, Enter uses it, Esc or a press outside closes it.
//! While it is closed, the field's keys keep their meaning.

use nsh_icon_lucide::Lucide;
use crate::kit::colors;
use nsh_base::theme;
use log_core::files::config_file::{esc, unesc};
use crate::kit::*;
use crate::search::Compiled;
use crate::ws::*;
use crate::command::ctx::Ctx;
use serde_json::{Value, json};
use nsh_core::element::ElementRef;
use nsh_core::keymap::When;
use nsh_core::overlay::{Align, Placement};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::path::PathBuf;

/// A Search History entry: 2 pt taller than a list row (`size::ROW_H`), so the
/// 20 pt × and the 12.5 pt mono text sit with 4 pt to spare above and below.
const ITEM_H: f32 = 28.0;

/// The most entries a history keeps.
pub const MAX: usize = 20;

/// One condition used: its text and whether the Regex switch was on.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    pub text: String,
    pub regex: bool,
}

/// The entries of one field, newest first.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct History {
    pub items: Vec<Entry>,
}

impl History {
    /// Puts `text` (its ends trimmed) on top: an entry of the same text and
    /// Regex moves up instead of coming twice; past [`MAX`] the oldest goes.
    /// A blank text writes nothing (`false`).
    pub fn record(&mut self, text: &str, regex: bool) -> bool {
        let text = text.trim();
        if text.is_empty() {
            return false;
        }
        let e = Entry { text: text.to_string(), regex };
        self.items.retain(|x| *x != e);
        self.items.insert(0, e);
        self.items.truncate(MAX);
        true
    }

    pub fn remove(&mut self, i: usize) {
        if i < self.items.len() {
            self.items.remove(i);
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }
}

/// Which field a history belongs to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Which {
    Search,
    Find,
}

impl Which {
    fn key(self) -> &'static str {
        match self {
            Which::Search => "search",
            Which::Find => "find",
        }
    }

    fn id(self) -> &'static str {
        match self {
            Which::Search => "search-history",
            Which::Find => "fp-find-history",
        }
    }
}

/// Whether `text` would be written: not blank, and a valid Search (regex).
pub fn worth_keeping(text: &str, regex: bool) -> bool {
    matches!(Compiled::compile(text, regex, log_core::palette::Tone::Light), Ok(Some(_)))
}

/// `history.tsv`: one line per entry, newest first: `search` or `find`,
/// `1` or `0` (Regex), the text escaped.
pub fn to_text(search: &History, find: &History) -> String {
    let mut s = String::new();
    for (w, h) in [(Which::Search, search), (Which::Find, find)] {
        for e in &h.items {
            s += &format!("{}\t{}\t{}\n", w.key(), if e.regex { 1 } else { 0 }, esc(&e.text));
        }
    }
    s
}

/// What [`to_text`] wrote; a line it cannot read is passed over.
pub fn from_text(text: &str) -> (History, History) {
    let (mut search, mut find) = (History::default(), History::default());
    for line in text.lines() {
        let f: Vec<&str> = line.splitn(3, '\t').collect();
        let [kind, rx, t] = f.as_slice() else { continue };
        let regex = match *rx {
            "1" => true,
            "0" => false,
            _ => continue,
        };
        let h = match *kind {
            "search" => &mut search,
            "find" => &mut find,
            _ => continue,
        };
        let text = unesc(t);
        let e = Entry { text: text.trim().to_string(), regex };
        if e.text.is_empty() || h.items.contains(&e) || h.items.len() >= MAX {
            continue;
        }
        h.items.push(e);
    }
    (search, find)
}

pub fn file() -> PathBuf {
    log_core::files::config_file::path("history.tsv")
}

fn load() -> (History, History) {
    std::fs::read_to_string(file()).map_or_else(|_| (History::default(), History::default()), |t| from_text(&t))
}

/// The two histories and the list (one field of `Ws`).
#[derive(Clone, Copy)]
pub struct Hist {
    pub(in crate::search) search: Signal<History>,
    pub(in crate::search) find: Signal<History>,
    /// The field whose list is open.
    pub(in crate::search) open: Signal<Option<Which>>,
    /// The entry ↑↓ picked in the open list.
    pub(in crate::search) at: Signal<usize>,
    /// The entry under the pointer (its × shows).
    pub(in crate::search) hover: Signal<Option<usize>>,
    /// The Focus Find field has the keyboard focus (⇧Enter writes its entry).
    pub(in crate::search) find_focused: Signal<bool>,
}

impl Hist {
    pub fn new() -> Self {
        let (search, find) = load();
        Hist {
            search: signal(search),
            find: signal(find),
            open: signal(None),
            at: signal(0),
            hover: signal(None),
            find_focused: signal(false),
        }
    }

    pub fn of(self, which: Which) -> Signal<History> {
        match which {
            Which::Search => self.search,
            Which::Find => self.find,
        }
    }
}

impl Default for Hist {
    fn default() -> Self {
        Self::new()
    }
}

/// Keeps `history.tsv` whenever a history changes; adds the commands.
pub fn install(w: Ws) {
    let Hist { search, find, .. } = w.hist;
    let first = std::cell::Cell::new(true);
    effect(move || {
        let text = to_text(&search.get(), &find.get());
        // The file read at start is already this.
        if first.replace(false) {
            return;
        }
        log_core::files::config_file::write_to(&file(), &text);
    });
    use crate::command::Command;
    use log_core::keymap::Command as K;
    // A menu over the window's fields: only on the View shown.
    w.palette.add(Command { keymap: Some(K::ShowSearchHistory), log_only: true, ..Command::window("search.show_history", "Search", "Show History", |w| show(w, Which::Search)) });
    w.palette.add(Command { keymap: Some(K::ShowFindHistory), log_only: true, ..Command::window("focus_find.show_history", "Focus Find", "Show History", show_find) });
}

/// What Use and Remove take.
const INDEX_ARGS: &[crate::command::args::Arg] = &[crate::command::args::Arg::required("index", crate::command::args::ArgKind::Int, "The entry, from 0 (the newest), as the history Command lists them.")];

/// An agent's reach of both histories: list, use, remove one, clear (no key, no palette row).
pub fn commands() -> Vec<crate::palette::Command> {
    use crate::palette::Command;
    let mut out = Vec::new();
    for (which, ns, group) in [(Which::Search, "search", "Search"), (Which::Find, "focus_find", "Focus Find")] {
        let id = |tail: &str| format!("{ns}.{tail}");
        let mk = |tail: &str, title: &'static str, args: &'static [crate::command::args::Arg], run: fn(&Ctx, Which) -> Result<Value, String>| Command {
            palette: false,
            log_only: true,
            args,
            scope: crate::command::Scope::Window,
            ..Command::view(id(tail), group, title, move |cx: &Ctx| run(cx, which))
        };
        out.push(mk("history", "History", &[], list_cmd));
        out.push(mk("use_history", "Use History Entry", INDEX_ARGS, use_cmd));
        out.push(mk("remove_history", "Remove History Entry", INDEX_ARGS, remove_cmd));
        out.push(mk("clear_history", "Clear History", &[], clear_cmd));
    }
    out
}

/// The entries of `which`, newest first.
fn entries(w: Ws, which: Which) -> Value {
    w.hist.of(which).with_untracked(|h| Value::Array(h.items.iter().enumerate().map(|(i, e)| json!({ "index": i, "text": e.text, "regex": e.regex })).collect()))
}

fn index_of(cx: &Ctx, w: Ws, which: Which) -> Result<usize, String> {
    let n = cx.arg("index").and_then(Value::as_i64).ok_or("missing `index`")?;
    let len = w.hist.of(which).with_untracked(|h| h.items.len());
    match usize::try_from(n) {
        Ok(i) if i < len => Ok(i),
        _ if len == 0 => Err("the history is empty".into()),
        _ => Err(format!("no entry {n}: the history has entries 0 to {}", len - 1)),
    }
}

fn list_cmd(cx: &Ctx, which: Which) -> Result<Value, String> {
    Ok(json!({ "history": entries(cx.window()?, which) }))
}

fn use_cmd(cx: &Ctx, which: Which) -> Result<Value, String> {
    let w = cx.window()?;
    use_entry(w, which, index_of(cx, w, which)?);
    Ok(json!({ "used": w.hist.of(which).with_untracked(|h| h.items.first().map(|e| json!({ "text": e.text, "regex": e.regex }))), "history": entries(w, which) }))
}

fn remove_cmd(cx: &Ctx, which: Which) -> Result<Value, String> {
    let w = cx.window()?;
    let i = index_of(cx, w, which)?;
    w.hist.of(which).update(|h| h.remove(i));
    Ok(json!({ "history": entries(w, which) }))
}

fn clear_cmd(cx: &Ctx, which: Which) -> Result<Value, String> {
    let w = cx.window()?;
    w.hist.of(which).update(|h| h.clear());
    Ok(json!({ "history": [] }))
}

/// "Focus Find: Show History": the Bottom View shows the Focus Tab first.
fn show_find(w: Ws) {
    if !crate::bottom::in_sight(w, crate::bottom::FpTab::Focus) {
        crate::bottom::open_on(w, crate::bottom::FpTab::Focus);
        set_timeout(std::time::Duration::from_millis(50), move || show(w, Which::Find));
    } else {
        show(w, Which::Find);
    }
}

/// The field's text and Regex now.
fn field_now(w: Ws, which: Which) -> (String, bool) {
    match which {
        Which::Search => (w.query.get_untracked(), w.regex.get_untracked()),
        Which::Find => (w.fp.find.get_untracked(), w.fp.find_regex.get_untracked()),
    }
}

/// The Focus Find field has the keyboard focus (⇧Enter writes its entry).
pub fn find_focused(w: Ws) -> bool {
    w.hist.find_focused.get()
}

/// Tells the History the Focus Find field got or lost the keyboard focus.
pub fn set_find_focused(w: Ws, on: bool) {
    w.hist.find_focused.set(on);
}

/// Writes what `which`'s field holds into its history (Enter, ⇧Enter, the
/// focus leaving), when it is worth keeping.
pub fn note(w: Ws, which: Which) {
    let (text, regex) = field_now(w, which);
    if !worth_keeping(&text, regex) {
        return;
    }
    let h = w.hist.of(which);
    let mut next = h.get_untracked();
    next.record(&text, regex);
    if next != h.get_untracked() {
        h.set(next);
    }
}

/// Opens `which`'s list (nothing picked), or closes it when it is open.
pub fn toggle(w: Ws, which: Which) {
    if w.hist.open.get_untracked() == Some(which) {
        close(w);
    } else {
        show(w, which);
    }
}

pub fn show(w: Ws, which: Which) {
    w.hist.at.set(0);
    w.hist.hover.set(None);
    w.hist.open.set(Some(which));
}

pub fn close(w: Ws) {
    w.hist.open.set(None);
    w.hist.hover.set(None);
}

/// Whether `which`'s list is open (the field's keys go to it).
pub fn is_open(w: Ws, which: Which) -> bool {
    w.hist.open.get_untracked() == Some(which)
}

/// Uses entry `i` of `which`: the field gets its text and Regex and runs it
/// at once; the list closes, the keyboard stays in the field, and the entry
/// goes to the top. The Find Filter of the Focus Tab is left as it is.
pub fn use_entry(w: Ws, which: Which, i: usize) {
    let h = w.hist.of(which);
    let Some(e) = h.with_untracked(|h| h.items.get(i).cloned()) else { return };
    match which {
        Which::Search => {
            w.regex.set(e.regex);
            w.query.set(e.text.clone());
        }
        Which::Find => {
            w.fp.find_regex.set(e.regex);
            w.fp.find.set(e.text.clone());
            w.fp.find_at.set(None);
        }
    }
    h.update(|h| {
        h.record(&e.text, e.regex);
    });
    close(w);
    let f = match which {
        Which::Search => w.search.field,
        Which::Find => w.fp.find_field,
    };
    f.focus();
}

/// The clock in the field: opens its list; faint while the history is empty.
pub fn button(w: Ws, which: Which) -> View {
    let h = w.hist.of(which);
    let empty = move || h.with(|h| h.items.is_empty());
    let open = move || w.hist.open.get() == Some(which);
    box_btn(size::BTN_SM, size::BTN_SM).rounded_md()
        .flex_none()
        .bg(move || if open() { theme().primary_soft() } else { rgba(0).into() })
        .opacity(move || if empty() && !open() { 0.45_f32 } else { 1.0 })
        // Pressed, it leaves the keyboard in the field: no blur, so what is
        // being typed is not written (the field was not left).
        .focusable(false)
        .label("History")
        .test_id(&format!("{}-button", which.id()))
        .on_press(move || toggle(w, which))
        .child(icon(Lucide::RotateCcwClock, 13.0).text_color(move || if open() { theme().primary } else { theme().muted_foreground }))
}

/// The list of `which`, below `anchor` (the field), while it is open.
pub fn list(w: Ws, which: Which, anchor: ElementRef, width: f32) -> View {
    // Out of the flow: the list is an overlay on `anchor`, so its holder takes
    // no room and no gap in the row it sits in.
    view().absolute().child(when(move || w.hist.open.get() == Some(which), move || {
        let Hist { at, hover, .. } = w.hist;
        let h = w.hist.of(which);
        let len = move || h.with_untracked(|h| h.items.len());
        // The keys while the list is open: they take the key from the field.
        let keys = KeyOptions { when: When::Always, over_focused: nsh_core::keymap::OverFocused::Always, ..KeyOptions::default() };
        on_key_with("down", keys, move |_| {
            let n = len();
            if n > 0 {
                at.set((at.get_untracked() + 1) % n);
            }
        });
        on_key_with("up", keys, move |_| {
            let n = len();
            if n > 0 {
                at.set((at.get_untracked() + n - 1) % n);
            }
        });
        on_key_with("enter", keys, move |_| use_entry(w, which, at.get_untracked()));
        on_key_with("escape", keys, move |_| close(w));
        let id = which.id();
        let rows = dynamic(move || {
            let items = h.with(|h| h.items.clone());
            let mut col = view();
            if items.is_empty() {
                return col.child(
                    view().h(px(size::FIELD_H)).px_2p5().justify_center().child(ui("No history yet").text_xs().text_color(theme().faint()).test_id(&format!("{id}-empty"))),
                );
            }
            for (i, e) in items.into_iter().enumerate() {
                let picked = move || at.get() == i;
                let mut row = view()
                    .h(px(ITEM_H))
                    .flex_row()
                    .items_center()
                    .gap_1p5()
                    .pl_2p5()
                    .pr_1()
                    .cursor_pointer()
                    .bg(move || if picked() { theme().primary_row() } else { theme().background })
                    .hover(move |s| s.bg(move || if picked() { colors::hovered(theme().primary_row()) } else { colors::soft_hover_overlay(theme().background) }))
                    .focusable(false)
                    .label(e.text.clone())
                    .test_id(&format!("{id}-item-{}", i + 1))
                    .on_mouse_enter(move |_: &MouseEvent| hover.set(Some(i)))
                    .on_mouse_leave(move |_: &MouseEvent| {
                        if hover.get_untracked() == Some(i) {
                            hover.set(None);
                        }
                    })
                    .on_press(move || use_entry(w, which, i))
                    .child(mono(SharedString::from(e.text.clone())).flex_1().min_w(px(0.0)).truncate().text_xs().text_color(theme().foreground));
                if e.regex {
                    row = row.child(mono(".*").font_weight(FontWeight::SEMIBOLD).text_xs().text_color(theme().primary).test_id(&format!("{id}-regex-{}", i + 1)));
                }
                row = row.child(dynamic(move || {
                    if hover.get() != Some(i) {
                        return view().w(px(size::BTN_XS)).h(px(size::BTN_XS));
                    }
                    view()
                        .w(px(size::BTN_XS))
                        .h(px(size::BTN_XS))
                        .rounded_md()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover_in_hover_bg()
                        .focusable(false)
                        .label("Remove from history")
                        .test_id(&format!("{id}-remove-{}", i + 1))
                        .on_press(move || {
                            h.update(|h| h.remove(i));
                            hover.set(None);
                            let n = h.with_untracked(|h| h.items.len());
                            if at.get_untracked() >= n {
                                at.set(n.saturating_sub(1));
                            }
                        })
                        .child(icon(Lucide::X, 10.0).text_color(theme().muted_foreground))
                }));
                col = col.child(row);
            }
            col.child(view().h(px(1.0)).my_1().bg(theme().line_soft())).child(
                view()
                    .h(px(size::ROW_H))
                    .px_2p5()
                    .justify_center()
                    .cursor_pointer()
                    .hover_soft()
                    .focusable(false)
                    .test_id(&format!("{id}-clear"))
                    .on_press(move || {
                        h.update(History::clear);
                        at.set(0);
                    })
                    .child(ui("Clear history").text_xs().text_color(theme().muted_foreground)),
            )
        });
        crate::kit::overlay::popover_at(&anchor, Placement::Bottom, Align::Start, 4.0, move || close(w), view().w(px(width)).py_1().rounded_lg().border_1().border_color(theme().border).bg(theme().background).test_id(id).child(rows))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(h: &History) -> Vec<(&str, bool)> {
        h.items.iter().map(|e| (e.text.as_str(), e.regex)).collect()
    }

    #[test]
    fn records_newest_first_without_doubles() {
        let mut h = History::default();
        assert!(h.record("timeout", false));
        assert!(h.record("  refused ", false));
        assert_eq!(texts(&h), [("refused", false), ("timeout", false)]);
        // Used again: up to the top, not twice.
        h.record("timeout", false);
        assert_eq!(texts(&h), [("timeout", false), ("refused", false)]);
        // The same text with Regex on is another entry.
        h.record("timeout", true);
        assert_eq!(texts(&h), [("timeout", true), ("timeout", false), ("refused", false)]);
        // Case counts.
        h.record("Timeout", false);
        assert_eq!(h.items.len(), 4);
        // Blank writes nothing.
        assert!(!h.record("   ", false));
        assert_eq!(h.items.len(), 4);
    }

    #[test]
    fn keeps_twenty_and_drops_the_oldest() {
        let mut h = History::default();
        for i in 0..MAX {
            h.record(&format!("q{i}"), false);
        }
        assert_eq!(h.items.len(), MAX);
        h.record("new", false);
        assert_eq!(h.items.len(), MAX);
        assert_eq!(h.items[0].text, "new");
        assert!(!h.items.iter().any(|e| e.text == "q0"), "the oldest went");
        assert!(h.items.iter().any(|e| e.text == "q1"));
    }

    #[test]
    fn removes_one_or_all() {
        let mut h = History::default();
        h.record("refused", false);
        h.record("timeout", false);
        h.remove(1);
        assert_eq!(texts(&h), [("timeout", false)]);
        h.remove(5);
        assert_eq!(h.items.len(), 1);
        h.clear();
        assert!(h.items.is_empty());
    }

    #[test]
    fn only_valid_searches_are_worth_keeping() {
        assert!(worth_keeping("timeout && payment", false));
        assert!(!worth_keeping("timeout &&", false));
        assert!(!worth_keeping("  ", false));
        assert!(worth_keeping("time(out|d)", true));
        assert!(!worth_keeping("time(out", true));
    }

    #[test]
    fn the_file_round_trips_and_skips_bad_lines() {
        let mut s = History::default();
        s.record("timeout", false);
        s.record("time(out|d)", true);
        s.record("a\tb\\c\nd", false);
        let mut f = History::default();
        f.record("user=42", false);
        let text = to_text(&s, &f);
        assert_eq!(from_text(&text), (s.clone(), f.clone()));
        // Broken lines are passed over.
        let text = format!("garbage\nsearch\tx\tbad flag\nother\t0\tnope\nsearch\t0\t   \n{text}");
        assert_eq!(from_text(&text), (s, f));
    }
}
