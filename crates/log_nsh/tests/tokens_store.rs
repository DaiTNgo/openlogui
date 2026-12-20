//! `log_nsh::tokens::to_tokens` with no engine (tickets 14 and 20): every name of every
//! Theme reads back exactly, and no shadcn name is missing. Not a run-time test of the
//! snapshot or `set_tokens` (those need the engine).

use log_core::zed_theme::{Catalog, Tokens as Zed};
use log_nsh::tokens::{self, SHADCN, to_tokens};
use nsh_core::color::Rgba;
use nsh_core::prelude::*;

fn hex(c: AdaptiveColor, dark: bool, alpha: bool) -> u32 {
    let v = u32::from(Rgba::from(if dark { c.dark } else { c.light }));
    if alpha { v } else { v >> 8 }
}

fn read(t: &Tokens, name: &str, dark: bool, alpha: bool) -> u32 {
    hex(t.color(name).unwrap_or_else(|| panic!("no token {name}")), dark, alpha)
}

/// Each field with the first name it is read by (`Name::field` and `all_names` agree with `to_tokens`).
fn check(z: &Zed, t: &Tokens, dark: bool, bad: &mut Vec<String>) {
    macro_rules! chk {
        ($($name:ident = $v:expr),* $(,)?) => {$(
            {
                let field = stringify!($name);
                let alpha = field.starts_with("BACKDROP");
                let want = z.$name;
                let n = tokens::Name::$name;
                // Every name the field fills reads the same value.
                for name in tokens::names_of(field) {
                    let got = read(t, &name, dark, alpha);
                    if got != want {
                        bad.push(format!("{field}/{name}: {got:#x} != {want:#x}"));
                    }
                }
                let _ = n;
            }
        )*};
    }
    log_core::for_each_color_token!(chk);
    for i in 0..16 {
        for (name, want) in [(format!("ansi-{i}"), z.ANSI[i]), (format!("ansi-bg-{i}"), z.ANSI_BG[i])] {
            if read(t, &name, dark, false) != want {
                bad.push(name);
            }
        }
    }
    for i in 0..7 {
        for (name, want) in [(format!("field-bg-{i}"), z.FIELD_BG[i]), (format!("field-fg-{i}"), z.FIELD_FG[i])] {
            if read(t, &name, dark, false) != want {
                bad.push(name);
            }
        }
    }
}

#[test]
fn every_name_of_every_theme_round_trips() {
    let c = Catalog::load(None);
    let mut bad = Vec::new();
    for th in &c.themes {
        let t = to_tokens(&th.tokens, &th.tokens);
        // Light = dark: both halves read the same.
        check(&th.tokens, &t, false, &mut bad);
        check(&th.tokens, &t, true, &mut bad);
        // The `dark` flag is the dark variant's.
        if (t.number("dark").unwrap_or(0.0) > 0.5) != th.tokens.dark {
            bad.push(format!("{}: dark flag", th.name));
        }
    }
    assert!(bad.is_empty(), "{} off, first: {:?}", bad.len(), &bad[..bad.len().min(10)]);
}

#[test]
fn a_light_and_a_dark_variant_each_read_their_own() {
    let c = Catalog::load(None);
    let (l, d) = (&c.themes[0].tokens, &c.themes.last().unwrap().tokens);
    let t = to_tokens(l, d);
    let mut bad = Vec::new();
    // `check` takes one Zed theme: the light half against `l`, the dark half against `d`.
    check(l, &t, false, &mut bad);
    let light_bad = bad.len();
    bad.clear();
    check(d, &t, true, &mut bad);
    assert_eq!(light_bad, 0);
    assert!(bad.is_empty(), "dark half: {:?}", &bad[..bad.len().min(10)]);
}

#[test]
fn no_shadcn_name_is_missing_in_any_theme() {
    assert_eq!(SHADCN.len(), 31);
    let c = Catalog::load(None);
    for th in &c.themes {
        let t = to_tokens(&th.tokens, &th.tokens);
        for n in SHADCN {
            assert!(t.color(n).is_some(), "{}: no {n}", th.name);
        }
        assert!(t.color("selection").is_some(), "{}: no selection", th.name);
    }
}

#[test]
fn backdrop_keeps_its_alpha_and_accent_is_primary() {
    let c = Catalog::load(None);
    let z = &c.themes[0].tokens;
    let t = to_tokens(z, z);
    assert_eq!(read(&t, "backdrop", false, true), z.BACKDROP);
    assert_eq!(read(&t, "backdrop-strong", false, true), z.BACKDROP_STRONG);
    assert_eq!(read(&t, "primary", false, false), z.ACCENT);
    assert_eq!(read(&t, "accent", false, false), z.HOVER);
}

#[test]
fn all_names_are_the_names_set_and_unique() {
    let c = Catalog::load(None);
    let z = &c.themes[0].tokens;
    let t = to_tokens(z, z);
    let names = tokens::all_names();
    for n in &names {
        assert!(t.color(n).is_some(), "listed but not set: {n}");
    }
    assert_eq!(names.len(), t.colors().count(), "set but not listed");
    for n in SHADCN {
        assert!(names.iter().any(|x| x == n), "{n}");
    }
}
