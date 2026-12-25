//! The Keymap page: every Command with its Shortcuts, laid out as VS Code's Keyboard Shortcuts: one flat list, each
//! Shortcut in a key cap, a search by name or by pressing the keys. What a row can do is in its ⋯ and right-click menu.

use crate::kit::colors;
use crate::kit::overlay::{tip, tip_wrapped};
use crate::kit::*;
use crate::kit::Appearance;
use nsh_base::theme;
use nsh_icon_lucide::Lucide;
use crate::ws::*;
use log_core::keymap::{Command, Shortcut};
use log_core::prefs::SetPage;
use nsh_core::element::desktop::{MenuItem, popup_menu, popup_menu_at};
use nsh_core::keyboard::{KeyCapture, KeyEvent};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use crate::settings::{KEYS_STACKED_W, KEYS_W};
use crate::settings::SOURCE_W;
use crate::settings::actions::{listen, recorder_focus, remove_shortcut, reset_shortcuts};
use crate::settings::record;
use crate::settings::page::stacked;
use crate::settings::state::Listen;

// ----- Keymap ---------------------------------------------------------------

/// `cmd-shift-f` as the platform writes it (`Keystroke::label`): ⇧⌘F on
/// macOS (Apple HIG order ⌃⌥⇧⌘), Ctrl+Shift+F on Windows and Linux.
pub fn glyphs(sc: &Shortcut) -> String {
    crate::kit::shortcut_label(&crate::kit::stroke_of(sc), crate::files::paths::Platform::current())
}

/// Why a row is in the list.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Found {
    /// By its name or a Shortcut (or nothing is searched).
    Shown,
    /// Only by its id in `keymap.json`, which the row then shows.
    ById,
}

/// Whether `q` finds a Command: words of its name, its id or part of a Shortcut; in quotes, one whole Shortcut.
fn finds(q: &str, name: &str, id: &str, keys: &[String]) -> Option<Found> {
    let q = q.trim().to_lowercase();
    if let Some(key) = q.strip_prefix('"').and_then(|k| k.strip_suffix('"')) {
        return keys.iter().any(|k| k.to_lowercase() == key).then_some(Found::Shown);
    }
    if name.to_lowercase().contains(&q) || keys.join(" ").to_lowercase().contains(&q) {
        return Some(Found::Shown);
    }
    id.contains(&q).then_some(Found::ById)
}

/// What can be done with `c`'s Shortcuts: the menu of its row.
fn row_menu(w: Ws, c: Command) -> Vec<MenuItem> {
    let km = w.set.keymap.get_untracked();
    let keys = km.shortcuts(c);
    let mut items = vec![MenuItem::new("Add Shortcut…").on_select(move || listen(w, Some(Listen::Add(c))))];
    if !keys.is_empty() {
        items.push(MenuItem::new(if keys.len() == 1 { "Replace Shortcut…" } else { "Replace All Shortcuts…" }).on_select(move || listen(w, Some(Listen::Replace(c)))));
        items.push(MenuItem::separator());
        for sc in keys {
            items.push(MenuItem::new(format!("Remove {}", glyphs(&sc))).on_select(move || remove_shortcut(w, c, &sc)));
        }
    }
    items.push(MenuItem::separator());
    items.push(MenuItem::new("Reset to Default").disabled(km.is_default(c)).on_select(move || reset_shortcuts(w, c)));
    items.push(MenuItem::new("Copy Command ID").on_select(move || {
        let _ = set_clipboard_text(c.id().to_string());
        w.say(format!("Copied {}", c.id()));
    }));
    items
}

/// What ↺ puts back.
fn reset_tip(c: Command) -> String {
    let keys: Vec<String> = c.default_shortcuts().iter().map(glyphs).collect();
    if keys.is_empty() { "Reset to no shortcut".to_string() } else { format!("Reset to {}", keys.join(", ")) }
}

