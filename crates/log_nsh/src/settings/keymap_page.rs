//! The Keymap page: every Command with its Shortcuts.

use crate::kit::colors;
use crate::kit::overlay::tip_wrapped;
use crate::kit::*;
use crate::kit::Appearance;
use nsh_base::theme;
use crate::ws::*;
use log_core::keymap::{Command, Shortcut};
use nsh_core::keyboard::{KeyCapture, KeyEvent};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use crate::settings::KEYS_W;
use crate::settings::SOURCE_W;
use crate::settings::record;
use crate::settings::page::stacked;

// ----- Keymap ---------------------------------------------------------------

/// The shrink factor of the command's id: it gives way before the name does.
const ID_GIVES_FIRST: f32 = 1000.0;

/// `cmd-shift-f` as the platform writes it (`Keystroke::label`): ⇧⌘F on
/// macOS (Apple HIG order ⌃⌥⇧⌘), Ctrl+Shift+F on Windows and Linux.
pub fn glyphs(sc: &Shortcut) -> String {
    crate::kit::shortcut_label(&crate::kit::stroke_of(sc), crate::files::paths::Platform::current())
}

/// Command `c` waits for its new Shortcut: the next key pressed is it.
pub(crate) fn start_recording(w: Ws, c: Command) {
    let s = w.set;
    s.recording.set(Some(c));
    s.key_note.set(String::new());
    // After the press settles, the recorder takes the keys (under the window's owner: the row pressed is
    // drawn anew as the recording starts, and the palette that asked is gone).
    let (r, f) = (s.recorder, s.keys_field);
    w.root.run(|| {
        set_timeout(std::time::Duration::from_millis(30), move || {
            f.blur();
            r.focus();
        })
    });
}

pub(crate) fn keymap_page(w: Ws) -> View {
    let s = w.set;
    // As the rows of the other pages: in a narrow page the Shortcut and its Source go under the name.
    let stacked = stacked(w);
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
                .child(btn("Only changed", "keys-only-changed").appearance(Appearance::Subtle).size(BtnSize::Small).checked(move || s.only_changed.get()).on_press(move || s.only_changed.set(!s.only_changed.get_untracked()))),
        )
        // Takes the key presses while a row waits for its new Shortcut.
        .child(
            view()
                .focusable(true)
                .capture_keys(move || if s.recording.get().is_some() { KeyCapture::All } else { KeyCapture::None })
                .element_ref(&s.recorder)
                .on_key_down(move |e: &KeyEvent| record(w, e))
                .test_id("keys-recorder")
                // The note keeps its one line while empty, so the table never
                // moves under the pointer as a row is clicked (ticket 22).
                .child(view().py_1().test_id("keys-note-line").child(dynamic(move || {
                    let note = s.key_note.get();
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
            let q = s.keys_q.get().trim().to_lowercase();
            let only = s.only_changed.get();
            // The recording state is read by leaf bindings in each row, not here:
            // starting or stopping a recording must not make every row again
            // (the pressed one included).
            let mut list = view().test_id("keys-list");
            let mut n = 0;
            for c in Command::ALL {
                let keys: Vec<String> = km.shortcuts(c).iter().map(glyphs).collect();
                let user = !km.is_default(c);
                let hay = format!("{} {} {}", c.name(), c.id(), keys.join(" ")).to_lowercase();
                if (only && !user) || (!q.is_empty() && !hay.contains(&q)) {
                    continue;
                }
                n += 1;
                let editing = move || s.recording.with(|r| *r == Some(c));
                let no_keys = keys.is_empty();
                let keys_text = if no_keys { "none".to_string() } else { keys.join(", ") };
                list = list.child(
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
                        .cursor_pointer()
                        .test_id(&format!("key-{}", c.id()))
                        .on_press(move || {
                            if s.recording.get_untracked() == Some(c) {
                                s.recording.set(None);
                            } else {
                                start_recording(w, c);
                            }
                        })
                        .child(
                            view()
                                .flex_1()
                                .min_w(move || if stacked.get() { Length::from(relative(1.0)) } else { Length::from(px(0.0)) })
                                .flex_row()
                                .items_center()
                                .gap_1p5()
                                .pr_2()
                                .child(
                                    view()
                                        .flex_shrink(1.0)
                                        .min_w(px(0.0))
                                        .tooltip(tip_wrapped(c.name()))
                                        .child(ui(c.name()).truncate().test_id(&format!("key-{}-name", c.id()))),
                                )
                                .child(mono(c.id()).truncate().flex_shrink(ID_GIVES_FIRST).min_w(px(0.0)).text_xs().text_color(theme().ghost()).test_id(&format!("key-{}-id", c.id()))),
                        )
                        .child(view().w(px(KEYS_W)).flex_none().test_id(&format!("key-{}-keys", c.id())).child(dynamic(move || {
                            if editing() {
                                ui("Press keys…  Esc cancels").truncate().text_xs().text_color(theme().primary)
                            } else {
                                mono(keys_text.clone()).truncate().text_xs().text_color(if no_keys { theme().ghost() } else { theme().fg_2() })
                            }
                        })))
                        .child(ui(if user { "User" } else { "Default" }).w(px(SOURCE_W)).flex_none().text_xs().text_color(if user { theme().primary } else { theme().faint() }).test_id(&format!("key-{}-source", c.id()))),
                );
            }
            if n == 0 {
                list = list.child(empty_state("No command matches.", NoteTone::Hint, "keys-empty", vec![]));
            }
            list
        }))
        .child(
            note("Click a row, then press the new shortcut.", NoteTone::Hint)
                .mt_2p5(),
        )
}
