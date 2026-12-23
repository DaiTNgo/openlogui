//! The paint of a Log Space's rows: what each Highlight Rule gives a row.
//! Types and helpers only; the pass that runs them (with the Filter's, one
//! `Filter`, off the UI thread) stays in `filter/compute.rs` (R12: one pass for speed).

use log_core::filter_index::ViewIndexRead;
use log_core::highlight::{HighlightRule, paint_rows_cancellable};
use log_core::palette::Tone;
use log_core::rows::Rows;
use log_core::search_expr::{Matcher, parse};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

pub use log_core::hl_rule::{ColInfo, RULE_COLOR_NAMES, Rule, RuleKind, parse_rule, rule_colors_for};

/// The six swatches of a new Highlight Rule in the Theme in use.
pub fn rule_colors() -> [u32; 6] {
    rule_colors_for(tone())
}

/// The Highlight Palette's tone for the Theme in use (engine thread: `dark()`).
pub(crate) fn tone() -> Tone {
    crate::kit::colors::tone()
}

/// How much of a rule's color a painted row shows: light enough that every
/// Syntax Color and level color on it still reads (4.5:1). A dark Theme's
/// light text needs a darker ground: less of the (pale) rule color.
pub const ROW_ALPHA: f32 = crate::kit::alpha::ROW_PAINT;
pub const ROW_ALPHA_DARK: f32 = crate::kit::alpha::ROW_PAINT_DARK;

/// The ground of a row a rule paints: its color, lighter. The swatches keep the full color.
pub fn row_ground(color: u32) -> u32 {
    let p = crate::kit::tokens::Palette::now();
    row_ground_on(p.bg(), color, p.is_dark())
}

/// [`row_ground`] on a page of color `bg`.
pub fn row_ground_on(bg: u32, color: u32, dark: bool) -> u32 {
    crate::kit::colors::mix(bg, color, if dark { ROW_ALPHA_DARK } else { ROW_ALPHA })
}

/// The paint of each row of one Log Space: a byte per row (0: none, else the
/// place of the color in `colors`, from 1).
#[derive(Clone, Debug)]
pub struct Paints {
    pub(crate) space: u64,
    pub(crate) seq: u64,
    /// `seq` of the paint of all rows this one grew from (its own when it painted all rows): equal
    /// `base` of one Log Space says the bytes of the rows both cover are the same, those merged in
    /// above the end apart (`Space::rows_shared_with`) (`ruler_lanes`).
    pub(crate) base: u64,
    pub(crate) rows: Arc<Vec<u8>>,
    pub(crate) colors: Vec<u32>,
    /// The id of the rule at each place of `colors` (the rules on, in list order).
    pub(crate) ids: Vec<u64>,
}

impl PartialEq for Paints {
    fn eq(&self, o: &Self) -> bool {
        self.space == o.space && self.seq == o.seq
    }
}

impl Paints {
    /// The byte of each row: the place of the rule that won it, from 1; 0 none.
    pub(crate) fn bytes(&self) -> &[u8] {
        &self.rows
    }

    /// The color of the rule that won row `row`, if one did.
    pub(crate) fn color_at(&self, row: usize) -> Option<u32> {
        let place = *self.rows.get(row)?;
        self.colors.get((place as usize).checked_sub(1)?).copied()
    }

    /// The places (as the bytes of [`Paints::bytes`] say them) of the rules `ids`.
    pub(crate) fn places_of(&self, ids: &[u64]) -> Vec<u8> {
        self.ids.iter().enumerate().filter(|(_, id)| ids.contains(id)).map(|(i, _)| (i + 1).min(255) as u8).collect()
    }

    /// The background a rule paints row `n` of space `space` with.
    pub fn color(&self, space: u64, n: usize) -> Option<u32> {
        if self.space != space {
            return None;
        }
        let at = *self.rows.get(n)?;
        at.checked_sub(1).and_then(|i| self.colors.get(i as usize)).copied()
    }
}

/// The byte of each row: the first rule in the list that matches it, from 1.
/// The rows are painted in parts across the cores; `None` once `cancel` is
/// set (the rules changed again).
pub(crate) fn paint<R: Rows + ?Sized>(rules: &[Rule], rows: &R, idx: &ViewIndexRead, cancel: &AtomicBool) -> Option<Vec<u8>> {
    paint_from(rules, rows, Some(idx), 0, cancel)
}

/// [`paint`] for the rows from `from` on only: the bytes of rows `from..`, to go after the
/// bytes of the rows before (`highlight::grow`). A row's byte reads that row and its Parent Line
/// (above it), never a row below, so the bytes of the rows before do not change when rows are added.
pub(crate) fn paint_from<R: Rows + ?Sized>(rules: &[Rule], rows: &R, idx: Option<&ViewIndexRead>, from: usize, cancel: &AtomicBool) -> Option<Vec<u8>> {
    let probe = crate::diagnostics::probe::paint_started();
    let out = paint_run(rules, rows, idx, from, cancel);
    crate::diagnostics::probe::paint_ended(probe, out.is_some(), rows.len().saturating_sub(from));
    out
}

fn paint_run<R: Rows + ?Sized>(rules: &[Rule], rows: &R, idx: Option<&ViewIndexRead>, from: usize, cancel: &AtomicBool) -> Option<Vec<u8>> {
    let n = rows.len();
    let from = from.min(n);
    // Column rules go through log_core's paint (by value ids where the index keeps them).
    let col: Vec<(usize, HighlightRule)> = rules
        .iter()
        .enumerate()
        .filter_map(|(i, r)| match &r.kind {
            RuleKind::Column(h) => Some((i, h.clone())),
            _ => None,
        })
        .collect();
    let col_rules: Vec<HighlightRule> = col.iter().map(|(_, h)| h.clone()).collect();
    let by_col = paint_rows_cancellable(&col_rules, rows, idx, from, cancel)?;
    let exprs: Vec<(usize, Matcher)> = rules
        .iter()
        .enumerate()
        .filter_map(|(i, r)| match &r.kind {
            RuleKind::Expr(t) => parse(t).ok().flatten().map(|e| (i, Matcher::compile(&e))),
            _ => None,
        })
        .collect();
    let byte = |row: usize| {
        let c = by_col.get(row - from).map(|p| col[p.rule].0);
        let first_expr = c.unwrap_or(usize::MAX);
        let e = if exprs.iter().any(|(i, _)| *i < first_expr) {
            rows.get(row).and_then(|entry| exprs.iter().take_while(|(i, _)| *i < first_expr).find(|(_, m)| m.is_match(&entry.raw_line)).map(|(i, _)| *i))
        } else {
            None
        };
        e.or(c).map_or(0, |i| (i + 1).min(255) as u8)
    };
    let parts = log_core::par::map_parts(from..n, cancel, |part| part.map(byte).collect::<Vec<u8>>())?;
    Some(parts.concat())
}
