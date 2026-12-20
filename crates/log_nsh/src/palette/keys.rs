//! The shortcuts: how a Keymap shortcut and a stroke are written, and the keys the registry binds.

use super::*;

/// A Keymap shortcut as nsh writes keystrokes (`cmd-alt-b` -> `mod+alt+b`).
pub(crate) fn stroke_of(s: &keymap::Shortcut) -> String {
    let mut out = String::new();
    if s.cmd {
        out.push_str("mod+");
    }
    if s.alt {
        out.push_str("alt+");
    }
    if s.shift {
        out.push_str("shift+");
    }
    // nsh writes the plus key as `plus`.
    out.push_str(if s.key == "+" { "plus" } else { &s.key });
    out
}

/// `mod+alt+b` -> `⌥⌘B` on macOS, `Ctrl+Alt+B` on Windows and Linux, as the
/// running platform writes it (one label path: `kit::shortcut_label`).
pub fn key_label(stroke: &str) -> String {
    shortcut_label(stroke, Platform::current())
}

/// Binds the shortcut of every command of the registry (again whenever it changes).
pub fn palette_keys(w: Ws) -> impl IntoElement {
    let p = w.palette;
    dynamic(move || {
        let apple = apple_keys();
        for c in p.commands.get() {
            let (stroke, _) = p.key_of(&c);
            if stroke.is_empty() || Keystroke::parse_with(&stroke, apple).is_err() {
                continue;
            }
            // A shortcut pressed while the palette shows closes it first.
            on_key(&stroke, move |_| {
                if c.id != "command_palette.toggle" {
                    close(w);
                }
                let _ = c.call(&Ctx::shown(w));
            });
        }
        view()
    })
}

