//! Markers and Text Highlights: the text menu, painting, marking text.

use nsh_base::theme;
use crate::kit::{InDock, cap, color_mark, compact_card, list_row, mono, remove_btn, shortcut_in, sp, switch, with_key};
use crate::files::paths::Platform;
use crate::bottom::FpTab;
use crate::ws::Ws;
use log_core::filter::FilterState;
use log_core::highlight::MESSAGE_COLUMN;
use log_core::keymap::{Command as K, Keymap};
use log_core::palette::{HighlightColor, Hue, Shade};
use log_core::text_highlight::add_text_highlight;
use nsh_core::element::desktop::MenuItem;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use super::{Bookmark, Kept, Marks, TextSel};

/// The colors of "Mark here" and "Everywhere", in the order M cycles them.
pub const SWATCHES: [Hue; 6] = [Hue::Orange, Hue::Amber, Hue::Green, Hue::Cyan, Hue::Purple, Hue::Pink];
pub const SWATCH_NAMES: [&str; 6] = ["Orange", "Amber", "Green", "Cyan", "Purple", "Pink"];

/// Where a cell's text is in its row's stored line (bytes), to count a
/// Marker on it from there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CellAt {
    /// Known from splitting the line into cells.
    At(usize),
    /// Not known: where the text is in the line, if it is there once.
    Find,
    /// Not known: the last place the text is in the line (a message ends it).
    FindLast,
    /// Not text of the line (the SOURCE column's file name): copied, not painted.
    Outside,
}

impl CellAt {
    /// Where `shown` starts in `raw`.
    pub fn resolve(self, raw: &str, shown: &str) -> Option<usize> {
        match self {
            CellAt::At(at) => Some(at),
            CellAt::Find if !shown.is_empty() => raw.find(shown).filter(|&i| raw[i + 1..].find(shown).is_none()),
            CellAt::FindLast if !shown.is_empty() => raw.rfind(shown),
            _ => None,
        }
    }
}

/// What the Selection Menu offers besides Copy (the system's): the colors
/// when the text is in one line, and the removals of what it is on.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct TextMenu {
    pub colors: bool,
    /// The selection is on a Marker.
    pub marker: bool,
    /// The selection is on this Text Highlight (its key).
    pub highlight: Option<String>,
    /// The selection is text of a MESSAGE cell: "Hide lines containing …" (Scope).
    pub hide: Option<String>,
}

/// The items of the Selection Menu after Copy; `None` is a separator.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TextAct {
    Mark,
    Everywhere,
    Color,
    RemoveMarker,
    RemoveHighlight,
    /// "Hide lines containing “…”": the text goes in the Scope's Message card, hidden.
    HideLines,
    /// "Focus on lines containing “…”": the text goes in the Filter's Message card, shown
    /// (or comes out of it when it is there already).
    FocusLines,
}

impl TextAct {
    /// Its menu label, with its shortcut in `km` as `platform` writes it.
    pub fn label(self, km: &Keymap, platform: Platform) -> String {
        let keyed = |name: &str, k: K| with_key(name, &shortcut_in(km, k, platform));
        match self {
            TextAct::Mark => keyed("Mark here", K::AddMarker),
            TextAct::Everywhere => keyed("Highlight everywhere", K::HighlightEverywhere),
            TextAct::Color => keyed("Color…", K::ColorSelection),
            TextAct::RemoveMarker => "Remove marker".to_string(),
            TextAct::RemoveHighlight => "Remove highlight".to_string(),
            TextAct::HideLines => "Hide lines containing…".to_string(),
            TextAct::FocusLines => "Focus on lines containing…".to_string(),
        }
    }
}

/// The label of "Focus on …" of a cell value in the Line Menu: it says "Stop
/// focusing on …" when the Filter shows the value already.
pub(super) fn focus_value_label(column: &str, value: &str, focused: bool) -> String {
    format!("{} {column} “{value}”", if focused { "Stop focusing on" } else { "Focus on" })
}

/// The label of the Selection Menu's focus item for message text `text`.
fn focus_text_label(text: &str, focused: bool) -> String {
    format!("{} lines containing “{}”", if focused { "Stop focusing on" } else { "Focus on" }, crate::live::scope::short(text))
}

/// The text of the Filter's Message card that `text` is (any case) and the
/// card shows, as it was typed.
fn shown_message_text(f: &FilterState, text: &str) -> Option<String> {
    let folded = log_core::unicode_text::fold(text.trim());
    f.column(MESSAGE_COLUMN)?.condition.custom.iter().find(|t| log_core::unicode_text::fold(t) == folded).cloned()
}

/// Adds `text` to the Filter's Message card as a shown text (one hidden
/// there already is shown instead). False when it is blank or shown already.
fn focus_on_message_text(f: &mut FilterState, text: &str) -> bool {
    if shown_message_text(f, text).is_some() {
        return false;
    }
    let folded = log_core::unicode_text::fold(text.trim());
    let hidden = f.column(MESSAGE_COLUMN).and_then(|c| c.hidden_custom.iter().find(|t| log_core::unicode_text::fold(t) == folded).cloned());
    if let Some(t) = hidden {
        f.remove_custom(MESSAGE_COLUMN, &t);
    }
    f.add_custom(MESSAGE_COLUMN, text)
}

/// Takes `text` out of the Filter's Message card when the card shows it.
fn stop_focusing_message_text(f: &mut FilterState, text: &str) -> bool {
    match shown_message_text(f, text) {
        Some(t) => {
            f.remove_custom(MESSAGE_COLUMN, &t);
            true
        }
        None => false,
    }
}

