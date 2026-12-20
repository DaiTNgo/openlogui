//! Kit — building blocks every screen uses (Tokens, Themes, icons, sizes).
//! Belongs here: builders, icons, sizes, Tokens, the theme catalog, computed grounds, built-in fonts, popovers, coloured text spans, ANSI program output in palette colors, Finder / Explorer / This Mac words. This is R13's closed list (ADR 0048): nothing else goes in.
//! Not here: anything that knows a Log Space or a Device → its feature folder; the `Ws` handle → `ws/`; window frame parts → `shell/`.
//!
//! The design's icons, sizes and the small builders every part of the workspace uses.
//!
//! Colors are not here: every color of the UI is an nsh token of the Theme in use, read in nsh's own
//! syntax: `nsh_base::theme().muted_foreground` for a shadcn name, `theme().primary_soft()` for the
//! app's own. Each is an `AdaptiveColor` that goes straight into `.bg(..)`, `.text_color(..)` and
//! `.border_color(..)` and flips light/dark natively (engine thread only; code that runs off it
//! takes a `tokens::Palette` as a value, and a CSS string like the scroll bars' thumb is made from one). Colors carry meaning: red is for errors only, amber for
//! warnings only, the accent blue for what can be pressed or is chosen; everything else is neutral
//! or a hue that means none of those. Computed grounds (tints, hovers) are `colors`. Builders that
//! take a color (`dot`, `checkbox`, `chip`, `row_hover_ground`) take `impl Into<AdaptiveColor>`.

pub(crate) mod overlay;
pub(crate) mod text_layers;
pub(crate) mod ansi;
pub mod tokens;
pub mod themes;
pub(crate) mod colors;
pub(crate) mod fonts;
pub(crate) mod os_words;

use crate::files::reading::spans_of;
use crate::kit::tokens::Palette;

use nsh_base::{button, checkbox as base_checkbox, color_swatch, dialog as base_dialog, progress as base_progress, radio, radio_group, switch as base_switch, theme, toggle};
use nsh_core::element::{ComponentBuilder, Dialog, ImageSrc, svg};
use nsh_core::geometry::Axis;
use nsh_core::ModalAnimation;
use nsh_core::{AccessibilityState, Checked};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use nsh_icon::Icon;
use std::rc::Rc;

/// The data font: IBM Plex Mono, built in (`fonts`). The rest only shows if
/// registering it failed; `font::MONO_ADVANCE` is Plex Mono's advance.
pub(crate) const MONO: &str = "IBM Plex Mono, Menlo, Consolas, monospace";
/// The UI font: IBM Plex Sans, built in (`fonts`).
pub(crate) const SANS: &str = "IBM Plex Sans, system-ui";

/// The UI font as the Theme sets it (`font-sans` of its `theme` block). nsh keeps only the first family of
/// the list a file writes, so the built-in `IBM Plex Sans` is put back with its fallback ([`SANS`]); another
/// family gets `system-ui` behind it. A Theme that sets none gets [`SANS`]. Engine thread (it reads `theme()`).
pub(crate) fn sans() -> SharedString {
    stack(theme().font_sans.as_deref(), SANS, "system-ui")
}

/// The data font stack as the Theme sets it (`font-mono`), the same way ([`MONO`]). Engine thread. The log
/// rows and the monospace text the user's Data Font changes go through [`mono_family`], not this.
pub(crate) fn mono_stack() -> SharedString {
    stack(theme().font_mono.as_deref(), MONO, "Menlo, Consolas, monospace")
}

/// `family` (the Theme's) in front of the fallback `tail`; the built-in family is `built_in` as it is.
fn stack(family: Option<&str>, built_in: &'static str, tail: &str) -> SharedString {
    match family {
        Some(f) if !f.eq_ignore_ascii_case(built_in.split(',').next().unwrap_or_default().trim()) => SharedString::from(format!("{f}, {tail}")),
        _ => SharedString::from(built_in),
    }
}

/// The data font the user chose (Settings › Appearance › Data Font and Data
/// Font Size): the family of the log rows and of every monospace text, and
/// the size of the log rows. Process-wide: it is set when the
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
#[allow(dead_code)] // token table: not every constant has a user
pub(crate) mod alpha {
    /// Blend ratio of `FG` over a row's own ground under the pointer (`colors::hovered`).
    pub const ROW_HOVER_BLEND: f32 = 0.045;
    /// `FG` laid over the ground under the pointer about what the solid HOVER was on BG.
    pub const HOVER_OVERLAY: f32 = 0.11;
    /// The same for a dense list's rows (`colors::soft_hover_overlay`).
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

// ----- small builders -------------------------------------------------------

/// A stroked Lucide icon (24×24 box, stroke 2), in the element's text color.
/// `src` is an `ic` constant, or a closure or signal giving one.
pub(crate) fn icon(src: impl IntoReactive<ImageSrc>, size: f32) -> nsh_core::element::Svg {
    nsh_icon::icon(src).w(px(size)).h(px(size)).flex_none()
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
    text(s).font_family(sans()).text_xs().whitespace_nowrap()
}

/// A small caps-like caption (column headers, section headings).
pub(crate) fn cap(s: impl IntoReactive<SharedString>) -> Text {
    text(s)
        .font_family(sans())
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme().muted_foreground)
        .whitespace_nowrap()
}

/// A section caption (`text_xs()`, `FontWeight::SEMIBOLD`, `MUTED`).
pub(crate) fn section_cap(title: impl IntoReactive<SharedString>) -> Text {
    cap(title)
}

/// A 1 px vertical separator of the bars.
pub(crate) fn vsep() -> View {
    view().w(px(1.0)).h(px(size::SEP_H)).mx_1p5().bg(theme().sep())
}

pub(crate) fn spacer() -> View {
    view().flex_1()
}

pub(crate) fn dot(color: impl Into<AdaptiveColor>, size: f32) -> View {
    view().w(px(size)).h(px(size)).rounded_full().bg(color.into()).flex_none()
}

