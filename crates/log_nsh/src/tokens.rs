//! The Theme's colors as nsh-core [`Tokens`] (tickets 14, 18, 19 and 20 of
//! `.scratch/tailwind-builders`): the one color store. There is no other: nsh's `theme()` is the
//! only color API (no global `0xRRGGBB` snapshot is left).
//!
//! ## Where the colors come from (final design, ticket 14)
//!
//! A theme is an nsh theme file, one per family: `assets/themes/<family>.json`, in nsh's own
//! `cssVars` format with a `light` and a `dark` half, holding all of [`SHADCN`] and every token of
//! the app ([`all_names`]); `assets/themes/README.md` says how to write one. `themes::Catalog` reads them
//! (`nsh_base::Theme::from_json_lenient`; the built-in files are `include_str!`ed, the user's are the
//! `.json` files of the themes folder, in nsh's format or Zed's), and [`apply`] is
//! `set_tokens(theme.into_tokens())` of the Tokens a family and its two chosen variants make
//! (`themes::Family::tokens`). Each color is an `AdaptiveColor` of its light and dark half under the
//! names of ticket 20: shadcn's where the meaning is the same (`background`, `primary`, `border`, ...), a
//! lowercase kebab-case app name for the rest (`primary-soft`, `syn-key`, `lv-error`, `ansi-0`).
//!
//! [`to_tokens`] / [`names_of`] are NOT how a theme is shown any more. They are the Zed importer's:
//! they give a Zed theme file the user dropped in the themes folder its nsh Tokens in memory, they are
//! what the generator of the built-in files (`tests/gen_themes.rs`) converts with, and they build the
//! [`Palette`] of an engine-free test from a `log_core::zed_theme::Tokens`.
//! - Engine-thread reads, in nsh's own syntax and no wrapper (they subscribe): `nsh_base::theme().muted_foreground`
//!   for a shadcn name (the typed `AdaptiveColor` fields, `theme().selection()` for the selection),
//!   `theme().color("primary-soft").unwrap()` for the app's own and `theme().color(&format!("field-bg-{i}")).unwrap()`
//!   for an indexed one. A name no Theme sets panics at the read; a typo is also caught by the test
//!   `every_color_literal_in_src_is_a_token` (it scans `src/**/*.rs` for each literal given to `.color(..)`
//!   and checks it is in [`all_names`]). An `AdaptiveColor` goes
//!   straight into `.bg(..)`, `.text_color(..)`, `.border_color(..)` and flips light/dark natively.
//! - Off the engine thread (`spawn_blocking`, the Lit terminal emulator `ansi.rs`, `file` syntax
//!   colors, `grid` cell colors, `mcp/*`, tests with no engine) `theme()` and `tokens()` panic, so
//!   the color comes as a VALUE: a [`Palette`] (`Arc<Tokens>` + the appearance, cheap to clone,
//!   `Send + Sync`). The UI thread captures [`Palette::now`] when it starts a job and passes it
//!   in; a result that is cached is keyed by the Palette (`==` is pointer identity of the Tokens
//!   plus the flag), so a new Theme or appearance drops it. Engine-free tests build one with
//!   [`Palette::of`] / [`Palette::of_pair`].
//!
//! A name missing from a [`Palette`] fails loudly: a `debug_assert` failure in debug builds and
//! magenta (`0xFF00FF`) in release.

use log_core::zed_theme::Tokens as Zed;
use nsh_core::color::{Rgba, rgba};
use nsh_core::prelude::*;
use std::sync::Arc;

/// A token every Theme sets: its presence tells a Theme has landed in the Tokens.
const PROBE: &str = "background";

// ---- the names -------------------------------------------------------------

/// Every shadcn name nsh-base reads (`nsh_base::Theme`'s typed fields). Every Theme
/// sets all of them, so no light default leaks into a dark Theme.
pub const SHADCN: &[&str] = &[
    "background", "foreground", "card", "card-foreground", "popover", "popover-foreground", "primary", "primary-foreground",
    "secondary", "secondary-foreground", "muted", "muted-foreground", "accent", "accent-foreground", "destructive", "border",
    "input", "ring", "chart-1", "chart-2", "chart-3", "chart-4", "chart-5", "sidebar", "sidebar-foreground", "sidebar-primary",
    "sidebar-primary-foreground", "sidebar-accent", "sidebar-accent-foreground", "sidebar-border", "sidebar-ring",
];

