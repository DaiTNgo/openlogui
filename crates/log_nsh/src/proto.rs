//! THROWAWAY prototype of `.scratch/tailwind-builders/issues/03` (colors as
//! nsh-core `Tokens`). Nothing here is meant to be merged.
//!
//! Three modes, chosen before the app starts ([`set_mode`]):
//! - `Pal`: today. The slice (Tab bar, Parsed View rows) reads `pal::X.get()`,
//!   a Theme change is `pal::apply` + a `generation` bump (root rebuilds).
//! - `Step1`: the slice reads `tokens().color("X")` at build time; a Theme
//!   change is `set_tokens(..)`; the window root rebuilds because it reads `tokens()`.
//! - `Step2`: as Step1, and the Parsed View's rows' ground is a reactive
//!   closure (`.bg(move || rgb(tk("X")))`); the root does NOT rebuild, so only
//!   what read a token through a closure repaints.
//!
//! `pal::apply` still runs in every mode (the rest of the app still reads
//! `pal`); the cost of its ~90 atomic stores is measured on its own.

use crate::kit::pal;
use log_core::zed_theme::Tokens as Zed;
use nsh_core::color::{Rgba, rgb, rgba};
use nsh_core::prelude::*;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Pal = 0,
    Step1 = 1,
    Step2 = 2,
}

static MODE: AtomicU8 = AtomicU8::new(0);

pub fn set_mode(m: Mode) {
    MODE.store(m as u8, Relaxed);
}

pub fn mode() -> Mode {
    match MODE.load(Relaxed) {
        1 => Mode::Step1,
        2 => Mode::Step2,
        _ => Mode::Pal,
    }
}

/// A copy of the tokens taken on the UI thread by [`apply`]: what an off-thread reader may read (`tokens()` panics there).
static SNAP: std::sync::RwLock<Option<std::sync::Arc<Tokens>>> = std::sync::RwLock::new(None);

fn hex(c: AdaptiveColor) -> u32 {
    u32::from(Rgba::from(c.light)) >> 8
}

/// `pal::X.get()` in `Pal` mode, else the snapshot of the tokens (any thread, no subscription).
pub(crate) fn get(name: &'static str, p: &pal::Token) -> u32 {
    match mode() {
        Mode::Pal => p.get(),
        _ => SNAP.read().unwrap().as_ref().and_then(|t| t.color(name)).map_or_else(|| p.get(), hex),
    }
}

/// The reactive read (`tokens()`: subscribes; engine thread only), for closures.
pub(crate) fn get_reactive(name: &'static str, p: &pal::Token) -> u32 {
    tokens().color(name).map_or_else(|| p.get(), hex)
}

/// `tokens().color(name)` as `0xRRGGBB` (the light value; light = dark).
pub fn tk(name: &str) -> u32 {
    resolve(&tokens(), name)
}

/// Same, from a `Tokens` (no engine needed).
pub fn resolve(t: &Tokens, name: &str) -> u32 {
    let c = t.color(name).unwrap_or_else(|| panic!("no token {name}"));
    u32::from(Rgba::from(c.light)) >> 8
}

/// `pal::X.get()` of the slice, as `c!(X)`.
macro_rules! c {
    ($n:ident) => {
        $crate::proto::get(stringify!($n), &$crate::kit::pal::$n)
    };
}
pub(crate) use c;

macro_rules! fill {
    ($($name:ident = $v:expr),* $(,)?) => {
        /// The Zed theme's colors as nsh `Tokens`, under the app's own names; light = dark.
        pub fn to_tokens(z: &Zed) -> Tokens {
            let mut t = Tokens::default();
            $(
                let name = stringify!($name);
                if name.starts_with("BACKDROP") {
                    t.set_color(name, AdaptiveColor::new(rgba(z.$name).to_hsla(), rgba(z.$name).to_hsla()));
                } else {
                    t.set_color(name, AdaptiveColor::rgb(z.$name, z.$name));
                }
            )*
            for (i, v) in z.ANSI.iter().enumerate() {
                t.set_color(&format!("ANSI{i}"), AdaptiveColor::rgb(*v, *v));
            }
            for (i, v) in z.ANSI_BG.iter().enumerate() {
                t.set_color(&format!("ANSI_BG{i}"), AdaptiveColor::rgb(*v, *v));
            }
            for (i, v) in z.FIELD_BG.iter().enumerate() {
                t.set_color(&format!("FIELD_BG{i}"), AdaptiveColor::rgb(*v, *v));
            }
            for (i, v) in z.FIELD_FG.iter().enumerate() {
                t.set_color(&format!("FIELD_FG{i}"), AdaptiveColor::rgb(*v, *v));
            }
            t.set_number("dark", if z.dark { 1.0 } else { 0.0 });
            t
        }
        /// Every color token name of the app (the `&'static str` list a typo-proof API would need).
        pub const NAMES: &[&str] = &[$(stringify!($name)),*];
    };
}
log_core::for_each_color_token!(fill);

