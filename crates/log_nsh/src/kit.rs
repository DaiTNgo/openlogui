//! The design's palette, icons and the small builders every part of the workspace uses.

use crate::file::spans_of;
use nsh_core::element::{ImageSrc, svg};
use nsh_core::prelude::*;
use std::rc::Rc;

/// The workspace palette. Every color of the UI comes from here, named for
/// what it means; the values come from the Theme in use
/// (`log_core::zed_theme`), set by [`pal::apply`]. Colors carry meaning:
/// red is for errors only, amber for warnings only, the accent blue for
/// what can be pressed or is chosen; everything else is neutral or a hue
/// that means none of those. Read a token with `pal::X`.
pub(crate) mod pal {
    use log_core::zed_theme::{LOG_NSH_LIGHT, Tokens};
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

    /// One color token: `0xRRGGBB` (`BACKDROP*`: `0xRRGGBBAA`) of the Theme in use.
    pub struct Token(AtomicU32);

    impl Token {
        pub const fn new(v: u32) -> Token {
            Token(AtomicU32::new(v))
        }
        pub fn get(&self) -> u32 {
            self.0.load(Relaxed)
        }
        fn set(&self, v: u32) {
            self.0.store(v, Relaxed)
        }
    }

    const fn tokens<const N: usize>(v: [u32; N]) -> [Token; N] {
        let mut out = [const { Token::new(0) }; N];
        let mut i = 0;
        while i < N {
            out[i] = Token::new(v[i]);
            i += 1;
        }
        out
    }

    macro_rules! def_pal {
        ($($name:ident = $v:expr),* $(,)?) => {
            $(pub static $name: Token = Token::new(LOG_NSH_LIGHT.$name);)*
            fn set_all(t: &Tokens) {
                $($name.set(t.$name);)*
            }
        };
    }
    log_core::for_each_color_token!(def_pal);

    /// The 16 ANSI colors of the Terminal (black, red, green, yellow, blue,
    /// magenta, cyan, white, then the bright ones).
    pub static ANSI: [Token; 16] = tokens(LOG_NSH_LIGHT.ANSI);
    /// The same 16 as the ground of cells.
    pub static ANSI_BG: [Token; 16] = tokens(LOG_NSH_LIGHT.ANSI_BG);
    /// The ground and the text of each field of the Log Format editor, in template order.
    pub static FIELD_BG: [Token; 7] = tokens(LOG_NSH_LIGHT.FIELD_BG);
    pub static FIELD_FG: [Token; 7] = tokens(LOG_NSH_LIGHT.FIELD_FG);

    static DARK: AtomicBool = AtomicBool::new(false);

    /// Use `t` from now on. The caller builds the windows again (`theme_ui`).
    pub fn apply(t: &Tokens) {
        set_all(t);
        for (tok, v) in ANSI.iter().zip(t.ANSI).chain(ANSI_BG.iter().zip(t.ANSI_BG)) {
            tok.set(v);
        }
        for (tok, v) in FIELD_BG.iter().zip(t.FIELD_BG).chain(FIELD_FG.iter().zip(t.FIELD_FG)) {
            tok.set(v);
        }
        DARK.store(t.dark, Relaxed);
    }

    /// The Theme in use is a dark one.
    pub fn is_dark() -> bool {
        DARK.load(Relaxed)
    }

    /// The Highlight Palette's tone for the Theme in use.
    pub fn tone() -> log_core::palette::Tone {
        if is_dark() { log_core::palette::Tone::Dark } else { log_core::palette::Tone::Light }
    }

    /// `ACCENT` at `alpha` (0..=255), for a ground laid over others.
    pub fn accent_a(alpha: u32) -> u32 {
        (ACCENT.get() << 8) | (alpha & 0xFF)
    }

    /// A fully clear ground (`0x00000000`), so callers never write `rgba(0)`.
    pub fn clear() -> nsh_core::color::Rgba {
        nsh_core::color::rgba(0)
    }

    /// `color` at `alpha` laid over whatever ground is behind it. Unlike a solid HOVER, it differs from every
    /// ground (BG, DOCK, CHROME, WELL, a selected row) by the same step, so a hover never vanishes into one.
    pub fn overlay(color: u32, alpha: f32) -> nsh_core::color::Rgba {
        nsh_core::color::rgba((color << 8) | (alpha * 255.0).round() as u32)
    }

    /// The ground under the pointer on anything that can be pressed (`HoverBg`).
    pub fn hover_overlay() -> nsh_core::color::Rgba {
        overlay(FG.get(), super::alpha::HOVER_OVERLAY)
    }

    /// The softer one, for the rows of a dense list (`HoverSoft`).
    pub fn soft_hover_overlay() -> nsh_core::color::Rgba {
        overlay(FG.get(), super::alpha::SOFT_HOVER_OVERLAY)
    }

    /// A row's ground under the pointer: its own ground a little darker
    /// (lighter on a dark Theme), so a chosen or painted row keeps its color.
    pub fn hovered(ground: u32) -> u32 {
        blend(ground, FG.get(), super::alpha::ROW_HOVER_BLEND)
    }

    /// A button's ground under the pointer when it sits on a row or tab
    /// that already shows HOVER: HOVER a step darker (lighter on a dark
    /// Theme), so the button stands out from the row around it.
    pub fn hover_in_hover() -> u32 {
        blend(HOVER.get(), FG.get(), super::alpha::HOVER_STRONG)
    }

    /// `color` laid over BG at `alpha` (0..1): a lighter ground of the same hue.
    pub fn tint(color: u32, alpha: f32) -> u32 {
        blend(BG.get(), color, alpha)
    }

    /// `over` laid on `base` at `alpha` (0..1), mixed in sRGB.
    pub fn blend(base: u32, over: u32, alpha: f32) -> u32 {
        use nsh_core::color::rgb;
        u32::from(rgb(base).blend(rgb(over).alpha(alpha))) >> 8
    }
}

/// Icon paths of the design (16×16 viewBox, stroked).
/// Every icon path of the app (16×16, stroked), one place, grouped by role.
/// A path is drawn once: two names with one path are a mistake, except the
/// pairs `registry_has_no_duplicate_paths` lists until their own pictures come.
pub(crate) mod ic {
    // ── Objects ──
    /// Stacked sheets: a Log Space.
    pub const SPACES: &str = "M5.5 2.5h8v8h-8z M2.5 5.5v8h8";
    pub const FOLDER: &str = "M2 4.5h4.2l1.5 1.6H14v6.4H2z";
    pub const FILE: &str = "M4 1.8h5.2L12 4.6v9.6H4z M9 1.8v3h3";
    pub const DEVICES: &str = "M2.5 2.5h11v4.5h-11z M2.5 9h11v4.5h-11z M5 4.75h1 M5 11.25h1";
    /// A monitor: this computer (no platform's logo).
    pub const COMPUTER: &str = "M2.5 3h11v7.5h-11z M6 13.5h4 M8 10.5v3";
    pub const STATIC: &str = "M2.5 3h11v3h-11z M3.5 6v7h9V6 M6.5 8.5h3";
    /// A four-point spark: made by an agent.
    pub const AGENT: &str = "M8 2l1.4 4.6L14 8l-4.6 1.4L8 14l-1.4-4.6L2 8l4.6-1.4z";
    /// An archive: a box with a zip seam.
    pub const ZIP: &str = "M3 2h10v12H3z M8 2v2 M8 5v2 M8 8v2";
    /// A wildcard: several files at once.
    pub const GLOB: &str = "M5.5 2.5l-1.5 11 M11.5 2.5l-1.5 11 M2.5 6h11 M2 10h11";
    /// A package: Install APK….
    pub const INSTALL: &str = "M8 1.8l5.5 2.7v7L8 14.2l-5.5-2.7v-7z M2.5 4.5L8 7.2l5.5-2.7 M8 7.2v7";
    /// A bug: Take bug report.
    pub const BUG: &str = "M5.5 5.5a2.5 2.5 0 0 1 5 0v4.5a2.5 2.5 0 0 1-5 0z M5.5 7.5h-3 M10.5 7.5h3 M5.5 10.5L3 12 M10.5 10.5L13 12 M6 3.2L4.5 1.8 M10 3.2l1.5-1.4";
    /// A file with an arrow going in: drop files here.
    pub const DROP_ICON: &str = "M4 1.8h5.2L12 4.6v9.6H4z M9 1.8v3h3 M8 7.5v4.5 M6 10l2 2 2-2";

