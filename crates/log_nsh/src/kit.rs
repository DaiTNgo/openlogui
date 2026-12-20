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

/// Every icon path of the app, one place, grouped by role. The paths are
/// Lucide's (24×24 viewBox, stroke 2, round caps and joins; lucide-static
/// 1.94.0, ISC, see `assets/ICONS.md`), flattened to one `d` string by
/// `scripts/lucide_icons.py`, which owns the `// lucide: <name>` comments:
/// re-run it instead of editing a path by hand.
/// A path is drawn once: two names with one path are a mistake, except the
/// pairs `registry_has_no_duplicate_paths` lists until their own pictures come.
pub(crate) mod ic {
    // ── Objects ──
    /// Stacked sheets: a Log Space.
    pub const SPACES: &str = "M12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83z M2 12a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 12 M2 17a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 17"; // lucide: layers
    pub const FOLDER: &str = "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"; // lucide: folder
    pub const FILE: &str = "M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z M14 2v5a1 1 0 0 0 1 1h5"; // lucide: file
    pub const DEVICES: &str = "M4 2h16a2 2 0 0 1 2 2v4a2 2 0 0 1 -2 2h-16a2 2 0 0 1 -2 -2v-4a2 2 0 0 1 2 -2z M4 14h16a2 2 0 0 1 2 2v4a2 2 0 0 1 -2 2h-16a2 2 0 0 1 -2 -2v-4a2 2 0 0 1 2 -2z M6 6L6.01 6 M6 18L6.01 18"; // lucide: server
    /// A monitor: this computer (no platform's logo).
    pub const COMPUTER: &str = "M4 3h16a2 2 0 0 1 2 2v10a2 2 0 0 1 -2 2h-16a2 2 0 0 1 -2 -2v-10a2 2 0 0 1 2 -2z M8 21L16 21 M12 17L12 21"; // lucide: monitor
    pub const STATIC: &str = "M3 3h18a1 1 0 0 1 1 1v3a1 1 0 0 1 -1 1h-18a1 1 0 0 1 -1 -1v-3a1 1 0 0 1 1 -1z M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8 M10 12h4"; // lucide: archive
    /// A four-point spark: made by an agent.
    pub const AGENT: &str = "M11.017 2.814a1 1 0 0 1 1.966 0l1.051 5.558a2 2 0 0 0 1.594 1.594l5.558 1.051a1 1 0 0 1 0 1.966l-5.558 1.051a2 2 0 0 0-1.594 1.594l-1.051 5.558a1 1 0 0 1-1.966 0l-1.051-5.558a2 2 0 0 0-1.594-1.594l-5.558-1.051a1 1 0 0 1 0-1.966l5.558-1.051a2 2 0 0 0 1.594-1.594z M20 2v4 M22 4h-4 M2 20a2 2 0 1 0 4 0a2 2 0 1 0 -4 0z"; // lucide: sparkles
    /// An archive: a box with a zip seam.
    pub const ZIP: &str = "M13.659 22H18a2 2 0 0 0 2-2V8a2.4 2.4 0 0 0-.706-1.706l-3.588-3.588A2.4 2.4 0 0 0 14 2H6a2 2 0 0 0-2 2v11.5 M14 2v5a1 1 0 0 0 1 1h5 M8 12v-1 M8 18v-2 M8 7V6 M6 20a2 2 0 1 0 4 0a2 2 0 1 0 -4 0z"; // lucide: file-archive
    /// A wildcard: several files at once.
    pub const GLOB: &str = "M12 5v14 M0 0m18.065 8.496-12.125 7 M0 0m5.94 8.504 12.125 7"; // lucide: asterisk
    /// A package: Install APK….
    pub const INSTALL: &str = "M11 21.73a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73z M12 22V12 M3.29 7L12 12L20.71 7 M0 0m7.5 4.27 9 5.15"; // lucide: package
    /// A bug: Take bug report.
    pub const BUG: &str = "M12 20v-9 M14 7a4 4 0 0 1 4 4v3a6 6 0 0 1-12 0v-3a4 4 0 0 1 4-4z M14.12 3.88 16 2 M21 21a4 4 0 0 0-3.81-4 M21 5a4 4 0 0 1-3.55 3.97 M22 13h-4 M3 21a4 4 0 0 1 3.81-4 M3 5a4 4 0 0 0 3.55 3.97 M6 13H2 M0 0m8 2 1.88 1.88 M9 7.13V6a3 3 0 1 1 6 0v1.13"; // lucide: bug
    /// A file with an arrow going in: drop files here.
    pub const DROP_ICON: &str = "M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z M14 2v5a1 1 0 0 0 1 1h5 M12 18v-6 M0 0m9 15 3 3 3-3"; // lucide: file-down