pub(crate) fn keymap_page(w: Ws) -> View {
    let s = w.set;
    // As the rows of the other pages: in a narrow page the Shortcut and its Source go under the name.
    let stacked = stacked(w);
    // Leaving the page (not its being drawn anew, as when the palette asks for a row): no row waits any more.
    cleanup(move || {
        let here = s.page.get_untracked() == SetPage::Keymap && s.q.with_untracked(|q| q.trim().is_empty()) && w.page.with_untracked(|p| *p == Some(Page::Settings));
        if !here {
            s.recorder_on.set(false);
            listen(w, None);
        }
    });
    let finding = move || s.listening.get() == Some(Listen::Find);
    let head = |t: &'static str| ui(t).text_xs().text_color(theme().faint());
    view()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .mb_2p5()
                .child(
                    field()
                        .words()
                        .flex_1()
                        .placeholder(format!("Search commands, or a shortcut like {}", crate::kit::key_label("mod+o")))
                        .label("Search commands")
                        .value(s.keys_q)
                        .on_change(move |t: &str| s.keys_q.set(t.to_string()))
                        .element_ref(&s.keys_field)
                        .test_id("keys-search"),
                )
                .child(
                    ibtn(Lucide::Keyboard, "Search by pressing keys", "keys-find")
                        .checked(finding)
                        .on_press(move || listen(w, if s.listening.get_untracked() == Some(Listen::Find) { None } else { Some(Listen::Find) })),
                )
                .child(btn("Only changed", "keys-only-changed").appearance(Appearance::Subtle).size(BtnSize::Small).checked(move || s.only_changed.get()).on_press(move || s.only_changed.set(!s.only_changed.get_untracked()))),
        )
        // Takes the key presses while a row waits for its new Shortcut.
        .child(
            view()
                .focusable(true)
                .capture_keys(move || if s.listening.get().is_some() { KeyCapture::All } else { KeyCapture::None })
                .element_ref(&s.recorder)
                .on_focus(move || recorder_focus(w, true))
                .on_blur(move || recorder_focus(w, false))
                .on_key_down(move |e: &KeyEvent| record(w, e))
                .test_id("keys-recorder")
                // The note keeps its one line while empty, so the table never
                // moves under the pointer as a row is clicked (ticket 22).
                .child(view().py_1().test_id("keys-note-line").child(dynamic(move || {
                    let note = if finding() { "Press the keys to search for.  Esc stops.".to_string() } else { s.key_note.get() };
                    if note.is_empty() { ui(" ") } else { ui(note).truncate().text_color(theme().primary).test_id("keys-note") }
                }))),
        )
        .child(
            view()
                .flex_row()
                .px_2()
                .py_1p5()
                .border_b(px(1.0))
                .border_color(theme().line_soft())
                .test_id("keys-head")
                // The same three columns as the rows; stacked rows have one.
                .child(view().flex_1().min_w(px(0.0)).pr_2().child(head("Command").truncate().test_id("keys-head-command")))
                .child(when(move || !stacked.get(), move || {
                    view()
                        .flex_none()
                        .flex_row()
                        .child(head("Shortcut").w(px(KEYS_W)).flex_none().test_id("keys-head-shortcut"))
                        .child(head("Source").w(px(SOURCE_W)).flex_none().test_id("keys-head-source"))
                })),
        )
        .child(dynamic(move || {
            let km = s.keymap.get();
            let q = s.keys_q.get();
            let only = s.only_changed.get();
            // What waits for a key is read by leaf bindings in each row, not here:
            // starting or stopping it must not make every row again
            // (the pressed one included).
            let mut list = view().test_id("keys-list");
            let mut n = 0;
            for c in Command::ALL {
                let keys: Vec<String> = km.shortcuts(c).iter().map(glyphs).collect();
                let strokes: Vec<String> = km.shortcuts(c).iter().map(crate::kit::stroke_of).collect();
                let user = !km.is_default(c);
                let Some(found) = finds(&q, c.name(), c.id(), &keys).filter(|_| user || !only) else { continue };
                n += 1;
                list = list.child(row(w, c, strokes, user, found, stacked));
            }
            if n == 0 {
                list = list.child(empty_state("No command matches.", NoteTone::Hint, "keys-empty", vec![]));
            }
            list
        }))
}

