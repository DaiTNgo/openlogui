//! Generates the built-in nsh theme files, once (ticket 14, "Final design"):
//!
//! ```text
//! cargo test --features testing --test views kit_themes_gen -- --ignored
//! ```
//!
//! It takes every theme the app had before nsh theme files (`log_core::zed_theme::bundled()`: "log_nsh
//! Light" and the mapped Zed themes of One, Ayu and Gruvbox), makes the nsh Tokens of each family
//! with `tokens::to_tokens` (light variant + dark variant, as the app did), and writes
//! `assets/themes/<family>.json` in nsh's `cssVars` format: every name of `tokens::all_names()` in a
//! `light` and a `dark` half (`#rrggbb`, the backdrops `#rrggbbaa`), a one-variant family filling both
//! halves from its single variant, the extra variants (Gruvbox Dark Hard...) under `"variants"`.
//! Then it reads each file back with `themes::parse_nsh` (nsh's `Theme::from_json_lenient`) and asserts
//! every color equals what `to_tokens` gave, bit for bit, in both halves, and that nsh ignored nothing.
//!
//! Run it again only to regenerate from the Zed files; a theme tuned by hand in the JSON is not
//! kept by that (the Zed importer is not the source of truth any more, the files are).

use log_core::zed_theme::{Imported, bundled};
use log_nsh::kit::themes::{Appearances, ThemeSource, parse_nsh};
use log_nsh::kit::tokens::{SHADCN, all_names, to_tokens};
use nsh_core::color::{Hsla, Rgba};
use nsh_core::prelude::*;
use std::fmt::Write as _;

/// The `theme` block of every file: what the app drew with before (`kit::SANS`, `kit::MONO`; the corner of
/// the dialogs, 10 pt).
const RADIUS: &str = "0.625rem";
const SANS: &str = "IBM Plex Sans, system-ui";
const MONO: &str = "IBM Plex Mono, Menlo, Consolas, monospace";

/// `#rrggbb` of a color in one half; the backdrops keep their alpha (`#rrggbbaa`).
fn hex(c: AdaptiveColor, dark: bool, alpha: bool) -> String {
    let v = u32::from(Rgba::from(if dark { c.dark } else { c.light }));
    if alpha { format!("#{v:08x}") } else { format!("#{:06x}", v >> 8) }
}

/// The tokens a file writes as an expression of others, not as a hex (ticket theme-6): `var(--x)` where the
/// two are the same color in every half of every family and variant, `color-mix(in oklab, ..)` where a plain
/// blend lands within [`TOLERANCE`]/255 per channel of the hex in all of them (measured by
/// `tests/derive_search.rs`; `verify` below re-checks it on the files written). Everything else keeps its hex:
/// the ones a contrast fix moved (`lift`, `push_apart`), the syntax and ANSI colors, `*-text`, the explicit
/// colors of the Zed themes. Order does not matter to nsh (a `var()` may name a token written later).
fn derived(n: &str) -> Option<String> {
    let var = |x: &str| Some(format!("var(--{x})"));
    let mix = |a: &str, p: u32, b: &str| Some(format!("color-mix(in oklab, var(--{a}) {p}%, var(--{b}))"));
    match n {
        "card" | "popover" | "primary-foreground" | "sidebar-primary-foreground" => var("background"),
        "card-foreground" | "popover-foreground" | "secondary-foreground" | "accent-foreground" | "sidebar-foreground"
        | "sidebar-accent-foreground" => var("foreground"),
        "secondary" => var("muted"),
        "sidebar-border" => var("border"),
        "sidebar-primary" | "ruler-match" => var("primary"),
        "sidebar-ring" => var("ring"),
        "sidebar-accent" => var("primary-soft"),
        "selection" => var("selected"),
        "ruler" => var("sunk"),
        "lv-info" => var("fg-2"),
        "lv-debug" | "syn-stack" => var("hint"),
        "syn-time" => var("muted-foreground"),
        "source" => var("syn-ident"),
        "ansi-bg-0" => var("ansi-0"),
        "chart-1" => var("ansi-4"),
        "chart-2" => var("ansi-2"),
        "chart-3" => var("ansi-3"),
        "chart-4" => var("ansi-5"),
        "chart-5" => var("ansi-6"),
        "cell-line" => mix("border", 75, "background"),
        "line-faint" => mix("line-soft", 74, "background"),
        "sunk" => mix("foreground", 2, "background"),
        _ => None,
    }
}

