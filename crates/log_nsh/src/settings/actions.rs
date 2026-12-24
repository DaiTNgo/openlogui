//! What Settings does: apply a preference, reset it, open a page, record a Shortcut.

use log_core::prefs::{Prefs, SetPage};
use crate::ws::*;
use log_core::keymap::{Command, Shortcut};
use nsh_core::element::LinkedSignal;
use nsh_core::keyboard::KeyEvent;
use nsh_core::prelude::*;
use crate::settings::copy;
use crate::settings::glyphs;
use log_core::prefs;

pub(crate) fn keymap_file() -> std::path::PathBuf {
    crate::files::paths::config_dir().join("keymap.json")
}

/// What the saved settings set when the window opens (the Data Font and the Appearance), and
/// the Performance Monitor's toggle, on when `NSH_FPS` turned the monitor on.
pub fn apply_at_start(w: Ws) {
    let p = w.set.prefs().get_untracked();
    apply_fonts(&p);
    // Once, before the first build: the saved Appearance (System follows the OS).
    crate::settings::appearance::set_appearance(&p.choice(prefs::APPEARANCE));
    if crate::diagnostics::perf_monitor::by_env() {
        w.set.perf_monitor.set(true);
    }
}

/// The Data Font and the Interface Text Size. At the default size the app
/// follows the computer's own text size, as it did before the setting.
fn apply_fonts(p: &Prefs) {
    let scale = p.interface_scale();
    crate::kit::data_font::apply(&p.data_font(), p.data_font_size());
    crate::kit::data_font::set_scale(scale);
    set_font_scale((scale != 1.0).then_some(scale));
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
        crate::settings::appearance::set_appearance(&p.choice(prefs::APPEARANCE));
    }
    if key == "theme" {
        crate::settings::appearance::chosen_changed(w, &p.choice("theme"));
    }
    // The Data Font and the text size: the windows build their content again, (a font is not a token, so it has its own signal).
    if key == prefs::DATA_FONT || key == prefs::DATA_FONT_SIZE || key == prefs::TEXT_SIZE {
        apply_fonts(p);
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

pub(crate) fn record(w: Ws, e: &KeyEvent) {
    let s = w.set;
    let Some(cmd) = s.recording.get_untracked() else { return };
    let sc = shortcut_of(e);
    if sc.key == "escape" && !sc.cmd && !sc.alt && !sc.shift {
        s.recording.set(None);
        s.key_note.set(String::new());
        return;
    }
    if sc.is_modifier_only() {
        return;
    }
    match set_shortcut(w, cmd, sc) {
        Ok(note) => {
            s.recording.set(None);
            s.key_note.set(note);
        }
        Err(e) => s.key_note.set(e),
    }
}

/// Gives Shortcut `sc` to `cmd` (a Command that had it loses it), keeps it
/// in `keymap.json` and binds it at once; what it did, as the Keymap page
/// says it. The Keymap page's recording and "Settings: Set Shortcut"
/// (`settings_cmds`) both end here.
pub(crate) fn set_shortcut(w: Ws, cmd: Command, sc: Shortcut) -> Result<String, String> {
    let mut km = w.set.keymap.get_untracked();
    match km.add(cmd, sc.clone()) {
        Ok(moved) => {
            let file = keymap_file();
            if let Err(e) = km.save_to(&file) {
                log::warn!("save keymap failed: {} ({}): {}", log_core::fail::file_name(&file), file.display(), log_core::fail::describe(&e));
            }
            w.set.keymap.set(km.clone());
            // The Command Palette shows and binds the Shortcuts from its own copy.
            w.palette.set_keymap(km);
            Ok(match moved {
                Some(other) => format!("{} now runs {} — {} no longer has it.", glyphs(&sc), cmd.name(), other.name()),
                None => format!("{} now runs {}.", glyphs(&sc), cmd.name()),
            })
        }
        Err(log_core::keymap::AssignError::ModifierOnly) => Err(format!("{} is only a modifier: a Shortcut needs a key too.", glyphs(&sc))),
        Err(log_core::keymap::AssignError::Fixed) => Err(format!("{} is a Fixed Key and cannot be given to a command.", glyphs(&sc))),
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
