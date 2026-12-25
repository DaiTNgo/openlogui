//! Painting a Match: colors, pieces of a long message, the field's segments.

use nsh_base::theme;
use crate::kit::tokens::Palette;
use crate::kit::*;
use crate::kit::text_layers::{Paint, Span, hit_spans, render_layers};
use crate::kit::text_layers::layer;
use log_core::search_color::{CURRENT_MATCH_OPACITY, MATCH_OPACITY};
use log_core::search_expr;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::ops::Range;
use super::Bad;
use super::Compiled;

/// The color behind a Match: stronger on the selected row. A data color (`0xRRGGBB`, a phrase hue) laid over
/// the page ground of the Palette at the opacity.
pub fn hit_bg(p: &Palette, color: u32, current: bool) -> u32 {
    crate::kit::colors::tint_on(p, color, if current { CURRENT_MATCH_OPACITY } else { MATCH_OPACITY })
}

/// What a Focus Tab paints over Search's Matches: its Find's finds, each in
/// its Phrase's color as Search's Matches are (stronger on the find ↑↓ stands
/// on). The Main View has none (`Finds::default()`).
#[derive(Clone, Copy, Default)]
pub struct Finds<'a> {
    pub find: Option<&'a Compiled>,
    /// The cell holds the find ↑↓ stands on.
    pub here: bool,
    /// The Focus Tab's names for the painted stretches in a build for tests:
    /// `<id>-hit-k` for Search's and `<id>-find-k` for Find's (the Main View's
    /// is `<id>-k`).
    pub named: bool,
}

/// A cell's text in `color` with its Matches painted behind, and Markers
/// and Text Highlights (`marks`: bytes of `s`, colors) behind the text;
/// `id` names the painted stretches (`<id>-0`, `<id>-1`, ...) for tests:
/// made only in a build for tests, and only when there is a Match.
pub fn painted_marked(p: &Palette, s: &str, color: u32, hl: Option<&Compiled>, current: bool, id: impl FnOnce() -> String, marks: &[(Range<usize>, u32)], finds: Finds) -> Text {
    painted_spans(p, s, &[], marks, color, hl, current, id, finds)
}

/// A message cell: its Syntax Color (`syn`, the row's kept spans, none
/// when Settings switched it off), its Matches, and Markers and Text
/// Highlights (`marks`: bytes of `s`, colors) behind the text; a Match
/// paints over a Marker.
#[allow(clippy::too_many_arguments)]
pub fn painted_message(p: &Palette, s: &str, size: f32, syn: &[Span], hl: Option<&Compiled>, current: bool, id: impl FnOnce() -> String, marks: &[(Range<usize>, u32)], finds: Finds) -> Text {
    painted_spans(p, s, syn, marks, p.syn_text(), hl, current, id, finds).text_size(px(size))
}

/// The one painter of a cell's text, in both views: Syntax Color, Search's
/// Matches, Find's finds (over Search's), Markers and Text Highlights behind.
/// Each Match is in its Phrase's color, stronger on the current line (`current`);
/// each find likewise, stronger on the one stood on (`finds.here`).
#[allow(clippy::too_many_arguments)]
fn painted_spans(p: &Palette, s: &str, syn: &[Span], marks: &[Span], color: u32, hl: Option<&Compiled>, current: bool, id: impl FnOnce() -> String, finds: Finds) -> Text {
    let hits = hl.map(|c| hit_spans(&c.ranges(s), |i| c.color(i))).unwrap_or_default();
    let found = finds.find.map(|c| hit_spans(&c.ranges(s), |i| c.color(i))).unwrap_or_default();
    let id = (!(hits.is_empty() && found.is_empty()) && crate::diagnostics::probe::row_ids()).then(id);
    let mut paint = painter(p, id, current, finds);
    render_layers(s, log_mono("").text_color(rgb(color)), 0..s.len(), &[syn, &hits, &found, marks], &mut paint)
}

/// How each stretch of a cell is drawn from its layers (Syntax Color, a
/// Match, a find, a Marker), numbering the Matches and finds for tests.
fn painter(p: &Palette, id: Option<String>, current: bool, finds: Finds) -> impl FnMut(&[Option<u32>]) -> Paint {
    let (mut kh, mut kf) = (0usize, 0usize);
    move |on| {
        let (fg, hit, find, mark) = (on[0], on[1], on[2], on[3]);
        let (bg, name) = if let Some(c) = find {
            kf += 1;
            (Some(hit_bg(p, c, finds.here)), Some(("find", kf - 1)))
        } else if let Some(c) = hit {
            kh += 1;
            (Some(hit_bg(p, c, current)), Some(("hit", kh - 1)))
        } else {
            (mark, None)
        };
        let id = name.and_then(|(what, k)| id.as_ref().map(|id| if finds.named { format!("{id}-{what}-{k}") } else { format!("{id}-{k}") }));
        Paint { fg, bg, hit: name.is_some(), id }
    }
}

