//! Where the floating Log Terminal panel is in the window, and how big
//! (ADR-0039, amendment 2026-12-22): the rectangle the user left it at, kept
//! inside the window, Maximized apart from it, and both kept for the next run
//! of the app. The panel itself is in [`super::terminal_panel`].

use log_core::files::config_file;

/// The config file the place is kept in.
const FILE: &str = "log_terminal.tsv";

/// The size of a panel never resized: the screen is about five rows.
const DEFAULT_W: f32 = 640.0;
const DEFAULT_H: f32 = 170.0;
/// The smallest panel: its title bar, three rows of the screen and the status row.
const MIN_W: f32 = 360.0;
const MIN_H: f32 = 140.0;
/// Between the window's edges and a panel at its first place or Maximized.
const MARGIN: f32 = 8.0;

/// A rectangle in the window's points.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// What is kept of the panel's place.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Place {
    /// Where the user dragged or resized it (None: never, it is at its first place).
    pub free: Option<Rect>,
    /// Over the whole window under the top bar; `free` waits for it to be toggled off.
    pub max: bool,
}

/// What a held part of the panel does when the pointer moves.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Grip {
    /// The title bar.
    Move,
    /// The bottom left corner: the right edge stays.
    Left,
    /// The bottom right corner: the left edge stays.
    Right,
}

impl Place {
    pub fn load() -> Self {
        config_file::read(FILE).map_or_else(Self::default, |t| Self::from_text(&t))
    }

    pub fn save(&self) {
        config_file::write(FILE, &self.to_text());
    }

    /// The place a file says; a line that says nothing usable is ignored.
    pub fn from_text(text: &str) -> Self {
        let mut place = Self::default();
        for line in text.lines() {
            let mut fields = line.split('\t');
            match fields.next() {
                Some("max") => place.max = fields.next() == Some("true"),
                Some("free") => {
                    let n: Vec<f32> = fields.filter_map(|f| f.parse::<f32>().ok()).filter(|n| n.is_finite()).collect();
                    if let [x, y, w, h] = n[..] {
                        place.free = Some(Rect { x, y, w, h });
                    }
                }
                _ => {}
            }
        }
        place
    }

    pub fn to_text(&self) -> String {
        let free = self.free.map_or_else(String::new, |r| format!("free\t{}\t{}\t{}\t{}\n", r.x, r.y, r.w, r.h));
        format!("{free}max\t{}\n", self.max)
    }

    /// The rectangle to draw in a window of (`ww`, `wh`) whose top bar ends
    /// at `top`. What is kept is not changed: a window made bigger again gives
    /// the panel its place back.
    pub fn rect(&self, (ww, wh): (f32, f32), top: f32) -> Rect {
        if self.max {
            return clamp(Rect { x: MARGIN, y: top, w: ww - 2.0 * MARGIN, h: wh - top - MARGIN }, (ww, wh));
        }
        clamp(self.free.unwrap_or(Rect { x: ww - DEFAULT_W - MARGIN, y: top, w: DEFAULT_W, h: DEFAULT_H }), (ww, wh))
    }
}

/// `r` inside the window: no smaller than the minimum (but never bigger than
/// the window), then moved in from the edges it is past.
pub fn clamp(r: Rect, (ww, wh): (f32, f32)) -> Rect {
    let w = r.w.max(MIN_W).min(ww.max(0.0));
    let h = r.h.max(MIN_H).min(wh.max(0.0));
    Rect { x: r.x.min(ww - w).max(0.0), y: r.y.min(wh - h).max(0.0), w, h }
}

