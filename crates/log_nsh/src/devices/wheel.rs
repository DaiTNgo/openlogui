//! Devices: the wheel over the Shell while a full-screen program shows. The alternate screen has no
//! lines above it to scroll to, so the wheel goes to the program as arrow keys (xterm's "alternate
//! scroll"): `less` and `vim` scroll.

use crate::kit::ansi::ProgramModes;
use nsh_core::prelude::*;
use nsh_core::{WheelDelta, WheelEvent};
use std::cell::Cell;

/// The arrows of one notch of a mouse wheel.
const PER_NOTCH: f32 = 3.0;
/// A touchpad's points for one arrow: the height of a row (`TerminalProps::line_height`'s default).
const ROW: f32 = 18.0;

/// Turns the wheel into keys, the part of a row a touchpad left over kept for its next step.
#[derive(Default)]
pub(crate) struct WheelKeys {
    rest: Cell<f32>,
}

impl WheelKeys {
    /// What `e` sends the program; `None` when the wheel is not the program's, or came to no whole row yet.
    pub(crate) fn keys(&self, modes: &ProgramModes, e: &WheelEvent) -> Option<String> {
        let held = e.modifiers.ctrl || e.modifiers.alt || e.modifiers.cmd || e.modifiers.shift;
        if !modes.wheel_is_keys() || held {
            self.rest.set(0.0);
            return None;
        }
        let (x, y) = e.delta.xy();
        if x.abs() > y.abs() {
            return None;
        }
        let rows = match e.delta {
            WheelDelta::Lines(_) => y * PER_NOTCH,
            WheelDelta::Points(_) => y / ROW,
        };
        // A turn the other way begins again.
        let before = if self.rest.get() * rows < 0.0 { 0.0 } else { self.rest.get() };
        let all = before + rows;
        // The least more than a whole row's share that floats lose stays a row.
        let whole = (all.abs() + 1e-3).floor() * all.signum();
        self.rest.set(all - whole);
        let count = whole.abs() as usize;
        (count > 0).then(|| modes.arrow(whole > 0.0).repeat(count))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_core::geometry::{Point, Points};
    use nsh_core::keymap::Modifiers;

    fn turn(delta: WheelDelta) -> WheelEvent {
        WheelEvent::new(Point::default(), Point::default(), delta, Modifiers::default())
    }

    fn notches(y: f32) -> WheelEvent {
        turn(WheelDelta::Lines(Point { x: 0.0, y }))
    }

    fn points(y: f32) -> WheelEvent {
        turn(WheelDelta::Points(Point { x: Points(0.0), y: Points(y) }))
    }

    #[test]
    fn a_notch_is_three_arrows_in_the_programs_cursor_mode() {
        let (w, m) = (WheelKeys::default(), ProgramModes::default());
        assert_eq!(w.keys(&m, &notches(1.0)), None, "the lines scroll");
        m.set(false, false, true);
        assert_eq!(w.keys(&m, &notches(1.0)).as_deref(), Some("\x1b[B\x1b[B\x1b[B"));
        assert_eq!(w.keys(&m, &notches(-1.0)).as_deref(), Some("\x1b[A\x1b[A\x1b[A"));
        m.set(false, true, true);
        assert_eq!(w.keys(&m, &notches(-1.0)).as_deref(), Some("\x1bOA\x1bOA\x1bOA"));
    }

    #[test]
    fn small_steps_add_up_to_rows_and_a_turn_back_begins_again() {
        let (w, m) = (WheelKeys::default(), ProgramModes::default());
        m.set(false, false, true);
        assert_eq!(w.keys(&m, &points(6.0)), None);
        assert_eq!(w.keys(&m, &points(6.0)), None);
        assert_eq!(w.keys(&m, &points(6.0)).as_deref(), Some("\x1b[B"));
        assert_eq!(w.keys(&m, &points(12.0)), None);
        assert_eq!(w.keys(&m, &points(-12.0)), None, "the 12 points down are forgotten");
        assert_eq!(w.keys(&m, &points(-6.0)).as_deref(), Some("\x1b[A"));
        assert_eq!(w.keys(&m, &points(45.0)).as_deref(), Some("\x1b[B\x1b[B"));
    }

    #[test]
    fn sideways_and_with_a_modifier_nothing_is_sent() {
        let (w, m) = (WheelKeys::default(), ProgramModes::default());
        m.set(false, false, true);
        assert_eq!(w.keys(&m, &turn(WheelDelta::Lines(Point { x: 2.0, y: 1.0 }))), None);
        let mut e = notches(1.0);
        e.modifiers.ctrl = true;
        assert_eq!(w.keys(&m, &e), None);
    }
}