/// Bytes of a MESSAGE longer than this are drawn in pieces (`painted_pieces`).
pub const PIECES_AFTER: usize = 512;
/// The bytes of one piece (cut at a character's start).
pub const PIECE: usize = 512;

/// `s` cut into stretches of about `piece` bytes, each starting and ending
/// on a character's boundary.
pub fn pieces_of(s: &str, piece: usize) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut a = 0;
    while a < s.len() {
        let mut b = (a + piece.max(1)).min(s.len());
        while !s.is_char_boundary(b) {
            b += 1;
        }
        out.push(a..b);
        a = b;
    }
    out
}

/// A long MESSAGE as `painted_message` draws it, but as one text per
/// stretch of `PIECE` bytes (each with its place in `s`), side by side.
/// The renderer draws each text into a picture as wide as the text: one
/// picture of a line 100,000 points wide costs tens of MB a row, while the
/// pieces out of sight are not drawn at all. Matches and finds are looked
/// for in the whole of `s`, so one across two pieces is painted in both;
/// nothing of the text is left out.
#[allow(clippy::too_many_arguments)]
pub fn painted_pieces(p: &Palette, s: &str, size: f32, syn: &[Span], hl: Option<&Compiled>, current: bool, id: impl FnOnce() -> String, marks: &[(Range<usize>, u32)], finds: Finds) -> Vec<(Range<usize>, Text)> {
    let hits = hl.map(|c| hit_spans(&c.ranges(s), |i| c.color(i))).unwrap_or_default();
    let found = finds.find.map(|c| hit_spans(&c.ranges(s), |i| c.color(i))).unwrap_or_default();
    let id = (!(hits.is_empty() && found.is_empty()) && crate::diagnostics::probe::row_ids()).then(id);
    let mut paint = painter(p, id, current, finds);
    pieces_of(s, PIECE)
        .into_iter()
        .map(|r| {
            let t = render_layers(s, log_mono("").text_color(theme().syn_text()), r.clone(), &[syn, &hits, &found, marks], &mut paint).text_size(px(size));
            (r, t)
        })
        .collect()
}

/// The field's text as stretches: each Phrase in its color (darkened as far as it takes to read), the operators
/// grey, and the wrong part with a red wavy underline. The other stretches are
/// transparent: only the Phrases are written over the input's text. `compiled` is the Search in use
/// (`Matches::compiled`), already compiled from the field by `install`: it
/// colors the Phrases only while it was compiled from this very text, so a
/// keystroke never compiles the Search a second time.
pub fn field_segments(p: &Palette, text: &str, regex: bool, bad: Option<&Bad>, compiled: Option<&Compiled>) -> Vec<(Range<usize>, Option<u32>, bool)> {
    let mut colored: Vec<Span> = Vec::new();
    if bad.is_none() {
        if let Some(c) = compiled.filter(|c| c.compiled_from(text, regex)) {
            if regex {
                colored.push((0..text.len(), c.color(0)));
            } else {
                let keys: Vec<String> = search_expr::phrase_spans(text).into_iter().map(|(_, k)| k).collect();
                let mut distinct: Vec<&str> = Vec::new();
                for k in &keys {
                    if !distinct.contains(&k.as_str()) {
                        distinct.push(k);
                    }
                }
                for (r, k) in search_expr::phrase_spans(text) {
                    let i = distinct.iter().position(|d| *d == k).unwrap_or(0);
                    colored.push((r, c.color(i)));
                }
            }
        }
    }
    let wrong: Vec<Span> = bad.map(|b| if b.span.is_empty() || b.span.end > text.len() { 0..text.len() } else { b.span.clone() }).map(|r| (r, 0)).into_iter().collect();
    layer(text, 0..text.len(), &[&colored, &wrong])
        .into_iter()
        .map(|g| (g.range, g.on[0].map(|c| crate::kit::ansi::readable(p, c, p.bg())), g.on[1].is_some()))
        .collect()
}
