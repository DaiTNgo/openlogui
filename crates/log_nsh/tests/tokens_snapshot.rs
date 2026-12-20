//! `tokens::apply_snapshot_only` with no engine (ticket 19): a Theme applied fills the
//! snapshot `c!(NAME)` (= `tokens::color(Name::NAME)`, the macro is crate-private) reads,
//! the light and dark halves resolve by the flag, and an unknown `&str` name falls back as
//! documented. Not run by the author; the owner runs it.
//!
//! The snapshot is one per process and tests run on parallel threads, so every test holds `LOCK`.

use log_core::zed_theme::{Catalog, Tokens as Zed};
use log_nsh::tokens::{self, Name, apply_snapshot_only};
use std::sync::{Mutex, MutexGuard};

static LOCK: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// A light and a dark Theme of the Catalog whose BG differ.
fn pair() -> (Zed, Zed) {
    let c = Catalog::load(None);
    let l = c.themes.iter().find(|t| !t.tokens.dark).expect("a light theme bundled").tokens.clone();
    let d = c.themes.iter().find(|t| t.tokens.dark).expect("a dark theme bundled").tokens.clone();
    assert_ne!(l.BG, d.BG, "the fixture needs different backgrounds");
    (l, d)
}

#[test]
fn applying_a_theme_changes_what_bg_returns() {
    let _g = lock();
    let (l, d) = pair();
    apply_snapshot_only(&l, &l);
    assert_eq!(tokens::color(Name::BG), l.BG);
    assert_eq!(tokens::color(Name::ACCENT), l.ACCENT);
    assert!(!tokens::is_dark());
    apply_snapshot_only(&d, &d);
    assert_eq!(tokens::color(Name::BG), d.BG);
    assert_eq!(tokens::color(Name::ACCENT), d.ACCENT);
    assert!(tokens::is_dark());
    apply_snapshot_only(&l, &l);
    assert_eq!(tokens::color(Name::BG), l.BG, "back to the first");
}

#[test]
fn light_and_dark_halves_resolve_by_the_flag() {
    let _g = lock();
    let (l, d) = pair();
    // The appearance is the dark variant's flag: a dark `dark` reads the dark half, ...
    apply_snapshot_only(&l, &d);
    assert!(d.dark);
    assert_eq!(tokens::color(Name::BG), d.BG);
    assert_eq!(tokens::ansi(1), d.ANSI[1]);
    // ... and a light one reads the light half.
    let mut l2 = d.clone();
    l2.dark = false;
    apply_snapshot_only(&l, &l2);
    assert_eq!(tokens::color(Name::BG), l.BG);
    assert_eq!(tokens::ansi(1), l.ANSI[1]);
}

#[test]
fn an_unknown_string_name_falls_back_as_documented() {
    let _g = lock();
    let (l, _) = pair();
    apply_snapshot_only(&l, &l);
    // A known `&str` name reads like the typed one.
    assert_eq!(tokens::color("background"), l.BG);
    // An unknown one: `debug_assert` failure (debug builds) or magenta (release).
    let r = std::panic::catch_unwind(|| tokens::color("no-such-token"));
    if cfg!(debug_assertions) {
        assert!(r.is_err(), "a missing name must fail loudly in debug builds");
    } else {
        assert_eq!(r.unwrap(), 0xFF00FF);
    }
}