/// `from` (the rectangle when `grip` was taken) with the pointer (`dx`, `dy`) further on.
pub fn dragged(grip: Grip, from: Rect, dx: f32, dy: f32, window: (f32, f32)) -> Rect {
    let (ww, wh) = window;
    // A resize stops at the window's edge; the other edges stay.
    let height = || (from.h + dy).min(wh - from.y).max(MIN_H);
    let r = match grip {
        Grip::Move => Rect { x: from.x + dx, y: from.y + dy, ..from },
        Grip::Right => Rect { w: (from.w + dx).min(ww - from.x).max(MIN_W), h: height(), ..from },
        Grip::Left => {
            let right = from.x + from.w;
            let w = (from.w - dx).min(right).max(MIN_W);
            Rect { x: right - w, w, h: height(), ..from }
        }
    };
    clamp(r, window)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: (f32, f32) = (1400.0, 900.0);
    const TOP: f32 = 78.0;

    fn at(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    #[test]
    fn the_first_place_is_the_top_right_under_the_top_bar() {
        assert_eq!(Place::default().rect(WINDOW, TOP), at(1400.0 - 640.0 - 8.0, TOP, 640.0, 170.0));
    }

    #[test]
    fn a_stored_rectangle_is_kept_inside_the_window_and_comes_back() {
        let place = Place { free: Some(at(1000.0, 800.0, 700.0, 300.0)), max: false };
        assert_eq!(place.rect(WINDOW, TOP), at(700.0, 600.0, 700.0, 300.0));
        assert_eq!(place.rect((500.0, 200.0), TOP), at(0.0, 0.0, 500.0, 200.0));
        assert_eq!(place.rect((2000.0, 1200.0), TOP), place.free.unwrap());
        assert_eq!(clamp(at(-50.0, -9.0, 10.0, 10.0), WINDOW), at(0.0, 0.0, MIN_W, MIN_H));
        // A window smaller than the smallest panel: the panel is the window.
        assert_eq!(clamp(at(5.0, 5.0, 640.0, 170.0), (300.0, 100.0)), at(0.0, 0.0, 300.0, 100.0));
    }

    #[test]
    fn maximized_fills_the_window_and_keeps_the_free_size() {
        let mut place = Place { free: Some(at(10.0, 100.0, 500.0, 200.0)), max: true };
        assert_eq!(place.rect(WINDOW, TOP), at(8.0, TOP, 1384.0, 900.0 - TOP - 8.0));
        place.max = false;
        assert_eq!(place.rect(WINDOW, TOP), at(10.0, 100.0, 500.0, 200.0));
    }

    #[test]
    fn a_drag_moves_and_the_corners_resize_from_the_other_edge() {
        let from = at(700.0, 100.0, 600.0, 200.0);
        assert_eq!(dragged(Grip::Move, from, -100.0, 50.0, WINDOW), at(600.0, 150.0, 600.0, 200.0));
        assert_eq!(dragged(Grip::Move, from, 9000.0, -9000.0, WINDOW), at(800.0, 0.0, 600.0, 200.0));
        assert_eq!(dragged(Grip::Right, from, 9000.0, 20.0, WINDOW), at(700.0, 100.0, 700.0, 220.0));
        assert_eq!(dragged(Grip::Right, from, -9000.0, -9000.0, WINDOW), at(700.0, 100.0, MIN_W, MIN_H));
        assert_eq!(dragged(Grip::Left, from, -100.0, 9000.0, WINDOW), at(600.0, 100.0, 700.0, 800.0));
        assert_eq!(dragged(Grip::Left, from, 9000.0, 0.0, WINDOW), at(1300.0 - MIN_W, 100.0, MIN_W, 200.0));
        assert_eq!(dragged(Grip::Left, from, -9000.0, 0.0, WINDOW), at(0.0, 100.0, 1300.0, 200.0));
    }

    #[test]
    fn the_place_is_read_as_it_was_written() {
        for place in [Place::default(), Place { free: Some(at(1.5, 2.0, 640.0, 170.0)), max: true }] {
            assert_eq!(Place::from_text(&place.to_text()), place);
        }
        assert_eq!(Place::from_text("free\t1\t2\tNaN\t4\nmax\tyes\nother\n"), Place::default());
    }
}
