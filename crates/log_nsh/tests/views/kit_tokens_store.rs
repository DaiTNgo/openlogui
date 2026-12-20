//! `log_nsh::kit::tokens::to_tokens` with no engine (tickets 14 and 20): every name of every
//! Theme reads back exactly, and no shadcn name is missing. Not a run-time test of the
//! `set_tokens` (that needs the engine); `tests/views/kit_palette_colors.rs` covers `Palette`.

use log_core::zed_theme::{Tokens as Zed, bundled};
use log_nsh::kit::tokens::{self, SHADCN, to_tokens};
use nsh_core::color::Rgba;
use nsh_core::prelude::*;

fn hex(c: AdaptiveColor, dark: bool, alpha: bool) -> u32 {
    let v = u32::from(Rgba::from(if dark { c.dark } else { c.light }));
    if alpha { v } else { v >> 8 }
}

fn read(t: &Tokens, name: &str, dark: bool, alpha: bool) -> u32 {
    hex(t.color(name).unwrap_or_else(|| panic!("no token {name}")), dark, alpha)
}

/// Each field with the first name it is read by (`names_of` and `all_names` agree with `to_tokens`).
fn check(z: &Zed, t: &Tokens, dark: bool, bad: &mut Vec<String>) {
    macro_rules! chk {
        ($($name:ident = $v:expr),* $(,)?) => {$(
            {
                let field = stringify!($name);
                let alpha = field.starts_with("BACKDROP");
                let want = z.$name;
                // Every name the field fills reads the same value.
                for name in tokens::names_of(field) {
                    let got = read(t, &name, dark, alpha);
                    if got != want {
                        bad.push(format!("{field}/{name}: {got:#x} != {want:#x}"));
                    }
                }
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
    let c = bundled();
    let mut bad = Vec::new();
    for th in &c {
        let t = to_tokens(&th.tokens, &th.tokens);
        // Light = dark: both halves read the same.
        check(&th.tokens, &t, false, &mut bad);
        check(&th.tokens, &t, true, &mut bad);
    }
    assert!(bad.is_empty(), "{} off, first: {:?}", bad.len(), &bad[..bad.len().min(10)]);
}

#[test]
fn a_light_and_a_dark_variant_each_read_their_own() {
    let c = bundled();
    let (l, d) = (&c[0].tokens, &c.last().unwrap().tokens);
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
    let c = bundled();
    for th in &c {
        let t = to_tokens(&th.tokens, &th.tokens);
        for n in SHADCN {
            assert!(t.color(n).is_some(), "{}: no {n}", th.name);
        }
        assert!(t.color("selection").is_some(), "{}: no selection", th.name);
    }
}

#[test]
fn backdrop_keeps_its_alpha_and_accent_is_primary() {
    let c = bundled();
    let z = &c[0].tokens;
    let t = to_tokens(z, z);
    assert_eq!(read(&t, "backdrop", false, true), z.BACKDROP);
    assert_eq!(read(&t, "backdrop-strong", false, true), z.BACKDROP_STRONG);
    assert_eq!(read(&t, "primary", false, false), z.ACCENT);
    assert_eq!(read(&t, "accent", false, false), z.HOVER);
}

#[test]
fn all_names_are_the_names_set_and_unique() {
    let c = bundled();
    let z = &c[0].tokens;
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

/// The built-in theme files (`assets/themes/*.json`, nsh's `cssVars` format): each parses with nothing
/// ignored, and writes every name of `all_names()` (the 31 shadcn ones and the app's) in BOTH halves, and in
/// the half of each extra variant (as a hex, or as an expression of other tokens for the derived ones, see
/// `derived` in `tests/gen_themes.rs`). A name missing from a file would be nsh's default color in the window.
#[test]
fn every_built_in_file_sets_every_name_in_both_halves() {
    use log_nsh::kit::themes::{BUILT_IN, Catalog};
    let c = Catalog::load(None);
    assert!(c.ignored.is_empty(), "nsh ignored: {:?}", c.ignored);
    assert!(c.errors.is_empty() && c.shadowed.is_empty());
    assert_eq!(c.families().len(), BUILT_IN.len());
    let names = tokens::all_names();
    assert!(SHADCN.iter().all(|s| names.iter().any(|n| n == s)));
    let has_all = |file: &str, what: &str, o: Option<&serde_json::Map<String, serde_json::Value>>, bad: &mut Vec<String>| {
        let Some(o) = o else { return bad.push(format!("{file}: no {what}")) };
        for n in &names {
            match o.get(n).and_then(|v| v.as_str()) {
                // A hex, or what `tests/gen_themes.rs` writes for a derived token: `var(--x)` or an oklab `color-mix` of two.
                Some(v) if v.starts_with('#') || v.starts_with("var(--") || v.starts_with("color-mix(in oklab, var(--") => {}
                _ => bad.push(format!("{file}: {what}.{n} is not a #hex color, a var(--x) or a color-mix of two")),
            }
        }
        assert_eq!(o.len(), names.len(), "{file}: {what} holds names all_names() does not list");
    };
    let mut bad = Vec::new();
    for (file, json) in BUILT_IN {
        let v: serde_json::Value = serde_json::from_str(json).unwrap();
        for half in ["light", "dark"] {
            has_all(file, half, v["cssVars"][half].as_object(), &mut bad);
        }
        for x in v["variants"].as_array().into_iter().flatten() {
            let side = x["appearance"].as_str().unwrap();
            has_all(file, &format!("variant {} {side}", x["name"]), x["cssVars"][side].as_object(), &mut bad);
        }
    }
    assert!(bad.is_empty(), "{} problems, first: {:?}", bad.len(), &bad[..bad.len().min(10)]);
}

/// The Catalog lists what it listed with Zed files: log_nsh first (light only), One, Ayu, Gruvbox, and the extra variants.
#[test]
fn the_catalog_offers_what_it_offered() {
    use log_nsh::kit::themes::{Appearances, Catalog, DEFAULT_THEME};
    let c = Catalog::load(None);
    let names: Vec<&str> = c.families().iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["log_nsh", "One", "Ayu", "Gruvbox"]);
    let nsh = c.family("log_nsh").unwrap();
    assert_eq!((nsh.appearances(), nsh.pick(true).name.as_str()), (Appearances::LightOnly, DEFAULT_THEME));
    let v = |f: &str, dark| c.family(f).unwrap().variants(dark).iter().map(|v| v.name.clone()).collect::<Vec<_>>();
    assert_eq!(v("One", false), ["One Light"]);
    assert_eq!(v("Ayu", true), ["Ayu Dark", "Ayu Mirage"]);
    assert_eq!(v("Gruvbox", true), ["Gruvbox Dark", "Gruvbox Dark Hard", "Gruvbox Dark Soft"]);
    assert_eq!(v("Gruvbox", false), ["Gruvbox Light", "Gruvbox Light Hard", "Gruvbox Light Soft"]);
    // A variant picked on one side keeps the family's default on the other.
    let g = c.family("Gruvbox").unwrap();
    let hard = &g.dark[1];
    let t = g.tokens(g.pick(false), hard);
    let (def, h) = (g.default_tokens(), hard.tokens());
    assert!(t.color("background").unwrap().light == def.color("background").unwrap().light);
    assert!(t.color("background").unwrap().dark == h.color("background").unwrap().dark);
    assert!(t.color("background").unwrap().dark != def.color("background").unwrap().dark, "Hard is not the default dark");
}

/// A user file in either format: nsh's as it is, Zed's converted; a broken one is reported; a built-in name wins.
#[test]
fn user_files_in_both_formats_and_a_broken_one() {
    use log_nsh::kit::themes::{Appearances, Catalog};
    let dir = std::env::temp_dir().join(format!("themes-both-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a_nsh.json"), r##"{"name":"Nshy","appearances":"dark","cssVars":{"dark":{"background":"#112233","no-such-thing":"oklch(banana)"}}}"##).unwrap();
    std::fs::write(dir.join("b_zed.json"), r##"{"name":"Zedy","themes":[{"name":"Zedy","appearance":"light","style":{"background":"#abcdefff"}}]}"##).unwrap();
    std::fs::write(dir.join("c_broken.json"), "{ nope").unwrap();
    std::fs::write(dir.join("d_nocss.json"), r##"{"name":"X","cssVars":5}"##).unwrap();
    std::fs::write(dir.join("e_shadow.json"), r##"{"name":"One","cssVars":{"light":{"background":"#000000"}}}"##).unwrap();
    let c = Catalog::load(Some(&dir));
    std::fs::remove_dir_all(&dir).unwrap();
    let n = c.family("Nshy").unwrap();
    assert_eq!(n.appearances(), Appearances::DarkOnly);
    let t = n.default_tokens();
    let hex = |t: &Tokens, dark| u32::from(Rgba::from(if dark { t.color("background").unwrap().dark } else { t.color("background").unwrap().light })) >> 8;
    assert_eq!(hex(&t, true), 0x112233);
    let z = c.family("Zedy").unwrap();
    assert_eq!(hex(&z.default_tokens(), false), 0xABCDEF);
    let files: Vec<&str> = c.errors.iter().map(|(f, _)| f.as_str()).collect();
    assert_eq!(files, ["c_broken.json", "d_nocss.json"]);
    assert_eq!(c.shadowed, [("One".to_string(), "e_shadow.json".to_string())]);
    assert!(c.ignored.iter().any(|(f, _)| f == "a_nsh.json"), "{:?}", c.ignored);
}

/// A user nsh file that sets only `background` and `primary` in `light`: every name resolves in both halves
/// (the rest is log_nsh's same half; a name set in one half is the other's too).
#[test]
fn a_sparse_user_file_is_applied_over_log_nsh() {
    use log_nsh::kit::themes::Catalog;
    let dir = std::env::temp_dir().join(format!("themes-sparse-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("sparse.json"), r##"{"name":"Sparse","cssVars":{"light":{"background":"#112233","primary":"#445566"}}}"##).unwrap();
    let c = Catalog::load(Some(&dir));
    std::fs::remove_dir_all(&dir).unwrap();
    let f = c.family("Sparse").unwrap();
    let t = f.default_tokens();
    let base = c.family("log_nsh").unwrap().default_tokens();
    let h = |t: &Tokens, n: &str, dark| read(t, n, dark, n.starts_with("backdrop"));
    for n in tokens::all_names() {
        assert!(t.color(&n).is_some(), "{n} unset");
    }
    assert_eq!((h(&t, "background", false), h(&t, "background", true)), (0x112233, 0x112233));
    assert_eq!(h(&t, "primary", true), 0x445566);
    for n in ["syn-key", "scroll-thumb", "foreground", "backdrop"] {
        assert_eq!((h(&t, n, false), h(&t, n, true)), (h(&base, n, false), h(&base, n, true)), "{n}");
    }
}
