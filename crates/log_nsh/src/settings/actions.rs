//! What Settings does: apply a preference, reset it, open a page, record a Shortcut.

use log_core::prefs::{Prefs, SetPage};
use crate::ws::*;
use log_core::keymap::{AssignError, Command, Keymap, Shortcut};
use nsh_core::element::LinkedSignal;
use nsh_core::keyboard::KeyEvent;
use nsh_core::prelude::*;
use crate::settings::copy;
use crate::settings::glyphs;
use crate::settings::state::Listen;
use log_core::prefs;

pub(crate) fn keymap_file() -> std::path::PathBuf {
    crate::files::paths::config_dir().join("keymap.json")
}

/// What the saved settings set when the window opens (the Data Font and the Appearance), and
/// the Performance Monitor's toggle, on when `NSH_FPS` turned the monitor on.
pub fn apply_at_start(w: Ws) {
    let p = w.set.prefs().get_untracked();
    follow_system_text(w);
    apply_fonts(w, &p);
    // Once, before the first build: the saved Appearance (System follows the OS).
    crate::settings::appearance::set_appearance(w, &p.choice(prefs::APPEARANCE));
    if crate::diagnostics::perf_monitor::by_env() {
        w.set.perf_monitor.set(true);
    }
}

/// Keeps the system's own text size, which the Interface Text Size multiplies.
///
/// nsh has one `font_scale()`: the system's until `set_font_scale(Some(..))`, then the app's.
/// So the system's is read while the app sends none: here, before the first `set_font_scale`,
/// and on each change at the default size. Known gap: a change of the system's text size while
/// the Interface Text Size is not 100% is not seen until it is 100% again or the app starts
/// again. nsh would have to give the system's value beside the app's.
fn follow_system_text(w: Ws) {
    let system = w.set.system_scale;
    system.set(untracked(font_scale));
    // It writes only `system`, which nothing tracks, so it never runs itself again.
    effect(move || {
        let now = font_scale();
        if w.set.prefs().with_untracked(|p| p.interface_scale()) == 1.0 {
            system.set(now);
        }
    });
}

/// The Data Font and the Interface Text Size. At the default size the app
/// follows the computer's own text size; another size multiplies it.
fn apply_fonts(w: Ws, p: &Prefs) {
    crate::kit::data_font::apply(&p.data_font(), p.data_font_size());
    let scale = p.interface_scale();
    set_font_scale((scale != 1.0).then(|| scale * w.set.system_scale.get_untracked()));
}

/// Sets preference `key` to `value`, notes it, does what it does now and keeps it.
pub fn set_value(w: Ws, key: &str, value: String) {
    let mut p = w.set.prefs().get_untracked();
    p.set(key, value.clone());
    crate::diagnostics::activity::record_setting(key, &value);
    apply(w, key, &p);
    p.save();
    w.set.prefs.set(p);
}

pub(crate) fn reset(w: Ws, key: &str) {
    crate::diagnostics::activity::record("setting-changed", format!("{key} reset to default"));
    let mut p = w.set.prefs().get_untracked();
    p.reset(key);
    apply(w, key, &p);
    p.save();
    w.set.prefs.set(p);
    w.set.bad.update(|v| v.retain(|(k, _)| k != key));
}

pub(crate) fn apply(w: Ws, key: &str, p: &Prefs) {
    if key == prefs::APPEARANCE {
        crate::settings::appearance::set_appearance(w, &p.choice(prefs::APPEARANCE));
    }
    if key == "theme" {
        crate::settings::appearance::chosen_changed(w, &p.choice("theme"));
    }
    // The Data Font: the windows build their content again (a font is not a token, so it has its own signal).
    // For the text size they do so when nsh's `font_scale()` changes, the system's or this one (`lib.rs`).
    if key == prefs::TEXT_SIZE {
        apply_fonts(w, p);
    }
    if key == prefs::DATA_FONT || key == prefs::DATA_FONT_SIZE {
        apply_fonts(w, p);
        w.theme.font_generation.update(|g| *g += 1);
    }
}