    // ── Connection kinds ──
    /// A key: an SSH Device (the secure shell).
    pub const SSH: &str = "M2.586 17.414A2 2 0 0 0 2 18.828V21a1 1 0 0 0 1 1h3a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h1a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h.172a2 2 0 0 0 1.414-.586l.814-.814a6.5 6.5 0 1 0-4-4z M16 7.5a0.5 0.5 0 1 0 1 0a0.5 0.5 0 1 0 -1 0z"; // lucide: key-round
    pub const ADB: &str = "M8 2h8a2 2 0 0 1 2 2v16a2 2 0 0 1 -2 2h-8a2 2 0 0 1 -2 -2v-16a2 2 0 0 1 2 -2z M12 18h.01"; // lucide: smartphone
    pub const SERIAL: &str = "M17 19a1 1 0 0 1-1-1v-2a2 2 0 0 1 2-2h2a2 2 0 0 1 2 2v2a1 1 0 0 1-1 1z M17 21v-2 M19 14V6.5a1 1 0 0 0-7 0v11a1 1 0 0 1-7 0V10 M21 21v-2 M3 5V3 M4 10a2 2 0 0 1-2-2V6a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2a2 2 0 0 1-2 2z M7 5V3"; // lucide: cable
    pub const TELNET: &str = "m7 11 2-2-2-2 M11 13h4 M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2z"; // lucide: square-terminal
    /// A globe: a Browser Device.
    pub const BROWSER: &str = "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0z M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20 M2 12h20"; // lucide: globe

