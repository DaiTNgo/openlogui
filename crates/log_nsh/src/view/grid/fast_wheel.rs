//! ⌥ (Alt) + wheel: a list of lines scrolls `FAST` times as far for each notch of a mouse wheel.
//!
//! The scroll stays the platform's own, with a longer line (`wheelLineHeight`), so a notch still glides.
//! Scrolling by hand is no way here: a list ignores `scroll_by`, and `scroll_to` ends the glide or momentum
//! going on. A touchpad on macOS is not reached (nsh reads `wheelLineHeight` for notches only): see ticket
//! keyboard-scroll/03.

use nsh_core::element::List;
use nsh_core::prelude::*;

const FAST: f32 = 5.0;

/// The list's `wheelLineHeight` (0: the platform's own), `viewport` its height.
/// The platform's own line, as nsh 0.11 has it: 10 points on macOS, 16 on Windows,
/// GtkScrolledWindow's `viewport^(2/3)` on Linux.
fn line_height(alt: bool, viewport: f32) -> f32 {
    if !alt {
        return 0.0;
    }
    let line = if cfg!(target_os = "macos") {
        10.0
    } else if cfg!(target_os = "windows") {
        16.0
    } else {
        viewport.max(1.0).powf(2.0 / 3.0)
    };
    FAST * line
}

/// `list`, its wheel `FAST` times as far while ⌥ is held.
pub(super) fn fast_wheel(list: List) -> List {
    let alt = signal(false);
    let viewport = signal(0.0);
    let held = move |down: bool| {
        if alt.get_untracked() != down {
            alt.set(down);
        }
    };
    list.wheel_line_height(computed(move || Points(line_height(alt.get(), viewport.get()))))
        .on_layout(move |b: &Bounds<Points>| {
            if viewport.get_untracked() != b.size.height.0 {
                viewport.set(b.size.height.0);
            }
        })
        // Heard before the first notch: nsh sends a move too when a modifier key changes under a resting pointer.
        .on_mouse_move(move |e: &MouseEvent| held(e.modifiers.alt))
        // And with each notch, for a key let go while another app had the keyboard (the notches after the first).
        // The list is itself the scroll view, so this only observes: the wheel still scrolls natively.
        .on_wheel(move |e: &nsh_core::WheelEvent| {
            held(e.modifiers.alt);
            if e.modifiers.alt {
                crate::view::alt_menu::alt_wheel_used();
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_lines_of_the_platform_while_alt_is_held() {
        assert_eq!(line_height(false, 600.0), 0.0);
        if cfg!(target_os = "macos") {
            assert_eq!(line_height(true, 600.0), 50.0);
        } else if cfg!(target_os = "windows") {
            assert_eq!(line_height(true, 600.0), 80.0);
        } else {
            assert_eq!(line_height(true, 1000.0).round(), 500.0);
        }
    }
}
