//! The columns' widths: defaults, fitted to the longest value, set by hand, and the late-line mark.

use log_core::view_cols::{ManualWidth, ViewCol};
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;

// ----- the Parsed View grid -------------------------------------------------

// Each column's width before a space's lines are counted (`col_widths` then
// fits them to the longest value): the Main View's own, not steps of a scale.
pub(crate) const COL_TIME: f32 = 196.0;
pub(crate) const COL_LEVEL: f32 = 62.0;
pub(crate) const COL_MODULE: f32 = 160.0;
pub(crate) const COL_SOURCE: f32 = 130.0;
pub(crate) const COL_DETECTED: f32 = 110.0;

/// How wide each column is, in both views: the width set by hand, else (Auto)
/// as wide as the longest value it holds, never narrower than its header; not
/// narrower than `FLOOR`. A value wider than its column is cut ("…").
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct ColWidths {
    /// The Gutter's, no column's: room for the digits of the line numbers ([`gutter_width`]).
    pub gutter: f32,
    /// The Gutter shows its line numbers (the Columns panel's switch).
    pub numbers: bool,
    pub time: f32,
    pub source: f32,
    pub level: f32,
    pub module: f32,
    /// The other columns shown (a Log Format's fields, Detected Fields switched on), by key.
    pub det: Vec<(String, f32)>,
}

impl Default for ColWidths {
    fn default() -> Self {
        ColWidths { gutter: gutter_width(GUTTER_DIGITS), numbers: true, time: COL_TIME, source: COL_SOURCE, level: COL_LEVEL, module: COL_MODULE, det: Vec::new() }
    }
}

impl ColWidths {
    pub fn det(&self, key: &str) -> f32 {
        self.det.iter().find(|(k, _)| k == key).map_or(COL_DETECTED, |(_, w)| *w)
    }

    /// How wide the column of key `key` ([`ViewCol::key`]) is.
    pub fn of_key(&self, key: &str) -> f32 {
        match key {
            "time" => self.time,
            "source" => self.source,
            "level" => self.level,
            "module" => self.module,
            k => self.det(k),
        }
    }

    /// How wide column `c` is.
    pub fn of(&self, c: &ViewCol) -> f32 {
        match c {
            ViewCol::Time => self.time,
            ViewCol::Source => self.source,
            ViewCol::Level => self.level,
            ViewCol::Module => self.module,
            ViewCol::Field(k) | ViewCol::Detected(k) => self.det(k),
        }
    }
}

/// The fewest digits the Gutter has room for, and how many more each step adds:
/// two at a time, so a log that grows seldom moves its columns.
const GUTTER_DIGITS: usize = 4;
const GUTTER_STEP: usize = 2;
/// The Gutter beside its number: the Error / Warn triangle with the space
/// around it (6 + 8 + 4), 8 on the right, and the Gutter's own border (1).
const GUTTER_REST: f32 = 27.0;
/// The Gutter without its numbers: the + (2 to 18), the triangle after it
/// (20 to 28), 3 on the right and the border.
const GUTTER_BARE: f32 = 32.0;

/// How many digits the Gutter has room for when its largest number is `number`.
pub(crate) fn gutter_digits(number: usize) -> usize {
    let digits = number.max(1).ilog10() as usize + 1;
    digits.max(GUTTER_DIGITS).next_multiple_of(GUTTER_STEP)
}

/// How wide the Gutter is with room for `digits`, at the size its numbers are
/// drawn at: `text_xs`, whatever the Data Font Size is.
fn gutter_width(digits: usize) -> f32 {
    let digit = font::TEXT_XS * crate::kit::data_font::scale() * font::MONO_ADVANCE;
    (GUTTER_REST + digits as f32 * digit).ceil()
}

/// How wide a column's header is: its name (11 pt, semibold) and, for a
/// Detected Field, "detected", with the header's padding.
fn header_width(name: &str, detected: bool) -> f32 {
    2.0 * sp::MD + log_core::text_metrics::text_cells(name) as f32 * font::CAP_CHAR_W * crate::kit::data_font::scale() + if detected { sp::XS + DETECTED_TAG_W } else { 0.0 }
}

/// About how wide the "detected" tag of a Detected Field's header is: eight
/// sans characters of about 0.55 em at its size (`column_header`).
const DETECTED_TAG_W: f32 = 8.0 * 0.55 * font::TEXT_XS;

/// The least a column is wide, Manual or Auto: room to press its Column
/// Resize Handle and to open its header's menu. There is no most.
pub(crate) const FLOOR: f32 = 40.0;

/// The text size the Main View's rows are drawn at now, which a Manual width
/// follows (`ManualWidth::font`): the Data Font Size setting.
fn font_now(_w: Ws) -> f32 {
    crate::kit::data_font::drawn_size()
}

