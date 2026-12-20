//! Finds which tokens of the built-in themes are plain blends of others (ticket theme-6). Run by hand:
//!
//! ```text
//! cargo test --features testing --test views kit_token_derive -- --ignored --nocapture
//! ```
//!
//! For each token it looks for the alias `var(--a)` or the blend `color-mix(in oklab, var(--a) N%, var(--b))`
//! that reproduces its hex within 2/255 per channel in EVERY half of EVERY family and variant, and prints
//! the best one (smallest max delta) with that delta. `gen_themes.rs` has the chosen ones in `DERIVED`.

use log_core::zed_theme::{Imported, bundled};
use log_nsh::kit::tokens::{all_names, to_tokens};
use nsh_core::color::Rgba;
use nsh_core::prelude::*;
use std::collections::BTreeMap;

fn px(c: AdaptiveColor, dark: bool) -> u32 {
    u32::from(Rgba::from(if dark { c.dark } else { c.light })) >> 8
}

fn ch(v: u32) -> [i32; 3] {
    [((v >> 16) & 255) as i32, ((v >> 8) & 255) as i32, ((v >> 0) & 255) as i32]
}

fn delta(a: u32, b: u32) -> i32 {
    let (x, y) = (ch(a), ch(b));
    (0..3).map(|i| (x[i] - y[i]).abs()).max().unwrap()
}

fn mix(a: u32, b: u32, pct: u32) -> u32 {
    let h = |v: u32| nsh_core::color::rgba((v << 8) | 0xff).to_hsla();
    let m = h(a).mix_oklab(h(b), pct as f32 / 100.0);
    u32::from(Rgba::from(m)) >> 8
}

fn halves_of() -> (Vec<String>, Vec<(String, BTreeMap<String, u32>)>) {
    let all = bundled();
    // Every half of every family and variant: name -> hex.
    let mut halves: Vec<(String, BTreeMap<String, u32>)> = Vec::new();
    let mut fams: BTreeMap<String, (Vec<&Imported>, Vec<&Imported>)> = BTreeMap::new();
    for t in &all {
        let e = fams.entry(t.family.clone()).or_default();
        if t.dark { e.1.push(t) } else { e.0.push(t) }
    }
    let names = all_names();
    for (_, (l, d)) in &fams {
        let (lv, dv) = (l.first().or(d.first()).unwrap(), d.first().or(l.first()).unwrap());
        let t = to_tokens(&lv.tokens, &dv.tokens);
        for dark in [false, true] {
            halves.push((format!("{} {}", lv.family, if dark { "dark" } else { "light" }), names.iter().map(|n| (n.clone(), px(t.color(n).unwrap(), dark))).collect()));
        }
        for v in l.iter().skip(1).chain(d.iter().skip(1)) {
            let t = to_tokens(&v.tokens, &v.tokens);
            halves.push((v.name.clone(), names.iter().map(|n| (n.clone(), px(t.color(n).unwrap(), v.dark))).collect()));
        }
    }
    (names, halves)
}