    // ── Connection kinds ──
    /// A padlock: an SSH Device (the secure shell).
    pub const SSH: &str = "M3 7.5h10v6.5H3z M5.5 7.5V5.5a2.5 2.5 0 0 1 5 0v2 M8 10v1.5";
    pub const ADB: &str = "M4.5 1.5h7v13h-7z M7 12.5h2";
    pub const SERIAL: &str = "M3 5h10v6H3z M5 5V3 M8 5V3 M11 5V3 M5 11v2 M8 11v2 M11 11v2";
    pub const TELNET: &str = "M2 3h12v10H2z M4.5 6l2 2-2 2 M8 10.5h3.5";
    /// A window with a title bar and its three dots.
    pub const BROWSER: &str = "M2 3h12v10H2z M2 6h12 M4 4.5h.01 M6 4.5h.01";

    // ── Docks, panels and views ──
    /// The Commands dock: a list with a play mark.
    pub const COMMANDS: &str = "M2.5 4h6 M2.5 8h4 M2.5 12h6 M10 6l4 2.5-4 2.5z";
    /// Three sliders: Options.
    pub const OPTIONS: &str = "M2.5 4h11 M2.5 8h11 M2.5 12h11 M5 2.5v3 M10.5 6.5v3 M7 10.5v3";
    /// A box with a search bar: the Command Palette (no key glyph, Windows too).
    pub const PALETTE: &str = "M2 2.5h12v11H2z M4 4.5h8v2.5H4z M4 9.5h5";
    /// Brackets around what stays in: the Scope panel.
    pub const SCOPE: &str = "M5 3H3v10h2 M11 3h2v10h-2 M6.5 8h3";
    pub const HIGHLIGHTS: &str = "M3 13h10 M5 10.5l5.5-7 2 1.5-5.5 7H5z";
    pub const FILTER: &str = "M2 3h12l-4.5 5.5V13l-3-1.5V8.5z";
    pub const COLUMNS: &str = "M2 3h12v10H2z M6 3v10 M10 3v10";
    pub const RIGHT_DOCK: &str = "M2 3h12v10H2z M10 3v10";
    /// A box with a right strip holding two arrows: the Device tab's Files and Transfers dock.
    pub const FILES_DOCK: &str = "M2 3h12v10H2z M10 3v10 M11.2 11V6 M10.2 7l1-1 1 1 M12.8 6v5 M11.8 10l1 1 1-1";
    /// Two panes side by side (Compare).
    pub const COMPARE: &str = "M2 3h5v10H2z M9 3h5v10H9z";
    /// The Bottom View: a window with its lower part marked.
    pub const BOTTOM_VIEW: &str = "M2 3h12v10H2z M2 9.5h12";
    /// A prompt: a Terminal.
    pub const TERMINAL: &str = "M3 4.5l3 3.5-3 3.5 M8 11.5h5";
    /// A shell in a folder: Open in Shell.
    pub const SHELL_HERE: &str = "M2 4.5h4.2l1.5 1.6H14v6.4H2z M5.5 8l1.75 1.25L5.5 10.5 M8.5 10.5h2.5";
    /// A folder joined by a link to a prompt: Files follows the Shell's folder.
    pub const FOLLOW_CWD: &str = "M2 2.5h3.5l1 1.2H10v3.8H2z M4 7.5v4.5h3 M8.5 10l2 2-2 2 M12 14h2.5";
    /// Curly braces: the pretty-printed view.
    pub const PRETTY_ICON: &str = "M5.5 3H4v3.5L2.5 8 4 9.5V13h1.5 M10.5 3H12v3.5L13.5 8 12 9.5V13h-1.5";
    /// Two panes: split the group.
    pub const SPLIT_ICON: &str = "M6.5 3.5h7v9h-7z M1.5 8h7 M5.5 5.5L8.5 8l-3 2.5";
    /// A tab leaving its group.
    pub const DOCK_ICON: &str = "M2.5 4.5h8v8h-8z M5.5 4.5V2.5h8v8h-3";
    /// A four-way move cross (it opens the Move/Split menu, it resizes nothing).
    pub const PLACE_ICON: &str = "M8 2v12 M2 8h12 M6 4l2-2 2 2 M6 12l2 2 2-2 M4 6L2 8l2 2 M12 6l2 2-2 2";
    pub const KEYBOARD: &str = "M1.5 4.5h13v7h-13z M4 7h1 M7 7h1 M10 7h1 M5 9.5h6";

    // ── Actions ──
    pub const PIN: &str = "M10 2l4 4-2.5 1L9 9.5 9.5 13 3 6.5 6.5 7 9 4.5z M5.5 10.5L2 14";
    pub const PEN: &str = "M10.5 2.5l3 3L6 13H3v-3z";
    pub const GEAR: &str = "M8 5.7a2.3 2.3 0 1 1 0 4.6a2.3 2.3 0 0 1 0-4.6z M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4";
    pub const SEARCH: &str = "M7 2.5a4.5 4.5 0 1 1 0 9a4.5 4.5 0 0 1 0-9z M10.3 10.3L14 14";
    pub const PLUS: &str = "M8 3v10 M3 8h10";
    pub const CLOSE: &str = "M3.5 3.5l9 9 M12.5 3.5l-9 9";
    pub const COPY: &str = "M5.5 5.5h7v8h-7z M3.5 10.5v-8h7";
    pub const CHECK: &str = "M3.5 8.5l3 3 6-7";
    pub const DELETE: &str = "M3 4.5h10 M6 4.5V3h4v1.5 M4.5 4.5l.7 9h5.6l.7-9";
    pub const REFRESH: &str = "M13 8a5 5 0 1 1-1.5-3.6 M13 2.5v3h-3";
    pub const NEW_FOLDER: &str = "M2 4.5h4.2l1.5 1.6H14v6.4H2z M8 7.5v3.5 M6.25 9.25h3.5";
    pub const NEW_FILE: &str = "M4 1.8h5.2L12 4.6v9.6H4z M9 1.8v3h3 M8 7.5v4.5 M5.75 9.75h4.5";
    /// Arcs and a dot: Wi-Fi.
    pub const WIFI: &str = "M2 6.5a8 8 0 0 1 12 0 M4.5 9a4.5 4.5 0 0 1 7 0 M8 12h.01";
    pub const LINK: &str = "M6.5 9.5l3-3 M7 4.5l1-1a2.5 2.5 0 0 1 3.5 3.5l-1 1 M9 11.5l-1 1a2.5 2.5 0 0 1-3.5-3.5l1-1";
    /// A tray open to the right with an arrow leaving to the side: Export…
    pub const EXPORT_ICON: &str = "M9 3H3v10h6 M6 8h8 M11.5 5.5L14 8l-2.5 2.5";
    pub const UPLOAD: &str = "M8 12V3 M4.5 6.5L8 3l3.5 3.5 M3 13.5h10";
    pub const DOWNLOAD: &str = "M8 3v9 M4.5 8.5L8 12l3.5-3.5 M3 13.5h10";
    pub const TRANSFERS: &str = "M5 13V3 M2.5 5.5L5 3l2.5 2.5 M11 3v10 M8.5 10.5L11 13l2.5-2.5";
    /// An eye: Watch (a tab that reads on while another shows).
    pub const EYE: &str = "M1.5 8s2.4-4.5 6.5-4.5S14.5 8 14.5 8s-2.4 4.5-6.5 4.5S1.5 8 1.5 8z M8 6a2 2 0 1 1 0 4a2 2 0 0 1 0-4z";
    /// A dashed file outline: Show hidden files.
    pub const HIDDEN: &str = "M4 1.8h1.6 M7.4 1.8h1.8L10.4 3 M12 5v1.4 M12 8.4v1.6 M12 12v.2h-1.2 M9 14.2H7.4 M5.6 14.2H4v-1.4 M4 11V9.4 M4 7.4V5.8 M4 4V2.8";
    /// An eye crossed out: hide this part.
    pub const HIDE: &str = "M1.5 8s2.4-4.5 6.5-4.5S14.5 8 14.5 8s-2.4 4.5-6.5 4.5S1.5 8 1.5 8z M3 13L13 3";
    pub const DOTS: &str = "M3.5 8h.01 M8 8h.01 M12.5 8h.01";
    pub const GRIP: &str = "M6 4h.01 M10 4h.01 M6 8h.01 M10 8h.01 M6 12h.01 M10 12h.01";