/// What the widths of the columns remember while the window is open (none of
/// it is kept: a Log Space opened again counts its lines again).
#[derive(Default)]
pub(crate) struct WidthMemo {
    /// The text size and row height (Density) that `seen` is for: another one
    /// forgets it, so the Auto columns fit again.
    pub(crate) look: (u32, u32),
    /// The widest each Auto column has been in a Log Space (a view's
    /// `SharedSpace::key`), by column key: an Auto column grows with its
    /// longest value but does not shrink (Clear, a file taken out) until it is
    /// fit again.
    pub(crate) seen: std::collections::BTreeMap<u64, std::collections::BTreeMap<String, f32>>,
    /// The most digits the Gutter had room for in a Log Space, by the same
    /// key: it grows with the line numbers and does not shrink.
    gutter: std::collections::BTreeMap<u64, usize>,
    /// What the last run of the width effect saw but the lines.
    basis: Option<Basis>,
    /// A frame is asked for, to show the widths that the lines gave.
    scheduled: bool,
}

/// What the widths of the columns depend on, but the lines: when it changes,
/// the user did it (or another Log Space shows), and the widths show at once.
#[derive(Clone, PartialEq)]
struct Basis {
    pub(crate) key: u64,
    pub(crate) look: (u32, u32),
    pub(crate) cols: Vec<ViewCol>,
    manual: std::collections::BTreeMap<String, ManualWidth>,
    numbers: bool,
}

/// How wide a column is shown. `fit` is what Auto-fit gives it now, `seen`
/// the widest Auto has been (taken up to `fit`, never below the floor); a
/// Manual width, scaled to text size `font`, wins over Auto; the floor holds
/// for both.
pub(crate) fn shown_width(manual: Option<ManualWidth>, font: f32, fit: f32, seen: &mut f32) -> f32 {
    *seen = (*seen).max(fit.max(FLOOR));
    match manual {
        // (A width read from a file that is no width: Auto.)
        Some(m) if m.px > 0.0 && m.font > 0.0 => (m.px * font / m.font).max(FLOOR),
        _ => *seen,
    }
}

/// The widths of the shown space's columns, from the longest value of each
/// (counted when the lines were indexed: nothing is read), the widths set by
/// hand taking the place of those.
pub(crate) fn col_widths(w: Ws) -> ColWidths {
    measure(w).0
}

/// The Gutter shows line numbers: one choice for every Log Space, kept over a
/// restart (`prefs::LINE_NUMBERS_HIDDEN`).
pub(crate) fn line_numbers(w: Ws) -> bool {
    w.set.prefs().with(|p| !p.switch(log_core::prefs::LINE_NUMBERS_HIDDEN))
}

/// [`col_widths`] and what it depended on.
fn measure(w: Ws) -> (ColWidths, Basis) {
    let cols = crate::view::actions::view_cols(w);
    let manual = w.vw.cols.with(|c| c.widths.clone());
    let font = font_now(w);
    let look = (font.to_bits(), w.set.prefs().with(|p| crate::view::grid::row_h(p)).to_bits());
    let numbers = line_numbers(w);
    let found = w.file.with(|f| f.as_ref().map(|f| (f.key(), f.space.max_chars(), f.space.largest_number())));
    let basis = Basis { key: found.as_ref().map_or(0, |(k, ..)| *k), look, cols: cols.clone(), manual: manual.clone(), numbers };
    let Some((key, max, number)) = found else {
        let mut none = ColWidths { numbers, ..ColWidths::default() };
        if !numbers {
            none.gutter = GUTTER_BARE;
        }
        return (none, basis);
    };
    let det: Vec<&ViewCol> = cols.iter().filter(|c| matches!(c, ViewCol::Field(_) | ViewCol::Detected(_))).collect();
    // A cell's padding (8 on each side), and a character to spare.
    let fit = |chars: usize, name: &str, detected: bool| (2.0 * sp::MD + (chars as f32 + 1.0) * crate::kit::data_font::char_w()).max(header_width(name, detected)).max(FLOOR).ceil();
    let widths = w.vw.width_memo.with(|memo| {
        if memo.look != look {
            memo.look = look;
            memo.seen.clear();
        }
        let digits = memo.gutter.entry(key).or_default();
        *digits = (*digits).max(gutter_digits(number));
        let gutter = if numbers { gutter_width(*digits) } else { GUTTER_BARE };
        let seen = memo.seen.entry(key).or_default();
        let mut one = |k: &str, fit: f32| shown_width(manual.get(k).copied(), font, fit, seen.entry(k.to_string()).or_insert(0.0));
        ColWidths {
            gutter,
            numbers,
            // With a Clock Offset in force, room for it beside the time (` +1.20s`); and room for
            // the ↩ of a Late Line.
            time: one("time", fit(max.timestamp + crate::live::ui::time_extra_chars(w) + late_extra_chars(w), "TIMESTAMP", false)),
            source: one("source", fit(max.source, "SOURCE", false)),
            level: one("level", fit(max.level, "LEVEL", false)),
            module: one("module", fit(max.module, "MODULE", false)),
            det: det
                .iter()
                .map(|c| {
                    let k = c.key();
                    let chars = max.fields.get(&log_core::model::FieldKey::new(k)).copied().unwrap_or(0);
                    (k.to_string(), one(k, fit(chars, &c.name(), matches!(c, ViewCol::Detected(_)))))
                })
                .collect(),
        }
    });
    (widths, basis)
}