/// The token names a field of `zed_theme::Tokens` fills; the first is its name for reads.
/// One table (ticket 20): shadcn's names where the meaning is the same, else kebab-case.
pub fn names_of(field: &str) -> Vec<String> {
    let e = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    match field {
        // `primary-foreground` (text on the brand blue) is today BG.
        "BG" => e(&["background", "card", "popover", "primary-foreground", "sidebar-primary-foreground"]),
        "FG" => e(&[
            "foreground", "sidebar-foreground", "card-foreground", "popover-foreground", "secondary-foreground", "accent-foreground",
            "sidebar-accent-foreground",
        ]),
        "FG2" => e(&["fg-2"]),
        "CHROME" => e(&["muted", "secondary"]),
        "MUTED" => e(&["muted-foreground"]),
        "DOCK" => e(&["sidebar"]),
        "LINE" => e(&["border", "sidebar-border"]),
        "CONTROL_EDGE" => e(&["input"]),
        // The brand blue is `primary`, NOT shadcn `accent` (the hover surface).
        "ACCENT" => e(&["primary", "sidebar-primary"]),
        "ACCENT_RING" => e(&["ring", "sidebar-ring"]),
        "ACCENT_SOFT" => e(&["primary-soft", "sidebar-accent"]),
        "ERROR" => e(&["destructive"]),
        "HOVER" => e(&["accent"]),
        "SELECTED" => e(&["selected", "selection"]),
        f => match f.strip_prefix("ACCENT_") {
            Some(rest) => vec![format!("primary-{}", kebab(rest))],
            None => vec![kebab(f)],
        },
    }
}

fn kebab(s: &str) -> String {
    s.to_ascii_lowercase().replace('_', "-")
}

/// `ANSI[i]` fills `chart-1..5` for these `i` (blue, green, yellow, magenta, cyan: no red,
/// red is for errors only).
const CHART_FROM_ANSI: [usize; 5] = [4, 2, 3, 5, 6];

macro_rules! declare {
    ($($name:ident = $v:expr),* $(,)?) => {
        /// The Rust field name of every app color token (`BACKDROP` and `BACKDROP_STRONG` included);
        /// the arrays (`ANSI`, `ANSI_BG`, `FIELD_BG`, `FIELD_FG`) are not here, see [`all_names`].
        pub const NAMES: &[&str] = &[$(stringify!($name)),*];

        /// The nsh Tokens of two Zed themes (light, dark): the importer's and the generator's (see the top of this file).
        pub fn to_tokens(light: &Zed, dark: &Zed) -> Tokens {
            let mut t = Tokens::default();
            $(
                let field = stringify!($name);
                let c = if field.starts_with("BACKDROP") {
                    AdaptiveColor::new(rgba(light.$name).to_hsla(), rgba(dark.$name).to_hsla())
                } else {
                    AdaptiveColor::rgb(light.$name, dark.$name)
                };
                for n in names_of(field) {
                    t.set_color(&n, c);
                }
            )*
            set_arrays(&mut t, light, dark);
            t
        }
    };
}
log_core::for_each_color_token!(declare);

fn set_arrays(t: &mut Tokens, l: &Zed, d: &Zed) {
    for i in 0..16 {
        t.set_color(&format!("ansi-{i}"), AdaptiveColor::rgb(l.ANSI[i], d.ANSI[i]));
        t.set_color(&format!("ansi-bg-{i}"), AdaptiveColor::rgb(l.ANSI_BG[i], d.ANSI_BG[i]));
    }
    for i in 0..FIELDS {
        t.set_color(&format!("field-bg-{i}"), AdaptiveColor::rgb(l.FIELD_BG[i], d.FIELD_BG[i]));
        t.set_color(&format!("field-fg-{i}"), AdaptiveColor::rgb(l.FIELD_FG[i], d.FIELD_FG[i]));
    }
    for (n, a) in CHART_FROM_ANSI.iter().enumerate() {
        t.set_color(&format!("chart-{}", n + 1), AdaptiveColor::rgb(l.ANSI[*a], d.ANSI[*a]));
    }
}

/// Every color token name `to_tokens` sets (shadcn's, the app's, the array ones), sorted, no duplicates.
pub fn all_names() -> Vec<String> {
    let mut v: Vec<String> = NAMES.iter().flat_map(|f| names_of(f)).collect();
    for i in 0..16 {
        v.push(format!("ansi-{i}"));
        v.push(format!("ansi-bg-{i}"));
    }
    for i in 0..FIELDS {
        v.push(format!("field-bg-{i}"));
        v.push(format!("field-fg-{i}"));
    }
    v.extend((1..=5).map(|n| format!("chart-{n}")));
    v.sort();
    v.dedup();
    v
}

// ---- engine thread ---------------------------------------------------------

/// Shows the Theme: `set_tokens(..)` of the Tokens of a family file (`Family::tokens`; the window root
/// reads `tokens()`, so it rebuilds). Engine thread.
pub fn apply(tokens: Tokens) {
    set_tokens(tokens);
}

