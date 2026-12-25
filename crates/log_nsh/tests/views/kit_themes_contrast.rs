//! The words in `faint` and `hint` read in every built-in theme file (WCAG 1.4.3: 4.5:1 for text). The files
//! are the source of truth: `log_core`'s `text_reads_on_its_grounds_in_every_theme` checks only what the
//! importer makes of the Zed files. No engine here; the colors are read as the app reads them, so a
//! `var(--x)` is the color it names.

use log_core::color_math::contrast_ratio;
use log_nsh::kit::themes::{BUILT_IN, Catalog};
use nsh_core::color::Rgba;
use nsh_core::prelude::*;

/// The grounds the pale words are written on, and the contrast asked there. On `muted` and on a selected
/// row 4.5 would make them the same as `muted-foreground`.
const GROUNDS: [(&str, f32); 4] = [("background", 4.5), ("sidebar", 4.5), ("muted", 3.0), ("primary-row", 3.0)];

/// `0xRRGGBB` of a token in one half.
fn rgb(t: &Tokens, name: &str, dark: bool) -> u32 {
    let c = t.color(name).unwrap_or_else(|| panic!("no token {name}"));
    u32::from(Rgba::from(if dark { c.dark } else { c.light })) >> 8
}

/// Every half of every built-in file, and every extra variant in its own half.
fn halves() -> Vec<(String, Tokens, bool)> {
    let c = Catalog::load(None);
    assert_eq!(c.families().len(), BUILT_IN.len());
    let mut out = Vec::new();
    for f in c.families() {
        for dark in [false, true] {
            // Both halves of the default file, also of a family with one appearance (log_nsh).
            out.push((format!("{} {}", f.name, if dark { "dark" } else { "light" }), f.default_tokens(), dark));
            for v in f.variants(dark).iter().skip(1) {
                out.push((v.name.clone(), v.tokens().clone(), dark));
            }
        }
    }
    out
}

#[test]
fn faint_and_hint_read_in_every_built_in_file() {
    let all = halves();
    // Four files with two halves each, and Ayu Mirage, Gruvbox Light and Dark, Hard and Soft.
    assert_eq!(all.len(), 13, "{:?}", all.iter().map(|h| &h.0).collect::<Vec<_>>());
    let mut bad = Vec::new();
    for (name, t, dark) in &all {
        for word in ["faint", "hint", "lv-debug", "syn-stack"] {
            for (ground, min) in GROUNDS {
                let (w, g) = (rgb(t, word, *dark), rgb(t, ground, *dark));
                let c = contrast_ratio(w, g);
                if c < min {
                    bad.push(format!("{name}: {word} #{w:06x} on {ground} #{g:06x} = {c:.2} < {min}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} pairs read badly:\n{}", bad.len(), bad.join("\n"));
}

/// `faint` is the paler of the two: it must not catch up with `muted-foreground`.
#[test]
fn muted_foreground_is_stronger_than_faint() {
    for (name, t, dark) in &halves() {
        let bg = rgb(t, "background", *dark);
        let (muted, faint) = (contrast_ratio(rgb(t, "muted-foreground", *dark), bg), contrast_ratio(rgb(t, "faint", *dark), bg));
        assert!(muted > faint, "{name}: muted-foreground {muted:.2}, faint {faint:.2}");
    }
}
