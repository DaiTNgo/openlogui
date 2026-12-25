//! Length, font and opacity tokens (`sp`, `size`, `font`, `alpha`) and the two idle grounds.

use nsh_base::theme;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;

// ----- length & alpha tokens -------------------------------------------------
// Every length, font weight and opacity of the UI comes from these, as every
// color comes from the tokens (`c!`): `sp` for gaps and padding, the `rounded_*`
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
#[allow(dead_code)] // token table: not every constant has a user
pub(crate) mod size {
    /// Status and tab indicator dot.
    pub const DOT: f32 = 7.0;
    /// A mark smaller than a status dot: a section of an index, an error in a lens.
    pub const DOT_SM: f32 = 6.0;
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
    /// A key cap: its height, and its least width.
    pub const KEY_CAP: f32 = 18.0;
    /// Compact pill badge and status chip height.
    pub const BADGE_H: f32 = 18.0;
    /// The count over the corner of a button (`count_badge`).
    pub const COUNT_BADGE_H: f32 = 14.0;
    /// Compact inline icon or toggle slot.
    pub const BTN_XS: f32 = 20.0;
    /// A button inside a field, and the slot of a field's leading icon.
    pub const BTN_SM: f32 = 22.0;
    /// A button standing alone (`BtnSize::Medium`).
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
    /// The main window's least width (ADR 0050): the status bar's tiers end above it.
    pub const WINDOW_MIN_W: f32 = 720.0;
    /// The main window's least height.
    pub const WINDOW_MIN_H: f32 = 480.0;
    /// A page narrower than this has its list and its margins in their compact form.
    pub const PAGE_COMPACT_BELOW: f32 = 600.0;
    /// A column of rows narrower than this has each row's control under its text.
    pub const ROWS_STACK_BELOW: f32 = 520.0;
    /// The Bottom View's tab row and each tab inside a group.
    pub const BOTTOM_ROW_H: f32 = 36.0;
    pub const BOTTOM_TAB_H: f32 = 29.0;
    /// A bar's height (the view bar).
    pub const BAR_H: f32 = 44.0;
    /// The line boxes of `text_xs()`, `text_sm()` and `text_lg()`, for heights kept before the text is there.
    pub const LINE_XS: f32 = 16.0;
    pub const LINE_SM: f32 = 20.0;
    pub const LINE_LG: f32 = 28.0;
    /// A row of the Terminal, of a command's output and of a script (mono `text_xs()`).
    pub const LINE_MONO: f32 = 18.0;
    /// A field or a picker's button with a name in it, and the short one (a glob, a time, a file name).
    pub const NAME_W: f32 = 220.0;
    pub const NAME_SM_W: f32 = 170.0;
    /// A line of `text_xs()` with its leading: the room a note keeps.
    pub const NOTE_LINE_H: f32 = 17.0;
    /// Dialog card widths: small, medium, large.
    pub const DIALOG_SM: f32 = 380.0;
    pub const DIALOG_MD: f32 = 420.0;
    pub const DIALOG_LG: f32 = 520.0;
    /// The padding of a dialog card.
    pub const DIALOG_PAD: f32 = 18.0;
    /// From the window's top to a dialog.
    pub const DIALOG_TOP: f32 = 120.0;

    /// The height of a box that holds text, `h` at the usual text size: it grows with the text above that
    /// (WCAG 1.4.4), and never gets smaller. Every fixed height of a bar, row, field, button or chip with text
    /// goes through it, and so does what is worked out from one (`estimated_item_size`, a page of rows, a drop
    /// target). Not for a box with no text (an icon's slot, a dot, a rule), nor for `line_height`: nsh grows that.
    ///
    /// Reactive and engine thread only, as `data_font::scale`. A window builds its content again when the text
    /// size changes (`lib.rs`), so a height may be read once, where the box is built.
    pub fn text_h(h: f32) -> f32 {
        let scale = crate::kit::data_font::scale();
        if scale <= 1.0 { h } else { (h * scale).round() }
    }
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

