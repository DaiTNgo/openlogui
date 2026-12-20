//! The Theme's colors as nsh-core [`Tokens`] (tickets 14 and 20 of
//! `.scratch/tailwind-builders`): the one color store that replaces
//! `pal::X.get()` (kit.rs) and `ThemeState::generation`.
//!
//! - [`to_tokens`] turns two `log_core::zed_theme::Tokens` (light, dark) into nsh
//!   `Tokens`, each color an `AdaptiveColor::rgb(light, dark)` under the names of
//!   ticket 20: shadcn's where the meaning is the same (`background`, `primary`,
//!   `border`, ...), a lowercase kebab-case app name for the rest (`primary-soft`,
//!   `syn-key`, `lv-error`, `ansi-0`). Until ticket 21 lands callers pass the same
//!   Theme twice.
//! - [`apply`] (UI thread) writes a snapshot, then `set_tokens`. [`color`] reads the
//!   snapshot from any thread; [`color_reactive`] reads `tokens()` and `dark()` and
//!   subscribes, for closures on the engine thread.
//! - `c!(ACCENT)` is the typed read: an unknown app name does not compile.
//!
//! A name missing from the tokens (before the first [`apply`]): a [`Name`] falls back
//! to its `pal` value, so the first build does not panic. A bad `&str` name is a
//! `debug_assert` failure and magenta. After ticket 18 (no `pal`) the fallback goes
//! and a missing name must fail loudly.

use crate::kit::pal;
use log_core::zed_theme::Tokens as Zed;
use nsh_core::color::{Rgba, rgba};
use nsh_core::prelude::*;
use std::sync::{Arc, OnceLock, RwLock};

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
        /// An app color by its Rust name (`zed_theme::Tokens` field). `c!(NAME)` reads one;
        /// a name that is not here does not compile.
        #[allow(non_camel_case_types)]
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Name { $($name),* }

        impl Name {
            /// Every name, in declaration order.
            pub const ALL: &'static [Name] = &[$(Name::$name),*];
            /// The Rust field name (`"ACCENT"`).
            pub const fn field(self) -> &'static str {
                match self { $(Name::$name => stringify!($name)),* }
            }
            /// What `pal` holds for it (the fallback before the first [`apply`]).
            fn pal(self) -> u32 {
                match self { $(Name::$name => pal::$name.get()),* }
            }
        }

        /// The Rust field name of every app color token (`BACKDROP` and `BACKDROP_STRONG` included);
        /// the arrays (`ANSI`, `ANSI_BG`, `FIELD_BG`, `FIELD_FG`) are not here, see [`all_names`].
        pub const NAMES: &[&str] = &[$(stringify!($name)),*];

        /// The nsh Tokens of two Zed themes (light, dark).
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
            t.set_number("dark", if dark.dark { 1.0 } else { 0.0 });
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
    for i in 0..7 {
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
    for i in 0..7 {
        v.push(format!("field-bg-{i}"));
        v.push(format!("field-fg-{i}"));
    }
    v.extend((1..=5).map(|n| format!("chart-{n}")));
    v.sort();
    v.dedup();
    v
}

/// The first token name of `n` (what a read looks up), cached.
fn canonical(n: Name) -> &'static str {
    static CANON: OnceLock<Vec<&'static str>> = OnceLock::new();
    CANON.get_or_init(|| Name::ALL.iter().map(|n| &*Box::leak(names_of(n.field()).remove(0).into_boxed_str())).collect())[n as usize]
}

/// What names a token: a [`Name`] (typed) or a `&str` (a token name, kebab-case or shadcn's).
pub trait Key {
    fn token(&self) -> &str;
    /// The value `pal` holds, where the key has one (before the first [`apply`]).
    fn fallback(&self) -> Option<u32>;
}

impl Key for Name {
    fn token(&self) -> &str {
        canonical(*self)
    }
    fn fallback(&self) -> Option<u32> {
        Some(self.pal())
    }
}

impl Key for &str {
    fn token(&self) -> &str {
        self
    }
    fn fallback(&self) -> Option<u32> {
        None
    }
}

// ---- the snapshot ----------------------------------------------------------

/// What an off-thread reader may read (`tokens()` and `nsh_base::theme()` panic off the engine thread).
struct Snap {
    tokens: Arc<Tokens>,
    /// The appearance the colors resolve to.
    dark: bool,
}

static SNAP: RwLock<Option<Arc<Snap>>> = RwLock::new(None);

fn snap() -> Option<Arc<Snap>> {
    SNAP.read().unwrap().clone()
}

/// Shows the Theme: writes the snapshot, then `set_tokens` (the window root reads `tokens()`, so it rebuilds).
/// UI (engine) thread. Pass the same Theme twice until ticket 21 gives a light and a dark variant.
pub fn apply(light: &Zed, dark: &Zed) {
    let t = Arc::new(to_tokens(light, dark));
    *SNAP.write().unwrap() = Some(Arc::new(Snap { tokens: t.clone(), dark: nsh_core::element::dark() }));
    set_tokens((*t).clone());
}