/// Reads `tokens()` and `dark()` (subscribing). The window root calls it in its `dynamic`, so a new
/// Theme or an appearance flip rebuilds the window (and every [`Palette::now`] taken after it is the new one).
pub fn track() {
    let _ = tokens();
    let _ = nsh_core::element::dark();
}

/// How many fields the Log Format editor colors (`FIELD_BG`, `FIELD_FG`), in template order.
pub const FIELDS: usize = 7;

// ---- off the engine thread -------------------------------------------------

/// The Theme as a value, for code that runs off the engine thread (where `theme()` and `tokens()`
/// panic): the tokens and the appearance they resolve to. Cheap to clone (`Arc`), `Send + Sync`.
///
/// The UI thread takes [`Palette::now`] when it starts a job and passes it in. A cache of what was
/// worked out from a Palette keeps the Palette next to it and compares with `==`: it is the same
/// Tokens (pointer identity, not their contents) and the same appearance, so a Theme or an
/// appearance change is a different Palette and drops the cache.
#[derive(Clone, Debug)]
pub struct Palette {
    tokens: Arc<Tokens>,
    dark: bool,
}

impl PartialEq for Palette {
    fn eq(&self, other: &Self) -> bool {
        self.dark == other.dark && Arc::ptr_eq(&self.tokens, &other.tokens)
    }
}

impl Eq for Palette {}

impl Palette {
    /// The Theme in use now (`tokens()` and `dark()`): engine thread only, subscribes.
    pub fn now() -> Self {
        Self { tokens: tokens(), dark: nsh_core::element::dark() }
    }

    /// The Palette of one Zed theme, with no engine (tests): its own `dark` flag picks the half.
    pub fn of(t: &Zed) -> Self {
        Self::of_pair(t, t)
    }

    /// The Palette of a Theme family (light, dark), with no engine: the appearance is the dark
    /// variant's own flag (pass the same Theme twice and a dark Theme reads its colors, a light one too).
    pub fn of_pair(light: &Zed, dark: &Zed) -> Self {
        Self { tokens: Arc::new(to_tokens(light, dark)), dark: dark.dark }
    }

    /// The Palette of a Theme family's default variants (both halves), reading `dark`'s half when `dark`;
    /// no engine (tests of the built-in files).
    pub fn of_family(f: &crate::themes::Family, dark: bool) -> Self {
        Self { tokens: Arc::new(f.default_tokens()), dark }
    }

    /// The same colors read in the other appearance (tests of light and dark with one Theme family).
    pub fn with_dark(&self, dark: bool) -> Self {
        Self { tokens: self.tokens.clone(), dark }
    }

    /// Whether a Theme has landed in these Tokens (before it, every color is magenta).
    pub fn has_theme(&self) -> bool {
        self.tokens.color(PROBE).is_some()
    }

    /// The Theme in use is dark (the Highlight Palette tone).
    pub fn is_dark(&self) -> bool {
        self.dark
    }

    /// The Highlight Palette's tone for this Theme.
    pub fn tone(&self) -> log_core::palette::Tone {
        if self.dark { log_core::palette::Tone::Dark } else { log_core::palette::Tone::Light }
    }

    /// `0xRRGGBB` of an `AdaptiveColor` in this appearance.
    pub fn resolve(&self, c: AdaptiveColor) -> u32 {
        u32::from(Rgba::from(if self.dark { c.dark } else { c.light })) >> 8
    }

    /// The color named `name` as `0xRRGGBB` (`backdrop*`: `0xRRGGBBAA`), in this appearance. A name no Theme
    /// sets is a `debug_assert` failure in debug builds and `0xFF00FF` in release.
    pub fn color(&self, name: &str) -> u32 {
        match self.tokens.color(name) {
            Some(c) if name.starts_with("backdrop") => u32::from(Rgba::from(if self.dark { c.dark } else { c.light })),
            Some(c) => self.resolve(c),
            None => {
                debug_assert!(self.tokens.color(PROBE).is_none(), "no color token {name:?} (a name no Theme sets)");
                0xFF00FF
            }
        }
    }

    /// The color named `name` as an `AdaptiveColor`, for the pure blends of `colors.rs`.
    pub fn adaptive(&self, name: &str) -> AdaptiveColor {
        self.tokens.color(name).unwrap_or_else(|| {
            debug_assert!(self.tokens.color(PROBE).is_none(), "no color token {name:?} (a name no Theme sets)");
            AdaptiveColor::rgb(0xFF00FF, 0xFF00FF)
        })
    }

    /// `ansi-i` of the Terminal.
    pub fn ansi(&self, i: usize) -> u32 {
        self.color(&format!("ansi-{i}"))
    }
    pub fn ansi_bg(&self, i: usize) -> u32 {
        self.color(&format!("ansi-bg-{i}"))
    }
    pub fn field_bg(&self, i: usize) -> u32 {
        self.color(&format!("field-bg-{i}"))
    }
    pub fn field_fg(&self, i: usize) -> u32 {
        self.color(&format!("field-fg-{i}"))
    }
}

