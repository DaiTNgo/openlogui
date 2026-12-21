//! The Inspector's body: the current line's block, in full, with Pretty on or off, and the Pretty switch.

use crate::spaces::{Build};
use nsh_base::theme;
use nsh_icon_lucide::Lucide;
use crate::kit::*;
use crate::kit::text_layers::{Paint, render_layers};
use crate::marks::CellAt;
use crate::ws::*;
use nsh_core::element::ElementRef;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::ops::Range;
use std::time::Duration;
use super::band::{process_band, time_band};

/// The Pretty switch's setting (app-wide, off by default).
pub const PRETTY: &str = "inspectorPretty";
/// The most lines of a block the Inspector shows.
const MAX_BLOCK: usize = 2000;
/// After a line number: no selection takes it for a list marker of the
/// line's text, as it takes a short text beside a text (four word joiners).
const NOT_A_MARKER: &str = "\u{2060}\u{2060}\u{2060}\u{2060}";
/// One level of Pretty's indent: two characters of the Inspector's text.
const INDENT: f32 = font::TREE_INDENT;
/// The line-number gutter on the left of the text (and the empty notice's
/// inset, so it lines up with the text): one of a kind, room for
/// "1 284 902" in `text_xs()` plus its right padding.
const GUTTER_W: f32 = 64.0;

pub fn pretty_on(w: Ws) -> bool {
    w.set.prefs().with(|p| p.switch(PRETTY))
}

pub fn toggle_pretty(w: Ws) {
    let on = w.set.prefs().with_untracked(|p| p.switch(PRETTY));
    crate::settings::set_value(w, PRETTY, (!on).to_string());
}


/// "Pretty" in the Inspector's header, before the buttons of its place:
/// always there, so the header does not move; on a line with no JSON it
/// changes nothing.
pub fn pretty_switch(w: Ws) -> View {
    pressable()
        .flex_none()
        .w(px(size::BTN_SM))
        .h(px(size::BTN_SM))
        .items_center()
        .justify_center()
        .rounded_md()
        .bg(move || if pretty_on(w) { theme().primary_soft() } else { rgba(0).into() })
        .label("Pretty: show the JSON of a line indented")
        .test_id("inspector-pretty")
        .on_press(move || toggle_pretty(w))
        .child(icon(Lucide::Braces, size::ICON_SM).text_color(move || if pretty_on(w) { theme().primary } else { theme().muted_foreground }))
}

/// The block of the current line: its Parent Line and every Continuation
/// Line of it, as rows of the space shown. Keyed on the [`Build`] of the
/// space, not on the space itself: a Live batch makes a new `SharedSpace`
/// every time, but the same block of the same rows is the same block.
type Block = Option<(Build, Vec<usize>)>;