/// The Theme in use is dark, from the tokens.
pub fn is_dark_from_tokens() -> bool {
    tokens().number("dark").unwrap_or(0.0) > 0.5
}

/// A Theme change in the mode in use (called on the engine thread, from `theme_ui::show`).
/// Returns true when the caller must bump `generation` (the `Pal` way).
pub(crate) fn apply(z: &Zed) -> bool {
    pal::apply(z);
    match mode() {
        Mode::Pal => true,
        _ => {
            let t = to_tokens(z);
            *SNAP.write().unwrap() = Some(std::sync::Arc::new(t.clone()));
            set_tokens(t);
            false
        }
    }
}

/// The row's ground: static in `Pal` / `Step1`, a closure on the token in `Step2`.
pub(crate) fn row_bg(row: View, selected: bool) -> View {
    let (name, p): (&'static str, &'static pal::Token) = if selected { ("SELECTED", &pal::SELECTED) } else { ("BG", &pal::BG) };
    match mode() {
        Mode::Step2 => row.bg(move || rgb(get_reactive(name, p))),
        _ => row.bg(rgb(if selected { c!(SELECTED) } else { c!(BG) })),
    }
}

/// A text colored from a token: static, or a closure in `Step2`.
pub(crate) fn fg(t: Text, name: &'static str, p: &'static pal::Token) -> Text {
    match mode() {
        Mode::Step2 => t.text_color(move || rgb(get_reactive(name, p))),
        _ => t.text_color(rgb(get(name, p))),
    }
}

// ---- the synthetic Main View: N whole rows, no virtual list ----------------

/// One row as `parsed_row` makes it: a ground with a hover ground, a gutter
/// and six text cells each with a color.
fn syn_row(i: usize) -> View {
    let sel = i % 97 == 0;
    let hov = if sel { pal::hovered(c!(SELECTED)) } else { pal::hovered(c!(BG)) };
    let mut row = row_bg(view().h(px(26.0)).flex_row().items_center(), sel).hover(move |s| s.bg(rgb(hov)));
    if i == 0 {
        row = row.test_id("syn-row-0");
    }
    row = row.child(view().w(px(8.0)).h(px(26.0)).bg(rgb(if i % 50 == 0 { c!(ERROR) } else { c!(LINE_FAINT) })));
    let cells: [(&'static str, &'static pal::Token); 6] =
        [("MUTED", &pal::MUTED), ("LV_INFO", &pal::LV_INFO), ("SYN_MODULE", &pal::SYN_MODULE), ("FG2", &pal::FG2), ("FG2", &pal::FG2), ("FG", &pal::FG)];
    for (k, (name, p)) in cells.into_iter().enumerate() {
        row = row.child(fg(text(format!("cell {i}:{k}")).w(px(120.0)), name, p));
    }
    row
}

/// `N` rows (env `LOG_NSH_PROTO_ROWS`, 10000), a button that switches theme
/// (`id:syn-next`), and a count of built rows.
#[component]
pub fn ProtoRows() -> impl IntoElement {
    use log_core::zed_theme::Catalog;
    let n: usize = std::env::var("LOG_NSH_PROTO_ROWS").ok().and_then(|v| v.parse().ok()).unwrap_or(10_000);
    let catalog = std::sync::Arc::new(Catalog::load(None));
    let generation = signal(0u64);
    let at = signal(0usize);
    {
        let z = &catalog.themes[0].tokens;
        if apply(z) {
            generation.update(|g| *g += 1);
        }
    }
    let rows = move || {
        let mut v = view().flex_col().size_full();
        for i in 0..n {
            v = v.child(syn_row(i));
        }
        v
    };
    let content = move || {
        let next = {
            let catalog = catalog.clone();
            move || {
                let i = (at.get_untracked() + 1) % 6.min(catalog.themes.len());
                at.set(i);
                if apply(&catalog.themes[i].tokens) {
                    generation.update(|g| *g += 1);
                }
            }
        };
        view()
            .size_full()
            .child(view().h(px(10.0)).w(px(40.0)).test_id("syn-next").on_press(next))
            .child(dynamic(move || {
                generation.get();
                if mode() == Mode::Step1 {
                    tokens();
                }
                untracked(rows)
            }))
    };
    nsh_core::element::desktop::window().id("main").content(content)
}