/// Copy, then the colors, then the removals: what the menu adds to Copy.
pub fn text_menu_items(m: &TextMenu) -> Vec<Option<TextAct>> {
    if !m.colors {
        return Vec::new();
    }
    let mut out = vec![Some(TextAct::Mark), Some(TextAct::Everywhere), None, Some(TextAct::Color)];
    if m.marker || m.highlight.is_some() {
        out.push(None);
    }
    if m.marker {
        out.push(Some(TextAct::RemoveMarker));
    }
    if m.highlight.is_some() {
        out.push(Some(TextAct::RemoveHighlight));
    }
    if m.hide.is_some() {
        out.push(None);
        out.push(Some(TextAct::HideLines));
        out.push(Some(TextAct::FocusLines));
    }
    out
}

/// The Selection Menu of `sel`, with what is kept now.
pub(super) fn text_menu_of(k: &Kept, sel: &TextSel) -> TextMenu {
    let over = |r: &std::ops::Range<usize>| r.start < sel.range.end && sel.range.start < r.end;
    let marker = k.markers.iter().any(|m| m.space == sel.space && m.row == sel.row && m.marks.iter().any(|t| over(&t.range)));
    let text = log_core::unicode_text::fold(&sel.text);
    let highlight = k.highlights.iter().map(|h| h.key()).find(|key| !key.is_empty() && (text.contains(key.as_str()) || key.contains(text.as_str())));
    TextMenu { colors: true, marker, highlight, hide: sel.message.then(|| sel.text.clone()) }
}

/// "Add to Bookmark ▸": the Bookmark used last first (with its shortcut), then the
/// others by number, each with its note.
pub fn add_to_items(bms: &[Bookmark], last: Option<u64>, km: &Keymap, platform: Platform) -> Vec<(u64, String)> {
    let last_key = shortcut_in(km, K::AddToLastBookmark, platform);
    let label = |i: usize, b: &Bookmark| {
        let note = if b.note.is_empty() { String::new() } else { format!(" · {}", b.note) };
        let key = if Some(b.id) == last { last_key.as_str() } else { "" };
        with_key(&format!("Bookmark {}{note}", i + 1), key)
    };
    let mut out: Vec<(u64, String)> = bms.iter().enumerate().filter(|(_, b)| Some(b.id) == last).map(|(i, b)| (b.id, label(i, b))).collect();
    out.extend(bms.iter().enumerate().filter(|(_, b)| Some(b.id) != last).map(|(i, b)| (b.id, label(i, b))));
    out
}

/// "Move to ▸" of a card in list `from`: the other lists, in the order of their tabs.
pub fn move_to_items(lists: &[u32], from: u32) -> Vec<u32> {
    lists.iter().copied().filter(|&n| n != from).collect()
}

pub fn swatch(i: usize) -> HighlightColor {
    HighlightColor::palette(SWATCHES[i % SWATCHES.len()], Shade::Medium)
}

pub fn paint_rgb(c: &HighlightColor) -> u32 {
    c.rgb(crate::kit::colors::tone())
}

/// UTF-16 offset `at` of `s` as a byte offset.
fn utf16_to_byte(s: &str, at: u32) -> usize {
    let mut n = 0u32;
    for (b, c) in s.char_indices() {
        if n >= at {
            return b;
        }
        n += c.len_utf16() as u32;
    }
    s.len()
}

// ----- Markers and Text Highlights ---------------------------------------

/// What a selectable cell or the Inspector (`cell` says which) reports:
/// `start` (UTF-16) in `shown`, which is at `at` of row `n`'s stored
/// text. Text over two lines, or not in the line, is copied, not painted.
pub fn text_selected(w: Ws, n: usize, cell: &str, shown: &str, at: CellAt, text: &str, start: Option<u32>) {
    let Marks { text_sel, sel_text, .. } = w.marks;
    let from = format!("{n}:{cell}");
    if text.is_empty() {
        // Another cell's selection may have come first: only this cell's goes.
        if sel_text.with_untracked(|s| s.as_ref().is_some_and(|(f, _)| *f == from)) {
            sel_text.set(None);
            text_sel.set(None);
        }
        return;
    }
    sel_text.set(Some((from, text.to_string())));
    // Selecting text does not make the row the current line: that rebuilds the
    // row (its ground and text colors depend on it) while the mouse is still
    // down, and the Windows backend cancels a drag whose text view is replaced,
    // so the selection could not be made in any row but the current one. A click
    // (not a drag) still makes the row current, through the row's own press.
    let offset = match at {
        CellAt::At(o) => Some(o),
        CellAt::Outside => None,
        _ => w.file.with_untracked(|f| f.as_ref().and_then(|f| f.space.raw(n))).and_then(|(raw, _)| at.resolve(&raw, shown)),
    };
    let (Some(space), Some(offset)) = (crate::marks::actions::space_id(w), offset) else { return text_sel.set(None) };
    if text.contains('\n') {
        return text_sel.set(None);
    }
    let begin = match start {
        Some(s) => utf16_to_byte(shown, s),
        None => shown.find(text).unwrap_or(0),
    };
    let end = (begin + text.len()).min(shown.len());
    text_sel.set(Some(TextSel { space, row: n, range: offset + begin..offset + end, text: text.to_string(), message: matches!(cell, "msg" | "fp-msg") }));
}