    // ── Navigation and state ──
    pub const UP: &str = "M8 13V3 M4 7l4-4 4 4";
    /// A chevron to the left: history Back in the Files toolbar.
    pub const NAV_BACK: &str = "M10 3L5 8l5 5";
    /// A chevron to the right: history Forward in the Files toolbar.
    pub const NAV_FORWARD: &str = "M6 3l5 5-5 5";
    pub const HOME: &str = "M2.5 7.5L8 3l5.5 4.5 M4 6.5V13h3v-3.5h2V13h3V6.5";
    pub const CHEV_DOWN: &str = "M4 6l4 4 4-4";
    pub const CHEV_RIGHT: &str = "M6 4l4 4-4 4";
    pub const CLOCK: &str = "M8 2.5a5.5 5.5 0 1 1 0 11a5.5 5.5 0 0 1 0-11z M8 5v3.2l2.2 1.4";
    /// A clock with an arrow going back round it (Search History).
    pub const HISTORY: &str = "M2.8 8a5.2 5.2 0 1 0 1.6-3.8 M2.6 2.4v2.4H5 M8 5.2v3l2 1.3";

    // ── Live strips ──
    pub const PLAY: &str = "M4 2.5l9 5.5-9 5.5z";
    pub const PAUSE: &str = "M5.5 3.5v9 M10.5 3.5v9";
    pub const CLEAR: &str = "M8 2.5a5.5 5.5 0 1 1 0 11a5.5 5.5 0 0 1 0-11z M4.1 4.1l7.8 7.8";
    /// An arrow up to a bar: the top of the held lines (older ones left, Extended, Generation, Limit).
    pub const TOP: &str = "M8 13.5v-8 M4.5 9L8 5.5l3.5 3.5 M3 2.5h10";
    /// A chevron over stacked lines: Load more (older lines above).
    pub const LOAD_MORE: &str = "M4.5 6L8 2.5 11.5 6 M3 9h10 M3 12.5h10";
    /// A dashed line cut by a gap: a Break between rows.
    pub const BREAK: &str = "M1.5 8h3 M11.5 8h3 M6.5 5.5v5 M9.5 5.5v5";
    /// A page with output lines: the Result of a command.
    pub const RESULT: &str = "M4 1.8h8v12.4H4z M6 5h4 M6 8h4 M6 11h2.5";
    /// A broken line: the connection is lost.
    pub const LOST: &str = "M2 8h4 M10 8h4 M6.5 4.5l3 7";
}

/// The data font: IBM Plex Mono, built in (`fonts`). The rest only shows if
/// registering it failed; `font::MONO_ADVANCE` is Plex Mono's advance.
pub(crate) const MONO: &str = "IBM Plex Mono, Menlo, Consolas, monospace";
/// The UI font: IBM Plex Sans, built in (`fonts`).
pub(crate) const SANS: &str = "IBM Plex Sans, system-ui";

/// The data font the user chose (Settings › Appearance › Data Font and Data
/// Font Size): the family of the log rows and of every monospace text, and
/// the size of the log rows. Process-wide, like [`pal`]: it is set when the
/// setting changes (`settings::apply`), and the windows build their content
/// again to show it.
pub(crate) mod data_font {
    use nsh_core::prelude::SharedString;
    use std::sync::RwLock;
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

    /// The size the log rows have unless the user sets one (pt).
    pub const DEFAULT_SIZE: f32 = super::font::TEXT_XS;
    /// The family the app brings (the first of [`super::MONO`]).
    pub const BUILT_IN: &str = "IBM Plex Mono";

    static SIZE: AtomicU32 = AtomicU32::new(DEFAULT_SIZE.to_bits());
    static FAMILY: RwLock<String> = RwLock::new(String::new());

    /// Use `family` (empty: the built-in one) and `size` (pt) from now on.
    pub fn apply(family: &str, size: f32) {
        SIZE.store(size.to_bits(), Relaxed);
        *FAMILY.write().unwrap_or_else(|e| e.into_inner()) = family.trim().to_string();
    }

    /// The size of the log rows, in pt.
    pub fn size() -> f32 {
        f32::from_bits(SIZE.load(Relaxed))
    }

    /// The family list monospace text is drawn with: the one the user chose,
    /// then the built-in stack, so a name that is not installed falls back.
    pub fn family() -> SharedString {
        stack(&FAMILY.read().unwrap_or_else(|e| e.into_inner()))
    }