    // ── Docks, panels and views ──
    /// The Commands dock: a list with a play mark.
    pub const COMMANDS: &str = "M21 5H3 M10 12H3 M10 19H3 M15 12.003a1 1 0 0 1 1.517-.859l4.997 2.997a1 1 0 0 1 0 1.718l-4.997 2.997a1 1 0 0 1-1.517-.86z"; // lucide: list-video
    /// Three sliders: Options.
    pub const OPTIONS: &str = "M10 5H3 M12 19H3 M14 3v4 M16 17v4 M21 12h-9 M21 19h-5 M21 5h-7 M8 10v4 M8 12H3"; // lucide: sliders-horizontal
    /// A magnifier over text lines: the Command Palette (no key glyph, Windows too).
    pub const PALETTE: &str = "M21 5H3 M10 12H3 M10 19H3 M14 15a3 3 0 1 0 6 0a3 3 0 1 0 -6 0z M0 0m21 19-1.9-1.9"; // lucide: text-search
    /// Corner brackets round what stays in: the Scope panel.
    pub const SCOPE: &str = "M3 7V5a2 2 0 0 1 2-2h2 M17 3h2a2 2 0 0 1 2 2v2 M21 17v2a2 2 0 0 1-2 2h-2 M7 21H5a2 2 0 0 1-2-2v-2"; // lucide: scan
    pub const HIGHLIGHTS: &str = "m9 11-6 6v3h9l3-3 M0 0m22 12-4.6 4.6a2 2 0 0 1-2.8 0l-5.2-5.2a2 2 0 0 1 0-2.8L14 4"; // lucide: highlighter
    pub const FILTER: &str = "M10 20a1 1 0 0 0 .553.895l2 1A1 1 0 0 0 14 21v-7a2 2 0 0 1 .517-1.341L21.74 4.67A1 1 0 0 0 21 3H3a1 1 0 0 0-.742 1.67l7.225 7.989A2 2 0 0 1 10 14z"; // lucide: funnel
    pub const COLUMNS: &str = "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2z M9 3v18 M15 3v18"; // lucide: columns-3
    pub const RIGHT_DOCK: &str = "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2z M15 3v18"; // lucide: panel-right
    /// A box with a right strip holding two arrows: the Device tab's Files and Transfers dock.
    pub const FILES_DOCK: &str = "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2z M15 3v18 M0 0m10 15-3-3 3-3"; // lucide: panel-right-open
    /// Two nodes with a pair of arrows between them: Compare.
    pub const COMPARE: &str = "M15 18a3 3 0 1 0 6 0a3 3 0 1 0 -6 0z M3 6a3 3 0 1 0 6 0a3 3 0 1 0 -6 0z M13 6h3a2 2 0 0 1 2 2v7 M11 18H8a2 2 0 0 1-2-2V9"; // lucide: git-compare
    /// The Bottom View: a window with its lower part marked.
    pub const BOTTOM_VIEW: &str = "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2z M3 15h18"; // lucide: panel-bottom
    /// A prompt: a Terminal.
    pub const TERMINAL: &str = "M12 19h8 M0 0m4 17 6-6-6-6"; // lucide: terminal
    /// An arrow going into a folder: Open in Shell.
    pub const SHELL_HERE: &str = "M2 13h8 M2 9V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H20a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2v-1 M0 0m7 16 3-3-3-3"; // lucide: folder-input
    /// A folder joined by a link to a prompt: Files follows the Shell's folder.
    pub const FOLLOW_CWD: &str = "M9 20H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H20a2 2 0 0 1 2 2v.5 M12 10v4h4 M0 0m12 14 1.535-1.605a5 5 0 0 1 8 1.5 M22 22v-4h-4 M0 0m22 18-1.535 1.605a5 5 0 0 1-8-1.5"; // lucide: folder-sync
    /// Curly braces: the pretty-printed view.
    pub const PRETTY_ICON: &str = "M8 3H7a2 2 0 0 0-2 2v5a2 2 0 0 1-2 2 2 2 0 0 1 2 2v5c0 1.1.9 2 2 2h1 M16 21h1a2 2 0 0 0 2-2v-5c0-1.1.9-2 2-2a2 2 0 0 1-2-2V5a2 2 0 0 0-2-2h-1"; // lucide: braces
    /// Two panes: split the group.
    pub const SPLIT_ICON: &str = "M12 2v20 M16 3h3a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-3 M8 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h3"; // lucide: square-split-horizontal
    /// A window with a title bar: a tab leaving its group.
    pub const DOCK_ICON: &str = "M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1 -2 2h-16a2 2 0 0 1 -2 -2v-12a2 2 0 0 1 2 -2z M14 4v4 M18 4v4 M2 8h20"; // lucide: app-window
    /// A four-way move cross (it opens the Move/Split menu, it resizes nothing).
    pub const PLACE_ICON: &str = "M12 2v20 M0 0m15 19-3 3-3-3 M0 0m19 9 3 3-3 3 M2 12h20 M0 0m5 9-3 3 3 3 M0 0m9 5 3-3 3 3"; // lucide: move
    pub const KEYBOARD: &str = "M10 8h.01 M12 12h.01 M14 8h.01 M16 12h.01 M18 8h.01 M6 8h.01 M7 16h10 M8 12h.01 M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1 -2 2h-16a2 2 0 0 1 -2 -2v-12a2 2 0 0 1 2 -2z"; // lucide: keyboard

