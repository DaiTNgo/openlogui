//! Scroll bar looks (nsh-base `Scrollbar` classes from Tokens).

use crate::kit::tokens::{Palette, AppTheme};
use nsh_core::prelude::*;
use super::*;

/// Scroll bars in the manner of Zed's: no track, a thin rounded thumb laid
/// over the content's edge, faint until the pointer is on it. It shows while
/// the view scrolls (and while the pointer is on it), then fades away.
pub(crate) mod bars {
    use crate::kit::{alpha, size};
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