pub(crate) fn commit_number(w: Ws, key: &'static str, typed: &str, field: LinkedSignal<String>) {
    let s = w.set;
    // The field still shows the value it has: nothing was typed (a blur after a wrong number).
    if typed.trim() == copy::shown(key, s.prefs.get_untracked().number(key)) {
        return;
    }
    match prefs::parse_number(typed).filter(|n| prefs::range(key).is_none_or(|r| r.contains(n))) {
        Some(n) => {
            s.bad.update(|v| v.retain(|(k, _)| k != key));
            if n != s.prefs.get_untracked().number(key) {
                set_value(w, key, n.to_string());
            }
        }
        None => {
            let t = typed.trim().to_string();
            s.bad.update(|v| {
                v.retain(|(k, _)| k != key);
                v.push((key.to_string(), t));
            });
            // The field shows the value that stays.
            field.set(copy::shown(key, s.prefs.get_untracked().number(key)));
        }
    }
}

/// A key press as a Shortcut: ⌃ is a key of its own on macOS, and Ctrl is `cmd` elsewhere.
fn shortcut_of(e: &KeyEvent) -> Shortcut {
    let m = e.modifiers;
    Shortcut { cmd: m.cmd || (m.ctrl && !apple_keys()), ctrl: m.ctrl && apple_keys(), alt: m.alt, shift: m.shift, key: log_core::keymap::normalize_key(&e.key.to_lowercase()) }
}

/// The next key pressed on the Keymap page does `what`; None: keys are the app's again.
pub(in crate::settings) fn listen(w: Ws, what: Option<Listen>) {
    let s = w.set;
    s.listening.set(what);
    s.key_note.set(String::new());
    if what.is_none() {
        w.palette.hold_keys(false);
        return;
    }
    // It may have the keyboard already (one row after another).
    w.palette.hold_keys(s.recorder_on.get_untracked());
    // The recorder is there: this waits for the press to settle, then it takes the keys (under the window's owner:
    // the row pressed is drawn anew as the recording starts, and the palette that asked is gone).
    let (r, f) = (s.recorder, s.keys_field);
    w.root.run(|| {
        set_timeout(std::time::Duration::from_millis(30), move || {
            f.blur();
            r.focus();
        })
    });
}

/// The recorder got or lost the keyboard. The app's own Shortcuts rest only while it has it, so ⌘J pressed for a
/// Command is heard and does not run; when the keyboard goes elsewhere the page stops waiting.
pub(in crate::settings) fn recorder_focus(w: Ws, on: bool) {
    let s = w.set;
    s.recorder_on.set(on);
    w.palette.hold_keys(on && s.listening.get_untracked().is_some());
    if on {
        return;
    }
    // Not at once: a press on another row takes the keyboard for a moment, and gives it back.
    w.root.run(|| {
        set_timeout(std::time::Duration::from_millis(250), move || {
            if !s.recorder_on.get_untracked() && s.listening.get_untracked().is_some() {
                listen(w, None);
            }
        })
    });
}

pub(crate) fn record(w: Ws, e: &KeyEvent) {
    let s = w.set;
    let Some(what) = s.listening.get_untracked() else { return };
    let sc = shortcut_of(e);
    if sc.key == "escape" && !sc.cmd && !sc.ctrl && !sc.alt && !sc.shift {
        listen(w, None);
        return;
    }
    if sc.is_modifier_only() {
        return;
    }
    let done = match what {
        // In quotes: that key exactly, as VS Code's Record Keys writes it.
        Listen::Find => return s.keys_q.set(format!("\"{}\"", glyphs(&sc))),
        Listen::Add(c) => set_shortcut(w, c, sc),
        Listen::Replace(c) => replace_shortcut(w, c, sc),
    };
    match done {
        Ok(note) => {
            listen(w, None);
            s.key_note.set(note);
        }
        Err(e) => s.key_note.set(e),
    }
}