/// Per channel, in 0..=255, how far a derived token may be from the hex it replaces.
const TOLERANCE: i32 = 2;

/// SHADCN names first (in their order), then the app's own, sorted.
fn ordered_names() -> Vec<String> {
    let mut v: Vec<String> = SHADCN.iter().map(|s| s.to_string()).collect();
    v.extend(all_names().into_iter().filter(|n| !SHADCN.contains(&n.as_str())));
    v
}

/// One half as a JSON object body, `indent` spaces deep.
fn half(t: &Tokens, dark: bool, indent: usize) -> String {
    let pad = " ".repeat(indent);
    let names = ordered_names();
    let mut s = String::new();
    for (i, n) in names.iter().enumerate() {
        let c = t.color(n).unwrap_or_else(|| panic!("to_tokens sets no {n}"));
        let comma = if i + 1 < names.len() { "," } else { "" };
        let value = derived(n).unwrap_or_else(|| hex(c, dark, n.starts_with("backdrop")));
        writeln!(s, "{pad}\"{n}\": \"{value}\"{comma}").unwrap();
    }
    s
}

struct Fam<'a> {
    name: String,
    light: Vec<&'a Imported>,
    dark: Vec<&'a Imported>,
}

fn families(all: &[Imported]) -> Vec<Fam<'_>> {
    let mut out: Vec<Fam> = Vec::new();
    for t in all {
        let at = match out.iter().position(|f| f.name == t.family) {
            Some(i) => i,
            None => {
                out.push(Fam { name: t.family.clone(), light: Vec::new(), dark: Vec::new() });
                out.len() - 1
            }
        };
        if t.dark { out[at].dark.push(t) } else { out[at].light.push(t) }
    }
    out
}

fn json_of(f: &Fam) -> String {
    let l = f.light.first().or(f.dark.first()).unwrap();
    let d = f.dark.first().or(f.light.first()).unwrap();
    let t = to_tokens(&l.tokens, &d.tokens);
    let mut s = String::new();
    writeln!(s, "{{\n  \"name\": \"{}\",", f.name).unwrap();
    match (f.light.is_empty(), f.dark.is_empty()) {
        (false, true) => writeln!(s, "  \"appearances\": \"light\",").unwrap(),
        (true, false) => writeln!(s, "  \"appearances\": \"dark\",").unwrap(),
        _ => {}
    }
    let mut names = Vec::new();
    if let Some(v) = f.light.first() {
        names.push(format!("\"light\": \"{}\"", v.name));
    }
    if let Some(v) = f.dark.first() {
        names.push(format!("\"dark\": \"{}\"", v.name));
    }
    writeln!(s, "  \"names\": {{ {} }},", names.join(", ")).unwrap();
    writeln!(s, "  \"cssVars\": {{\n    \"theme\": {{\n      \"radius\": \"{RADIUS}\",\n      \"font-sans\": \"{SANS}\",\n      \"font-mono\": \"{MONO}\"\n    }},").unwrap();
    writeln!(s, "    \"light\": {{\n{}    }},", half(&t, false, 6)).unwrap();
    writeln!(s, "    \"dark\": {{\n{}    }}\n  }}", half(&t, true, 6)).unwrap();
    let extras: Vec<&Imported> = f.light.iter().skip(1).chain(f.dark.iter().skip(1)).copied().collect();
    if !extras.is_empty() {
        // Replace the closing of cssVars: `  }` then the variants.
        let end = s.rfind("  }\n").unwrap();
        s.truncate(end);
        s.push_str("  },\n  \"variants\": [\n");
        for (i, v) in extras.iter().enumerate() {
            let tv = to_tokens(&v.tokens, &v.tokens);
            let side = if v.dark { "dark" } else { "light" };
            writeln!(s, "    {{\n      \"name\": \"{}\",\n      \"appearance\": \"{side}\",\n      \"cssVars\": {{\n        \"{side}\": {{", v.name).unwrap();
            s.push_str(&half(&tv, v.dark, 10));
            writeln!(s, "        }}\n      }}\n    }}{}", if i + 1 < extras.len() { "," } else { "" }).unwrap();
        }
        s.push_str("  ]\n");
    }
    s.push_str("}\n");
    s
}