/// One method per app color the off-thread code reads: `palette.fg()` is `color("foreground")`.
macro_rules! named {
    ($($m:ident => $t:literal),* $(,)?) => {
        impl Palette {
            $(pub fn $m(&self) -> u32 { self.color($t) })*
        }
        /// The token each named method of [`Palette`] reads (a test checks they are all set).
        #[cfg(test)]
        const NAMED: &[&str] = &[$($t),*];
    };
}
named! {
    bg => "background", fg => "foreground", fg2 => "fg-2", chrome => "muted", muted => "muted-foreground",
    accent => "primary", error => "destructive", line_soft => "line-soft", cell_line => "cell-line",
    faint => "faint", ghost => "ghost", warn => "warn", warn_dot => "warn-dot", warn_text => "warn-text",
    ruler => "ruler", ruler_match => "ruler-match", scroll_thumb => "scroll-thumb", source => "source",
    console => "console", find => "find", placeholder => "placeholder",
    lv_error => "lv-error", lv_warn => "lv-warn", lv_info => "lv-info", lv_debug => "lv-debug",
    syn_text => "syn-text", syn_time => "syn-time", syn_key => "syn-key", syn_number => "syn-number",
    syn_string => "syn-string", syn_ident => "syn-ident", syn_module => "syn-module", syn_stack => "syn-stack",
    syn_caused => "syn-caused",
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every name a read looks up exists in what `to_tokens` sets: the first name of each field
    /// (`theme().color("..")` for the app's own, `theme().x` for shadcn's) and every shadcn name `theme()` has a field for.
    #[test]
    fn every_name_a_read_uses_is_set() {
        let all = all_names();
        for f in NAMES {
            let first = names_of(f).remove(0);
            assert!(all.contains(&first), "{f}: first name {first:?} is not set by to_tokens");
        }
        for n in SHADCN {
            assert!(all.iter().any(|a| a == n), "shadcn name {n:?} is not set by to_tokens");
        }
        // The indexed names `theme().color(&format!("field-bg-{i}"))` builds.
        for i in 0..FIELDS {
            for p in ["field-bg", "field-fg"] {
                assert!(all.contains(&format!("{p}-{i}")));
            }
        }
        for i in 0..16 {
            assert!(all.contains(&format!("ansi-{i}")) && all.contains(&format!("ansi-bg-{i}")));
        }
        // `theme().selection()` reads `selection`.
        assert!(all.iter().any(|a| a == "selection"));
    }

    /// Every named method of `Palette` reads a token `to_tokens` sets, and the halves resolve by the flag.
    #[test]
    fn palette_names_are_set() {
        let all = all_names();
        for n in NAMED {
            assert!(all.iter().any(|a| a == n), "Palette method reads {n:?}, which no Theme sets");
        }
        let l = &log_core::zed_theme::LOG_NSH_LIGHT;
        let p = Palette::of(l);
        assert_eq!(p.bg(), l.BG);
        assert_eq!(p.ansi(1), l.ANSI[1]);
    }

    /// A typo in a color name read through `theme().color("..")` would panic only when that code runs:
    /// every string literal given to `.color(..)` in `src` is a token `to_tokens` sets (and so is the
    /// prefix of every `.color(&format!("prefix-{..}"))`).
    #[test]
    fn every_color_literal_in_src_is_a_token() {
        fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    files(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        let mut all_files = Vec::new();
        files(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all_files);
        let all = all_names();
        let (mut seen, mut bad) = (0, Vec::new());
        for f in all_files.into_iter().filter(|f| !f.ends_with("tokens.rs")) {
            let text = std::fs::read_to_string(&f).unwrap();
            for (at, _) in text.match_indices(".color(") {
                let rest = &text[at + ".color(".len()..];
                let (lit, indexed) = if let Some(r) = rest.strip_prefix("&format!(\"") {
                    (r.split('"').next().unwrap_or(""), true)
                } else if let Some(r) = rest.strip_prefix('"') {
                    (r.split('"').next().unwrap_or(""), false)
                } else {
                    continue;
                };
                seen += 1;
                let name = if indexed { lit.split("-{").next().unwrap_or("").to_string() + "-0" } else { lit.to_string() };
                if !all.contains(&name) {
                    bad.push(format!("{}: {lit:?}", f.display()));
                }
            }
        }
        assert!(seen > 100, "the scan found only {seen} color literals: did the pattern change?");
        assert!(bad.is_empty(), "not tokens: {bad:?}");
    }
}
