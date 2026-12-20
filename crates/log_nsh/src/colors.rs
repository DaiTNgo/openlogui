//! Computed grounds: pure functions over `0xRRGGBB` colors (tickets 18 of `.scratch/tailwind-builders`).
//!
//! Not a store and not a token layer: every color is an nsh token (`c!(NAME)`, `tokens`); these
//! only mix two of them (or one of them and a given color) with nsh's own `Rgba::blend`, the way
//! they did when they were `kit::pal`'s helpers, so the pixels are the same. A function is here
//! only when the same expression is used at several places. A plain `.hover(|s| ..)`, `.active`,
//! `.selected` or `AdaptiveColor::opacity` stays inline where it is used once.

use crate::kit::alpha;
use crate::tokens::{self, c};
use log_core::palette::Tone;
use nsh_core::color::{Rgba, rgb, rgba};

/// `over` laid on `base` at `alpha` (0..1), mixed in sRGB.
pub(crate) fn blend(base: u32, over: u32, alpha: f32) -> u32 {
    u32::from(rgb(base).blend(rgb(over).alpha(alpha))) >> 8
}

/// `color` laid over `BG` at `alpha` (0..1): a lighter ground of the same hue.
pub(crate) fn tint(color: u32, alpha: f32) -> u32 {
    blend(c!(BG), color, alpha)
}

/// A row's ground under the pointer: its own ground a little darker (lighter on a dark Theme),
/// so a chosen or painted row keeps its color.
pub(crate) fn hovered(ground: u32) -> u32 {
    blend(ground, c!(FG), alpha::ROW_HOVER_BLEND)
}

/// A button's ground under the pointer when it sits on a row or tab that already shows `HOVER`:
/// `HOVER` a step darker (lighter on a dark Theme), so the button stands out from the row around it.
pub(crate) fn hover_in_hover() -> u32 {
    blend(c!(HOVER), c!(FG), alpha::HOVER_STRONG)
}

/// `FG` at `alpha` laid over whatever ground is behind it. Unlike a solid `HOVER` it differs from
/// every ground (BG, DOCK, CHROME, a selected row) by the same step, so a hover never vanishes into one.
fn fg_over(alpha: f32) -> Rgba {
    rgba((c!(FG) << 8) | (alpha * 255.0).round() as u32)
}

/// The ground under the pointer on anything that can be pressed (`HoverBg`).
pub(crate) fn hover_overlay() -> Rgba {
    fg_over(alpha::HOVER_OVERLAY)
}

/// The softer one, for the rows of a dense list (`HoverSoft`).
pub(crate) fn soft_hover_overlay() -> Rgba {
    fg_over(alpha::SOFT_HOVER_OVERLAY)
}

/// The Highlight Palette's tone for the Theme in use.
pub(crate) fn tone() -> Tone {
    if tokens::is_dark() { Tone::Dark } else { Tone::Light }
}