    /// [`family`] for the name `chosen`.
    fn stack(chosen: &str) -> SharedString {
        if chosen.is_empty() || chosen.eq_ignore_ascii_case(BUILT_IN) {
            SharedString::from(super::MONO)
        } else {
            SharedString::from(format!("{chosen}, {}", super::MONO))
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_chosen_family_comes_first_and_the_built_in_stack_stays_behind_it() {
            assert_eq!(stack("").as_str(), crate::kit::MONO);
            assert_eq!(stack("ibm plex mono").as_str(), crate::kit::MONO);
            assert_eq!(stack("JetBrains Mono").as_str(), format!("JetBrains Mono, {}", crate::kit::MONO));
        }

        #[test]
        fn rows_keep_their_height_at_the_default_size_and_grow_above_it() {
            assert_eq!(row_scale(DEFAULT_SIZE), 1.0);
            assert_eq!(row_scale(8.0), 1.0);
            assert_eq!(row_scale(24.0), 2.0);
        }
    }

    /// About the width of one character of a log row, from its size: Plex
    /// Mono's advance, which other monospace fonts come near (the `+ 1`
    /// character a width leaves covers the difference).
    pub fn char_w() -> f32 {
        size() * super::font::MONO_ADVANCE
    }

    /// `size` as a multiple of the default one, never below 1: what the rows'
    /// height grows by, so a larger font keeps its room.
    pub fn row_scale(size: f32) -> f32 {
        (size / DEFAULT_SIZE).max(1.0)
    }
}

/// The family monospace text is drawn with now ([`data_font::family`]).
pub(crate) fn mono_family() -> SharedString {
    data_font::family()
}

// ----- length & alpha tokens -------------------------------------------------
// Every length, font weight and opacity of the UI comes from these, as every
// color comes from `pal`: `sp` for gaps and padding, the `rounded_*`
// builders for corners, `size` for the boxes of controls and shared bar/row heights, the
// `text_*` builders for text (`font` keeps glyph metrics), `alpha` for opacities
// and blend ratios. All lengths are in points.
//
// Scale fold decisions (ticket 01):
// - Corner radii are the nsh-core builders (`rounded_xs/sm/md/lg/full`): buttons,
//   chips and rows `rounded_md`; dialogs, cards and menus `rounded_lg`; pills,
//   circular badges and switch tracks `rounded_full`.
// - Gaps and padding are the nsh-core step builders (`gap_1p5()`, `px_2()`,
//   `mt_0p5()`, ...: 4 pt steps). `sp` keeps only the steps that computed
//   geometry (constants and sums) and the few lengths with no builder
//   (`content_padding_*`, overlay offsets) still read.
// - Text sizes are the nsh-core presets: `text_xs()` for UI text, captions and
//   counts, `text_sm()` for titles and Search text, `text_lg()` for page headings.

/// Spacing steps still read by computed geometry (constants, sums) and by
/// lengths with no step builder (`content_padding_*`, overlay offsets).
/// Everything else uses the builders (`gap_1p5()`, `px_2()`, ...).
pub(crate) mod sp {
    pub const XXS: f32 = 2.0;
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 6.0;
    pub const MD: f32 = 8.0;
    pub const LG: f32 = 10.0;
    pub const XL: f32 = 12.0;
    pub const XL2: f32 = 14.0;
    pub const XXL: f32 = 16.0;
}

/// The boxes of controls and shared bar/row heights that must agree across parts.
#[allow(dead_code)]
pub(crate) mod size {
    /// Status and tab indicator dot.
    pub const DOT: f32 = 7.0;
    /// Compact chevrons and close glyphs.
    pub const ICON_XS: f32 = 10.0;
    /// Small inline icons.
    pub const ICON_SM: f32 = 12.0;
    /// An icon's square.
    pub const ICON: f32 = 14.0;
    /// Header and empty-state icons.
    pub const ICON_LG: f32 = 16.0;
    /// The empty edge inside an `ICON` box before its stroke begins (the
    /// 16-unit paths start about 2.5 units in, less half the stroke). Taken
    /// off where an icon must line up with text or a box edge.
    pub const ICON_BEARING: f32 = 1.5;
    /// Scrollbar track thickness (and horizontal scrollbar room under rows).
    pub const SCROLL_TRACK: f32 = 12.0;
    /// Overview ruler width.
    pub const RULER_W: f32 = 14.0;
    /// Height of a vertical bar separator (`vsep`).
    pub const SEP_H: f32 = 14.0;
    /// Switch track width, height and thumb diameter (`switch`).
    pub const SWITCH_W: f32 = 24.0;
    pub const SWITCH_H: f32 = 14.0;
    pub const SWITCH_THUMB: f32 = 10.0;
    /// Compact pill badge and status chip height.
    pub const BADGE_H: f32 = 18.0;
    /// Compact inline icon or toggle slot.
    pub const BTN_XS: f32 = 20.0;
    /// A button inside a field, and the slot of a field's leading icon.
    pub const BTN_SM: f32 = 22.0;
    /// A button standing alone (`icon_btn`, `bar_btn`, `action_btn`).
    pub const BTN: f32 = 24.0;
    /// A list row across docks, menus and rule lists.
    pub const ROW_H: f32 = 26.0;
    /// The Column Header and the top band over the overview ruler.
    pub const COL_HEADER_H: f32 = 26.0;
    /// Status bar, dock headers and footers, target/break strips (`STATUS_H`).
    pub const SMALL_BAR_H: f32 = 28.0;
    /// A text field's height.
    pub const FIELD_H: f32 = 30.0;
    /// The inset of a field: its border to its first and last button, the
    /// same on every side (the field's height less its 1 pt borders and a
    /// `BTN_SM`, halved), so both ends of a field look alike.
    pub const FIELD_INSET: f32 = (FIELD_H - 2.0 - BTN_SM) / 2.0;
    /// The workspace tab bar.
    pub const TAB_BAR_H: f32 = 32.0;
    /// The window title bar (and Device files top alignment).
    pub const TITLE_BAR_H: f32 = 34.0;
    /// The Bottom View's tab row and each tab inside a group.
    pub const BOTTOM_ROW_H: f32 = 36.0;
    pub const BOTTOM_TAB_H: f32 = 29.0;
    /// A bar's height (the view bar).
    pub const BAR_H: f32 = 44.0;
}

/// Font facts the text builders (`text_xs()`, `text_sm()`) cannot say: widths
/// worked out from a size. No design size lives here; text is sized with the
/// builders, and log rows with the user's data font size (`data_font`).
pub(crate) mod font {
    /// The size of `text_xs()` (nsh-core gives no accessor), for widths worked out from it.
    pub const TEXT_XS: f32 = 12.0;
    /// The advance of one Plex Mono cell, as a fraction of its size (`7.3` pt at `12.0` pt).
    pub const MONO_ADVANCE: f32 = 7.3 / 12.0;
    /// The advance of one uppercase Plex Sans header cell, as a fraction of its size (`7.2` pt at `11.0` pt).
    pub const CAP_ADVANCE: f32 = 7.2 / 11.0;

    /// Advance of one cell of `text_xs()` monospace text.
    pub const MONO_CHAR_W: f32 = TEXT_XS * MONO_ADVANCE;
    /// Advance of one uppercase header cell of `text_xs()` text, for `grid.rs`.
    pub const CAP_CHAR_W: f32 = TEXT_XS * CAP_ADVANCE;
    /// One tree / JSON Pretty indent step: two cells of `text_xs()` monospace text.
    pub const TREE_INDENT: f32 = 2.0 * MONO_CHAR_W;
}

/// Opacity, tint/blend ratios and scrollbar thumb percentage tokens.
#[allow(dead_code)]
pub(crate) mod alpha {
    /// Blend ratio of `FG` over a row's own ground under the pointer (`pal::hovered`).
    pub const ROW_HOVER_BLEND: f32 = 0.045;
    /// `FG` laid over the ground under the pointer (`pal::hover_overlay`): about what the solid HOVER was on BG.
    pub const HOVER_OVERLAY: f32 = 0.11;
    /// The same for a dense list's rows (`pal::soft_hover_overlay`).
    pub const SOFT_HOVER_OVERLAY: f32 = 0.055;
    /// Stronger hover blend over colored tabs or chips.
    pub const HOVER_STRONG: f32 = 0.12;
    /// Highlight Rule row tint on a dark Theme.
    pub const ROW_PAINT_DARK: f32 = 0.20;
    /// Subtle idle affordance (e.g. shortcut rebind icon before row hover, ANSI dim).
    pub const FAINT: f32 = 0.35;
    /// Muted control opacity when clean/unchanged.
    pub const MUTED: f32 = 0.40;
    /// Search match highlight tint (`pal::tint`).
    pub const MATCH: f32 = 0.40;
    /// Dimmed Secondary/Unavailable item opacity.
    pub const DIM: f32 = 0.45;
    /// Highlight Rule row tint on a light Theme.
    pub const ROW_PAINT: f32 = 0.45;
    /// Disabled control or stale preview opacity.
    pub const DISABLED: f32 = 0.55;
    /// Current Search match highlight tint (`pal::tint`).
    pub const MATCH_CURRENT: f32 = 0.55;
    /// Switched-off rule or invalid-submit button opacity.
    pub const INACTIVE: f32 = 0.60;

    /// Standard scrollbar thumb opacity percentages (idle / hover / dragged).
    pub const THUMB_IDLE_PCT: u8 = 30;
    pub const THUMB_HOVER_PCT: u8 = 50;
    pub const THUMB_ACTIVE_PCT: u8 = 65;