    // ── Actions ──
    pub const PIN: &str = "M12 17v5 M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"; // lucide: pin
    pub const PEN: &str = "M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z M0 0m15 5 4 4"; // lucide: pencil
    pub const GEAR: &str = "M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915 M9 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0z"; // lucide: settings
    pub const SEARCH: &str = "m21 21-4.34-4.34 M3 11a8 8 0 1 0 16 0a8 8 0 1 0 -16 0z"; // lucide: search
    pub const PLUS: &str = "M5 12h14 M12 5v14"; // lucide: plus
    pub const CLOSE: &str = "M18 6 6 18 M0 0m6 6 12 12"; // lucide: x
    pub const COPY: &str = "M10 8h10a2 2 0 0 1 2 2v10a2 2 0 0 1 -2 2h-10a2 2 0 0 1 -2 -2v-10a2 2 0 0 1 2 -2z M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"; // lucide: copy
    pub const CHECK: &str = "M20 6 9 17l-5-5"; // lucide: check
    pub const DELETE: &str = "M10 11v6 M14 11v6 M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6 M3 6h18 M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"; // lucide: trash-2
    pub const REFRESH: &str = "M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8 M21 3v5h-5 M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16 M8 16H3v5"; // lucide: refresh-cw
    pub const NEW_FOLDER: &str = "M12 10v6 M9 13h6 M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"; // lucide: folder-plus
    pub const NEW_FILE: &str = "M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z M14 2v5a1 1 0 0 0 1 1h5 M9 15h6 M12 18v-6"; // lucide: file-plus
    /// Wi-Fi arcs and a dot.
    pub const WIFI: &str = "M12 20h.01 M2 8.82a15 15 0 0 1 20 0 M5 12.859a10 10 0 0 1 14 0 M8.5 16.429a5 5 0 0 1 7 0"; // lucide: wifi
    pub const LINK: &str = "m11 6 1.5-1.5a5 5 0 0 1 8.415 3.51A5 5 0 0 1 19.5 11.5L18 13 M0 0m13 18-1.5 1.5a5 5 0 0 1-8.415-3.51A5 5 0 0 1 4.5 12.5L6 11 M0 0m9 15 6-6"; // lucide: link
    /// A file with an arrow leaving it: Export…
    pub const EXPORT_ICON: &str = "M14 2v5a1 1 0 0 0 1 1h5 M4 9.344V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.706.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2H6a2 2 0 0 1-1.821-1.172 M0 0m7 12-3 3 M0 0m7 18-3-3h8"; // lucide: file-output
    pub const UPLOAD: &str = "M12 3v12 M0 0m17 8-5-5-5 5 M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"; // lucide: upload
    pub const DOWNLOAD: &str = "M12 15V3 M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4 M0 0m7 10 5 5 5-5"; // lucide: download
    pub const TRANSFERS: &str = "m3 16 4 4 4-4 M7 20V4 M0 0m21 8-4-4-4 4 M17 4v16"; // lucide: arrow-down-up
    /// An eye: Watch (a tab that reads on while another shows).
    pub const EYE: &str = "M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0 M9 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0z"; // lucide: eye
    /// A file with a minus: Show hidden files.
    pub const HIDDEN: &str = "M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z M14 2v5a1 1 0 0 0 1 1h5 M9 15h6"; // lucide: file-minus
    /// An eye crossed out: hide this part.
    pub const HIDE: &str = "M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.8 10.8 0 0 1-1.444 2.49 M14.084 14.158a3 3 0 0 1-4.242-4.242 M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143 M0 0m2 2 20 20"; // lucide: eye-off
    pub const DOTS: &str = "M11 12a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z M18 12a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z M4 12a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z"; // lucide: ellipsis
    pub const GRIP: &str = "M8 12a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z M8 5a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z M8 19a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z M14 12a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z M14 5a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z M14 19a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z"; // lucide: grip-vertical

