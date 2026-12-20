//! Generates the built-in nsh theme files, once (ticket 14, "Final design"):
//!
//! ```text
//! cargo test --features testing --test gen_themes -- --ignored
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
use log_nsh::themes::{Appearances, ThemeSource, parse_nsh};
use log_nsh::tokens::{SHADCN, all_names, to_tokens};
use nsh_core::color::Rgba;
use nsh_core::prelude::*;
use std::fmt::Write as _;

/// `#rrggbb` of a color in one half; the backdrops keep their alpha (`#rrggbbaa`).
fn hex(c: AdaptiveColor, dark: bool, alpha: bool) -> String {
    let v = u32::from(Rgba::from(if dark { c.dark } else { c.light }));
    if alpha { format!("#{v:08x}") } else { format!("#{:06x}", v >> 8) }
}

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
        writeln!(s, "{pad}\"{n}\": \"{}\"{comma}", hex(c, dark, n.starts_with("backdrop"))).unwrap();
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
    writeln!(s, "  \"cssVars\": {{\n    \"theme\": {{\n      \"radius\": \"0.625rem\"\n    }},").unwrap();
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

fn same(a: AdaptiveColor, b: AdaptiveColor, light: bool, dark: bool) -> bool {
    (!light || a.light == b.light) && (!dark || a.dark == b.dark)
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
    let mut n = 0;
    for name in all_names() {
        let (w, g) = (want.color(&name).unwrap(), got.color(&name).unwrap_or_else(|| panic!("{}: {name} missing", f.name)));
        assert!(same(w, g, true, true), "{}: {name} is not what to_tokens gave", f.name);
        n += 2;
    }
    // The names of the variants, and each extra one in its own half.
    for (side_dark, side, imported) in [(false, &fam.light, &f.light), (true, &fam.dark, &f.dark)] {
        assert_eq!(side.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), imported.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), "{}", f.name);
        for (v, z) in side.iter().zip(imported.iter()).skip(1) {
            let tv = to_tokens(&z.tokens, &z.tokens);
            for name in all_names() {
                let c = v.tokens().color(&name).unwrap_or_else(|| panic!("{}: {name} missing", v.name));
                assert!(same(c, tv.color(&name).unwrap(), !side_dark, side_dark), "{}: {name}", v.name);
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