/// [`apply`] without the engine (ticket 19): fills the snapshot only and never calls `set_tokens`,
/// `tokens()` or `nsh_base::theme()`, so unit tests and integration tests with no engine can read
/// `c!(NAME)`, [`color`], [`ansi`] and [`is_dark`]. Nothing is rebuilt, there is no window.
///
/// The appearance the colors resolve to is the dark variant's own flag (`dark.dark`), since
/// `element::dark()` needs the engine thread: pass the same Theme twice and a dark Theme reads its
/// colors, a light one reads them too (the halves are equal). A later [`track`] does not run
/// without an engine, so the flag stays as set here until the next call.
///
/// What `c!` returns when nothing was applied (no [`apply`], no `apply_snapshot_only`):
/// a [`Name`] (`c!(BG)`) falls back to its `pal` value (until ticket 18 removes `pal`); a `&str`
/// name is a `debug_assert` failure in debug builds and `0xFF00FF` (magenta) in release. After the
/// first call a missing `&str` name behaves the same way.
///
/// The snapshot is one process-wide store: tests in one binary run on parallel threads, so a test
/// that applies a Theme and then reads must serialize with the others (a shared `Mutex`).
pub fn apply_snapshot_only(light: &Zed, dark: &Zed) {
    let t = Arc::new(to_tokens(light, dark));
    *SNAP.write().unwrap() = Some(Arc::new(Snap { tokens: t, dark: dark.dark }));
}

/// Reads `tokens()` and `dark()` (subscribing) and keeps the snapshot's appearance in step with `dark()`.
/// The window root calls it in its `dynamic`, so an appearance flip rebuilds the window and updates the snapshot.
pub fn track() {
    let _ = tokens();
    let dark = nsh_core::element::dark();
    let mut s = SNAP.write().unwrap();
    if let Some(cur) = s.as_ref().filter(|c| c.dark != dark) {
        *s = Some(Arc::new(Snap { tokens: cur.tokens.clone(), dark }));
    }
}

// ---- reads -----------------------------------------------------------------

/// `0xRRGGBB` (`backdrop*`: `0xRRGGBBAA`) of `c` in the appearance `dark`.
fn resolve(c: AdaptiveColor, dark: bool, alpha: bool) -> u32 {
    let v = u32::from(Rgba::from(if dark { c.dark } else { c.light }));
    if alpha { v } else { v >> 8 }
}

fn missing(k: &impl Key) -> u32 {
    k.fallback().unwrap_or_else(|| {
        debug_assert!(false, "no color token {:?}", k.token());
        0xFF00FF
    })
}

/// The color `0xRRGGBB` (`BACKDROP*`: `0xRRGGBBAA`) in the appearance now, from the snapshot:
/// any thread, no subscription. Build-time reads use this.
pub fn color(k: impl Key) -> u32 {
    let alpha = k.token().starts_with("backdrop");
    snap().and_then(|s| s.tokens.color(k.token()).map(|c| resolve(c, s.dark, alpha))).unwrap_or_else(|| missing(&k))
}

/// [`color`] read through `tokens()` and `dark()`: subscribes, engine thread only. For closures (`.bg(move || rgb(cr!(BG)))`).
pub fn color_reactive(k: impl Key) -> u32 {
    let alpha = k.token().starts_with("backdrop");
    let dark = nsh_core::element::dark();
    tokens().color(k.token()).map(|c| resolve(c, dark, alpha)).unwrap_or_else(|| missing(&k))
}

/// The array colors (`ansi-i`, `ansi-bg-i`, `field-bg-i`, `field-fg-i`) read the snapshot, and fall back to the
/// `pal` value when there is no snapshot or no such token: the Terminal factory builds at App start, before the
/// first [`apply`]. Ticket 18 removes `pal` and this fallback with it.
fn array(name: String, pal_value: impl FnOnce() -> u32) -> u32 {
    snap().and_then(|s| s.tokens.color(&name).map(|c| resolve(c, s.dark, false))).unwrap_or_else(pal_value)
}

/// `ANSI[i]` of the Terminal.
pub fn ansi(i: usize) -> u32 {
    array(format!("ansi-{i}"), || pal::ANSI[i].get())
}
pub fn ansi_bg(i: usize) -> u32 {
    array(format!("ansi-bg-{i}"), || pal::ANSI_BG[i].get())
}
pub fn field_bg(i: usize) -> u32 {
    array(format!("field-bg-{i}"), || pal::FIELD_BG[i].get())
}
pub fn field_fg(i: usize) -> u32 {
    array(format!("field-fg-{i}"), || pal::FIELD_FG[i].get())
}

/// The Theme in use is dark (the Highlight Palette tone), from the snapshot: any thread.
/// Before ticket 21 this is the Theme's own flag; after, `dark()`.
pub fn is_dark() -> bool {
    snap().map_or_else(pal::is_dark, |s| s.tokens.number("dark").unwrap_or(0.0) > 0.5)
}

/// `c!(ACCENT)`: [`color`] of an app name; an unknown name does not compile.
macro_rules! c {
    ($n:ident) => {
        $crate::tokens::color($crate::tokens::Name::$n)
    };
}
/// `cr!(ACCENT)`: [`color_reactive`] of an app name, for closures.
macro_rules! cr {
    ($n:ident) => {
        $crate::tokens::color_reactive($crate::tokens::Name::$n)
    };
}
pub(crate) use {c, cr};
