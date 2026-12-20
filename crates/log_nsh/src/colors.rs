//! Computed grounds over the Theme's `AdaptiveColor`s (ticket 18 of `.scratch/tailwind-builders`,
//! phase 3 of the theme migration).
//!
//! Not a store and not a token layer: every color is `nsh_base::theme()` (a shadcn field) or
//! `tokens::app(..)`; these only mix two of them with nsh's own `Hsla::blend`, one half at a time
//! (the light halves together, the dark halves together), so the result flips light/dark natively
//! like a token does and the pixels are the same as the `u32` versions. Engine thread only: they
//! read `theme()` (reactive).
//!
//! The `*_u32` versions mix `0xRRGGBB` snapshot colors for the callers that run off the engine
//! thread (`ansi.rs`, `agent_group.rs`, `search.rs` over spawn_blocking results, tests).
//! A function is here only when the same expression is used at several places. A plain
//! `.hover(|s| ..)`, `.active`, `.selected` or `AdaptiveColor::opacity` stays inline where it is used once.

use crate::kit::alpha;
use crate::tokens::{self, c};
use log_core::palette::Tone;
use nsh_base::theme;
use nsh_core::color::{rgb};
use nsh_core::prelude::*;

/// `over` laid on `base` at `a` (0..1), mixed in sRGB, per half.
pub(crate) fn blend(base: AdaptiveColor, over: AdaptiveColor, a: f32) -> AdaptiveColor {
    AdaptiveColor::new(base.light.blend(over.light.opacity(a)), base.dark.blend(over.dark.opacity(a)))
}

/// `c` laid over `background` at `a` (0..1): a lighter ground of the same hue.
pub(crate) fn tint(c: AdaptiveColor, a: f32) -> AdaptiveColor {
    blend(theme().background, c, a)
}

/// A row's ground under the pointer: its own ground a little darker (lighter on a dark Theme),
/// so a chosen or painted row keeps its color.
pub(crate) fn hovered(ground: AdaptiveColor) -> AdaptiveColor {
    blend(ground, theme().foreground, alpha::ROW_HOVER_BLEND)
}

/// A button's ground under the pointer when it sits on a row or tab that already shows the hover
/// ground (`accent`): that a step darker (lighter on a dark Theme), so the button stands out from the row around it.
pub(crate) fn hover_in_hover() -> AdaptiveColor {
    blend(theme().accent, theme().foreground, alpha::HOVER_STRONG)
}

/// The ground under the pointer on anything that can be pressed (`HoverBg`): `foreground` over
/// `ground` by a step, so it differs from every ground (background, sidebar, muted, a selected row) by the same amount.
pub(crate) fn hover_overlay(ground: AdaptiveColor) -> AdaptiveColor {
    blend(ground, theme().foreground, alpha::HOVER_OVERLAY)
}

/// `foreground` at `a` laid over whatever ground is behind it (translucent). Unlike a solid ground it
/// differs from every ground (background, sidebar, muted, a selected row) by the same step, so a hover never vanishes into one:
/// `HoverBg` and `HoverSoft` use it where the ground is not known.
pub(crate) fn fg_over(a: f32) -> AdaptiveColor {
    theme().foreground.opacity(a)
}

/// The softer one, for the rows of a dense list (`HoverSoft`).
pub(crate) fn soft_hover_overlay(ground: AdaptiveColor) -> AdaptiveColor {
    blend(ground, theme().foreground, alpha::SOFT_HOVER_OVERLAY)
}

/// The Highlight Palette's tone for the Theme in use.
pub(crate) fn tone() -> Tone {
    if tokens::is_dark() { Tone::Dark } else { Tone::Light }
}

// ---- off the engine thread: `0xRRGGBB` of the snapshot ------------------------------------------

/// [`blend`] of `0xRRGGBB` colors (snapshot reads).
pub(crate) fn blend_u32(base: u32, over: u32, a: f32) -> u32 {
    u32::from(rgb(base).blend(rgb(over).alpha(a))) >> 8
}

/// [`tint`] of a `0xRRGGBB` color over the snapshot's `BG`.
pub(crate) fn tint_u32(color: u32, a: f32) -> u32 {
    blend_u32(c!(BG), color, a)
}

/// [`hovered`] of a `0xRRGGBB` ground, `FG` from the snapshot.
pub(crate) fn hovered_u32(ground: u32) -> u32 {
    blend_u32(ground, c!(FG), alpha::ROW_HOVER_BLEND)
}