/// Says `text` at the current line, where the eyes are (ADR-0054): in the list the keyboard is in, else the other. In
/// the status bar when no current line is in sight, or an agent asked.
fn say_at_line(w: Ws, text: &str) {
    if crate::ws::agent_acts() || w.selected.get_untracked().is_none() {
        return w.say(text.to_string());
    }
    let text = text.to_string();
    let bottom_first = w.focus_open.get_untracked() && w.fp.keys_here().get_untracked();
    w.root.run(|| {
        spawn(async move {
            for bottom in [bottom_first, !bottom_first] {
                let list = if bottom { w.fp.list() } else { w.list };
                let (Some(row), Some(list)) = (w.current_row[usize::from(bottom)].measure().await, list.measure().await) else { continue };
                let (top, end) = (list.page.y.0, list.page.y.0 + list.frame.size.height.0);
                if row.page.y.0 >= top && row.page.y.0 + row.frame.size.height.0 <= end {
                    return w.marks.line_note.set(Some((bottom, text)));
                }
            }
            w.say(text)
        });
    });
}

/// M: a Marker on the selected text in the color used last; on a
/// Marker already there, the next color.
pub fn mark_here(w: Ws, swatch_at: Option<usize>) {
    let Some(sel) = w.marks.text_sel().get() else { return say_at_line(w, "Select some text in a line first, then press M") };
    mark_range(w, sel.space, sel.row, sel.range, swatch_at, None);
}

/// M on `range` (bytes of the stored text) of row `row` of `space` (a
/// `SharedSpace::key`): a Marker in swatch `swatch_at`, or the color used
/// last (on a Marker already there, the next color), made by `by`. With
/// an Undo. The swatch it painted with.
pub fn mark_range(w: Ws, space: u64, row: usize, range: std::ops::Range<usize>, swatch_at: Option<usize>, by: Option<&str>) -> usize {
    let mut painted = 0;
    crate::marks::actions::change_kept(w, "Marked", |k| {
        let i = k.markers.iter().position(|m| m.space == space && m.row == row);
        let same = i.and_then(|i| k.markers[i].marks.iter().position(|m| m.range == range));
        let color = match (swatch_at, same) {
            (Some(c), _) => c,
            (None, Some(j)) => {
                let now = &k.markers[i.unwrap()].marks[j].color;
                (0..SWATCHES.len()).find(|&c| &swatch(c) == now).map_or(k.color, |c| c + 1) % SWATCHES.len()
            }
            (None, None) => k.color,
        };
        k.color = color;
        painted = color;
        k.mark(space, row, range.clone(), swatch(color), by.map(str::to_string));
    });
    painted
}

/// H: the selected text painted everywhere (a Text Highlight); H again changes its color.
pub fn mark_everywhere(w: Ws, swatch_at: Option<usize>) {
    let Some(sel) = w.marks.text_sel().get() else { return say_at_line(w, "Select some text in a line first, then press H") };
    highlight_text(w, &sel.text, swatch_at);
}

/// H on `text`: a Text Highlight in swatch `swatch_at`, or the color used
/// last (on one already there, the next color). With an Undo. The swatch
/// it painted with; None for text that cannot be highlighted (several
/// lines, only blanks).
pub fn highlight_text(w: Ws, text: &str, swatch_at: Option<usize>) -> Option<usize> {
    if text.contains('\n') || text.trim().is_empty() {
        return None;
    }
    let mut painted = None;
    {
    crate::marks::actions::change_kept(w, "Highlighted everywhere", |k| {
        let key = log_core::unicode_text::fold(text);
        let now = k.highlights.iter().find(|h| h.key() == key).map(|h| h.color.clone());
        let color = match (swatch_at, now) {
            (Some(c), _) => c,
            (None, Some(now)) => (0..SWATCHES.len()).find(|&c| swatch(c) == now).map_or(k.color, |c| c + 1) % SWATCHES.len(),
            (None, None) => k.color,
        };
        k.color = color;
        painted = Some(color);
        add_text_highlight(&mut k.highlights, text, swatch(color));
    });
    }
    painted
}

/// "Remove marker": the Markers under the selected text go.
pub fn remove_marker(w: Ws) {
    let Some(sel) = w.marks.text_sel().get_untracked() else { return };
    remove_markers(w, sel.space, sel.row, sel.range);
}

/// The Markers of row `row` of `space` that overlap `range` (bytes of
/// the stored text) go, with an Undo. How many went.
pub fn remove_markers(w: Ws, space: u64, row: usize, range: std::ops::Range<usize>) -> usize {
    let mut gone = 0;
    crate::marks::actions::change_kept(w, "Marker removed", |k| {
        for m in k.markers.iter_mut().filter(|m| m.space == space && m.row == row) {
            let before = m.marks.len();
            m.marks.retain(|t| t.range.end <= range.start || t.range.start >= range.end);
            gone += before - m.marks.len();
        }
        k.markers.retain(|m| !m.marks.is_empty());
    });
    gone
}

/// The painted stretches of row `n` (bytes of its stored text, colors):
/// its Markers over the Text Highlights.
pub fn paint_of(w: Ws, n: usize, raw: &str) -> Vec<(std::ops::Range<usize>, u32)> {
    let Some(space) = crate::marks::actions::space_id(w) else { return Vec::new() };
    paint_in(w, space, n, raw)
}