    // ── Navigation and state ──
    pub const UP: &str = "m5 12 7-7 7 7 M12 19V5"; // lucide: arrow-up
    /// A chevron to the left: history Back in the Files toolbar.
    pub const NAV_BACK: &str = "m12 19-7-7 7-7 M19 12H5"; // lucide: arrow-left
    /// A chevron to the right: history Forward in the Files toolbar.
    pub const NAV_FORWARD: &str = "M5 12h14 M0 0m12 5 7 7-7 7"; // lucide: arrow-right
    pub const HOME: &str = "M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8 M3 10a2 2 0 0 1 .709-1.528l7-6a2 2 0 0 1 2.582 0l7 6A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"; // lucide: house
    pub const CHEV_DOWN: &str = "m6 9 6 6 6-6"; // lucide: chevron-down
    pub const CHEV_RIGHT: &str = "m9 18 6-6-6-6"; // lucide: chevron-right
    pub const CLOCK: &str = "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0z M12 6v6l4 2"; // lucide: clock
    /// A clock with an arrow going back round it (Search History).
    pub const HISTORY: &str = "M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8 M3 3v5h5 M12 7v5l4 2"; // lucide: history

    // ── Live strips ──
    pub const PLAY: &str = "M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z"; // lucide: play
    pub const PAUSE: &str = "M15 3h3a1 1 0 0 1 1 1v16a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-16a1 1 0 0 1 1 -1z M6 3h3a1 1 0 0 1 1 1v16a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-16a1 1 0 0 1 1 -1z"; // lucide: pause
    pub const CLEAR: &str = "M21 21H8a2 2 0 0 1-1.42-.587l-3.994-3.999a2 2 0 0 1 0-2.828l10-10a2 2 0 0 1 2.829 0l5.999 6a2 2 0 0 1 0 2.828L12.834 21 M0 0m5.082 11.09 8.828 8.828"; // lucide: eraser
    /// An arrow up to a bar: the top of the held lines (older ones left, Extended, Generation, Limit).
    pub const TOP: &str = "M5 3h14 M0 0m18 13-6-6-6 6 M12 7v14"; // lucide: arrow-up-to-line
    /// A chevron over stacked lines: Load more (older lines above).
    pub const LOAD_MORE: &str = "m17 11-5-5-5 5 M0 0m17 18-5-5-5 5"; // lucide: chevrons-up
    /// A line with arrows pointing apart: a Break between rows.
    pub const BREAK: &str = "m16 16-4 4-4-4 M3 12h18 M0 0m8 8 4-4 4 4"; // lucide: separator-horizontal
    /// A page with output lines: the Result of a command.
    pub const RESULT: &str = "M15 12h-5 M15 8h-5 M19 17V5a2 2 0 0 0-2-2H4 M8 21h12a2 2 0 0 0 2-2v-1a1 1 0 0 0-1-1H11a1 1 0 0 0-1 1v1a2 2 0 1 1-4 0V5a2 2 0 1 0-4 0v2a1 1 0 0 0 1 1h3"; // lucide: scroll-text
    /// A broken line: the connection is lost.
    pub const LOST: &str = "m11 6 1.5-1.5a5 5 0 0 1 8.415 3.51A5 5 0 0 1 19.5 11.5L18 13 M0 0m13 18-1.5 1.5a5 5 0 0 1-8.415-3.51A5 5 0 0 1 4.5 12.5L6 11 M17 20v2 M2 7h2 M20 17h2 M7 2v2"; // lucide: unlink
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
    /// The empty edge inside an `ICON` box before its stroke begins. Lucide
    /// keeps its shapes 2 units (of 24) inside the box, so the stroke's outer
    /// edge, half the stroke width (1 unit) further out, is 1 unit in:
    /// 1 / 24 × 14 ≈ 0.6 (the old 16-unit paths began 2.5 in, 1.5 here).
    /// Taken off where an icon must line up with text or a box edge.
    pub const ICON_BEARING: f32 = 0.6;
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

/// A stroked Lucide icon (24×24 box, stroke 2), in the element's text color.
pub(crate) fn icon(path: &'static str, size: f32) -> nsh_core::element::Svg {
    let markup = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="{path}" stroke="currentColor" fill="none" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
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
                // The path ends at `";`; a `// lucide: …` note follows it.
                let (path, _) = rest.split_once("\";")?;
                Some((name.to_string(), path.to_string()))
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