#[test]
#[ignore = "search by hand"]
fn which_tokens_are_blends() {
    let (names, halves) = halves_of();
    let halves: Vec<BTreeMap<String, u32>> = halves.into_iter().map(|h| h.1).collect();
    println!("{} halves", halves.len());
    let roots = ["background", "foreground", "primary", "border", "muted-foreground", "destructive", "line-soft", "hint", "fg-2", "warn", "ok-text", "muted", "sidebar", "ring"];
    for n in &names {
        let mut best: Option<(i32, String)> = None;
        let mut consider = |d: i32, s: String| {
            if best.as_ref().map_or(true, |b| d < b.0) {
                best = Some((d, s));
            }
        };
        // Alias.
        for a in &names {
            if a == n {
                continue;
            }
            let d = halves.iter().map(|h| delta(h[n], h[a])).max().unwrap();
            if d <= 2 {
                consider(d, format!("var(--{a})"));
            }
        }
        // Blend of a (any token) with b (a root), N from 1 to 99: stop a candidate at its first miss.
        let lefts: Vec<&String> = names.iter().filter(|a| roots.contains(&a.as_str()) || a.starts_with("ansi-") && !a.starts_with("ansi-bg") || a.starts_with("field-fg") || a.starts_with("ok-") || a.starts_with("warn") || a.starts_with("error")).collect();
        for a in lefts {
            if a == n {
                continue;
            }
            for b in roots {
                if b == a || b == n {
                    continue;
                }
                for p in 1..100 {
                    let mut d = 0;
                    for h in &halves {
                        d = d.max(delta(h[n], mix(h[a], h[b], p)));
                        if d > 2 {
                            break;
                        }
                    }
                    if d <= 2 {
                        consider(d, format!("color-mix(in oklab, var(--{a}) {p}%, var(--{b}))"));
                    }
                }
            }
        }
        match best {
            Some((d, s)) => println!("{n:24} {d} {s}"),
            None => println!("{n:24} -"),
        }
    }
}

/// The relation `zed_theme::map_raw` gives each token, measured as `color-mix(in oklab, a N%, b)`: the
/// delta at the source's N, and the best N over all of them.
#[test]
#[ignore = "search by hand"]
fn the_source_relations() {
    let (_, halves) = halves_of();
    let mut rels: Vec<(String, String, u32, String)> = vec![
        ("primary-hover", "primary", 80, "foreground"),
        ("primary-lift", "primary", 90, "background"),
        ("primary-lift-edge", "primary", 78, "background"),
        ("primary-soft", "primary", 15, "background"),
        ("primary-border", "primary", 15, "border"),
        ("ring", "primary", 45, "background"),
        ("primary-row", "primary", 13, "background"),
        ("primary-wash", "primary", 5, "background"),
        ("primary-wash-edge", "primary", 22, "background"),
        ("primary-off", "primary", 40, "background"),
        ("kept", "primary", 65, "background"),
        ("selected", "primary", 7, "background"),
        ("row-hover", "foreground", 4, "background"),
        ("line-faint", "line-soft", 70, "background"),
        ("cell-line", "border", 75, "background"),
        ("sep", "border", 90, "foreground"),
        ("input", "foreground", 32, "background"),
        ("track-off", "foreground", 22, "background"),
        ("scroll-thumb", "foreground", 70, "background"),
        ("ghost", "hint", 60, "background"),
        ("fg-2", "foreground", 88, "background"),
        ("sunk", "foreground", 3, "background"),
        ("error-soft", "destructive", 10, "background"),
        ("error-edge", "destructive", 35, "background"),
        ("warn-soft", "warn", 10, "background"),
        ("warn-edge", "warn", 35, "background"),
        ("warn-ink", "warn", 45, "foreground"),
        ("ok-soft", "ok-text", 10, "background"),
        ("ok-edge", "ok-text", 40, "background"),
        ("ok-soft-hover", "ok-text", 12, "ok-soft"),
    ]
    .into_iter()
    .map(|(n, a, p, b)| (n.to_string(), a.to_string(), p, b.to_string()))
    .collect();
    for i in 0..16 {
        rels.push((format!("ansi-bg-{i}"), format!("ansi-{i}"), 18, "background".into()));
    }
    for i in 0..7 {
        rels.push((format!("field-bg-{i}"), format!("field-fg-{i}"), 15, "background".into()));
    }
    for (n, a, p, b) in rels {
        let worst = |p: u32| halves.iter().map(|(l, h)| (delta(h[&n], mix(h[&a], h[&b], p)), l.clone())).max_by_key(|x| x.0).unwrap();
        let (d, at) = worst(p);
        let (bp, (bd, bat)) = (1..100).map(|p| (p, worst(p))).min_by_key(|x| (x.1).0).unwrap();
        println!("{n:20} {a} {p}% {b}: max {d} ({at}); best N {bp}% -> {bd} ({bat})");
    }
}