/// [`paint_of`] for row `n` of `space`, shown or not.
pub fn paint_in(w: Ws, space: u64, n: usize, raw: &str) -> Vec<(std::ops::Range<usize>, u32)> {
    let mut out: Vec<(std::ops::Range<usize>, u32)> = w.marks.hl_on().with(|h| h.matcher.ranges(raw).into_iter().map(|r| (r.range, paint_rgb(&r.color))).collect());
    w.marks.row_marks().with(|m| {
        for t in m.get(&(space, n)).into_iter().flatten() {
            out.retain(|(r, _)| r.end <= t.range.start || r.start >= t.range.end);
            out.push((t.range.clone(), paint_rgb(&t.color)));
        }
    });
    out.sort_by_key(|(r, _)| r.start);
    out
}

/// Switches the Text Highlight `key` on or off (the Highlights panel).
pub fn flip_text_highlight(w: Ws, key: &str) {
    let mut v = w.marks.hl_off().get_untracked();
    match v.iter().position(|k| k == key) {
        Some(i) => {
            v.remove(i);
        }
        None => v.push(key.to_string()),
    }
    w.marks.hl_off.set(v);
}

/// Switches the Text Highlight `key` on (true) or off. Whether there is one.
pub fn set_text_highlight_on(w: Ws, key: &str, on: bool) -> bool {
    if !w.marks.kept().with_untracked(|k| k.highlights.iter().any(|h| h.key() == key)) {
        return false;
    }
    let mut v = w.marks.hl_off().get_untracked();
    v.retain(|k| k != key);
    if !on {
        v.push(key.to_string());
    }
    w.marks.hl_off.set(v);
    true
}

/// Removes the Text Highlight `key` everywhere (⌘Z brings it back).
pub fn remove_text_highlight(w: Ws, key: &str) {
    let key = key.to_string();
    crate::marks::actions::change_kept(w, "Removed the highlight everywhere", |k| k.highlights.retain(|h| h.key() != key));
}

/// Whether any Text Highlight is on or any Marker kept: else rows paint nothing.
pub fn has_paint(w: Ws) -> bool {
    w.marks.hl_on().with(|h| !h.list.is_empty()) || w.marks.row_marks().with(|m| !m.is_empty())
}

/// The Selection Menu: what a right click on selected text adds to the
/// system's menu (Copy is the system's). It reads what is selected, so
/// it changes with it. A selection menu takes plain items only, so
/// Color… shows the six colors in a menu of its own.
pub fn text_menu(w: Ws) -> Vec<MenuItem> {
    let m = w.marks.menu().get();
    let focused = m.hide.as_ref().is_some_and(|t| w.filter.filter().with_untracked(|f| shown_message_text(f, t).is_some()));
    text_menu_items(&m)
        .into_iter()
        .map(|a| match a {
            None => MenuItem::separator(),
            Some(a) => MenuItem::new(match (a, &m.hide) {
                (TextAct::HideLines, Some(text)) => format!("Hide lines containing “{}”", crate::live::scope::short(text)),
                (TextAct::FocusLines, Some(text)) => focus_text_label(text, focused),
                _ => w.palette.keymap().with_untracked(|km| a.label(km, Platform::current())),
            }).on_select({ let hide = m.hide.clone(); move || match a {
                TextAct::Mark => mark_here(w, None),
                TextAct::Everywhere => mark_everywhere(w, None),
                TextAct::Color => color_menu(w),
                TextAct::RemoveMarker => remove_marker(w),
                TextAct::RemoveHighlight => {
                    if let Some(key) = w.marks.menu().get_untracked().highlight {
                        remove_text_highlight(w, &key);
                    }
                }
                TextAct::HideLines => {
                    if let (Some(text), Some((id, _))) = (hide.as_ref(), crate::spaces::show::view_key(w)) {
                        crate::live::scope::hide_text(w, id, text);
                    }
                }
                TextAct::FocusLines => {
                    if let Some(text) = hide.as_ref() {
                        focus_on_text(w, text, focused);
                    }
                }
            } }),
        })
        .collect()
}

/// "Focus on lines containing “text”" of the Selection Menu: the Filter's
/// Message card shows the text and the Bottom View
/// opens on the Focus Tab; `focused`, the text is there already and
/// comes out instead ("Stop focusing on …").
pub fn focus_on_text(w: Ws, text: &str, focused: bool) {
    let short = crate::live::scope::short(text);
    if focused {
        let mut gone = false;
        w.filter.edit(|f| gone = stop_focusing_message_text(f, text));
        if gone {
            w.say(format!("Focus no longer lists only lines containing “{short}”"));
        }
        return;
    }
    let mut added = false;
    w.filter.edit(|f| added = focus_on_message_text(f, text));
    if !added {
        return;
    }
    w.filter.open_card(MESSAGE_COLUMN);
    crate::bottom::open_on(w, FpTab::Focus);
    w.say(format!("Focus lists lines containing “{short}”"));
}

/// Color… (⌘⇧H) without a color: the six colors, for a Marker here or
/// the text everywhere. Each item runs Color… again with its color
/// (`more_cmds::highlight_color`).
pub fn color_menu(w: Ws) {
    if w.marks.text_sel().get_untracked().is_none() {
        return say_at_line(w, "Select some text in a line first, then pick its color");
    }
    let pick = move |color: &'static str, everywhere: bool| {
        let cx = crate::command::ctx::Ctx::shown(w).with_args(serde_json::json!({ "color": color, "everywhere": everywhere }));
        let _ = crate::marks::cmds::highlight_color(&cx);
    };
    let mut items = Vec::new();
    for name in SWATCH_NAMES {
        items.push(MenuItem::new(format!("Mark here in {name}")).on_select(move || pick(name, false)));
    }
    items.push(MenuItem::separator());
    for name in SWATCH_NAMES {
        items.push(MenuItem::new(format!("Everywhere in {name}")).on_select(move || pick(name, true)));
    }
    let _ = crate::kit::overlay::native_menu(w.root, items, None);
}