/// Keeps `km` in `keymap.json` and binds it at once.
fn keep_keymap(w: Ws, km: Keymap) {
    let file = keymap_file();
    if let Err(e) = km.save_to(&file) {
        log::warn!("save keymap failed: {} ({}): {}", log_core::fail::file_name(&file), file.display(), log_core::fail::describe(&e));
    }
    w.set.keymap.set(km.clone());
    // The Command Palette shows and binds the Shortcuts from its own copy.
    w.palette.set_keymap(km);
}

/// Gives Shortcut `sc` to `cmd` (a Command that had it loses it), keeps it
/// in `keymap.json` and binds it at once; what it did, as the Keymap page
/// says it. The Keymap page's recording and "Settings: Set Shortcut"
/// (`settings_cmds`) both end here.
pub(crate) fn set_shortcut(w: Ws, cmd: Command, sc: Shortcut) -> Result<String, String> {
    give(w, cmd, sc, Keymap::add)
}

/// [`set_shortcut`] in place of all the Shortcuts `cmd` had.
pub(in crate::settings) fn replace_shortcut(w: Ws, cmd: Command, sc: Shortcut) -> Result<String, String> {
    give(w, cmd, sc, Keymap::replace)
}

fn give(w: Ws, cmd: Command, sc: Shortcut, how: fn(&mut Keymap, Command, Shortcut) -> Result<Option<Command>, AssignError>) -> Result<String, String> {
    let mut km = w.set.keymap.get_untracked();
    match how(&mut km, cmd, sc.clone()) {
        Ok(moved) => {
            keep_keymap(w, km);
            Ok(match moved {
                Some(other) => format!("{} now runs {} — {} no longer has it.", glyphs(&sc), cmd.name(), other.name()),
                None => format!("{} now runs {}.", glyphs(&sc), cmd.name()),
            })
        }
        Err(AssignError::ModifierOnly) => Err(format!("{} is only a modifier: a Shortcut needs a key too.", glyphs(&sc))),
        Err(AssignError::Fixed) => Err(format!("{} is a Fixed Key and cannot be given to a command.", glyphs(&sc))),
    }
}

/// Takes Shortcut `sc` from `cmd`, from the Keymap page.
pub(in crate::settings) fn remove_shortcut(w: Ws, cmd: Command, sc: &Shortcut) {
    listen(w, None);
    let note = take_shortcut(w, cmd, sc);
    w.set.key_note.set(note);
}

/// Takes Shortcut `sc` from `cmd`; what it did, as the Keymap page says it.
pub(in crate::settings) fn take_shortcut(w: Ws, cmd: Command, sc: &Shortcut) -> String {
    let mut km = w.set.keymap.get_untracked();
    km.remove(cmd, sc);
    keep_keymap(w, km);
    format!("{} no longer runs {}.", glyphs(sc), cmd.name())
}

/// Puts `cmd` back to its default Shortcuts, from the Keymap page.
pub(in crate::settings) fn reset_shortcuts(w: Ws, cmd: Command) {
    listen(w, None);
    let note = default_shortcuts(w, cmd);
    w.set.key_note.set(note);
}

/// Puts `cmd` back to its default Shortcuts; one given to another Command stays there, and the note says so.
pub(in crate::settings) fn default_shortcuts(w: Ws, cmd: Command) -> String {
    let mut km = w.set.keymap.get_untracked();
    km.reset(cmd);
    let has = km.shortcuts(cmd);
    let gone: Vec<String> = cmd.default_shortcuts().iter().filter(|s| !has.contains(s)).map(glyphs).collect();
    keep_keymap(w, km);
    if gone.is_empty() {
        format!("{} is back to its default.", cmd.name())
    } else {
        format!("{} is back to its default, but {} stays with the command you gave it to.", cmd.name(), gone.join(", "))
    }
}

/// Shows Settings on `page`, its search cleared (the tab itself opens through `ws::show_page`).
pub fn show_page_on(w: Ws, page: SetPage) {
    w.set.page.set(page);
    w.set.q.set(String::new());
}

/// Sets the Setting `key` to `value` (the same as the user's change; not kept until saved by the caller).
#[cfg(test)]
pub fn set_pref(w: Ws, key: &str, value: String) {
    w.set.prefs.update(|p| p.set(key, value));
}
