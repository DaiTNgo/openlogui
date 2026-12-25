//! The keys the registry binds (how a stroke is written and labelled lives in `kit/text.rs`).

use crate::command::ctx::Ctx;
use crate::command::needs_terminal;
use nsh_core::desktop::Shortcut;
use log_core::files::picker::Platform;
use nsh_core::keymap::{Key, Keystroke, OverFocused, When};
use nsh_core::platform::Os;
use super::actions::close;
use super::{Command, Palette, stroke_of};
use crate::ws::*;
use nsh_core::prelude::*;

/// Whether `k` works while a text field has the keyboard too: ⌃Tab and Ctrl+Page Up/Down
/// switch tabs from anywhere, though a field would else keep the keys that move in it.
fn works_in_fields(k: &Keystroke) -> bool {
    (k.modifiers.ctrl || k.modifiers.cmd) && matches!(k.key, Key::Tab | Key::PageUp | Key::PageDown)
}

/// `stroke` as a key the app may have. None: nsh cannot read it, or the system keeps it (⌘Q), and binding it would panic.
pub(crate) fn bindable(stroke: &str) -> Option<Keystroke> {
    Keystroke::parse_with(stroke, apple_keys()).ok().filter(|k| k.reserved(os()).is_none())
}

/// The Shortcut the menu bar shows for `c` (tracked): the first one, when a menu may have it. A menu hears a key the
/// app's own keys let through, and those let a text field keep the keys it types and moves with: such a key (E, ⌘←)
/// in the menu would run the Command while the user types. None too while the Keymap page hears the next key.
pub(crate) fn menu_stroke(p: Palette, c: &Command) -> Option<String> {
    if p.held.get() {
        return None;
    }
    let stroke = p.strokes(c).into_iter().next()?;
    let k = bindable(&stroke)?;
    let held = k.modifiers.cmd || k.modifiers.ctrl || matches!(k.key, Key::F(_));
    let free = works_in_fields(&k) || !k.edits_text();
    // The menu reads keys by itself, and panics on one it cannot.
    (held && free && Shortcut::parse(&stroke, apple_keys()).is_ok()).then_some(stroke)
}

/// Runs `c` on the View shown, as its Shortcut does: for the key and for the menu bar.
pub(crate) fn run_on_shown(w: Ws, c: &Command) {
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
}

/// The system the window's keys follow.
fn platform() -> Platform {
    match os() {
        _ if apple_keys() => Platform::MacOs,
        Os::Windows => Platform::Windows,
        _ => Platform::Linux,
    }
}

/// While an nsh `Terminal` has the keyboard it binds Ctrl with every letter itself, over the keys of
/// [`palette_keys`]. The few that skip the shell (`log_core::keymap::over_terminal`) are bound over it here.
fn over_terminal_keys(w: Ws) {
    let p = w.palette;
    effect(move || {
        let Some((_, place)) = p.terminal.get() else { return };
        if p.held.get() {
            return;
        }
        let keys = p.keymap.with(|m| log_core::keymap::over_terminal(m, place, platform()));
        let on_page = w.page.with(|p| p.is_some());
        for c in p.commands.get() {
            // It would do nothing on a page (`run_on_shown`): the shell has the key.
            if c.log_only && on_page {
                continue;
            }
            for (_, s) in keys.iter().filter(|(k, _)| c.keymap == Some(*k)) {
                let stroke = stroke_of(s);
                if bindable(&stroke).is_none() {
                    continue;
                }
                let c = c.clone();
                let over = KeyOptions { when: When::Always, for_focus: true, over_focused: OverFocused::Always, ..KeyOptions::default() };
                // Run as the window's: this binding ends as the keyboard leaves the terminal, what the Command makes does not.
                on_key_with(&stroke, over, move |_| w.root.run(|| run_on_shown(w, &c)));
            }
        }
    });
}

/// Binds every shortcut of every command of the registry (again whenever one changes).
pub fn palette_keys(w: Ws) -> impl IntoElement {
    let p = w.palette;
    over_terminal_keys(w);
    dynamic(move || {
        if p.held.get() {
            return view();
        }
        for c in p.commands.get() {
            // The keys that move the current line are bound by the Main View (`view::line_keys`),
            // early and only while it is in front, so that a list with the keys keeps them.
            if c.keymap.is_some_and(|k| k.moves_line()) {
                continue;
            }
            for stroke in p.strokes(&c) {
                let Some(k) = bindable(&stroke) else { continue };
                let when = if works_in_fields(&k) { When::Always } else { When::Auto };
                let c = c.clone();
                on_key_with(&stroke, KeyOptions { when, ..KeyOptions::default() }, move |_| run_on_shown(w, &c));
            }
        }
        view()
    })
}
