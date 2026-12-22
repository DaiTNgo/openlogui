//! The Keymap page: every Command with its Shortcuts.

use crate::kit::colors;
use crate::kit::*;
use nsh_base::theme;
use crate::ws::*;
use log_core::keymap::{Command, Shortcut};
use nsh_core::element::input;
use nsh_core::keyboard::{KeyCapture, KeyEvent};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use crate::settings::CTRL_H;
use crate::settings::KEYS_W;
use crate::settings::SOURCE_W;
use crate::settings::record;

// ----- Keymap ---------------------------------------------------------------

/// `cmd-shift-f` as the platform writes it (`Keystroke::label`): ⇧⌘F on
/// macOS (Apple HIG order ⌃⌥⇧⌘), Ctrl+Shift+F on Windows and Linux.
pub fn glyphs(sc: &Shortcut) -> String {
    crate::kit::shortcut_label(&crate::kit::stroke_of(sc), crate::files::paths::Platform::current())
}

pub(crate) fn keymap_page(w: Ws) -> View {
    let s = w.set;
    let head = |t: &'static str| ui(t).text_xs().text_color(theme().faint());
    view()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .mb_2p5()
                .child(
                    input()
                        .flex_1()
                        .h(px(CTRL_H))
                        .px_2()
                        .rounded_md()
                        .border_1()
                        .border_color(theme().border)
                        .font_family(sans())
                        .text_xs()
                        .placeholder(format!("Search commands, or a shortcut like {}", crate::kit::key_label("mod+o")))
                        .label("Search commands")
                        .value(s.keys_q)
                        .on_change(move |t: &str| s.keys_q.set(t.to_string()))
                        .element_ref(&s.keys_field)
                        .test_id("keys-search"),
                )
                .child(
                    view()
                        .h(px(CTRL_H))
                        .px_3()
                        .rounded_md()
                        .justify_center()
                        .border_1()
                        .border_color(move || if s.only_changed.get() { theme().primary } else { theme().border })
                        .bg(move || soft_ground(s.only_changed.get()))
                        .cursor_pointer()
                        .test_id("keys-only-changed")
                        .on_press(move || s.only_changed.set(!s.only_changed.get_untracked()))
                        .child(ui("Only changed").text_color(theme().fg_2())),
                ),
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
                .child(head("Command").flex_1())
                .child(head("Shortcut").w(px(KEYS_W)))
                .child(head("Source").w(px(SOURCE_W))),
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
                                s.recording.set(Some(c));
                                s.key_note.set(String::new());
                                // After the press settles, the recorder takes the keys.
                                // After the press settles, the recorder takes the keys (under the
                                // window's owner: this row is drawn anew as the recording starts).
                                let (r, f) = (s.recorder, s.keys_field);
                                w.root.run(|| {
                                    set_timeout(std::time::Duration::from_millis(30), move || {
                                        f.blur();
                                        r.focus();
                                    })
                                });
                            }
                        })
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex_row()
                                .items_center()
                                .gap_1p5()
                                .child(ui(c.name()))
                                .child(mono(c.id()).text_xs().text_color(theme().ghost()).truncate()),
                        )
                        .child(view().w(px(KEYS_W)).child(dynamic(move || {
                            if editing() {
                                ui("Press keys…  Esc cancels").text_xs().text_color(theme().primary)
                            } else {
                                mono(keys_text.clone()).text_xs().text_color(if no_keys { theme().ghost() } else { theme().fg_2() })
                            }
                        })))
                        .child(ui(if user { "User" } else { "Default" }).w(px(SOURCE_W)).text_xs().text_color(if user { theme().primary } else { theme().faint() })),
                );
            }
            if n == 0 {
                list = list.child(ui("No command matches.").py_4().text_color(theme().hint()));
            }
            list
        }))
        .child(
            ui(format!("Click a row, then press the new shortcut. Giving a shortcut another command has moves it, and that command shows the change. Only changed commands are kept, in keymap.json. This build still runs its own fixed keys ({}, {}, {}).", crate::kit::key_label("mod+o"), crate::kit::key_label("ctrl+g"), crate::kit::key_label("mod+,")))
                .whitespace_normal()
                .mt_2p5()
                .text_xs()
                .text_color(theme().faint()),
        )
}
