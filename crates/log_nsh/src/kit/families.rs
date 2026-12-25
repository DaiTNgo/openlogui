//! The two font families (Plex Mono for data, Plex Sans for the UI) and the Data Font setting.

use nsh_base::theme;
use nsh_core::prelude::*;

/// The data font: IBM Plex Mono, built in (`fonts`). The rest only shows if
/// registering it failed; `font::MONO_ADVANCE` is Plex Mono's advance.
pub(crate) const MONO: &str = "IBM Plex Mono, Menlo, Consolas, monospace";
/// The UI font: IBM Plex Sans, built in (`fonts`).
pub(crate) const SANS: &str = "IBM Plex Sans, system-ui";

/// The UI font as the Theme sets it (`font-sans` of its `theme` block). nsh keeps only the first family of
/// the list a file writes, so the built-in `IBM Plex Sans` is put back with its fallback ([`SANS`]); another
/// family gets `system-ui` behind it. A Theme that sets none gets [`SANS`]. Engine thread (it reads `theme()`).
pub(crate) fn sans() -> SharedString {
    stack(theme().font_sans.as_deref(), SANS, "system-ui")
}

/// The data font stack as the Theme sets it (`font-mono`), the same way ([`MONO`]). Engine thread. The log
/// rows and the monospace text the user's Data Font changes go through [`mono_family`], not this.
pub(crate) fn mono_stack() -> SharedString {
    stack(theme().font_mono.as_deref(), MONO, "Menlo, Consolas, monospace")
}

/// `family` (the Theme's) in front of the fallback `tail`; the built-in family is `built_in` as it is.
fn stack(family: Option<&str>, built_in: &'static str, tail: &str) -> SharedString {
    match family {
        Some(f) if !f.eq_ignore_ascii_case(built_in.split(',').next().unwrap_or_default().trim()) => SharedString::from(format!("{f}, {tail}")),
        _ => SharedString::from(built_in),
    }
}

/// The data font the user chose (Settings › Appearance › Data Font and Data
/// Font Size): the family of the log rows and of every monospace text, and
/// the size of the log rows. Process-wide: it is set when the
/// setting changes (`settings::apply`), and the windows build their content
/// again to show it.
pub(crate) mod data_font {
    use nsh_core::prelude::SharedString;
    use std::sync::RwLock;
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

    /// The size the log rows have unless the user sets one (pt).
    pub const DEFAULT_SIZE: f32 = crate::kit::font::TEXT_XS;
    /// The family the app brings (the first of [`super::MONO`]).
    pub const BUILT_IN: &str = "IBM Plex Mono";

    static SIZE: AtomicU32 = AtomicU32::new(DEFAULT_SIZE.to_bits());
    static FAMILY: RwLock<String> = RwLock::new(String::new());

    /// Use `family` (empty: the built-in one) and `size` (pt) from now on.
    pub fn apply(family: &str, size: f32) {
        SIZE.store(size.to_bits(), Relaxed);
        *FAMILY.write().unwrap_or_else(|e| e.into_inner()) = family.trim().to_string();
    }

    /// How much larger than its size nsh draws text: the system's text size times the
    /// Interface Text Size (`settings::apply_fonts` sends it). The one factor of every
    /// measure worked out from text; nsh grows the text itself, its line height too.
    /// Reactive: what reads it in a memo or a closure is worked out again when it changes.
    ///
    /// Engine thread only: work on another thread gets the number passed in. Outside an
    /// engine (a unit test) it is 1.
    pub fn scale() -> f32 {
        if nsh_core::element::engine_id().is_none() { 1.0 } else { nsh_core::element::font_scale() }
    }

    /// The size the log rows' text is drawn at, in pt. Reactive ([`scale`]).
    pub fn drawn_size() -> f32 {
        size() * scale()
    }

    /// The size of the log rows before [`scale`], in pt.
    pub fn size() -> f32 {
        f32::from_bits(SIZE.load(Relaxed))
    }

    /// The family list monospace text is drawn with: the one the user chose,
    /// then the built-in stack, so a name that is not installed falls back.
    pub fn family() -> SharedString {
        stack(&FAMILY.read().unwrap_or_else(|e| e.into_inner()))
    }

    /// [`family`] for the name `chosen`.
    fn stack(chosen: &str) -> SharedString {
        if chosen.is_empty() || chosen.eq_ignore_ascii_case(BUILT_IN) {
            SharedString::from(super::MONO)
        } else {
            SharedString::from(format!("{chosen}, {}", super::MONO))
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_chosen_family_comes_first_and_the_built_in_stack_stays_behind_it() {
            assert_eq!(stack("").as_str(), crate::kit::MONO);
            assert_eq!(stack("ibm plex mono").as_str(), crate::kit::MONO);
            assert_eq!(stack("JetBrains Mono").as_str(), format!("JetBrains Mono, {}", crate::kit::MONO));
        }

        #[test]
        fn rows_keep_their_height_at_the_default_size_and_grow_above_it() {
            assert_eq!(row_scale(DEFAULT_SIZE), 1.0);
            assert_eq!(row_scale(8.0), 1.0);
            assert_eq!(row_scale(24.0), 2.0);
        }
    }

    /// About the width of one character of a log row, from its size: Plex
    /// Mono's advance, which other monospace fonts come near (the `+ 1`
    /// character a width leaves covers the difference).
    pub fn char_w() -> f32 {
        drawn_size() * crate::kit::font::MONO_ADVANCE
    }

    /// [`char_w`] for the interface's monospace text (`mono()`, 12 pt): the Data Font Size is not in it.
    pub fn ui_char_w() -> f32 {
        crate::kit::font::mono_char_w()
    }

    /// `size` as a multiple of the default one, never below 1: what the rows'
    /// height grows by, so a larger font keeps its room.
    pub fn row_scale(size: f32) -> f32 {
        (size / DEFAULT_SIZE).max(1.0)
    }
}

/// The family monospace text is drawn with now ([`data_font::family`]).
pub(crate) fn mono_family() -> SharedString {
    data_font::family()
}