    /// Overview-ruler scrollbar thumb opacity percentages (idle / border / hover / dragged).
    pub const RULER_IDLE_PCT: u8 = 20;
    pub const RULER_BORDER_PCT: u8 = 25;
    pub const RULER_HOVER_PCT: u8 = 35;
    pub const RULER_ACTIVE_PCT: u8 = 50;
}

// ----- grounds --------------------------------------------------------------

/// A fully clear ground (`rgba(0)`), for controls that paint no fill while idle or off.
pub(crate) fn no_ground() -> Rgba {
    pal::clear()
}

/// [`pal::ACCENT_SOFT`] when `on`, and [`no_ground`] when off.
pub(crate) fn soft_ground(on: bool) -> Rgba {
    if on { rgb(pal::ACCENT_SOFT.get()) } else { no_ground() }
}

// ----- small builders -------------------------------------------------------

/// A stroked icon of the design, in the element's text color.
pub(crate) fn icon(path: &'static str, size: f32) -> nsh_core::element::Svg {
    let markup = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="{path}" stroke="currentColor" fill="none" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
    );
    svg(ImageSrc::svg_markup(&markup)).w(px(size)).h(px(size)).flex_none()
}

/// The "more" mark (⋯): three filled dots, `size` points square, larger and
/// clearer than a stroked path would draw them.
pub(crate) fn more_dots(size: f32) -> nsh_core::element::Svg {
    const MARKUP: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><g fill="currentColor"><circle cx="3" cy="8" r="1.5"/><circle cx="8" cy="8" r="1.5"/><circle cx="13" cy="8" r="1.5"/></g></svg>"#;
    svg(ImageSrc::svg_markup(MARKUP)).w(px(size)).h(px(size)).flex_none()
}

pub(crate) fn mono(s: impl IntoReactive<SharedString>) -> Text {
    text(s).font_family(mono_family()).text_size(px(data_font::size())).whitespace_nowrap()
}

pub(crate) fn ui(s: impl IntoReactive<SharedString>) -> Text {
    text(s).font_family(SANS).text_xs().whitespace_nowrap()
}

/// A small caps-like caption (column headers, section headings).
pub(crate) fn cap(s: impl IntoReactive<SharedString>) -> Text {
    text(s)
        .font_family(SANS)
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(pal::MUTED.get()))
        .whitespace_nowrap()
}

/// A section caption (`text_xs()`, `FontWeight::SEMIBOLD`, `pal::MUTED`).
#[allow(dead_code)]
pub(crate) fn section_cap(title: impl IntoReactive<SharedString>) -> Text {
    cap(title)
}

/// A 1 px vertical separator of the bars.
pub(crate) fn vsep() -> View {
    view().w(px(1.0)).h(px(size::SEP_H)).mx_1p5().bg(rgb(pal::SEP.get()))
}

pub(crate) fn spacer() -> View {
    view().flex_1()
}

pub(crate) fn dot(color: u32, size: f32) -> View {
    view().w(px(size)).h(px(size)).rounded_full().bg(rgb(color)).flex_none()
}

/// The design's 24×24 icon button (`.ib`): pressed paints it accent on a soft accent ground.
pub(crate) fn icon_btn(path: &'static str, label: &'static str, id: &'static str, on: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View {
    let on = Rc::new(on);
    let (on_bg, on_fg) = (on.clone(), on);
    view()
        .w(px(size::BTN))
        .h(px(size::BTN))
        .rounded_md()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .bg(move || soft_ground(on_bg()))
        .hover_bg()
        .label(label)
        .test_id(id)
        .on_press(press)
        .child(icon(path, size::ICON).text_color(move || rgb(if on_fg() { pal::ACCENT.get() } else { pal::MUTED.get() })))
}