/// One Command: its name, its Shortcuts, whose they are, ↺ and ⋯. A press waits for one more Shortcut.
fn row(w: Ws, c: Command, strokes: Vec<String>, user: bool, found: Found, stacked: Memo<bool>) -> View {
    let s = w.set;
    let editing = move || s.listening.with(|l| l.and_then(Listen::command) == Some(c));
    let mut name = view()
        .flex_1()
        .min_w(move || if stacked.get() { Length::from(relative(1.0)) } else { Length::from(px(0.0)) })
        .pr_2()
        .child(
            view()
                .tooltip(tip_wrapped(format!("{}\n{}", c.name(), c.id())))
                .child(ui(c.name()).truncate().test_id(&format!("key-{}-name", c.id()))),
        );
    if found == Found::ById {
        name = name.child(mono(c.id()).truncate().text_xs().text_color(theme().faint()).test_id(&format!("key-{}-id", c.id())));
    }
    let shortcuts = view().w(move || px(if stacked.get() { KEYS_STACKED_W } else { KEYS_W })).flex_none().pr_2().test_id(&format!("key-{}-keys", c.id())).child(dynamic(move || {
        if editing() {
            return view().child(ui("Press keys…  Esc cancels").truncate().text_xs().text_color(theme().primary));
        }
        if strokes.is_empty() {
            return view().child(ui("—").text_xs().text_color(theme().ghost()));
        }
        strokes.iter().fold(view().flex_row().flex_wrap().gap_x_3().gap_y_1(), |v, s| v.child(key_caps(s)))
    }));
    let mut source = view()
        .w(px(SOURCE_W))
        .flex_none()
        .flex_row()
        .items_center()
        .gap_1()
        .test_id(&format!("key-{}-source", c.id()))
        .child(ui(if user { "User" } else { "Default" }).flex_1().text_xs().text_color(if user { theme().primary } else { theme().faint() }));
    if user {
        source = source.child(
            view()
                .tooltip(tip(reset_tip(c)))
                .child(ibtn(Lucide::RotateCcw, "Reset to default", format!("key-{}-reset", c.id())).size(BtnSize::Xs).in_row().no_tip().on_press(move || reset_shortcuts(w, c))),
        );
    }
    source = source.child(
        more_btn(format!("{} shortcuts", c.name()), format!("key-{}-more", c.id()))
            .size(BtnSize::Xs)
            .in_row()
            .icon_color(theme().faint())
            .on_press(move || {
                let _ = popup_menu(row_menu(w, c));
            }),
    );
    view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .px_2()
        .py_1p5()
        .border_b(px(1.0))
        .border_color(theme().line_faint())
        .bg(move || if editing() { theme().primary_row() } else { theme().background })
        .hover(move |st| st.bg(move || if editing() { colors::hovered(theme().primary_row()) } else { colors::fg_over(alpha::SOFT_HOVER_OVERLAY) }))
        .active(move |st| st.bg(move || if editing() { colors::pressed(theme().primary_row()) } else { colors::fg_over(alpha::HOVER_OVERLAY) }))
        .focus_visible(focus_ring_inside)
        .cursor_pointer()
        .test_id(&format!("key-{}", c.id()))
        .on_press(move || listen(w, if s.listening.get_untracked().and_then(Listen::command) == Some(c) { None } else { Some(Listen::Add(c)) }))
        .on_context_menu(move |e: &ContextMenuEvent| {
            let _ = popup_menu_at(row_menu(w, c), e.page_position);
        })
        .child(name)
        .child(shortcuts)
        .child(source)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_finds_names_parts_of_shortcuts_ids_and_in_quotes_one_whole_shortcut() {
        let keys = ["⇧⌘O".to_string(), "F1".to_string()];
        let find = |q: &str| finds(q, "Workspace: Quick Connect…", "workspace.quick_connect", &keys);
        for q in ["", "quick con", "⌘O", "f1", "\"⇧⌘O\""] {
            assert_eq!(find(q), Some(Found::Shown), "{q}");
        }
        assert_eq!(find("quick_connect"), Some(Found::ById));
        assert_eq!(find("\"⌘O\""), None, "⇧⌘O is another key");
        assert_eq!(find("settings"), None);
    }
}
