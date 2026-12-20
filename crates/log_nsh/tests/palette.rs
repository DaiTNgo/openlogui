//! `tokens::Palette`, the Theme as a value for code that runs off the engine thread (no engine here):
//! `Palette::of` / `of_pair` read the Theme's colors, the light and dark halves resolve by the
//! appearance, a new Theme is a different Palette (the key of what is cached by it), and `backdrop`
//! keeps its alpha. Not run by the author; the owner runs it.

use log_core::zed_theme::{Catalog, Tokens as Zed};
use log_nsh::tokens::Palette;

/// A light and a dark Theme of the Catalog whose BG differ.
fn pair() -> (Zed, Zed) {
    let c = Catalog::load(None);
    let l = c.themes.iter().find(|t| !t.tokens.dark).expect("a light theme bundled").tokens.clone();
    let d = c.themes.iter().find(|t| t.tokens.dark).expect("a dark theme bundled").tokens.clone();
    assert_ne!(l.BG, d.BG, "the fixture needs different backgrounds");
    (l, d)
}

#[test]
fn of_reads_the_themes_own_colors() {
    let (l, d) = pair();
    let p = Palette::of(&l);
    assert_eq!((p.bg(), p.accent(), p.is_dark()), (l.BG, l.ACCENT, false));
    assert_eq!(p.color("background"), l.BG);
    assert_eq!((p.ansi(1), p.ansi_bg(1), p.field_bg(2), p.field_fg(2)), (l.ANSI[1], l.ANSI_BG[1], l.FIELD_BG[2], l.FIELD_FG[2]));
    let q = Palette::of(&d);
    assert_eq!((q.bg(), q.accent(), q.is_dark()), (d.BG, d.ACCENT, true));
}

#[test]
fn light_and_dark_halves_resolve_by_the_flag() {
    let (l, d) = pair();
    // The appearance is the dark variant's flag: a dark `dark` reads the dark half, ...
    let p = Palette::of_pair(&l, &d);
    assert!(d.dark && p.is_dark());
    assert_eq!((p.bg(), p.ansi(1)), (d.BG, d.ANSI[1]));
    // ... `with_dark(false)` reads the light half of the same Tokens (and is the same Tokens) ...
    let light = p.with_dark(false);
    assert_eq!((light.bg(), light.ansi(1)), (l.BG, l.ANSI[1]));
    assert!(!light.is_dark());
    // ... and a light flag on the dark variant does too.
    let mut d2 = d.clone();
    d2.dark = false;
    let q = Palette::of_pair(&l, &d2);
    assert_eq!((q.bg(), q.ansi(1)), (l.BG, l.ANSI[1]));
}

#[test]
fn a_new_theme_is_a_different_palette() {
    let (l, d) = pair();
    let p = Palette::of(&l);
    // A clone is the same (the cache key stays); so is the same Palette with the same flag.
    assert_eq!(p, p.clone());
    assert_eq!(p, p.with_dark(false));
    // Another appearance of the same Tokens is another key.
    assert_ne!(p, p.with_dark(true));
    // The same Theme applied again makes new Tokens: another key (a cache by it starts again).
    assert_ne!(p, Palette::of(&l));
    assert_ne!(p, Palette::of(&d));
}

#[test]
fn backdrop_keeps_its_alpha_and_no_other_color_has_one() {
    let (l, _) = pair();
    let p = Palette::of(&l);
    assert_eq!(p.color("backdrop"), l.BACKDROP);
    assert_eq!(p.color("backdrop-strong"), l.BACKDROP_STRONG);
    assert!(p.color("primary") <= 0xFF_FFFF);
}

#[test]
fn an_unknown_name_fails_loudly() {
    let (l, _) = pair();
    let p = Palette::of(&l);
    let r = std::panic::catch_unwind(|| p.color("no-such-token"));
    if cfg!(debug_assertions) {
        assert!(r.is_err(), "a missing name must fail loudly in debug builds");
    } else {
        assert_eq!(r.unwrap(), 0xFF00FF);
    }
}
