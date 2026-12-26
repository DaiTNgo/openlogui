//! The Parsed View: its grid of rows, the column headers above it and the overview ruler beside it
//! (four lanes: Highlight, Level, Match, Marker; the Ruler Lens in `ruler_lens` shows over it).

use crate::ws::*;
use nsh_core::prelude::*;

mod cache;
mod drag;
mod fast_wheel;
mod frame;
mod gutter;
mod header;
mod held_mouse;
mod list;
mod row;
mod ruler_lanes;
mod widths;

pub(crate) use cache::{Cache, block_lines, block_of, with_row_near};
#[cfg(test)]
pub(crate) use cache::with_row;
#[cfg(test)]
pub(crate) use cache::KEPT;
pub(crate) use frame::{FrameIds, bar, content_width, frame, hbar_room, vbar_over};
pub(crate) use gutter::{Gutter, GutterState, gutter, gutter_number};
pub(crate) use header::column_header;
pub(crate) use widths::narrow;
pub use list::{ROW_H, row_h};
pub(crate) use list::{ListKind, row_list};
pub(crate) use row::{Look, PaneRow, look_key, parsed_row};
pub(crate) use ruler_lanes::{lane_color, level_totals, passing_rows, ruler, ruler_marker_hits};
pub(crate) use widths::{ColWidths, FLOOR, LATE_MARK, WidthMemo, auto_fit, column_width, late_tip, line_numbers, refresh_widths, set_width, toggle_fit};