/// Text with Syntax Color, and `paint` (bytes of `line`, colors) behind it:
/// Markers and Text Highlights.
pub(crate) fn painted(line: &str, size: f32, paint: &[(std::ops::Range<usize>, u32)]) -> nsh_core::element::Text {
    use crate::files::reading::spans_of;
    use crate::kit::log_mono;
    if paint.is_empty() {
        return crate::kit::colored(line, size);
    }
    let pal = crate::kit::tokens::Palette::now();
    let syn: Vec<crate::kit::text_layers::Span> = spans_of(line, &pal).into_iter().map(|sp| (sp.start..sp.end, sp.color)).collect();
    let out = log_mono("").text_size(px(size)).text_color(theme().syn_text());
    crate::kit::text_layers::render_layers(line, out, 0..line.len(), &[&syn, paint], |on| crate::kit::text_layers::Paint { fg: on[0], bg: on[1], hit: false, id: None })
}

#[cfg(test)]
mod tests {
    use crate::spaces::SharedSpace;
    use log_core::filter::ValueState;
    use log_core::marker::TextMarker;
    use std::sync::Arc;
    use super::super::{Gone, RowMarks, bookmarks_markdown_in, export_names, markdown::fence_for, state::row_mark_index};
    use log_core::bookmarks::runs;
    use super::*;
    use crate::spaces::timeline::SpaceFile;
    use log_core::parsed_file::ParsedFile;

    const API: &str = "2026-12-08 10:00:00.000 INFO [DB] open\n\
2026-12-08 10:00:01.000 INFO [API] request\n\
2026-12-08 10:00:01.240 ERROR [DB] query failed\n\
    at db.Pool.run\n\
2026-12-08 10:00:01.252 WARN [API] slow\n";

    fn shared(text: &str) -> SharedSpace {
        let files = vec![SpaceFile::read("api.log".to_string(), "api.log".into(), ParsedFile::from_text(text))];
        SharedSpace { id: 1, space: Arc::new(crate::spaces::timeline::Space::of_read("s".into(), files, crate::spaces::timeline::Reading::default(), 4, 2)), part: None }
    }

    fn bookmark(rows: &[usize], note: &str) -> Bookmark {
        Bookmark::new(1, 1, rows.to_vec(), note.to_string(), 1, None)
    }

    #[test]
    fn the_markdown_has_a_step_per_bookmark_with_its_note_apart_from_the_heading() {
        let sp = shared(API);
        let md = bookmarks_markdown_in(&sp, &[bookmark(&[1, 2], "the gateway fails\nbefore the retry"), bookmark(&[4], "")], "payments", &[]);
        assert!(md.starts_with("# payments — Bookmarks\n\n"), "{md}");
        // The heading: number, file, range, first time, Δt. The note is not in it.
        assert!(md.contains("## Step 1 · api.log : 2–3 · 10:00:01 · 240 ms\n\n"), "{md}");
        assert!(md.contains("> **Why these lines matter:** the gateway fails\n> before the retry\n\n"), "{md}");
        // The lines, numbered as in the file, whole.
        assert!(md.contains("```\n2  2026-12-08 10:00:01.000 INFO [API] request\n3  2026-12-08 10:00:01.240 ERROR [DB] query failed\n```\n"), "{md}");
        // No note: no quote; one line: no Δt.
        let step2 = md.split("## Step 2").nth(1).expect("a second step");
        assert!(step2.starts_with(" · api.log : 5 · 10:00:01\n"), "{step2}");
        assert!(!step2.contains("Why these lines matter"), "{step2}");
    }