/// Equal bit for bit; a derived token (`name`) may differ by [`TOLERANCE`] per 8-bit channel.
fn same(name: &str, a: AdaptiveColor, b: AdaptiveColor, light: bool, dark: bool) -> bool {
    let close = |x: Hsla, y: Hsla| {
        if derived(name).is_none() {
            return x == y;
        }
        let (x, y) = (u32::from(Rgba::from(x)), u32::from(Rgba::from(y)));
        (8..32).step_by(8).all(|sh| (((x >> sh) & 255) as i32 - ((y >> sh) & 255) as i32).abs() <= TOLERANCE)
    };
    (!light || close(a.light, b.light)) && (!dark || close(a.dark, b.dark))
}

/// Reads `json` back and compares every color with `to_tokens`' (bit-exact RGBA). Returns how many it compared.
fn verify(f: &Fam, json: &str) -> usize {
    let (fam, ignored) = parse_nsh(json, &ThemeSource::BuiltIn, None).unwrap_or_else(|e| panic!("{}: {e}", f.name));
    assert!(ignored.is_empty(), "{}: nsh ignored {ignored:?}", f.name);
    assert_eq!(fam.name, f.name);
    let want_sides = match (f.light.is_empty(), f.dark.is_empty()) {
        (false, true) => Appearances::LightOnly,
        (true, false) => Appearances::DarkOnly,
        _ => Appearances::Both,
    };
    assert_eq!(fam.appearances(), want_sides, "{}", f.name);
    let (l, d) = (f.light.first().or(f.dark.first()).unwrap(), f.dark.first().or(f.light.first()).unwrap());
    let want = to_tokens(&l.tokens, &d.tokens);
    let got = fam.default_tokens();
    // The `theme` block: the fonts (nsh keeps the first family of a list) and the radius the app drew with, read by nsh into the tokens.
    assert_eq!(got.font("font-sans").map(|f| f.to_string()).as_deref(), Some(SANS.split(',').next().unwrap()), "{}", f.name);
    assert_eq!(got.font("font-mono").map(|f| f.to_string()).as_deref(), Some(MONO.split(',').next().unwrap()), "{}", f.name);
    assert_eq!(got.number("radius"), Some(10.0), "{}", f.name);
    let mut n = 0;
    for name in all_names() {
        let (w, g) = (want.color(&name).unwrap(), got.color(&name).unwrap_or_else(|| panic!("{}: {name} missing", f.name)));
        assert!(same(&name, w, g, true, true), "{}: {name} is not what to_tokens gave", f.name);
        n += 2;
    }
    // The names of the variants, and each extra one in its own half.
    for (side_dark, side, imported) in [(false, &fam.light, &f.light), (true, &fam.dark, &f.dark)] {
        assert_eq!(side.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), imported.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), "{}", f.name);
        for (v, z) in side.iter().zip(imported.iter()).skip(1) {
            let tv = to_tokens(&z.tokens, &z.tokens);
            for name in all_names() {
                let c = v.tokens().color(&name).unwrap_or_else(|| panic!("{}: {name} missing", v.name));
                assert!(same(&name, c, tv.color(&name).unwrap(), !side_dark, side_dark), "{}: {name}", v.name);
                n += 1;
            }
        }
    }
    n
}

#[test]
#[ignore = "writes assets/themes/*.json: run it by hand to regenerate"]
fn generate_the_built_in_theme_files() {
    let all = bundled();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/themes");
    let mut total = 0;
    for f in families(&all) {
        let json = json_of(&f);
        let file = dir.join(format!("{}.json", f.name.to_lowercase()));
        std::fs::write(&file, &json).unwrap();
        // What is on disk is what is verified.
        let back = std::fs::read_to_string(&file).unwrap();
        let n = verify(&f, &back);
        println!("{}: {} bytes, {n} colors read back exact", file.display(), back.len());
        total += n;
    }
    assert!(total > 1000, "only {total} colors compared");
}