/// A toggle of the status bar and the dock footers: no ground while on, only
/// the icon turns accent (off it is muted); a ground shows on hover only.
pub(crate) fn bar_btn(path: &'static str, label: impl IntoReactive<SharedString>, id: &'static str, on: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View {
    view()
        .w(px(size::BTN))
        .h(px(size::BTN))
        .rounded_md()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover_bg()
        .label(label)
        .test_id(id)
        .on_press(press)
        .child(icon(path, size::ICON).text_color(move || rgb(if on() { pal::ACCENT.get() } else { pal::MUTED.get() })))
}

/// A `size`-point square checkbox: ticked, it is filled with `color` and
/// shows `mark` (an icon path) in the ground color; unticked, an empty box.
pub(crate) fn checkbox(ticked: bool, size: f32, color: u32, mark: &'static str) -> View {
    view()
        .w(px(size))
        .h(px(size))
        .flex_none()
        .rounded_sm()
        .border_1()
        .border_color(rgb(if ticked { color } else { pal::CONTROL_EDGE.get() }))
        .bg(rgb(if ticked { color } else { pal::BG.get() }))
        .items_center()
        .justify_center()
        .child(icon(mark, (size - sp::XS).max(0.0)).text_color(rgb(pal::BG.get())).opacity(if ticked { 1.0 } else { 0.0 }))
}

/// A switch of the Columns and Settings panels.
pub(crate) fn switch(on: bool) -> View {
    let thumb_on_x = size::SWITCH_W - size::SWITCH_THUMB - sp::XXS;
    view()
        .w(px(size::SWITCH_W))
        .h(px(size::SWITCH_H))
        .rounded_full()
        .bg(rgb(if on { pal::ACCENT.get() } else { pal::TRACK_OFF.get() }))
        .relative()
        .child(
            view()
                .absolute()
                .top_0p5()
                .left(px(if on { thumb_on_x } else { sp::XXS }))
                .w(px(size::SWITCH_THUMB))
                .h(px(size::SWITCH_THUMB))
                .rounded_full()
                .bg(rgb(pal::BG.get())),
        )
}

/// A color as `#rrggbb` (an `0xRRGGBB` color; any bits above them are dropped).
pub(crate) fn css_hex(color: u32) -> String {
    format!("#{:06x}", color & 0x00ff_ffff)
}

pub(crate) fn fmt_count(n: usize) -> String {
    if n >= 10_000 {
        format!("{}k", n / 1000)
    } else if n >= 1000 {
        format!("{:.1}k", n as f64 / 1000.0)
    } else {
        n.to_string()
    }
}

/// `1284902` -> `1 284 902`, as the design writes line numbers.
pub(crate) fn spaced(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// Text with Syntax Color: stretches of it in the color of their token.
pub(crate) fn colored(line: &str, size: f32) -> Text {
    let mut out = mono("").text_size(px(size)).text_color(rgb(pal::SYN_TEXT.get()));
    let mut at = 0usize;
    for s in spans_of(line) {
        if s.start > at {
            out = out.child(SharedString::from(line[at..s.start].to_string()));
        }
        out = out.child(text(SharedString::from(line[s.start..s.end].to_string())).text_color(rgb(s.color)));
        at = s.end;
    }
    if at < line.len() {
        out = out.child(SharedString::from(line[at..].to_string()));
    }
    out
}

/// Scroll bars in the manner of Zed's: no track, a thin rounded thumb laid
/// over the content's edge, faint until the pointer is on it. It shows while
/// the view scrolls (and while the pointer is on it), then fades away.
pub(crate) mod bars {
    use super::{alpha, pal, size};
    use nsh_base::{ScrollbarEntrance, ScrollbarLook, ScrollbarMode, ScrollbarMotion, ScrollbarTheme};
    use nsh_core::prelude::*;

    /// The shortest a thumb gets, so it stays easy to grab.
    pub(crate) const MIN_THUMB: f32 = 32.0;
    /// Shown while scrolling, not on hover: a hidden `hover` bar would take the
    /// clicks of the 12 pt along every list's edge (a row's buttons there).
    pub(crate) const MODE: ScrollbarMode = ScrollbarMode::Scrolling;
    /// The Main View's bars (`grid::bar`) also show while the pointer is on
    /// their edge strip, so the thumb can be grabbed without scrolling first.
    /// The cost: the hidden strip takes the pointer (the ruler, and the rows'
    /// bottom 12 pt), which is why the other lists stay on `MODE`.
    pub(crate) const MAIN_MODE: ScrollbarMode = ScrollbarMode::Hover;

    /// How the bars come and go: a quick fade in, a slower fade out.
    pub(crate) fn motion() -> ScrollbarMotion {
        let mut m = ScrollbarMotion::default();
        m.idle = 1200.0;
        m.enter = 120.0;
        m.exit = 300.0;
        m.entrance = ScrollbarEntrance::Fade;
        m
    }

    /// The thumb: a pill, faint, darker under the pointer and while dragged.
    pub(crate) fn thumb_class() -> String {
        let c = format!("#{:06X}", pal::SCROLL_THUMB.get());
        let (idle, hover, active) = (alpha::THUMB_IDLE_PCT, alpha::THUMB_HOVER_PCT, alpha::THUMB_ACTIVE_PCT);
        format!("w-full h-full rounded-full bg-[{c}]/{idle} hover:bg-[{c}]/{hover} active:bg-[{c}]/{active} transition-colors duration-150")
    }

    /// The vertical scrollbar thumb laid over the overview ruler (`grid::bar`):
    /// see-through so the error, warning and match marks stay visible beneath it.
    #[allow(dead_code)]
    pub(crate) fn ruler_thumb_class() -> String {
        let c = format!("#{:06X}", pal::SCROLL_THUMB.get());
        let (idle, border, hover, active) = (
            alpha::RULER_IDLE_PCT,
            alpha::RULER_BORDER_PCT,
            alpha::RULER_HOVER_PCT,
            alpha::RULER_ACTIVE_PCT,
        );
        format!("w-full h-full rounded-sm bg-[{c}]/{idle} border border-[{c}]/{border} hover:bg-[{c}]/{hover} active:bg-[{c}]/{active} transition-colors duration-150")
    }

    /// The track, along the right edge (vertical) or the bottom (horizontal):
    /// a `size::SCROLL_TRACK` strip whose thumb thickens under the pointer.
    pub(crate) fn track_class(vertical: bool) -> String {
        let track = size::SCROLL_TRACK as u32;
        if vertical {
            format!("absolute inset-y-0 right-0 w-[{track}px] p-1 hover:px-0.5 transition-all duration-150")
        } else {
            format!("absolute inset-x-0 bottom-0 h-[{track}px] p-1 hover:py-0.5 transition-all duration-150")
        }
    }

    fn look(vertical: bool) -> ScrollbarLook {
        let mut l = ScrollbarLook::default();
        l.class = Some(track_class(vertical).into());
        l.thumb_class = Some(thumb_class().into());
        l
    }

    /// Every scroll view and list of the app draws these bars in place of
    /// the platform's indicator (the Main View draws its own: `grid::bar`).
    pub(crate) fn install() {
        let mut t = ScrollbarTheme::default();
        t.mode = MODE;
        t.motion = motion();
        t.min_thumb_length = px(MIN_THUMB);
        t.vertical = Some(look(true));
        t.horizontal = Some(look(false));
        nsh_base::set_scrollbar_theme(Some(t));
    }
}

/// `n` and `word`, with an `s` unless `n` is 1: "1 file", "3 files".
pub(crate) fn plural<N: std::fmt::Display + PartialEq + From<u8>>(n: N, word: &str) -> String {
    let s = if n == N::from(1) { "" } else { "s" };
    format!("{n} {word}{s}")
}

// ----- buttons --------------------------------------------------------------

/// The HOVER ground under the pointer, on anything that can be pressed.
pub(crate) trait HoverBg: Interactive {
    fn hover_bg(self) -> Self {
        self.hover(|s| s.bg(pal::hover_overlay()))
    }
}

impl<T: Interactive> HoverBg for T {}

/// The softer ground under the pointer, for the rows of a dense list.
pub(crate) trait HoverSoft: Interactive {
    fn hover_soft(self) -> Self {
        self.hover(|s| s.bg(pal::soft_hover_overlay()))
    }
}

impl<T: Interactive> HoverSoft for T {}

/// A row that may be selected, under the pointer: the selected ground one step
/// darker when it is (a selection keeps its tint), else HOVER.
pub(crate) fn row_hover_ground(selected: bool, selected_ground: u32) -> u32 {
    if selected { pal::hovered(selected_ground) } else { pal::HOVER.get() }
}

/// The hover ground of a row that may be `on` (selected, painted `selected_ground`):
/// use it in place of `hover_bg()` on such a row, or the pointer turns the selection gray.
pub(crate) trait HoverRow: Interactive {
    fn hover_row(self, on: bool, selected_ground: u32) -> Self {
        self.hover(move |s| s.bg(rgb(row_hover_ground(on, selected_ground))))
    }
}

impl<T: Interactive> HoverRow for T {}

/// The stronger ground under the pointer, for a button inside a row or tab
/// that already shows HOVER (`pal::hover_in_hover`).
pub(crate) trait HoverInHoverBg: Interactive {
    fn hover_in_hover_bg(self) -> Self {
        self.hover(|s| s.bg(rgb(pal::hover_in_hover())))
    }
}

impl<T: Interactive> HoverInHoverBg for T {}

/// A `w`×`h` button inside a row or tab: the pointer cursor, and the
/// stronger hover ground, so it shows over the row's own HOVER. The caller sets the corners.
pub(crate) fn inner_box_btn(w: f32, h: f32) -> View {
    view().cursor_pointer().hover_in_hover_bg().w(px(w)).h(px(h)).items_center().justify_center()
}

/// Something to press: the pointer cursor, and the HOVER ground under it.
pub(crate) fn pressable() -> View {
    view().cursor_pointer().hover_bg()
}

/// A `w`×`h` button with its icon or glyph in the middle; the caller sets the corners (`.rounded_md()`).
pub(crate) fn box_btn(w: f32, h: f32) -> View {
    pressable().w(px(w)).h(px(h)).items_center().justify_center()
}

/// A row to press (a menu item, a list row): its children side by side, centered across.
pub(crate) fn row_btn() -> View {
    pressable().flex_row().items_center()
}

/// A small inline accent text button ("↑ More above", "+ Add lines").
pub(crate) fn text_btn(label: impl IntoReactive<SharedString>, id: impl AsRef<str>, press: impl Fn() + 'static) -> View {
    pressable()
        .px_1p5()
        .py(px(1.0))
        .rounded_md()
        .test_id(id.as_ref())
        .on_press(press)
        .child(ui(label).text_xs().text_color(rgb(pal::ACCENT.get())))
}

// ----- repeated controls (tickets 03, 04, 25) --------------------------------

fn soft_toggle_base(id: impl AsRef<str>, on: Rc<dyn Fn() -> bool>, press: impl Fn() + 'static) -> View {
    let (on_bg, on_hover) = (on.clone(), on);
    view()
        .h(px(size::BTN_SM))
        .flex_none()
        .flex_row()
        .items_center()
        .justify_center()
        .rounded_md()
        .cursor_pointer()
        .bg(move || soft_ground(on_bg()))
        .hover(move |s| {
            s.bg(rgb(if on_hover() {
                pal::hovered(pal::ACCENT_SOFT.get())
            } else {
                pal::HOVER.get()
            }))
        })
        .test_id(id.as_ref())
        .on_press(press)
}

/// An unlabelled soft-accent toggle container (`BTN_SM`×`BTN_SM` by default;
/// callers may chain `.w`/`.h`/`.px` and `.child(...)`), painting [`soft_ground`]
/// when `on` and keeping its exact box in both states.
#[allow(dead_code)]
pub(crate) fn soft_toggle_box(id: impl AsRef<str>, on: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View {
    soft_toggle_base(id, Rc::new(on), press).w(px(size::BTN_SM))
}

/// A text toggle chip/button that paints [`pal::ACCENT_SOFT`] ground and
/// [`pal::ACCENT`] text when `on`, [`no_ground`] and [`pal::MUTED`] text when
/// off, with fixed dimensions and a single font weight in both states.
#[allow(dead_code)]
pub(crate) fn soft_toggle(
    label: impl IntoReactive<SharedString>,
    id: impl AsRef<str>,
    on: impl Fn() -> bool + 'static,
    press: impl Fn() + 'static,
) -> View {
    let on: Rc<dyn Fn() -> bool> = Rc::new(on);
    let on_fg = on.clone();
    soft_toggle_base(id, on, press)
        .px_1p5()
        .child(
            ui(label)
                .text_xs()
                .text_color(move || rgb(if on_fg() { pal::ACCENT.get() } else { pal::MUTED.get() })),
        )
}

/// A 28 pt small bar (status bar, dock header or footer, target or break strip),
/// with a 1 pt top (`top_border == true`) or bottom (`false`) line in [`pal::LINE`].
#[allow(dead_code)]
pub(crate) fn small_bar(top_border: bool) -> View {
    let v = view()
        .h(px(size::SMALL_BAR_H))
        .flex_none()
        .flex_row()
        .items_center()
        .px_2()
        .bg(rgb(pal::DOCK.get()));
    let v = if top_border { v.border_t(px(1.0)) } else { v.border_b(px(1.0)) };
    v.border_color(rgb(pal::LINE.get()))
}

/// A 26 pt list row across docks, menus and rule lists: [`pal::ACCENT_SOFT`]
/// ground when `selected`, [`no_ground`] otherwise, and a hover ground that
/// preserves selection tint. Never varies font weight by `selected` (ticket 25).
#[allow(dead_code)]
pub(crate) fn list_row(selected: bool) -> View {
    let hover = if selected { pal::hovered(pal::ACCENT_SOFT.get()) } else { pal::HOVER.get() };
    view()
        .h(px(size::ROW_H))
        .flex_none()
        .flex_row()
        .items_center()
        .px_2()
        .gap_1p5()
        .cursor_pointer()
        .bg(soft_ground(selected))
        .hover(move |s| s.bg(rgb(hover)))
}

/// Reactive variant of [`list_row`] driven by a signal/closure `selected`.
#[allow(dead_code)]
pub(crate) fn list_row_on(selected: impl Fn() -> bool + 'static) -> View {
    let selected = Rc::new(selected);
    let (sel_bg, sel_hover) = (selected.clone(), selected);
    view()
        .h(px(size::ROW_H))
        .flex_none()
        .flex_row()
        .items_center()
        .px_2()
        .gap_1p5()
        .cursor_pointer()
        .bg(move || soft_ground(sel_bg()))
        .hover(move |s| {
            s.bg(rgb(if sel_hover() {
                pal::hovered(pal::ACCENT_SOFT.get())
            } else {
                pal::HOVER.get()
            }))
        })
}

/// A 24 pt primary or secondary action button with an enabled flag: both
/// variants carry `.border_1()` so primary, secondary, hover and disabled states
/// share the exact same outer box and never shift by 2 pt.
#[allow(dead_code)]
pub(crate) fn action_btn_state(
    label: impl Into<SharedString>,
    id: impl AsRef<str>,
    primary: bool,
    enabled: bool,
    press: impl Fn() + 'static,
) -> View {
    let (bg_c, border_c, fg_c, hover_bg, hover_border) = if primary {
        (
            pal::ACCENT.get(),
            pal::ACCENT.get(),
            pal::BG.get(),
            pal::ACCENT_HOVER.get(),
            pal::ACCENT_HOVER.get(),
        )
    } else {
        (
            pal::BG.get(),
            pal::CONTROL_EDGE.get(),
            pal::FG.get(),
            pal::HOVER.get(),
            pal::CONTROL_EDGE.get(),
        )
    };
    let v = view()
        .h(px(size::BTN))
        .flex_none()
        .flex_row()
        .items_center()
        .justify_center()
        .px_2p5()
        .rounded_md()
        .border_1()
        .border_color(rgb(border_c))
        .bg(rgb(bg_c))
        .test_id(id.as_ref())
        .child(ui(label.into()).text_color(rgb(fg_c)).font_weight(FontWeight::MEDIUM));
    if enabled {
        v.cursor_pointer()
            .hover(move |s| s.bg(rgb(hover_bg)).border_color(rgb(hover_border)))
            .on_press(press)
    } else {
        v.opacity(alpha::DISABLED)
    }
}

/// Alias of [`action_btn_state`] for primary/secondary text action buttons with `enabled` state.
#[allow(dead_code)]
pub(crate) fn text_btn_state(
    label: impl Into<SharedString>,
    id: impl AsRef<str>,
    primary: bool,
    enabled: bool,
    press: impl Fn() + 'static,
) -> View {
    action_btn_state(label, id, primary, enabled, press)
}

/// Enabled 24 pt primary (`primary == true`) or secondary (`false`) action button.
#[allow(dead_code)]
pub(crate) fn action_btn(
    label: impl Into<SharedString>,
    id: impl AsRef<str>,
    primary: bool,
    press: impl Fn() + 'static,
) -> View {
    action_btn_state(label, id, primary, true, press)
}

/// A 30 pt text field container matching `view_bar.rs`: `rounded_lg`, 1 pt
/// border ([`pal::ACCENT_RING`] when `focused`, [`pal::LINE`] when idle) on [`pal::BG`].
#[allow(dead_code)]
pub(crate) fn field_box(focused: bool) -> View {
    view()
        .h(px(size::FIELD_H))
        .flex_row()
        .items_center()
        .gap_1()
        .px_2()
        .rounded_lg()
        .border_1()
        .border_color(rgb(if focused { pal::ACCENT_RING.get() } else { pal::LINE.get() }))
        .bg(rgb(pal::BG.get()))
}

/// Reactive variant of [`field_box`], updating border color without rebuilding child inputs.
#[allow(dead_code)]
pub(crate) fn field_box_on(focused: impl Fn() -> bool + 'static) -> View {
    view()
        .h(px(size::FIELD_H))
        .flex_row()
        .items_center()
        .gap_1()
        .px_2()
        .rounded_lg()
        .border_1()
        .border_color(move || rgb(if focused() { pal::ACCENT_RING.get() } else { pal::LINE.get() }))
        .bg(rgb(pal::BG.get()))
}

/// A compact rounded-full pill count badge (`rounded_full`, `px_1p5()`, `text_xs()`).
#[allow(dead_code)]
pub(crate) fn pill_badge(text_: impl IntoReactive<SharedString>) -> View {
    view()
        .h(px(size::BADGE_H))
        .flex_none()
        .flex_row()
        .items_center()
        .justify_center()
        .px_1p5()
        .rounded_full()
        .bg(rgb(pal::CHROME.get()))
        .child(mono(text_).text_xs().text_color(rgb(pal::MUTED.get())))
}

/// A compact status or tag chip (`rounded_md`, `px_1p5()`, `text_xs()`) in `fg` on `bg`.
#[allow(dead_code)]
pub(crate) fn chip(text_: impl IntoReactive<SharedString>, fg: u32, bg: u32) -> View {
    view()
        .h(px(size::BADGE_H))
        .flex_none()
        .flex_row()
        .items_center()
        .justify_center()
        .px_1p5()
        .rounded_md()
        .bg(rgb(bg))
        .child(ui(text_).text_xs().text_color(rgb(fg)))
}

/// A keyboard shortcut cap (`⌃G`, `⌘⌥1`): `text_xs()` monospace in a 1 pt
/// [`pal::LINE`] bordered `rounded_sm` box on [`pal::DOCK`].
#[allow(dead_code)]
pub(crate) fn key_cap(keys: impl IntoReactive<SharedString>) -> View {
    view()
        .flex_none()
        .flex_row()
        .items_center()
        .px_1()
        .py(px(1.0))
        .rounded_sm()
        .border_1()
        .border_color(rgb(pal::LINE.get()))
        .bg(rgb(pal::DOCK.get()))
        .child(mono(keys).text_xs().text_color(rgb(pal::MUTED.get())))
}

/// A modal dialog, card or floating menu surface (`rounded_lg`, 1 pt [`pal::SEP`] border on [`pal::BG`]).
#[allow(dead_code)]
pub(crate) fn dialog_surface(width: f32) -> View {
    view()
        .w(px(width))
        .rounded_lg()
        .border_1()
        .border_color(rgb(pal::SEP.get()))
        .bg(rgb(pal::BG.get()))
}

/// A segmented choice holder (`pal::CHROME` track with `sp::XXS` padding and gap).
#[allow(dead_code)]
pub(crate) fn segment_bar() -> View {
    view()
        .flex_row()
        .p_0p5()
        .gap_0p5()
        .rounded_md()
        .bg(rgb(pal::CHROME.get()))
}

/// One segment inside [`segment_bar`]: [`pal::BG`] ground and [`pal::FG`] text
/// when `on`, [`no_ground`] and [`pal::MUTED`] when off, with a single font
/// weight in both states so adjacent segments never shift (ticket 25).
#[allow(dead_code)]
pub(crate) fn segment_btn(
    label: impl IntoReactive<SharedString>,
    id: impl AsRef<str>,
    on: impl Fn() -> bool + 'static,
    press: impl Fn() + 'static,
) -> View {
    let on = Rc::new(on);
    let (on_bg, on_fg) = (on.clone(), on);
    view()
        .h(px(size::BTN_SM))
        .flex_none()
        .flex_row()
        .items_center()
        .justify_center()
        .px_2p5()
        .rounded_sm()
        .cursor_pointer()
        .bg(move || if on_bg() { rgb(pal::BG.get()) } else { no_ground() })
        .test_id(id.as_ref())
        .on_press(press)
        .child(
            ui(label)
                .text_xs()
                .text_color(move || rgb(if on_fg() { pal::FG.get() } else { pal::MUTED.get() })),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `ic` registry's source: its `NAME: path` pairs.
    fn registry() -> Vec<(String, String)> {
        let src = include_str!("kit.rs");
        let from = src.find("pub(crate) mod ic {").unwrap();
        let body = &src[from..from + src[from..].find("\n}\n").unwrap()];
        body.lines()
            .filter_map(|l| {
                let l = l.trim().strip_prefix("pub const ")?;
                let (name, rest) = l.split_once(": &str = \"")?;
                Some((name.to_string(), rest.trim_end_matches("\";").to_string()))
            })
            .collect()
    }

    #[test]
    fn registry_has_no_duplicate_paths() {
        // Every icon has its own picture; add a pair here only with a reason.
        let allowed: [(&str, &str); 0] = [];
        let icons = registry();
        assert!(icons.len() > 50, "the registry was not read");
        for (i, (a, pa)) in icons.iter().enumerate() {
            for (b, pb) in &icons[i + 1..] {
                if pa == pb {
                    assert!(
                        allowed.iter().any(|&(x, y)| (x == a && y == b) || (x == b && y == a)),
                        "{a} and {b} draw the same path; use one"
                    );
                }
            }
        }
    }

    fn rust_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                rust_files(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }

    #[test]
    fn every_registry_icon_is_used_outside_the_registry() {
        let mut files = Vec::new();
        rust_files(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
        let mut text = String::new();
        for f in files {
            let s = std::fs::read_to_string(&f).unwrap();
            if f.ends_with("kit.rs") {
                // Everything but the registry itself.
                let from = s.find("pub(crate) mod ic {").unwrap();
                let to = from + s[from..].find("\n}\n").unwrap();
                text.push_str(&s[..from]);
                text.push_str(&s[to..]);
            } else {
                text.push_str(&s);
            }
        }
        let unused: Vec<String> = registry()
            .into_iter()
            .map(|(n, _)| n)
            .filter(|n| !text.contains(&format!("ic::{n}")))
            .collect();
        assert!(unused.is_empty(), "icons nothing draws: {unused:?}");
    }

    #[test]
    fn spacing_size_and_font_scales_are_strictly_ordered() {
        assert!(sp::XXS < sp::XS && sp::XS < sp::SM && sp::SM < sp::MD && sp::MD < sp::LG && sp::LG < sp::XL);
        assert!(sp::XL < sp::XL2 && sp::XL2 < sp::XXL);

        assert!(size::BTN_XS < size::BTN_SM && size::BTN_SM < size::BTN && size::BTN < size::ROW_H);
        assert_eq!(size::ROW_H, size::COL_HEADER_H);
        assert!(size::ROW_H < size::SMALL_BAR_H && size::SMALL_BAR_H < size::FIELD_H);
        assert!(size::FIELD_H < size::TAB_BAR_H && size::TAB_BAR_H < size::TITLE_BAR_H);
        assert!(size::TITLE_BAR_H < size::BOTTOM_ROW_H && size::BOTTOM_ROW_H < size::BAR_H);
        assert!(size::BOTTOM_TAB_H < size::BOTTOM_ROW_H);
    }

    #[test]
    fn derived_text_metrics_match_design_values() {
        assert!((font::MONO_CHAR_W - 7.3).abs() < 1e-5);
        assert!((font::CAP_CHAR_W - 7.2 * 12.0 / 11.0).abs() < 1e-4);
        assert!((font::TREE_INDENT - 14.6).abs() < 1e-5);
        assert_eq!(size::FIELD_INSET, 3.0);
    }

    #[test]
    fn ground_and_scrollbar_class_helpers_reflect_tokens() {
        assert_eq!(u32::from(no_ground()), 0);
        assert_eq!(soft_ground(false), no_ground());
        assert_eq!(soft_ground(true), rgb(pal::ACCENT_SOFT.get()));

        let thumb = bars::thumb_class();
        assert!(thumb.contains("/30") && thumb.contains("hover:") && thumb.contains("/50") && thumb.contains("/65"));

        let ruler = bars::ruler_thumb_class();
        assert!(ruler.contains("rounded-sm") && ruler.contains("/20") && ruler.contains("/25") && ruler.contains("/35") && ruler.contains("/50"));

        assert_eq!(
            bars::track_class(true),
            "absolute inset-y-0 right-0 w-[12px] p-1 hover:px-0.5 transition-all duration-150"
        );
        assert_eq!(
            bars::track_class(false),
            "absolute inset-x-0 bottom-0 h-[12px] p-1 hover:py-0.5 transition-all duration-150"
        );
    }

    #[test]
    fn repeated_control_builders_construct_without_panicking() {
        let _ = small_bar(true);
        let _ = small_bar(false);
        let _ = list_row(false);
        let _ = list_row(true);
        let _ = list_row_on(|| true);
        let _ = soft_toggle("Pretty", "pretty", || true, || {});
        let _ = action_btn("Save", "save", true, || {});
        let _ = action_btn("Cancel", "cancel", false, || {});
        let _ = text_btn_state("Apply", "apply", true, false, || {});
        let _ = text_btn("↑ More above", "more-above", || {});
        let _ = field_box(false);
        let _ = field_box(true);
        let _ = field_box_on(|| false);
        let _ = pill_badge("42");
        let _ = chip("On", pal::OK_TEXT.get(), pal::OK_SOFT.get());
        let _ = key_cap("⌃G");
        let _ = dialog_surface(400.0);
        let _ = section_cap("COLUMNS");
        let _ = segment_bar().child(segment_btn("SSH", "seg-ssh", || true, || {}));
    }
}