    #[test]
    fn a_record_is_copied_as_its_own_text_and_exported_with_its_number() {
        let records: Vec<String> = ["one", "two", "three"].iter().map(|b| format!(r#"{{"body":{{"stringValue":"{b}"}}}}"#)).collect();
        let sp = shared(&format!("plain\n{{\"resourceLogs\":[{{\"scopeLogs\":[{{\"logRecords\":[{}]}}]}}]}}\n", records.join(",")));
        assert_eq!(crate::marks::lines_text_in(&sp, &[1, 3]), format!("{}\n{}", records[0], records[2]));
        let md = bookmarks_markdown_in(&sp, &[bookmark(&[2], "")], "s", &[]);
        assert!(md.contains("## Step 1 · api.log : 2, record 2 of 3"), "{md}");
        assert!(md.contains(&format!("2, record 2 of 3  {}", records[1])), "{md}");
        let cells = sp.space.out_rows(&[3], &["line".to_string()], false);
        assert_eq!(cells[0].cells, ["2, record 3 of 3"]);
    }

    #[test]
    fn a_long_line_is_not_cut_in_the_markdown() {
        let long = format!("2026-12-08 10:00:00.000 ERROR {}", "x".repeat(600));
        let sp = shared(&long);
        let md = bookmarks_markdown_in(&sp, &[bookmark(&[0], "n")], "s", &[]);
        assert!(md.contains(&"x".repeat(600)), "the 600 characters are all there");
    }

    #[test]
    fn lines_no_longer_held_stay_out_of_the_code_block_but_in_the_range() {
        let sp = shared(API);
        let mut b = bookmark(&[4], "why");
        b.gone = vec![Gone { file: 0, seq: 0, line: 1, name: "api.log".into() }].into();
        let md = bookmarks_markdown_in(&sp, &[b], "s", &[]);
        assert!(md.contains("## Step 1 · api.log : 1–5"), "the range counts the line that left: {md}");
        assert_eq!(md.matches("```").count(), 2, "one block: {md}");
        // Every line gone: the step and its note stay, no block.
        let mut all_gone = bookmark(&[], "still why");
        all_gone.gone = vec![Gone { file: 0, seq: 0, line: 7, name: "api.log".into() }].into();
        let md = bookmarks_markdown_in(&sp, &[all_gone], "s", &[]);
        assert!(md.contains("## Step 1 · api.log : 7") && md.contains("still why") && !md.contains("```"), "{md}");
    }

    #[test]
    fn the_pictures_are_linked_when_there_are_some_and_not_otherwise() {
        let sp = shared(API);
        let list = [bookmark(&[1], "n")];
        let with = bookmarks_markdown_in(&sp, &list, "s", &["s-1.png".to_string(), "s-2.png".to_string()]);
        assert!(with.contains("![Bookmarks](s-1.png)\n\n![Bookmarks](s-2.png)\n\n## Step 1"), "{with}");
        assert!(!bookmarks_markdown_in(&sp, &list, "s", &[]).contains("!["));
    }

    #[test]
    fn a_fence_is_longer_than_the_backticks_in_the_lines() {
        assert_eq!(fence_for("plain"), "```");
        assert_eq!(fence_for("has ``` inside"), "````");
        let sp = shared("2026-12-08 10:00:00.000 INFO ```code``` here\n");
        let md = bookmarks_markdown_in(&sp, &[bookmark(&[0], "")], "s", &[]);
        assert!(md.contains("````\n1  2026-12-08 10:00:00.000 INFO ```code``` here\n````\n"), "{md}");
    }

    #[test]
    fn an_export_drops_the_md_or_png_the_user_typed_and_nothing_else() {
        let n = export_names(std::path::Path::new("/t/incident.md"));
        assert_eq!((n.markdown.to_str(), n.image(1).to_str()), (Some("/t/incident.md"), Some("/t/incident-1.png")));
        let n = export_names(std::path::Path::new("/t/incident.PNG"));
        assert_eq!((n.markdown.to_str(), n.image(2).to_str()), (Some("/t/incident.md"), Some("/t/incident-2.png")));
        let n = export_names(std::path::Path::new("/t/payments-bookmarks"));
        assert_eq!((n.markdown.to_str(), n.image(1).to_str()), (Some("/t/payments-bookmarks.md"), Some("/t/payments-bookmarks-1.png")));
        // Another extension is part of the name: the extension chooses nothing.
        let n = export_names(std::path::Path::new("/t/run.v2"));
        assert_eq!(n.markdown.to_str(), Some("/t/run.v2.md"));
    }

    #[test]
    fn runs_split_where_rows_are_not_next_to_each_other() {
        assert_eq!(runs(&[1, 2, 3, 7, 9, 10]), vec![vec![1, 2, 3], vec![7], vec![9, 10]]);
        assert!(runs(&[]).is_empty());
    }

    #[test]
    fn bookmarks_and_markers_made_by_an_agent_name_it() {
        let mut k = Kept::default();
        let ids = k.bookmark_runs(1, &[2, 3, 7], "why", 1, Some("Claude Code"));
        assert_eq!(ids.len(), 2);
        assert_eq!(k.last, ids.last().copied());
        assert!(k.bookmarks.iter().all(|b| b.by.as_deref() == Some("Claude Code") && b.note == "why"));
        k.bookmark_runs(1, &[9], "", 1, None);
        assert_eq!(k.bookmarks.last().unwrap().by, None);
        // A Marker cut by another keeps who made what is left of it.
        assert!(k.mark(1, 4, 0..10, swatch(0), Some("Claude Code".into())));
        assert!(k.mark(1, 4, 2..4, swatch(1), None));
        let by: Vec<Option<&str>> = k.markers[0].marks.iter().map(|m| m.by.as_deref()).collect();
        assert_eq!(by, [Some("Claude Code"), None, Some("Claude Code")]);
        assert!(!k.mark(1, 5, 3..3, swatch(0), None));
        assert_eq!(k.markers.len(), 1, "an empty range adds no row");
    }

    #[test]
    fn a_cell_is_found_in_its_line_once_or_last() {
        let raw = "10:00 ERROR DB DB down";
        assert_eq!(CellAt::At(6).resolve(raw, "ERROR"), Some(6));
        assert_eq!(CellAt::Find.resolve(raw, "ERROR"), Some(6));
        assert_eq!(CellAt::Find.resolve(raw, "DB"), None, "twice: not a guess");
        assert_eq!(CellAt::FindLast.resolve(raw, "DB down"), Some(15));
        assert_eq!(CellAt::Outside.resolve(raw, "ERROR"), None);
    }

    #[test]
    fn the_selection_menu_has_copy_colors_and_removals_only() {
        let labels = |m: &TextMenu| text_menu_items(m).into_iter().map(|a| a.map_or("—".to_string(), |a| a.label(&Keymap::default(), Platform::MacOs))).collect::<Vec<_>>();
        // Over two lines (or not in a line): Copy alone.
        assert!(text_menu_items(&TextMenu::default()).is_empty());
        let plain = TextMenu { colors: true, ..TextMenu::default() };
        assert_eq!(labels(&plain), vec!["Mark here  M", "Highlight everywhere  H", "—", "Color…  ⇧⌘H"]);
        assert_eq!(TextAct::Color.label(&Keymap::default(), Platform::Windows), "Color…  Ctrl+Shift+H");
        let on = TextMenu { colors: true, marker: true, highlight: Some("timeout".into()), hide: None };
        assert_eq!(labels(&on)[4..], ["—", "Remove marker", "Remove highlight"]);
        for l in labels(&on) {
            assert!(!l.contains("rows where") && !l.contains("Show only") && !l.contains("Hide"), "{l}");
        }
    }

    #[test]
    fn the_selection_menu_sees_the_marker_and_highlight_it_is_on() {
        let sel = TextSel { space: 1, row: 4, range: 6..11, text: "ERROR".into(), message: false };
        let mut k = Kept::default();
        assert_eq!(text_menu_of(&k, &sel), TextMenu { colors: true, ..TextMenu::default() });
        k.markers.push(RowMarks { space: 1, row: 4, marks: vec![TextMarker { range: 8..10, color: swatch(0), by: None }] });
        add_text_highlight(&mut k.highlights, "err", swatch(1));
        let m = text_menu_of(&k, &sel);
        assert!(m.marker);
        assert_eq!(m.highlight.as_deref(), Some("err"));
        let other = TextSel { row: 5, text: "INFO".into(), ..sel };
        assert_eq!(text_menu_of(&k, &other), TextMenu { colors: true, ..TextMenu::default() });
    }

    #[test]
    fn text_of_a_message_cell_can_be_hidden_in_the_scope() {
        let k = Kept::default();
        let sel = TextSel { space: 1, row: 4, range: 6..18, text: "health check".into(), message: true };
        let m = text_menu_of(&k, &sel);
        assert_eq!(m.hide.as_deref(), Some("health check"));
        let items = text_menu_items(&m);
        assert_eq!(items[items.len() - 2..], [Some(TextAct::HideLines), Some(TextAct::FocusLines)]);
        assert_eq!(items[items.len() - 3], None, "a separator before them");
        // Text of another cell has no such item.
        let other = TextSel { message: false, ..sel };
        assert_eq!(text_menu_of(&k, &other).hide, None);
    }

    #[test]
    fn message_text_can_be_focused_on_and_taken_off_again() {
        let mut f = FilterState::default();
        assert!(shown_message_text(&f, "Timeout").is_none());
        assert!(focus_on_message_text(&mut f, " Timeout "));
        // Shown as typed; the same text in any case is the same text.
        assert_eq!(f.column(MESSAGE_COLUMN).unwrap().customs(), vec![("Timeout".to_string(), ValueState::Show)]);
        assert_eq!(shown_message_text(&f, "timeout").as_deref(), Some("Timeout"));
        assert!(!focus_on_message_text(&mut f, "TIMEOUT"), "already shown: nothing to add");
        assert!(stop_focusing_message_text(&mut f, "timeout"));
        assert!(f.column(MESSAGE_COLUMN).is_none(), "an empty card leaves no condition");
        assert!(!stop_focusing_message_text(&mut f, "timeout"));
    }

    #[test]
    fn focusing_on_text_the_message_card_hides_shows_it_instead() {
        let mut f = FilterState::default();
        f.add_custom(MESSAGE_COLUMN, "retry");
        f.cycle_custom(MESSAGE_COLUMN, "retry");
        assert_eq!(f.column(MESSAGE_COLUMN).unwrap().customs(), vec![("retry".to_string(), ValueState::Hide)]);
        assert!(shown_message_text(&f, "retry").is_none());
        assert!(focus_on_message_text(&mut f, "Retry"));
        assert_eq!(f.column(MESSAGE_COLUMN).unwrap().customs(), vec![("Retry".to_string(), ValueState::Show)]);
    }

    #[test]
    fn the_focus_items_say_stop_when_the_filter_shows_it_already() {
        assert_eq!(focus_value_label("level", "ERROR", false), "Focus on level “ERROR”");
        assert_eq!(focus_value_label("level", "ERROR", true), "Stop focusing on level “ERROR”");
        assert_eq!(focus_text_label("health check", false), "Focus on lines containing “health check”");
        assert_eq!(focus_text_label("health check", true), "Stop focusing on lines containing “health check”");
        assert_eq!(TextAct::FocusLines.label(&Keymap::default(), Platform::MacOs), "Focus on lines containing…");
    }

    #[test]
    fn add_to_bookmark_lists_the_last_used_first() {
        let bm = |id, note: &str| Bookmark { id, space: 1, rows: vec![id as usize].into(), note: note.into(), list: 1, gone: Default::default(), by: None };
        let bms = vec![bm(10, ""), bm(11, "timeouts"), bm(12, "")];
        assert_eq!(add_to_items(&bms, Some(11), &Keymap::default(), Platform::MacOs), vec![(11, "Bookmark 2 · timeouts  ⇧B".to_string()), (10, "Bookmark 1".to_string()), (12, "Bookmark 3".to_string())]);
        assert_eq!(add_to_items(&bms, Some(11), &Keymap::default(), Platform::Windows)[0].1, "Bookmark 2 · timeouts  Shift+B");
        assert!(add_to_items(&[], None, &Keymap::default(), Platform::MacOs).is_empty());
    }

    #[test]
    fn move_to_lists_the_other_lists_only() {
        assert_eq!(move_to_items(&[1, 2, 4], 2), vec![1, 4]);
        assert!(move_to_items(&[1], 1).is_empty(), "one list: no Move to");
    }

    #[test]
    fn utf16_offsets_become_bytes() {
        assert_eq!(utf16_to_byte("aé b", 2), 3);
        assert_eq!(utf16_to_byte("abc", 9), 3);
    }

    #[test]
    fn the_highlight_matcher_is_compiled_again_only_when_highlights_change() {
        let rt = nsh_core::element::Runtime::default();
        let _in = rt.enter();
        let (_owner, m) = nsh_core::element::reactive::create_root(Marks::new);
        let matcher = || m.hl_on.with(|h| h.matcher.clone());
        assert!(m.hl_on.with(|h| h.list.is_empty()));
        m.kept.update(|k| {
            add_text_highlight(&mut k.highlights, "timeout", swatch(0));
            add_text_highlight(&mut k.highlights, "conn", swatch(1));
        });
        let first = matcher();
        assert_eq!(first.ranges("conn timeout").len(), 2);
        assert!(Arc::ptr_eq(&first, &matcher()), "read again: the same");
        // Bookmarks and Markers are in `kept` too: nothing is compiled again.
        m.kept.update(|k| {
            k.bookmarks.push(Bookmark { id: 1, space: 1, rows: vec![3].into(), note: String::new(), list: 1, gone: Default::default(), by: None });
            k.markers.push(RowMarks { space: 1, row: 3, marks: vec![TextMarker { range: 0..2, color: swatch(2), by: None }] });
        });
        assert!(Arc::ptr_eq(&first, &matcher()), "a Bookmark or Marker compiles nothing");
        // A switch or a color does.
        m.hl_off.set(vec!["conn".into()]);
        let off = matcher();
        assert!(!Arc::ptr_eq(&first, &off));
        assert_eq!(off.ranges("conn timeout").len(), 1);
        m.hl_off.set(Vec::new());
        m.kept.update(|k| {
            add_text_highlight(&mut k.highlights, "conn", swatch(3));
        });
        let recolored = matcher();
        assert!(!Arc::ptr_eq(&off, &recolored));
        assert_eq!(recolored.ranges("conn").first().map(|r| r.color.clone()), Some(swatch(3)));
    }

    #[test]
    fn markers_are_found_by_space_and_row() {
        let mk = |space, row, c| RowMarks { space, row, marks: vec![TextMarker { range: 0..1, color: swatch(c), by: None }] };
        let ix = row_mark_index(&[mk(1, 3, 0), mk(2, 3, 1), mk(1, 4, 2), mk(1, 3, 4)]);
        assert_eq!(ix.len(), 3);
        assert_eq!(ix.get(&(1, 3)).map(|m| m[0].color.clone()), Some(swatch(0)), "the first, as the scan found it");
        assert_eq!(ix.get(&(2, 3)).map(|m| m[0].color.clone()), Some(swatch(1)));
        assert!(!ix.contains_key(&(2, 4)));
        // Kept up to date with the Markers.
        let rt = nsh_core::element::Runtime::default();
        let _in = rt.enter();
        let (_owner, m) = nsh_core::element::reactive::create_root(Marks::new);
        assert!(m.row_marks.with(|i| i.is_empty()));
        m.kept.update(|k| k.markers.push(mk(7, 9, 5)));
        assert_eq!(m.row_marks.with(|i| i.get(&(7, 9)).cloned()), Some(mk(7, 9, 5).marks));
        // A Bookmark, its note or a Text Highlight builds no lookup again.
        let index = m.row_marks.with(Arc::clone);
        m.kept.update(|k| k.bookmarks.push(Bookmark { id: 1, space: 7, rows: vec![9].into(), note: String::new(), list: 1, gone: Default::default(), by: None }));
        m.kept.update(|k| k.bookmarks[0].note = "why".into());
        m.kept.update(|k| {
            add_text_highlight(&mut k.highlights, "timeout", swatch(1));
        });
        assert!(Arc::ptr_eq(&index, &m.row_marks.with(Arc::clone)), "the same lookup");
        // A Marker does.
        m.kept.update(|k| k.markers.push(mk(7, 10, 2)));
        assert!(!Arc::ptr_eq(&index, &m.row_marks.with(Arc::clone)));
        assert!(m.row_marks.with(|i| i.contains_key(&(7, 10))));
    }
}

/// The Text Highlights section of the Highlights panel (H): the text painted everywhere, each
/// with its switch and a remove button. Drawn here because this folder writes them (R12);
/// `shell/right_dock.rs` passes it to `highlight::panel::highlights_panel`.
pub fn text_highlights_section(w: Ws) -> AnyElement {
    dynamic(move || {
        let hs = w.marks.kept().with(|k| k.highlights.clone());
        if hs.is_empty() {
            return view();
        }
        let mut list = compact_card().in_dock();
        let off = w.marks.hl_off().get();
        for h in hs {
            let key = h.key();
            let on = !off.contains(&key);
            let (k1, k2) = (key.clone(), key.clone());
            list = list.child(
                list_row(format!("hl-text-row-{key}"))
                    .passive()
                    .indent(sp::XL2)
                    .dimmed(!on)
                    .face()
                    .label("Text Highlight — paints the text everywhere")
                    .child(color_mark(rgb(paint_rgb(&h.color))))
                    .child(mono(h.text.clone()).flex_1().truncate().text_color(theme().foreground))
                    .child(switch("Text Highlight", format!("hl-text-{key}")).checked(on).on_change(move |_| flip_text_highlight(w, &k1)))
                    .child(
                        remove_btn("Remove the highlight everywhere", format!("hl-text-remove-{key}"))
                            .tip("Remove the highlight everywhere")
                            .in_row()
                            .on_press(move || remove_text_highlight(w, &k2)),
                    ),
            );
        }
        view().child(cap("Text Highlights  H").in_dock().test_id("hl-texts")).child(list)
    })
}