/// The mark in front of the time of a Late Line.
pub(crate) const LATE_MARK: &str = "\u{21A9}";

/// How many more characters the TIMESTAMP column needs for the mark of a Late Line: the mark
/// and a space, in a Log Space of several files whose Row Order is not Time (the only ones
/// that have Late Lines). Not tracked.
fn late_extra_chars(w: Ws) -> usize {
    let any = w.file.with_untracked(|f| f.as_ref().is_some_and(|f| f.space.is_merged() && !f.space.row_order().is_time()));
    if any { 2 } else { 0 }
}

/// What the TIMESTAMP cell of a Late Line says when hovered: how much earlier than the newest line above it is.
pub(crate) fn late_tip(secs: f64) -> String {
    format!("{} earlier than the newest line above", log_core::duration_fmt::format_duration((secs * 1000.0).round() as i64, true))
}

/// The width effect's work (`lib.rs`): the widths of the columns now into
/// `w.widths`. What the user did (a width set, a column switched, another Log
/// Space) shows at once; what the lines gave (a Live batch, an index that
/// goes on) is gathered into one change for the next frame, so a burst of
/// batches draws the rows once.
pub(crate) fn refresh_widths(w: Ws) {
    let (widths, basis) = measure(w);
    let by_user = w.vw.width_memo.with(|m| {
        let same = m.basis.as_ref() == Some(&basis);
        if !same {
            m.basis = Some(basis);
        }
        !same
    });
    if w.widths.with_untracked(|v| *v == widths) {
        return;
    }
    if by_user {
        w.vw.widths.set(widths);
        return;
    }
    if w.vw.width_memo.with(|m| std::mem::replace(&mut m.scheduled, true)) {
        return;
    }
    // Under the window's owner, not this effect's: its next run would end the wait.
    w.root.run(|| {
        request_animation_frame(move |_| {
            w.vw.width_memo.with(|m| m.scheduled = false);
            show_widths(w);
        });
    });
}

/// The widths of the columns now into `w.widths`, if they are not there.
fn show_widths(w: Ws) {
    let widths = untracked(|| col_widths(w));
    if w.widths.with_untracked(|v| *v != widths) {
        w.vw.widths.set(widths);
    }
}

/// How wide column `key` is shown now (what a drag of its handle starts from).
pub(crate) fn column_width(w: Ws, key: &str) -> f32 {
    w.widths.with_untracked(|wd| wd.of_key(key))
}

/// Column `key` is `px` wide from now on, by hand (not below the floor), at
/// the text size now; shown at once, in both views.
pub(crate) fn set_width(w: Ws, key: &str, px: f32) {
    let px = if px.is_finite() { px.max(FLOOR) } else { FLOOR };
    let font = font_now(w);
    w.vw.cols.update(|c| c.set_width(key, px, font));
    show_widths(w);
}

/// A double click on the handle of column `key`: an Auto column wider than its
/// header narrows to it (by hand); a width set by hand goes back to Auto-fit.
/// An Auto column already that narrow stays Auto, so it still grows.
pub(crate) fn toggle_fit(w: Ws, key: &str) {
    if w.vw.cols.with_untracked(|c| c.manual(key).is_some()) {
        return auto_fit(w, Some(key));
    }
    narrow(w, key);
}

/// An Auto column wider than its header, or one set by hand, as narrow as its header (by hand).
pub(crate) fn narrow(w: Ws, key: &str) {
    let cols = untracked(|| crate::view::actions::view_cols(w));
    let Some(c) = cols.iter().find(|c| c.key() == key) else { return };
    let narrow = header_width(&c.name(), matches!(c, ViewCol::Detected(_))).max(FLOOR).ceil();
    if column_width(w, key) > narrow {
        set_width(w, key, narrow);
    }
}

/// Column `key` (None: every column) back to Auto-fit: as wide as its longest
/// value, however wide it has been; shown at once.
pub(crate) fn auto_fit(w: Ws, key: Option<&str>) {
    // Counted again from the longest value now (`measure` sets it back to the fit).
    if let Some(space) = w.file.with_untracked(|f| f.as_ref().map(|f| f.key())) {
        w.vw.width_memo.with(|m| {
            if let Some(seen) = m.seen.get_mut(&space) {
                match key {
                    Some(k) => {
                        seen.remove(k);
                    }
                    None => seen.clear(),
                }
            }
        });
    }
    w.vw.cols.update(|c| match key {
        Some(k) => c.auto_fit(k),
        None => c.auto_fit_all(),
    });
    show_widths(w);
}