    // Functions, so that no caller forgets the text size (`data_font::scale`, reactive).

    /// Advance of one cell of `text_xs()` monospace text, as it is drawn.
    pub fn mono_char_w() -> f32 {
        TEXT_XS * MONO_ADVANCE * crate::kit::data_font::scale()
    }

    /// Advance of one uppercase header cell of `text_xs()` text, for `grid.rs`.
    pub fn cap_char_w() -> f32 {
        TEXT_XS * CAP_ADVANCE * crate::kit::data_font::scale()
    }

    /// One tree / JSON Pretty indent step: two cells of `text_xs()` monospace text.
    pub fn tree_indent() -> f32 {
        2.0 * mono_char_w()
    }
}

/// Opacity, tint/blend ratios and scrollbar thumb percentage tokens.
#[allow(dead_code)] // token table: not every constant has a user
pub(crate) mod alpha {
    /// Blend ratio of `FG` over a row's own ground under the pointer (`colors::hovered`).
    pub const ROW_HOVER_BLEND: f32 = 0.045;
    /// `FG` laid over the ground under the pointer about what the solid HOVER was on BG.
    pub const HOVER_OVERLAY: f32 = 0.11;
    /// `FG` laid over the ground of what is pressed: twice the hover, so a press shows at once.
    pub const PRESSED_OVERLAY: f32 = 0.22;
    /// What is laid over a ground that already has `HOVER_OVERLAY`, to make `PRESSED_OVERLAY` of the two.
    pub const PRESS_OVER_HOVER: f32 = 1.0 - (1.0 - PRESSED_OVERLAY) / (1.0 - HOVER_OVERLAY);
    /// The same as `HOVER_OVERLAY` for a dense list's rows (`HoverSoft`).
    pub const SOFT_HOVER_OVERLAY: f32 = 0.055;
    /// Stronger hover blend over colored tabs or chips.
    pub const HOVER_STRONG: f32 = 0.12;
    /// Highlight Rule row tint on a dark Theme.
    pub const ROW_PAINT_DARK: f32 = 0.20;
    /// Subtle idle affordance (e.g. shortcut rebind icon before row hover, ANSI dim).
    pub const FAINT: f32 = 0.35;
    /// Muted control opacity when clean/unchanged.
    pub const MUTED: f32 = 0.40;
    /// Search match highlight tint (`colors::tint`).
    pub const MATCH: f32 = 0.40;
    /// Dimmed Secondary/Unavailable item opacity.
    pub const DIM: f32 = 0.45;
    /// Highlight Rule row tint on a light Theme.
    pub const ROW_PAINT: f32 = 0.45;
    /// Disabled control or stale preview opacity.
    pub const DISABLED: f32 = 0.55;
    /// Current Search match highlight tint (`colors::tint`).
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
pub(crate) fn no_ground() -> AdaptiveColor {
    AdaptiveColor::TRANSPARENT
}

/// `ACCENT_SOFT` when `on`, and [`no_ground`] when off.
pub(crate) fn soft_ground(on: bool) -> AdaptiveColor {
    if on { theme().primary_soft() } else { no_ground() }
}

// ----- the overlays' own lengths ------------------------------------------------
// Shared by the Command Palette and the theme list (`theme_ui`), which look alike.

/// From the window's top to the dialog.
pub(crate) const OVERLAY_TOP: f32 = 64.0; // token-ok: the overlay's place in the window
/// The tallest the dialog gets, and its list.
pub(crate) const DIALOG_MAX_H: f32 = 560.0; // token-ok: the overlay's tallest
pub(crate) const LIST_H: f32 = 470.0; // token-ok: the overlay's list, under its tallest
/// The field bar: a 14 pt field with room above and below.
pub(crate) const FIELD_BAR_H: f32 = 42.0; // token-ok: the overlay's field bar