/// The current line's block, in full; its text can be selected, to paint
/// it. The row of the current line is tinted when the block has two lines
/// or more; when the current line moves within the block, the Inspector
/// scrolls just enough to show it.
pub fn body(w: Ws) -> View {
    let block: Memo<Block> = computed(move || {
        // Tracks `file` (the last block can get a Continuation Line in a batch),
        // but its value is only the rows: a batch that adds none leaves it equal,
        // so the Inspector neither scrolls to the top nor drops the text selected.
        let sp = w.file.get()?;
        let n = w.selected.get()?;
        let rows = sp.space.block(n, MAX_BLOCK);
        (!rows.is_empty()).then(|| (sp.build(), rows))
    });
    let scroller = element_ref();
    let rows_shown: std::rc::Rc<std::cell::RefCell<Vec<(usize, ElementRef)>>> = Default::default();
    // The current line kept in sight: to the top for a new block, just enough within one.
    let seen: Signal<Block> = signal(None);
    effect({
        let rows_shown = rows_shown.clone();
        move || {
            let b = block.get();
            let n = w.selected.get();
            let new = untracked(|| seen.get()) != b;
            untracked(|| seen.set(b));
            let rows_shown = rows_shown.clone();
            set_timeout(Duration::from_millis(16), move || {
                if new {
                    scroller.scroll_to(nsh_core::geometry::point(Points(0.0), Points(0.0)), false);
                }
                let Some(n) = n else { return };
                if let Some((_, r)) = rows_shown.borrow().iter().find(|(r, _)| *r == n) {
                    r.reveal(nsh_core::RevealOptions::default().vertical(nsh_core::ScrollAlignment::Nearest).animated(false));
                }
            });
        }
    });
    view().flex_1().min_h(px(0.0)).bg(theme().background).test_id("inspector").child(time_band(w)).child(process_band(w)).child(scroll().flex_1().min_h(px(0.0)).element_ref(&scroller).child(dynamic(move || {
        let body = view().pt_2p5().pb_2p5().pr_3p5();
        let Some((_, rows)) = block.get() else {
            rows_shown.borrow_mut().clear();
            return body.pl(px(GUTTER_W)).child(text("Click a line to see all of its text here.").font_family(sans()).text_xs().text_color(theme().faint()));
        };
        // The lines of the rows, which are the same in every space of one build.
        let Some(sp) = w.file.get_untracked() else { return body };
        let pretty = pretty_on(w);
        let syntax = w.set.prefs().with(|p| p.switch("syntaxColor"));
        let pal = crate::kit::tokens::Palette::now();
        let hl = w.search.found.with(|f| f.compiled.clone());
        let lines: Vec<String> = rows.iter().map(|&r| sp.space.raw(r).map(|(l, _)| l).unwrap_or_default()).collect();
        let mut pieces: Vec<crate::inspector::pretty::Piece> = Vec::new();
        let mut refs = Vec::new();
        let multi = rows.len() > 1;
        let mut text_col = view().flex_1().min_w(px(0.0));
        let mut hits_k = 0usize;
        for (i, (&row, line)) in rows.iter().zip(&lines).enumerate() {
            let shown = if pretty { crate::inspector::pretty::rows(line) } else { vec![crate::inspector::pretty::PrettyRow { range: 0..line.len(), depth: 0 }] };
            let look = Look {
                syn: if syntax { crate::files::reading::spans_of(line, &pal).into_iter().map(|s| (s.start..s.end, s.color)).collect() } else { Vec::new() },
                paint: crate::marks::markers::paint_of(w, row, line),
                hits: hl.as_ref().map(|c| c.ranges(line).into_iter().map(|(a, b, k)| (a..b, crate::search::hit_bg(&pal, c.color(k), false))).collect()).unwrap_or_default(),
            };
            let current = move || multi && w.selected.get() == Some(row);
            let r = element_ref();
            refs.push((row, r));
            let mut texts = view().flex_1().min_w(px(0.0));
            for (k, p) in shown.iter().enumerate() {
                pieces.push(crate::inspector::pretty::Piece { line: i, range: p.range.clone() });
                // A Pretty line's rows are one line to a copy: nothing between them.
                let t = piece(line, p.range.clone(), &look, &mut hits_k).continues_text(k > 0).whitespace_normal().test_id(&format!("inspector-piece-{}-{k}", row + 1));
                texts = texts.child(view().pl(px(p.depth as f32 * INDENT)).child(t));
            }
            text_col = text_col.child(
                view()
                    .flex_row()
                    .element_ref(&r)
                    .bg(move || if current() { theme().accent } else { rgba(0).into() })
                    .test_id(&format!("inspector-row-{}", row + 1))
                    // Rows a Pretty line adds have no number: it is on its first row only.
                    // It is no list marker to a copy (a short text beside the text is):
                    // word joiners, which show nothing, make it longer.
                    .child(
                        mono(format!("{}{NOT_A_MARKER}", grouped(row + 1)))
                            .select_none()
                            .flex_none()
                            .w(px(GUTTER_W))
                            .pr_2p5()
                            .text_right()
                            .text_xs()
                            // Darker on the current line's row.
                            .text_color(move || if current() { theme().foreground } else { theme().ghost() }),
                    )
                    .child(texts),
            );
        }
        *rows_shown.borrow_mut() = refs;
        let (rows, lines, pieces) = (std::rc::Rc::new(rows), std::rc::Rc::new(lines), std::rc::Rc::new(pieces));
        body.child(
            text_col
                // Its text can be selected, to paint it: M, H, or a right click.
                .selectable(true)
                // Over two lines it offers Copy only: a Marker stays in one line.
                .selection_menu(move || crate::marks::markers::text_menu(w))
                .on_text_selection_change(move |e: &TextSelectionEvent| text_selected(w, &rows, &lines, &pieces, &e.text, e.start))
                .test_id("inspector-text"),
        )
    })))
}

/// What is painted on one stored line, in bytes of it: Syntax Color, the
/// Markers and Text Highlights, the Matches (backgrounds).
struct Look {
    syn: Vec<(Range<usize>, u32)>,
    paint: Vec<(Range<usize>, u32)>,
    hits: Vec<(Range<usize>, u32)>,
}

/// The bytes `at` of `line` as one text, painted as the whole line is: a
/// Match paints over a Marker. Matches are named `inspector-hit-0`, … for tests.
fn piece(line: &str, at: Range<usize>, look: &Look, k: &mut usize) -> Text {
    let out = mono("").text_xs().text_color(theme().syn_text());
    render_layers(line, out, at, &[&look.syn, &look.hits, &look.paint], |on| {
        let (fg, hit, mark) = (on[0], on[1], on[2]);
        let id = hit.map(|_| {
            *k += 1;
            format!("inspector-hit-{}", *k - 1)
        });
        Paint { fg, bg: hit.or(mark), hit: hit.is_some(), id }
    })
}

/// What the Inspector's selection reports, as text of its stored lines:
/// within one line it can be painted; over two it is copied only. What ⌘C
/// copies is always stored text, never the breaks or indent of Pretty.
fn text_selected(w: Ws, rows: &[usize], lines: &[String], pieces: &[crate::inspector::pretty::Piece], text: &str, start: Option<u32>) {
    let mine = |s: &Option<(String, String)>| s.as_ref().is_some_and(|(f, _)| f.ends_with(":inspector"));
    if text.is_empty() {
        if w.marks.sel_text.with_untracked(mine) {
            w.marks.sel_text.set(None);
            w.marks.text_sel.set(None);
        }
        return;
    }
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    match crate::inspector::pretty::picked(&refs, pieces, text, start) {
        Some(p) if p.from.0 == p.to.0 => {
            let (l, at) = p.from;
            let start16 = lines[l][..at].encode_utf16().count() as u32;
            crate::marks::markers::text_selected(w, rows[l], "inspector", &lines[l], CellAt::At(0), &p.text, Some(start16));
        }
        Some(p) => crate::marks::markers::text_selected(w, rows[p.from.0], "inspector", "", CellAt::Outside, &p.text, None),
        None => crate::marks::markers::text_selected(w, rows[0], "inspector", "", CellAt::Outside, text, None),
    }
}