/// The design's 24×24 icon button (`.ib`): pressed paints it accent on soft accent ground.
pub(crate) fn icon_btn(path: Icon, label: &'static str, id: &'static str, on: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View {
    icon_btn_with(path, label, id, on, None, press)
}

/// [`icon_btn`] of a button that opens a popup (a menu, a popover the app shows): screen readers hear
/// "has popup" and, by `open`, expanded or collapsed.
pub(crate) fn icon_btn_popup(path: Icon, label: &'static str, id: &'static str, on: impl Fn() -> bool + 'static, open: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View {
    icon_btn_with(path, label, id, on, Some(Rc::new(open)), press)
}

fn icon_btn_with(path: Icon, label: &'static str, id: &'static str, on: impl Fn() -> bool + 'static, open: Option<Rc<dyn Fn() -> bool>>, press: impl Fn() + 'static) -> View {
    let on = Rc::new(on);
    let (on_bg, on_sel, on_fg) = (on.clone(), on.clone(), on);
    // The box keeps the look (size, ground, hover); the nsh-base `Button` fills it and owns the press,
    // the keyboard focus and the state screen readers hear (`selected` while on).
    let b = button()
        .size_full()
        .flex_row()
        .items_center()
        .justify_center()
        .rounded_md()
        .cursor_pointer()
        .focus_visible(|s| s.bg(theme().accent))
        .selected(move || on_sel())
        .accessibility_label(label)
        .test_id(id);
    let b = match open {
        Some(open) => b.has_popup(true).expanded(move || Some(open())),
        None => b,
    };
    view()
        .w(px(size::BTN))
        .h(px(size::BTN))
        .flex_row()
        .rounded_md()
        .bg(move || soft_ground(on_bg()))
        .hover_bg()
        .child(b.on_press(press).child(icon(path, size::ICON).text_color(move || if on_fg() { theme().primary } else { theme().muted_foreground })))
}

/// A toggle of the status bar and the dock footers: no ground while on, only
/// the icon turns accent (off it is muted); a ground shows on hover only.
pub(crate) fn bar_btn(path: Icon, label: impl IntoReactive<SharedString>, id: &'static str, on: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View {
    bar_btn_with(path, label, id, on, None, press)
}

/// [`bar_btn`] of a button that opens a popup: see [`icon_btn_popup`].
pub(crate) fn bar_btn_popup(path: Icon, label: impl IntoReactive<SharedString>, id: &'static str, on: impl Fn() -> bool + 'static, open: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View {
    bar_btn_with(path, label, id, on, Some(Rc::new(open)), press)
}

fn bar_btn_with(path: Icon, label: impl IntoReactive<SharedString>, id: &'static str, on: impl Fn() -> bool + 'static, open: Option<Rc<dyn Fn() -> bool>>, press: impl Fn() + 'static) -> View {
    let on = Rc::new(on);
    let (on_sel, on_fg) = (on.clone(), on);
    // `label` is a reactive text here, so it goes through `ComponentBuilder`'s setter.
    let b = ComponentBuilder::accessibility_label(
        button()
            .size_full()
            .flex_row()
            .items_center()
            .justify_center()
            .rounded_md()
            .cursor_pointer()
            .focus_visible(|s| s.bg(theme().accent))
            .selected(move || on_sel()),
        label,
    )
    .test_id(id);
    let b = match open {
        Some(open) => b.has_popup(true).expanded(move || Some(open())),
        None => b,
    };
    view()
        .w(px(size::BTN))
        .h(px(size::BTN))
        .flex_row()
        .rounded_md()
        .hover_bg()
        .child(b.on_press(press).child(icon(path, size::ICON).text_color(move || if on_fg() { theme().primary } else { theme().muted_foreground })))
}

/// A `size`-point square checkbox: ticked, it is filled with `color` and
/// shows `mark` (an icon) in the ground color; unticked, an empty box.
pub(crate) fn checkbox(ticked: bool, size: f32, color: impl Into<AdaptiveColor>, mark: Icon) -> View {
    let color = color.into();
    view()
        // Only the look: the row or button around it takes the press. Screen readers hear its value.
        .role(AccessibilityRole::Checkbox)
        .accessibility_state(move || AccessibilityState {
            checked: Some(if ticked { Checked::True } else { Checked::False }),
            ..AccessibilityState::default()
        })
        .w(px(size))
        .h(px(size))
        .flex_none()
        .rounded_sm()
        .border_1()
        .border_color(if ticked { color } else { theme().input })
        .bg(if ticked { color } else { theme().background })
        .items_center()
        .justify_center()
        .child(icon(mark, (size - sp::XS).max(0.0)).text_color(theme().background).opacity(if ticked { 1.0 } else { 0.0 }))
}

// ----- switch and checkbox as nsh-base components (ADR-0047, ticket nsh-base 08) --------------------
//
// `checkbox(..)` above stays the bare look (a box that is not pressable: a dimmed or fixed row). The builders below render the nsh-base `Switch` / `Checkbox` with the same look: focusable,
// Space/Return toggle it, screen readers hear its checked state.
//
// Who takes the press (it must never be both, or one click toggles twice):
//  * `switch_btn` / `checkbox_btn`: the component owns the press and the test id. For a control that
//    stands alone, or whose wrapper row was only there to carry the press.
//  * `switch_in_row` / `checkbox_in_row`: the whole row stays pressable (the label toggles too), so the ROW
//    keeps the pointer press and the component is inert to the pointer (`PointerEvents::None`: a click
//    lands on the row, never on the component). Keyboard focus and Space/Return stay on the component,
//    and its change calls the very same `Press` the row calls. One path per input device, so no double toggle.

/// A press shared by a row and the component inside it (see above).
pub(crate) type Press = Rc<dyn Fn()>;

/// A `Press` from a closure.
pub(crate) fn press_of(f: impl Fn() + 'static) -> Press {
    Rc::new(f)
}

/// The press as a plain closure, for `.on_press(...)` of the row.
pub(crate) fn run_of(p: &Press) -> impl Fn() + 'static {
    let p = p.clone();
    move || p()
}

fn switch_track(on: bool, s: nsh_core::element::StyleRefinement) -> nsh_core::element::StyleRefinement {
    s.size_full().rounded_full().relative().bg(if on { theme().primary } else { theme().track_off() })
}

fn switch_thumb(on: bool, s: nsh_core::element::StyleRefinement) -> nsh_core::element::StyleRefinement {
    let thumb_on_x = size::SWITCH_W - size::SWITCH_THUMB - sp::XXS;
    s.absolute()
        .top_0p5()
        .left(px(if on { thumb_on_x } else { sp::XXS }))
        .w(px(size::SWITCH_THUMB))
        .h(px(size::SWITCH_THUMB))
        .rounded_full()
        .bg(theme().background)
}

/// The look of [`switch`] on an nsh-base `Switch`, in a box of the switch's size.
fn switch_component(on: bool, label: impl Into<SharedString>, id: Option<&str>, inert: bool, press: impl Fn() + 'static) -> View {
    let mut sw = ComponentBuilder::accessibility_label(
        base_switch()
            .checked(on)
            .size_full()
            .cursor_pointer()
            .focus_visible(|s| s.bg(theme().accent))
            .track_style(move |s| switch_track(on, s))
            .thumb_style(move |s| switch_thumb(on, s))
            .on_change(move |_: &bool| press()),
        label.into(),
    );
    if let Some(id) = id {
        sw = sw.test_id(id);
    }
    if inert {
        sw = sw.pointer_events(PointerEvents::None);
    }
    view().w(px(size::SWITCH_W)).h(px(size::SWITCH_H)).flex_none().child(sw)
}

/// A switch that owns its press and `id`: Space/Return and a click both call `press`. `label` is what screen readers say.
pub(crate) fn switch_btn(on: bool, label: impl Into<SharedString>, id: &str, press: impl Fn() + 'static) -> View {
    switch_component(on, label, Some(id), false, press)
}

/// A switch inside a row that keeps the pointer press: only the keyboard reaches the component (see above).
pub(crate) fn switch_in_row(on: bool, label: impl Into<SharedString>, press: &Press) -> View {
    switch_component(on, label, None, true, run_of(press))
}

/// A row of color swatches on nsh-base `ColorSwatch` (no `ColorPicker` around: it reports the press).
/// `colors` are `0xRRGGBB`, `names` what screen readers say of each; `selected` says which is outlined
/// (read where the border paints, so a signal it reads repaints it); `press` gets the color pressed.
/// Swatch `i` has the test id `{id_prefix}-{i}`. The caller adds the row's own padding and test id.
pub(crate) fn swatch_row(colors: &[u32], names: &[&str], side: f32, selected: impl Fn() -> Option<u32> + Clone + 'static, id_prefix: &str, press: impl Fn(u32) + Clone + 'static) -> View {
    let mut row = view().flex_row().items_center().gap_1p5();
    for (i, c) in colors.iter().copied().enumerate() {
        let selected = selected.clone();
        let press = press.clone();
        row = row.child(
            color_swatch()
                .color(Some(rgb(c).into()))
                .accessibility_label(SharedString::from(names.get(i).copied().unwrap_or_default().to_string()))
                .w(px(side))
                .h(px(side))
                .flex_none()
                .rounded_md()
                .cursor_pointer()
                .border_2()
                .border_color(move || if selected() == Some(c) { theme().fg_2() } else { theme().background })
                .test_id(&format!("{id_prefix}-{i}"))
                .on_press(move |_: &Hsla| press(c)),
        );
    }
    row
}

/// The look of [`checkbox`] on an nsh-base `Checkbox`.
fn checkbox_component(ticked: bool, size: f32, color: AdaptiveColor, mark: Icon, label: impl Into<SharedString>, id: Option<&str>, inert: bool, press: impl Fn() + 'static) -> View {
    let mut cb = ComponentBuilder::accessibility_label(
        base_checkbox()
            .checked(ticked)
            .cursor_pointer()
            .focus_visible(|s| s.bg(theme().accent))
            .indicator_style(move |s| {
                s.w(px(size))
                    .h(px(size))
                    .flex_none()
                    .rounded_sm()
                    .border_1()
                    .border_color(if ticked { color } else { theme().input })
                    .bg(if ticked { color } else { theme().background })
                    .items_center()
                    .justify_center()
            })
            .indicator(icon(mark, (size - sp::XS).max(0.0)).text_color(theme().background).opacity(if ticked { 1.0 } else { 0.0 }))
            .on_change(move |_: &bool| press()),
        label.into(),
    );
    if let Some(id) = id {
        cb = cb.test_id(id);
    }
    if inert {
        cb = cb.pointer_events(PointerEvents::None);
    }
    view().w(px(size)).h(px(size)).flex_none().child(cb)
}

/// A checkbox that owns its press and `id`, in the look of [`checkbox`].
pub(crate) fn checkbox_btn(ticked: bool, size: f32, color: impl Into<AdaptiveColor>, mark: Icon, label: impl Into<SharedString>, id: &str, press: impl Fn() + 'static) -> View {
    checkbox_component(ticked, size, color.into(), mark, label, Some(id), false, press)
}

/// A checkbox inside a row that keeps the pointer press: only the keyboard reaches the component (see above).
pub(crate) fn checkbox_in_row(ticked: bool, size: f32, color: impl Into<AdaptiveColor>, mark: Icon, label: impl Into<SharedString>, press: &Press) -> View {
    checkbox_component(ticked, size, color.into(), mark, label, None, true, run_of(press))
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

/// `1284902` as the user's locale writes it (CLDR digit grouping): `1,284,902`
/// in en-US, `1.284.902` in de/vi, `1 284 902` (narrow no-break space) in fr.
/// The one helper for every count and line number on screen. The locale is the
/// user's (`nsh_core::element::locale()`), en-US where it has no data.
pub(crate) fn grouped(n: impl TryInto<u64>) -> String {
    grouped_in(&current_locale_tag(), n.try_into().unwrap_or(u64::MAX))
}

/// `n` grouped as `tag` (a BCP 47 tag such as `de-DE`) writes it; en-US where
/// `tag` is not a locale. Formatters are kept per tag: building one reads data.
pub(crate) fn grouped_in(tag: &str, n: u64) -> String {
    use icu_decimal::{DecimalFormatter, input::Decimal};
    use std::cell::RefCell;
    use std::collections::HashMap;
    thread_local! {
        static FORMATTERS: RefCell<HashMap<String, Rc<DecimalFormatter>>> = RefCell::new(HashMap::new());
    }
    let formatter = FORMATTERS.with(|m| {
        m.borrow_mut()
            .entry(tag.to_string())
            .or_insert_with(|| {
                let locale = tag.parse::<icu_locale_core::Locale>().unwrap_or(icu_locale_core::locale!("en-US"));
                let make = |l: &icu_locale_core::Locale| DecimalFormatter::try_new(l.into(), Default::default());
                Rc::new(make(&locale).or_else(|_| make(&icu_locale_core::locale!("en-US"))).expect("en-US decimal data is compiled in"))
            })
            .clone()
    });
    formatter.format(&Decimal::from(n)).to_string()
}

/// The user's locale tag; tests have no running core, so they read en-US.
fn current_locale_tag() -> String {
    #[cfg(test)]
    {
        "en-US".to_string()
    }
    #[cfg(not(test))]
    {
        nsh_core::element::locale().as_str().to_string()
    }
}

/// Text with Syntax Color: stretches of it in the color of their token.
pub(crate) fn colored(line: &str, size: f32) -> Text {
    let mut out = mono("").text_size(px(size)).text_color(theme().syn_text());
    let mut at = 0usize;
    let pal = Palette::now();
    for s in spans_of(line, &pal) {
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
    use super::{alpha, size};
    use crate::kit::tokens::Palette;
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
    pub(crate) fn thumb_class(p: &Palette) -> String {
        let c = format!("#{:06X}", p.scroll_thumb());
        let (idle, hover, active) = (alpha::THUMB_IDLE_PCT, alpha::THUMB_HOVER_PCT, alpha::THUMB_ACTIVE_PCT);
        format!("w-full h-full rounded-full bg-[{c}]/{idle} hover:bg-[{c}]/{hover} active:bg-[{c}]/{active} transition-colors duration-150")
    }

    /// The vertical scrollbar thumb laid over the overview ruler (`grid::bar`):
    /// see-through so the error, warning and match marks stay visible beneath it.
    pub(crate) fn ruler_thumb_class(p: &Palette) -> String {
        let c = format!("#{:06X}", p.scroll_thumb());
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

    fn look(p: &Palette, vertical: bool) -> ScrollbarLook {
        let mut l = ScrollbarLook::default();
        l.class = Some(track_class(vertical).into());
        l.thumb_class = Some(thumb_class(p).into());
        l
    }

    /// Every scroll view and list of the app draws these bars in place of
    /// the platform's indicator (the Main View draws its own: `grid::bar`).
    /// The thumb's color is the Theme's (`p`): the root calls it again when a Theme lands or changes.
    pub(crate) fn install(p: &Palette) {
        let mut t = ScrollbarTheme::default();
        t.mode = MODE;
        t.motion = motion();
        t.min_thumb_length = px(MIN_THUMB);
        t.vertical = Some(look(p, true));
        t.horizontal = Some(look(p, false));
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
        self.hover(|s| s.bg(colors::fg_over(alpha::HOVER_OVERLAY)))
    }
}

impl<T: Interactive> HoverBg for T {}

/// The softer ground under the pointer, for the rows of a dense list.
pub(crate) trait HoverSoft: Interactive {
    fn hover_soft(self) -> Self {
        self.hover(|s| s.bg(colors::fg_over(alpha::SOFT_HOVER_OVERLAY)))
    }
}

impl<T: Interactive> HoverSoft for T {}

/// A row that may be selected, under the pointer: the selected ground one step
/// darker when it is (a selection keeps its tint), else HOVER.
pub(crate) fn row_hover_ground(selected: bool, selected_ground: impl Into<AdaptiveColor>) -> AdaptiveColor {
    if selected { colors::hovered(selected_ground.into()) } else { theme().accent }
}

/// The hover ground of a row that may be `on` (selected, painted `selected_ground`):
/// use it in place of `hover_bg()` on such a row, or the pointer turns the selection gray.
pub(crate) trait HoverRow: Interactive {
    fn hover_row(self, on: bool, selected_ground: impl Into<AdaptiveColor>) -> Self {
        let selected_ground = selected_ground.into();
        self.hover(move |s| s.bg(row_hover_ground(on, selected_ground)))
    }
}

impl<T: Interactive> HoverRow for T {}

/// The stronger ground under the pointer, for a button inside a row or tab
/// that already shows HOVER (`colors::hover_in_hover`).
pub(crate) trait HoverInHoverBg: Interactive {
    fn hover_in_hover_bg(self) -> Self {
        self.hover(|s| s.bg(colors::hover_in_hover()))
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

/// The trigger of a disclosure (the head row that folds and unfolds a section kept in an nsh-base `Collapsible`):
/// a button that says to screen readers whether its section is expanded or collapsed.
pub(crate) fn disclosure_trigger(head: View, open: impl Fn() -> bool + 'static) -> View {
    head.role(AccessibilityRole::Button).accessibility_state(move || AccessibilityState { expanded: Some(open()), ..AccessibilityState::default() })
}

/// The open items of an nsh-base `Accordion` (several at once) as it takes them, from the app's list of keys.
pub(crate) fn accordion_value(open: Signal<Vec<String>>) -> Memo<Vec<SharedString>> {
    computed(move || open.with(|o| o.iter().map(|k| SharedString::from(k.clone())).collect()))
}

/// The app's list of keys from the open items an `Accordion` reports.
pub(crate) fn accordion_keys(next: &[SharedString]) -> Vec<String> {
    next.iter().map(|k| k.to_string()).collect()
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
    text_btn_with(label, id, None, press)
}

/// [`text_btn`] of a button that opens a popup: see [`icon_btn_popup`].
pub(crate) fn text_btn_popup(label: impl IntoReactive<SharedString>, id: impl AsRef<str>, open: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View {
    text_btn_with(label, id, Some(Rc::new(open)), press)
}

fn text_btn_with(label: impl IntoReactive<SharedString>, id: impl AsRef<str>, open: Option<Rc<dyn Fn() -> bool>>, press: impl Fn() + 'static) -> View {
    let b = button()
        .flex_row()
        .items_center()
        .px_1p5()
        .py(px(1.0))
        .rounded_md()
        .cursor_pointer()
        .focus_visible(|s| s.bg(theme().accent))
        .test_id(id.as_ref());
    let b = match open {
        Some(open) => b.has_popup(true).expanded(move || Some(open())),
        None => b,
    };
    pressable().flex_row().rounded_md().child(b.on_press(press).child(ui(label).text_xs().text_color(theme().primary)))
}

/// A button of the status-bar note (Undo, or the note's action): the box of [`text_btn`], but `content` is its own
/// (the semibold label, the shortcut). `held(true / false)` tells the note the keyboard focus came to the button or
/// left it, so the note does not hide under it (WCAG 2.2.1).
pub(crate) fn note_btn(id: impl AsRef<str>, held: impl Fn(bool) + Clone + 'static, press: impl Fn() + 'static, content: impl IntoElement) -> View {
    let (on, off) = (held.clone(), held);
    pressable().flex_row().rounded_md().child(
        button()
            .flex_row()
            .gap_1p5()
            .items_center()
            .px_1p5()
            .py(px(1.0))
            .rounded_md()
            .cursor_pointer()
            .focus_visible(|s| s.bg(theme().accent))
            .test_id(id.as_ref())
            .on_focus(move || on(true))
            .on_blur(move || off(false))
            .on_press(press)
            .child(content),
    )
}

// ----- repeated controls (tickets 03, 04, 25) --------------------------------

/// The box of a soft-accent toggle (size, ground, hover) around an nsh-base `Toggle` that owns the press,
/// the keyboard focus and `pressed` for screen readers. `inner` is what the toggle shows: `px_1p5()` and the
/// label, or nothing.
fn soft_toggle_base(id: impl AsRef<str>, on: Rc<dyn Fn() -> bool>, press: impl Fn() + 'static, inner: Option<Text>) -> View {
    let (on_bg, on_hover, on_pressed) = (on.clone(), on.clone(), on);
    let mut t = toggle()
        .flex_row()
        .items_center()
        .justify_center()
        .rounded_md()
        .cursor_pointer()
        .focus_visible(|s| s.bg(theme().accent))
        .pressed(move || on_pressed())
        .test_id(id.as_ref())
        .on_change(move |_: &bool| press());
    t = match inner {
        Some(label) => t.px_1p5().child(label),
        None => t.flex_1(),
    };
    view()
        .h(px(size::BTN_SM))
        .flex_none()
        .flex_row()
        .rounded_md()
        .bg(move || soft_ground(on_bg()))
        .hover(move |s| {
            s.bg(if on_hover() {
                colors::hovered(theme().primary_soft())
            } else {
                theme().accent
            })
        })
        .child(t)
}

/// A text toggle chip/button that paints `ACCENT_SOFT` ground and
/// `ACCENT` text when `on`, [`no_ground`] and `MUTED` text when
/// off, with fixed dimensions and a single font weight in both states.
pub(crate) fn soft_toggle(
    label: impl IntoReactive<SharedString>,
    id: impl AsRef<str>,
    on: impl Fn() -> bool + 'static,
    press: impl Fn() + 'static,
) -> View {
    let on: Rc<dyn Fn() -> bool> = Rc::new(on);
    let on_fg = on.clone();
    let label = ui(label)
        .text_xs()
        .text_color(move || if on_fg() { theme().primary } else { theme().muted_foreground });
    soft_toggle_base(id, on, press, Some(label))
}

/// [`small_bar`] as an nsh-base `Toolbar`: the same look, and its buttons are one Tab stop with arrow keys
/// between them (the status bar's docks and toggles).
pub(crate) fn small_toolbar(top_border: bool) -> nsh_base::ToolbarElement {
    let v = nsh_base::toolbar()
        .h(px(size::SMALL_BAR_H))
        .flex_none()
        .flex_row()
        .items_center()
        .px_2()
        .bg(theme().sidebar);
    let v = if top_border { v.border_t(px(1.0)) } else { v.border_b(px(1.0)) };
    v.border_color(theme().border)
}

/// A 28 pt small bar (status bar, dock header or footer, target or break strip),
/// with a 1 pt top (`top_border == true`) or bottom (`false`) line in `LINE`.
pub(crate) fn small_bar(top_border: bool) -> View {
    let v = view()
        .h(px(size::SMALL_BAR_H))
        .flex_none()
        .flex_row()
        .items_center()
        .px_2()
        .bg(theme().sidebar);
    let v = if top_border { v.border_t(px(1.0)) } else { v.border_b(px(1.0)) };
    v.border_color(theme().border)
}

/// A 26 pt list row across docks, menus and rule lists driven by a signal/closure `selected`: `ACCENT_SOFT`
/// ground when selected, and a hover ground that preserves the selection tint.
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
            s.bg(if sel_hover() {
                colors::hovered(theme().primary_soft())
            } else {
                theme().accent
            })
        })
}

/// A 24 pt primary or secondary action button with an enabled flag: both
/// variants carry `.border_1()` so primary, secondary, hover and disabled states
/// share the exact same outer box and never shift by 2 pt.
pub(crate) fn action_btn_state(
    label: impl Into<SharedString>,
    id: impl AsRef<str>,
    primary: bool,
    enabled: bool,
    press: impl Fn() + 'static,
) -> View {
    let (bg_c, border_c, fg_c, hover_bg, hover_border) = if primary {
        (
            theme().primary,
            theme().primary,
            theme().background,
            theme().primary_hover(),
            theme().primary_hover(),
        )
    } else {
        (
            theme().background,
            theme().input,
            theme().foreground,
            theme().accent,
            theme().input,
        )
    };
    // The box keeps the look (both variants carry the border); the nsh-base `Button` fills it and owns the
    // press, the focus and `disabled` (no presses, no pointer cursor, dimmed for screen readers).
    let v = view()
        .h(px(size::BTN))
        .flex_none()
        .flex_row()
        .rounded_md()
        .border_1()
        .border_color(border_c)
        .bg(bg_c)
        .child({
            let b = button()
                .flex_row()
                .items_center()
                .justify_center()
                .px_2p5()
                .rounded_md()
                .focus_visible(|s| s.bg(hover_bg))
                .disabled(!enabled)
                .test_id(id.as_ref())
                .on_press(press)
                .child(ui(label.into()).text_color(fg_c).font_weight(FontWeight::MEDIUM));
            if enabled { b.cursor_pointer() } else { b }
        });
    if enabled {
        v.hover(move |s| s.bg(hover_bg).border_color(hover_border))
    } else {
        v.opacity(alpha::DISABLED)
    }
}

/// Enabled 24 pt primary (`primary == true`) or secondary (`false`) action button.
pub(crate) fn action_btn(
    label: impl Into<SharedString>,
    id: impl AsRef<str>,
    primary: bool,
    press: impl Fn() + 'static,
) -> View {
    action_btn_state(label, id, primary, true, press)
}

/// A 30 pt text field container matching `view_bar.rs`: `rounded_lg`, 1 pt
/// border (`ACCENT_RING` when `focused`, `LINE` when idle) on `BG`.
pub(crate) fn field_box(focused: bool) -> View {
    view()
        .h(px(size::FIELD_H))
        .flex_row()
        .items_center()
        .gap_1()
        .px_2()
        .rounded_lg()
        .border_1()
        .border_color(if focused { theme().ring } else { theme().border })
        .bg(theme().background)
}

/// Reactive variant of [`field_box`], updating border color without rebuilding child inputs.
pub(crate) fn field_box_on(focused: impl Fn() -> bool + 'static) -> View {
    view()
        .h(px(size::FIELD_H))
        .flex_row()
        .items_center()
        .gap_1()
        .px_2()
        .rounded_lg()
        .border_1()
        .border_color(move || if focused() { theme().ring } else { theme().border })
        .bg(theme().background)
}

/// A compact status or tag chip (`rounded_md`, `px_1p5()`, `text_xs()`) in `fg` on `bg`.
pub(crate) fn chip(text_: impl IntoReactive<SharedString>, fg: impl Into<AdaptiveColor>, bg: impl Into<AdaptiveColor>) -> View {
    view()
        .h(px(size::BADGE_H))
        .flex_none()
        .flex_row()
        .items_center()
        .justify_center()
        .px_1p5()
        .rounded_md()
        .bg(bg.into())
        .child(ui(text_).text_xs().text_color(fg.into()))
}

/// A keyboard shortcut cap (`⌃G`, `⌘⌥1`): `text_xs()` monospace in a 1 pt
/// `LINE` bordered `rounded_sm` box on `DOCK`.
pub(crate) fn key_cap(keys: impl IntoReactive<SharedString>) -> View {
    view()
        .flex_none()
        .flex_row()
        .items_center()
        .px_1()
        .py(px(1.0))
        .rounded_sm()
        .border_1()
        .border_color(theme().border)
        .bg(theme().sidebar)
        .child(mono(keys).text_xs().text_color(theme().muted_foreground))
}

/// A modal dialog, card or floating menu surface (`rounded_lg`, 1 pt `SEP` border on `BG`).
pub(crate) fn dialog_surface(width: f32) -> View {
    view()
        .w(px(width))
        .rounded_lg()
        .border_1()
        .border_color(theme().sep())
        .bg(theme().background)
}

/// What sits behind a [`dialog`] card: which scrim, the ids tests find it by, and whether a press on it cancels.
#[derive(Clone, Copy, Default)]
pub(crate) struct Scrim {
    strong: bool,
    inert: bool,
    overlay_id: Option<&'static str>,
    backdrop_id: Option<&'static str>,
}

impl Scrim {
    /// The usual scrim (`backdrop`).
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// The stronger scrim (`backdrop_strong`) of the pickers.
    pub(crate) fn strong(mut self) -> Self {
        self.strong = true;
        self
    }

    /// A press on the scrim does nothing (the card answers only through its own buttons and Escape).
    pub(crate) fn inert(mut self) -> Self {
        self.inert = true;
        self
    }

    /// The test id of the full-window layer around the scrim and the card.
    pub(crate) fn overlay_id(mut self, id: &'static str) -> Self {
        self.overlay_id = Some(id);
        self
    }

    /// The test id of the scrim.
    pub(crate) fn backdrop_id(mut self, id: &'static str) -> Self {
        self.backdrop_id = Some(id);
        self
    }
}

/// A modal card: `nsh_base::dialog()` (its own window layer, Dialog role, focus enters it, Escape reports
/// `on_cancel`) around the kit's scrim and `card` (a [`dialog_surface`] or the pickers' own card), `top` pt
/// below the window's top and centered across. `cancel` runs on Escape and on a press on the scrim (unless
/// [`Scrim::inert`]). Present it by putting it in the view (in a `when`), dismiss it by leaving it out.
pub(crate) fn dialog(top: f32, scrim: Scrim, cancel: impl Fn() + 'static, card: impl IntoElement) -> Dialog {
    let cancel: Rc<dyn Fn()> = Rc::new(cancel);
    let press = cancel.clone();
    dialog_with(top, scrim, cancel, move || press(), card)
}

/// [`dialog`] whose press on the scrim does something else than Escape (the Add Device card keeps a typed form
/// on a slip of the pointer, not of the keyboard).
pub(crate) fn dialog_with(top: f32, scrim: Scrim, escape: impl Fn() + 'static, backdrop: impl Fn() + 'static, card: impl IntoElement) -> Dialog {
    let esc = escape;
    let press = backdrop;
    let mut back = view()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .bottom(px(0.0))
        // Read on each change: the Theme list previews other Themes under its own scrim.
        .bg(move || if scrim.strong { theme().backdrop_strong() } else { theme().backdrop() });
    if let Some(id) = scrim.backdrop_id {
        back = back.test_id(id);
    }
    if !scrim.inert {
        back = back.on_press(move || press());
    }
    let mut layer = view().absolute().top(px(0.0)).left(px(0.0)).right(px(0.0)).bottom(px(0.0)).items_center().pt(px(top));
    if let Some(id) = scrim.overlay_id {
        layer = layer.test_id(id);
    }
    base_dialog()
        // The card appears at once, as it did before (the default slides up).
        .animation(ModalAnimation::None)
        .on_cancel(move || esc())
        .child(layer.child(back).child(card))
}

/// How big the segments of [`segments`] are: `Small` (`BTN_SM`, pickers, Settings, paste mode)
/// or `Regular` (`BTN`, Device Settings).
#[derive(Clone, Copy)]
pub(crate) enum SegSize {
    Small,
    Regular,
}

/// One segment of [`segments`].
pub(crate) struct Seg {
    label: String,
    id: String,
    on: Rc<dyn Fn() -> bool>,
    pick: Option<Rc<dyn Fn()>>,
    why_off: Option<SharedString>,
}

impl Seg {
    /// A segment whose state is known when the row is built.
    pub(crate) fn new(label: impl Into<String>, id: impl Into<String>, on: bool, pick: impl Fn() + 'static) -> Self {
        Self::live(label, id, move || on, pick)
    }

    /// A segment that reads its state when it draws (a preference).
    pub(crate) fn live(label: impl Into<String>, id: impl Into<String>, on: impl Fn() -> bool + 'static, pick: impl Fn() + 'static) -> Self {
        Self { label: label.into(), id: id.into(), on: Rc::new(on), pick: Some(Rc::new(pick)), why_off: None }
    }

    /// A segment that is seen but cannot be picked: dimmed, `why` in its tooltip.
    pub(crate) fn disabled(label: impl Into<String>, id: impl Into<String>, on: bool, why: impl Into<SharedString>) -> Self {
        Self { label: label.into(), id: id.into(), on: Rc::new(move || on), pick: None, why_off: Some(why.into()) }
    }
}

/// A segmented choice on nsh-base `RadioGroup`: one of the segments is on; Tab enters at the
/// chosen one and Left/Right move the choice (a disabled segment is skipped). `CHROME` track with
/// `sp::XXS` padding and gap; `BG` ground and `FG` text when on, [`no_ground`] and `MUTED` when
/// off, one font weight in both states so neighbours never shift (ticket 25). `label` is what
/// screen readers call the set.
pub(crate) fn segments(label: &'static str, size: SegSize, items: Vec<Seg>) -> View {
    let (height, pad_x) = match size {
        SegSize::Small => (size::BTN_SM, sp::LG),
        SegSize::Regular => (size::BTN, sp::XL),
    };
    let mut group = ComponentBuilder::accessibility_label(
        radio_group().axis(Axis::Horizontal).flex_row().p_0p5().gap_0p5().rounded_md().bg(theme().muted),
        label,
    );
    for item in items {
        let Seg { label, id, on, pick, why_off } = item;
        let (on_bg, on_fg, on_checked) = (on.clone(), on.clone(), on);
        let off = pick.is_none();
        let mut r = ComponentBuilder::accessibility_label(
            radio()
                .checked(move || on_checked())
                .disabled(off)
                .h_full()
                .flex_row()
                .items_center()
                .justify_center()
                .px(px(pad_x))
                .rounded_sm()
                .cursor_pointer()
                .focus_visible(|s| s.bg(theme().accent))
                .bg(move || if on_bg() { theme().background } else { no_ground() })
                .test_id(&id)
                .on_change(move |_: &bool| {
                    if let Some(p) = &pick {
                        p()
                    }
                })
                .child(
                    ui(label.clone())
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || if on_fg() { theme().foreground } else { theme().muted_foreground }),
                ),
            if off { format!("{label}, not built yet").into() } else { SharedString::from(label) },
        );
        if off {
            r = r.opacity(alpha::DISABLED);
        }
        let mut cell = view().h(px(height)).flex_none().flex_row().child(r);
        if let Some(why) = why_off {
            cell = cell.tooltip(crate::kit::overlay::tip(why));
        }
        group = group.child(cell);
    }
    view().flex_row().child(group)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `Lucide::Name` a screen draws is listed, with its meaning, in the Icons
    /// section of CONTEXT.md (ADR-0046): the vocabulary is that document.
    #[test]
    fn every_lucide_icon_in_use_is_listed_in_context_md() {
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
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let doc = std::fs::read_to_string(root.join("../../CONTEXT.md")).unwrap();
        let from = doc.find("\n### Icons\n").expect("CONTEXT.md has no Icons section");
        let icons = &doc[from + 1..];
        let icons = &icons[..icons[4..].find("\n## ").map_or(icons.len(), |n| n + 4)];
        let mut files = Vec::new();
        rust_files(&root.join("src"), &mut files);
        let mut used = std::collections::BTreeSet::new();
        for f in files {
            let text = std::fs::read_to_string(&f).unwrap();
            for line in text.lines().filter(|l| !l.trim_start().starts_with("//")) {
                let mut rest = line;
                while let Some(at) = rest.find("Lucide::") {
                    let after = &rest[at + "Lucide::".len()..];
                    let end = after.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(after.len());
                    if end > 0 {
                        used.insert(after[..end].to_string());
                    }
                    rest = &after[end..];
                }
            }
        }
        assert!(used.len() > 50, "the icons in use were not read");
        let missing: Vec<&String> = used.iter().filter(|n| !icons.contains(&format!("`Lucide::{n}`"))).collect();
        assert!(missing.is_empty(), "icons in use but not listed in CONTEXT.md (Icons): {missing:?}");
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
        let p = Palette::of(&log_core::zed_theme::LOG_NSH_LIGHT);
        assert_eq!(no_ground(), AdaptiveColor::TRANSPARENT);
        assert_eq!(soft_ground(false), no_ground());

        let thumb = bars::thumb_class(&p);
        assert!(thumb.contains("/30") && thumb.contains("hover:") && thumb.contains("/50") && thumb.contains("/65"));

        let ruler = bars::ruler_thumb_class(&p);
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

    // The repeated-control builders read `theme()`, which needs the engine thread: tests/views build them in the app.
}

// ----- small look-alike buttons (cleanup ticket 04) ----------------------------

/// A small square icon button inside a row or tab (the dock's pin / more / close, a tab's ×): `box_px` square,
/// `rounded_md`, the stronger hover ground (it shows over the row's own HOVER). The nsh-base `Button` fills it
/// and owns the press, the keyboard focus and the label screen readers hear. A tooltip is added by the caller.
pub(crate) fn small_icon_btn(path: Icon, box_px: f32, icon_px: f32, color: impl Into<AdaptiveColor>, label: &'static str, id: impl AsRef<str>, press: impl Fn() + 'static) -> View {
    view()
        .w(px(box_px))
        .h(px(box_px))
        .flex_none()
        .flex_row()
        .rounded_md()
        .hover_in_hover_bg()
        .child(
            button()
                .size_full()
                .flex_row()
                .items_center()
                .justify_center()
                .rounded_md()
                .cursor_pointer()
                .focus_visible(|s| s.bg(theme().accent))
                .accessibility_label(label)
                .test_id(id.as_ref())
                .on_press(press)
                .child(icon(path, icon_px).text_color(color.into())),
        )
}

/// [`text_btn`] with the text in `color` (Save primary, Cancel muted, Delete destructive) and `py_0p5()`, the
/// box of the Log Formats page's buttons.
pub(crate) fn text_btn_in(label: &'static str, id: impl AsRef<str>, color: impl Into<AdaptiveColor>, press: impl Fn() + 'static) -> View {
    pressable().flex_row().rounded_md().child(
        button()
            .flex_row()
            .items_center()
            .px_1p5()
            .py_0p5()
            .rounded_md()
            .cursor_pointer()
            .focus_visible(|s| s.bg(theme().accent))
            .test_id(id.as_ref())
            .on_press(press)
            .child(ui(label).text_xs().text_color(color.into())),
    )
}

/// A thin loading bar along the bottom edge of its parent (which must be positioned), on an nsh-base `Progress`
/// (progressbar role, value 0–100). `pct` is held to `min..=100` so a started load always shows a sliver;
/// `inset` is the search field's look (a little off both sides, rounded track), otherwise the tab bar's (edge to edge).
/// `id` is the track's test id. nsh's `Progress` has no test id for the indicator, so the old `loading-bar-fill` id is gone.
pub(crate) fn loading_bar(id: &str, pct: u8, min: u8, inset: bool, label: impl Into<SharedString>) -> View {
    use nsh_core::element::{Style, StyleRefinement};
    let track = StyleRefinement::default().size_full().bg(theme().line_soft());
    let track = if inset { track.rounded_xs() } else { track };
    let indicator = StyleRefinement::default().h_full().rounded_xs().bg(theme().primary);
    let bar = ComponentBuilder::accessibility_label(
        base_progress()
            .value(f32::from(pct.clamp(min, 100)))
            .absolute()
            .bottom(px(0.0))
            .h_0p5()
            .pointer_events(PointerEvents::None)
            .track_style(Style::from(track))
            .indicator_style(Style::from(indicator)),
        label.into(),
    )
    .test_id(id);
    let bar = if inset { bar.left_1().right_1() } else { bar.left(px(0.0)).right(px(0.0)) };
    // An absolute wrapper over the parent: takes no room in its flex row, and the bar sits on its bottom edge.
    view().absolute().top(px(0.0)).left(px(0.0)).right(px(0.0)).bottom(px(0.0)).pointer_events(PointerEvents::None).child(bar)
}

/// A stroke as nsh writes it (`mod+alt+b`) as `platform` writes it, from
/// `Keystroke::label`: Apple HIG on macOS (`⌥⌘B`, order ⌃⌥⇧⌘, ↩, ⎋), else
/// `Ctrl+Alt+B` (`mod` is Ctrl, never Win/Super: `pressed(true)`). A text nsh
/// cannot parse is shown as written.
pub fn shortcut_label(stroke: &str, platform: crate::files::paths::Platform) -> String {
    use crate::files::paths::Platform;
    use nsh_core::keymap::Keystroke;
    use nsh_core::platform::Os;
    let (os, apple) = match platform {
        Platform::MacOs => (Os::MacOs, true),
        Platform::Windows => (Os::Windows, false),
        Platform::Linux => (Os::Linux, false),
    };
    match Keystroke::parse_with(stroke, apple) {
        Ok(k) => k.pressed(!apple).label(os, apple),
        Err(_) => stroke.to_string(),
    }
}

/// The row of column titles over a list (Patterns Tab, Otel Tab): one row high,
/// a soft line under it. Put `sort_title`s in it.
pub(crate) fn titles_row() -> View {
    view().h(px(size::ROW_H)).flex_none().flex_row().items_center().gap_1p5().px_2().border_b(px(1.0)).border_color(theme().line_soft())
}

/// A column title over a list. With `by` it sorts the list by that column (a
/// press sets `sort`, the title in use is primary); without, it is only a
/// label. `width` fixes the column; `None` lets it take what is left.
pub(crate) fn sort_title<S: Copy + PartialEq + 'static>(sort: Signal<S>, label: &'static str, by: Option<S>, width: Option<f32>, id: &'static str) -> View {
    let v = match by {
        Some(by) => pressable()
            .label("Sort by this column")
            .test_id(id)
            .on_press(move || sort.set(by))
            .child(ui(label).text_xs().text_color(move || if sort.get() == by { theme().primary } else { theme().muted_foreground })),
        None => view().child(ui(label).text_xs().text_color(theme().muted_foreground)),
    };
    match width {
        Some(wd) => v.w(px(wd)).flex_none(),
        None => v.flex_1().min_w(px(0.0)),
    }
}
