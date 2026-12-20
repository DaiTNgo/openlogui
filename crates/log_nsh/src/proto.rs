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
    /// Tokens set, rows static, the root does not rebuild (control: nothing should update).
    Static = 3,
    /// As Step2 but one shared `Memo<AdaptiveColor>` per token name, `.bg(memo)`.
    Memo = 4,
    /// As Step2 on the ground of the first `BOUND` rows only, no rebuild.
    Bound = 5,
}

static BOUND: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// Every theme applies as theme 0 (identical colors), whatever is picked.
static IDENT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_bound(n: usize) {
    BOUND.store(n, Relaxed);
}

pub fn set_ident(on: bool) {
    IDENT.store(on, Relaxed);
}


static MODE: AtomicU8 = AtomicU8::new(0);

pub fn set_mode(m: Mode) {
    MODE.store(m as u8, Relaxed);
}

pub fn mode() -> Mode {
    match MODE.load(Relaxed) {
        1 => Mode::Step1,
        2 => Mode::Step2,
        3 => Mode::Static,
        4 => Mode::Memo,
        5 => Mode::Bound,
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
    static ZERO: std::sync::OnceLock<Zed> = std::sync::OnceLock::new();
    let z = if IDENT.load(Relaxed) { ZERO.get_or_init(|| log_core::zed_theme::Catalog::load(None).themes[0].tokens.clone()) } else { z };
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

thread_local! {
    /// One shared memo per token name (mode `Memo`).
    static MEMOS: std::cell::RefCell<std::collections::HashMap<&'static str, Memo<AdaptiveColor>>> = Default::default();
}

fn memo(name: &'static str, p: &'static pal::Token) -> Memo<AdaptiveColor> {
    MEMOS.with(|m| *m.borrow_mut().entry(name).or_insert_with(|| computed(move || tokens().color(name).unwrap_or(AdaptiveColor::rgb(p.get(), p.get())))))
}

pub(crate) fn row_bg(row: View, selected: bool) -> View {
    row_bg_i(row, selected, 0)
}

/// The row's ground (row `i`): static, or reactive by the mode.
pub(crate) fn row_bg_i(row: View, selected: bool, i: usize) -> View {
    let (name, p): (&'static str, &'static pal::Token) = if selected { ("SELECTED", &pal::SELECTED) } else { ("BG", &pal::BG) };
    match mode() {
        Mode::Step2 => row.bg(move || rgb(get_reactive(name, p))),
        Mode::Memo => row.bg(memo(name, p)),
        Mode::Bound if i < BOUND.load(Relaxed) => row.bg(move || rgb(get_reactive(name, p))),
        _ => row.bg(rgb(get(name, p))),
    }
}

/// A text colored from a token: static, or reactive by the mode.
pub(crate) fn fg(t: Text, name: &'static str, p: &'static pal::Token) -> Text {
    match mode() {
        Mode::Step2 => t.text_color(move || rgb(get_reactive(name, p))),
        Mode::Memo => t.text_color(memo(name, p)),
        _ => t.text_color(rgb(get(name, p))),
    }
}

// ---- the synthetic Main View: N whole rows, no virtual list ----------------

/// One row as `parsed_row` makes it: a ground with a hover ground, a gutter
/// and six text cells each with a color.
fn syn_row(i: usize) -> View {
    let sel = i % 97 == 0;
    let hov = if sel { pal::hovered(c!(SELECTED)) } else { pal::hovered(c!(BG)) };
    let mut row = row_bg_i(view().h(px(26.0)).flex_row().items_center(), sel, i).hover(move |s| s.bg(rgb(hov)));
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
    MEMOS.with(|m| m.borrow_mut().clear());
    let catalog2 = catalog.clone();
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
        let cat2 = catalog2.clone();
        let bump = move || generation.update(|g| *g += 1);
        let same = {
            let cat = catalog2.clone();
            move || {
                if apply(&cat.themes[0].tokens) {
                    generation.update(|g| *g += 1);
                }
            }
        };
        let one = {
            let flip = signal(false);
            move || {
                flip.update(|f| *f = !*f);
                let mut z = cat2.themes[0].tokens.clone();
                if flip.get_untracked() {
                    z.SELECTED = 0x123456;
                }
                if apply(&z) {
                    generation.update(|g| *g += 1);
                }
            }
        };
        view()
            .size_full()
            .child(view().flex_none().h(px(10.0)).w(px(40.0)).test_id("syn-next").on_press(next))
            .child(view().flex_none().h(px(10.0)).w(px(40.0)).test_id("syn-bump").on_press(bump))
            .child(view().flex_none().h(px(10.0)).w(px(40.0)).test_id("syn-same").on_press(same))
            .child(view().flex_none().h(px(10.0)).w(px(40.0)).test_id("syn-one").on_press(one))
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

// ---- ticket 21 verification: does the appearance reach what reads it? -------

pub static APPEARANCE_BUILDS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Three probes of the appearance: a static `AdaptiveColor` ground, a closure reading `dark()`, and a
/// `dynamic` that reads `tokens()` and `dark()` and counts its builds. Buttons: force dark / light / system,
/// and `set_tokens` of a changed token (to check one rebuild, not two, when both happen).
#[component]
pub fn ProtoAppearance() -> impl IntoElement {
    use nsh_core::element::{dark, set_color_scheme};
    use nsh_core::platform::Appearance;
    let content = move || {
        view()
            .size_full()
            .child(view().flex_none().h(px(20.0)).w(px(40.0)).test_id("adaptive").bg(AdaptiveColor::rgb(0xFFFFFF, 0x000000)))
            .child(view().flex_none().h(px(20.0)).w(px(40.0)).test_id("reactive").bg(move || if dark() { rgb(0x000001) } else { rgb(0xFFFFFE) }))
            .child(dynamic(move || {
                tokens();
                let d = dark();
                APPEARANCE_BUILDS.fetch_add(1, Relaxed);
                untracked(move || view().flex_none().h(px(20.0)).w(px(40.0)).test_id("rebuilt").bg(rgb(if d { 0x111111 } else { 0xEEEEEE })))
            }))
            .child(view().flex_none().h(px(10.0)).w(px(40.0)).test_id("force-dark").on_press(|| set_color_scheme(Appearance::Dark)))
            .child(view().flex_none().h(px(10.0)).w(px(40.0)).test_id("force-light").on_press(|| set_color_scheme(Appearance::Light)))
            .child(view().flex_none().h(px(10.0)).w(px(40.0)).test_id("force-system").on_press(|| set_color_scheme(Appearance::System)))
            .child(view().flex_none().h(px(10.0)).w(px(40.0)).test_id("tokens-change").on_press(|| {
                let mut t = Tokens::default();
                t.set_color("X", AdaptiveColor::rgb(0x123456, 0x654321));
                set_tokens(t);
            }))
    };
    nsh_core::element::desktop::window().id("main").content(content)
}
