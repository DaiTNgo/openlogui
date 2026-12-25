//! The keys the registry binds (how a stroke is written and labelled lives in `kit/text.rs`).

use crate::command::ctx::Ctx;
use crate::command::needs_terminal;
use nsh_core::keymap::{Key, Keystroke, When};
use super::actions::close;
use crate::ws::*;
use nsh_core::prelude::*;

/// Whether `k` works while a text field has the keyboard too: ⌃Tab and Ctrl+Page Up/Down
/// switch tabs from anywhere, though a field would else keep the keys that move in it.
fn works_in_fields(k: &Keystroke) -> bool {
    (k.modifiers.ctrl || k.modifiers.cmd) && matches!(k.key, Key::Tab | Key::PageUp | Key::PageDown)
}

/// Binds every shortcut of every command of the registry (again whenever one changes).
pub fn palette_keys(w: Ws) -> impl IntoElement {
    let p = w.palette;
    dynamic(move || {
        if p.held.get() {
            return view();
        }
        let apple = apple_keys();
        for c in p.commands.get() {
            for stroke in p.strokes(&c) {
                // One nsh cannot read, or the system keeps (⌘Q): binding it would panic.
                let Ok(k) = Keystroke::parse_with(&stroke, apple) else { continue };
                if k.reserved(os()).is_some() {
                    continue;
                }
                let when = if works_in_fields(&k) { When::Always } else { When::Auto };
                let c = c.clone();
                on_key_with(&stroke, KeyOptions { when, ..KeyOptions::default() }, move |_| {
                    // On a page (Settings, a Device) the log under it is out of sight: its keys do
                    // nothing there. The Terminal's say themselves where they run.
                    if c.log_only && !needs_terminal(&c.id) && w.page.with_untracked(|p| p.is_some()) {
                        return;
                    }
                    // A shortcut pressed while the palette shows closes it first.
                    if c.id != "command_palette.toggle" {
                        close(w);
                    }
                    w.marks.line_note_gone();
                    let _ = c.call(&Ctx::shown(w));
                });
            }
        }
        view()
    })
}