/// The Parsed View: every row of the space shown, read a block at a time.
pub fn grid(w: Ws) -> impl IntoElement {
    row_list(w, ListKind::Main, w.vw.hscroll_w)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use super::widths::{COL_DETECTED, gutter_digits, shown_width};
    use crate::files::reading::ParsedRowColors;
    use crate::kit::tokens::Palette;
    use crate::spaces::SharedSpace;
    use log_core::view_cols::{ManualWidth, ViewCol};
    use std::sync::{Arc, Mutex};

    pub(crate) use crate::spaces::test_support::space_of; // layout shim: ticket 18

    fn screen(cache: &Mutex<Cache>, sp: &SharedSpace, rows: std::ops::Range<usize>) -> usize {
        crate::diagnostics::probe::take();
        for n in rows {
            let msg = with_row(cache, sp, n, |r| r.map(|r| r.message().to_string()));
            assert_eq!(msg.as_deref(), Some(format!("api line {n}").as_str()));
        }
        crate::diagnostics::probe::take().parsed
    }

    #[test]
    fn a_redraw_of_the_rows_on_screen_reads_nothing() {
        let sp = space_of("grid", 1000);
        let cache = Mutex::new(Cache::default());
        // A screen of 40 rows over a block edge (rows 100..140: blocks 64 and 128).
        assert_eq!(screen(&cache, &sp, 100..140), 2);
        // Drawn again (another line chosen, a Search typed): no read.
        assert_eq!(screen(&cache, &sp, 100..140), 0);
        // Scrolled down and back: the block below (192) is read, then nothing.
        assert_eq!(screen(&cache, &sp, 160..200), 1);
        assert_eq!(screen(&cache, &sp, 100..140), 0);
        assert_eq!(screen(&cache, &sp, 120..160), 0);
        // Down the whole space: never more than 4 blocks of 64 kept.
        for start in (0..1000).step_by(40) {
            screen(&cache, &sp, start..(start + 40).min(1000));
            let held = cache.lock().unwrap().held();
            assert!(held <= KEPT, "{held} lines kept");
        }
        // Another build of the space: read again.
        let other = space_of("grid2", 1000);
        assert_eq!(screen(&cache, &other, 960..1000), 1);
    }

    /// Draws rows `rows` with Syntax Color; how many rows were tokenized.
    fn colored(cache: &Mutex<Cache>, sp: &SharedSpace, rows: std::ops::Range<usize>) -> usize {
        crate::diagnostics::probe::take();
        let pal = Palette::of(&log_core::zed_theme::LOG_NSH_LIGHT);
        for n in rows {
            let syn = with_row(cache, sp, n, |r| r.map(|r| r.message_syntax(&pal)));
            assert!(syn.is_some_and(|s| !s.is_empty()), "row {n} colored");
        }
        crate::diagnostics::probe::take().row_syntax
    }

    #[test]
    fn syntax_color_is_worked_out_once_per_row_kept() {
        let sp = space_of("grid_syn", 1000);
        let cache = Mutex::new(Cache::default());
        assert_eq!(colored(&cache, &sp, 100..140), 40);
        // Drawn again (another line chosen, a Search typed): none tokenized.
        assert_eq!(colored(&cache, &sp, 100..140), 0);
        // Scrolled down and back: only the rows not drawn yet.
        assert_eq!(colored(&cache, &sp, 120..160), 20);
        assert_eq!(colored(&cache, &sp, 100..160), 0);
        // A block dropped: its rows go with it, and are tokenized when read again.
        for start in (256..1000).step_by(64) {
            with_row(&cache, &sp, start, |_| ());
        }
        assert_eq!(colored(&cache, &sp, 100..140), 40);
    }

    #[test]
    fn a_miss_drops_the_lines_used_longest_ago() {
        let sp = space_of("grid_lru", 1000);
        let cache = Mutex::new(Cache::default());
        // Blocks A, B, C, D read in that order, then A's first line used again.
        for n in [0, 64, 128, 192, 0] {
            with_row(&cache, &sp, n, |_| ());
        }
        // A miss (block E) drops 64 of the lines used longest ago: the rest of A, not D, not the line used again.
        with_row(&cache, &sp, 256, |_| ());
        assert_eq!(screen(&cache, &sp, 192..256), 0);
        assert_eq!(screen(&cache, &sp, 0..1), 0);
        assert_eq!(screen(&cache, &sp, 1..64), 1);
    }

    #[test]
    fn a_live_batch_reads_only_the_block_it_ends() {
        use crate::spaces::timeline::{Reading, SpaceFile};
        use log_core::index::BytesSource;
        use log_core::index::file::IndexedFile;
        use log_core::parsed_file::ParsedFile;
        let line = |i: usize| format!("2026-12-08 10:{:02}:{:02}.000 INFO api line {i}\n", i / 60 % 60, i % 60);
        let src = Arc::new(BytesSource::new((0..1000).map(line).collect::<String>().into_bytes()));
        let file = ParsedFile::from_indexed(IndexedFile::index_now(src.clone(), Default::default()).unwrap());
        let s = crate::spaces::timeline::Space::of_read("live".into(), vec![SpaceFile::read("app.log".into(), "h:/a".into(), file.clone())], Reading::default(), 4, 2);
        let sp = SharedSpace { id: 1, space: Arc::new(s), part: None };
        let cache = Mutex::new(Cache::default());
        // The newest rows on screen (blocks 896 and 960, cut at 1000).
        assert_eq!(screen(&cache, &sp, 950..1000), 2);
        src.append((1000..1010).map(line).collect::<String>().as_bytes());
        file.indexed.as_ref().unwrap().extend().unwrap();
        let next = SharedSpace { id: 1, space: Arc::new(sp.space.appended(&[1000]).expect("appended")), part: None };
        // The rows kept are not read again; the block cut at the old end is.
        assert_eq!(screen(&cache, &next, 950..960), 0);
        assert_eq!(screen(&cache, &next, 960..1010), 1);
        assert_eq!(screen(&cache, &next, 950..1010), 0);
    }

    #[test]
    fn a_width_set_by_hand_wins_over_auto_and_nothing_is_narrower_than_the_floor() {
        let hand = |px| Some(ManualWidth { px, font: 12.0 });
        let mut seen = 0.0;
        // Auto fits the value; by hand it is as set, however long the value is.
        assert_eq!(shown_width(None, 12.0, 200.0, &mut seen), 200.0);
        assert_eq!(shown_width(hand(90.0), 12.0, 200.0, &mut seen), 90.0);
        assert_eq!(shown_width(hand(500.0), 12.0, 200.0, &mut seen), 500.0);
        // The floor holds for both.
        assert_eq!(shown_width(hand(10.0), 12.0, 200.0, &mut seen), FLOOR);
        assert_eq!(shown_width(None, 12.0, 5.0, &mut 0.0), FLOOR);
        // A width that is no width is Auto.
        assert_eq!(shown_width(hand(0.0), 12.0, 200.0, &mut 0.0), 200.0);
        assert_eq!(shown_width(Some(ManualWidth { px: 90.0, font: 0.0 }), 12.0, 200.0, &mut 0.0), 200.0);
    }

    #[test]
    fn a_width_set_by_hand_follows_the_text_size() {
        let m = Some(ManualWidth { px: 140.0, font: 12.0 });
        assert_eq!(shown_width(m, 12.0, 0.0, &mut 0.0), 140.0);
        assert_eq!(shown_width(m, 15.0, 0.0, &mut 0.0), 175.0);
        assert_eq!(shown_width(m, 6.0, 0.0, &mut 0.0), 70.0);
        // ... but not below the floor.
        assert_eq!(shown_width(m, 2.0, 0.0, &mut 0.0), FLOOR);
    }

    #[test]
    fn an_auto_column_grows_with_its_longest_value_and_does_not_shrink() {
        let mut seen = 0.0;
        assert_eq!(shown_width(None, 12.0, 120.0, &mut seen), 120.0);
        assert_eq!(shown_width(None, 12.0, 260.0, &mut seen), 260.0);
        // Clear, or a file taken out: the longest value is shorter now.
        assert_eq!(shown_width(None, 12.0, 80.0, &mut seen), 260.0);
        assert_eq!(shown_width(None, 12.0, 0.0, &mut seen), 260.0);
        // Longer again than ever.
        assert_eq!(shown_width(None, 12.0, 300.0, &mut seen), 300.0);
        // Fit again (what `auto_fit` does: forget `seen`): as wide as the value now.
        seen = 0.0;
        assert_eq!(shown_width(None, 12.0, 80.0, &mut seen), 80.0);
        // A column by hand keeps the width while `seen` follows the values.
        let mut seen = 0.0;
        let m = Some(ManualWidth { px: 100.0, font: 12.0 });
        assert_eq!(shown_width(m, 12.0, 300.0, &mut seen), 100.0);
        assert_eq!(seen, 300.0);
    }

    #[test]
    fn the_gutter_has_room_for_an_even_number_of_digits_from_four() {
        for (number, digits) in [(0, 4), (1, 4), (9_999, 4), (10_000, 6), (999_999, 6), (1_000_000, 8), (99_999_999, 8), (100_000_000, 10)] {
            assert_eq!(gutter_digits(number), digits, "{number}");
        }
    }

    #[test]
    fn a_column_is_found_by_its_key() {
        let w = ColWidths { gutter: 9.0, numbers: true, time: 1.0, source: 2.0, level: 3.0, module: 4.0, det: vec![("pid".into(), 5.0)] };
        let by_key: Vec<f32> = ["time", "source", "level", "module", "pid", "other"].iter().map(|k| w.of_key(k)).collect();
        assert_eq!(by_key, vec![1.0, 2.0, 3.0, 4.0, 5.0, COL_DETECTED]);
        assert_eq!(w.of(&ViewCol::Field("pid".into())), w.of_key("pid"));
    }

    #[test]
    fn a_late_line_says_how_much_earlier_it_is_than_the_newest_line_above() {
        assert_eq!(late_tip(1.4), "1.4 s earlier than the newest line above");
        assert_eq!(late_tip(0.25), "250 ms earlier than the newest line above");
        assert_eq!(late_tip(125.0), "2 m 05 s earlier than the newest line above");
    }
}
