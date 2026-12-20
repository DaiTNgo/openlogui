//! Inspector — the Inspector group of the Bottom View (Inspector, Time band).
//! Belongs here: the Inspector panel for the selected line, the Pretty view of a value, the Time band (Δt between lines).
//! Not here: the Bottom View's layout and drag → `bottom/`; the status bar Δt → `view/`; duration arithmetic → `log_core` (`time_delta.rs` is not yet split, R12: its arithmetic and status-bar part still sit here).
//!
//! The Inspector: the current line exactly as stored, in full, with its
//! block (its Parent Line and every Continuation Line of it; the current
//! line's row tinted when there are two or more). It sits where `panels`
//! puts it (a tab of the Bottom View by default); its tab says the file, the
//! line and the file's whole path, then the Pretty switch. Above the text,
//! the Time band says how long since the lines it is measured from
//! (`time_delta`); it is not part of the text, so selecting all and copying
//! copies the lines only. Pretty (`pretty`) lays out the JSON of a line one
//! key a row; it only shows it so: a copy, a Marker and a Match still count
//! in bytes of the stored lines.

pub(crate) mod cmds;
pub(crate) mod pretty;
pub(crate) mod time_band;

use nsh_base::theme;
use nsh_icon_lucide::Lucide;
use crate::kit::*;
use crate::kit::text_layers::{Paint, render_layers};
use crate::marks::{CellAt, FpTab};
use crate::ws::*;
use crate::inspector::time_band::{LOOK_BACK, Looked, Origin, Since, band, look};
use nsh_core::element::ElementRef;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::ops::Range;
use std::time::Duration;

/// How long after the current line changes the looks back start: a key
/// held down moves on before they would.
const LOOK_AFTER: Duration = Duration::from_millis(120);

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
    w.set.prefs.with(|p| p.switch(PRETTY))
}

pub fn toggle_pretty(w: Ws) {
    let on = w.set.prefs.with_untracked(|p| p.switch(PRETTY));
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
        let syntax = w.set.prefs.with(|p| p.switch("syntaxColor"));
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
                paint: w.paint_of(row, line),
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
                .selection_menu(move || w.text_menu())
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
            w.text_selected(rows[l], "inspector", &lines[l], CellAt::At(0), &p.text, Some(start16));
        }
        Some(p) => w.text_selected(rows[p.from.0], "inspector", "", CellAt::Outside, &p.text, None),
        None => w.text_selected(rows[0], "inspector", "", CellAt::Outside, text, None),
    }
}

/// The Time band of the current line: one row per line it is measured from,
/// each a press away (it becomes the current line). The looks back for the
/// same MODULE and the same file run in the background, only while the
/// Inspector is in sight, a moment after the current line last changed; a
/// look for a line no longer current is dropped.
fn time_band(w: Ws) -> View {
    // What the looks back found, and for which view and row.
    // Keyed on the view's [`Build`], not its `SharedSpace`: a Live batch that
    // only adds rows at the end keeps what was found, and starts no new look.
    let looked: Signal<Option<(Build, usize, Looked)>> = signal(None);
    let seq = signal(0u64);
    effect(move || {
        let build = w.build.get();
        let n = w.selected.get();
        let seen = crate::bottom::in_sight(w, FpTab::Inspector);
        untracked(|| {
            let g = seq.get() + 1;
            seq.set(g);
            let (Some(build), Some(n), true, Some(sp)) = (build, n, seen, w.file.get_untracked()) else { return };
            if looked.with(|l| l.as_ref().is_some_and(|(b, r, _)| *b == build && *r == n)) {
                return;
            }
            set_timeout(LOOK_AFTER, move || {
                if seq.try_get() != Some(g) {
                    return;
                }
                spawn(async move {
                    let space = sp.space.clone();
                    let Ok(found) = blocking(move || look(&space, n, LOOK_BACK)).await else { return };
                    if seq.try_get() == Some(g) {
                        looked.try_set(Some((build, n, found)));
                    }
                });
            });
        });
    });
    view().flex_none().child(dynamic(move || {
        let (Some(build), Some(n)) = (w.build.get(), w.selected.get()) else { return view() };
        let Some(sp) = w.file.get_untracked() else { return view() };
        // Live: since the last Break above (Breaks are drawn on the merged view only).
        let origin = match crate::live::shown(w) {
            Some((_, None, info)) => Origin::Break(info.breaks.range(..=n).next_back().map(|(r, _)| *r)),
            Some(_) => Origin::Break(None),
            None => Origin::First,
        };
        let found = looked.with(|l| l.as_ref().filter(|(b, r, _)| *b == build && *r == n).map(|(_, _, l)| *l));
        let rows = band(&sp.space, n, origin, found);
        if rows.is_empty() {
            return view();
        }
        rows.into_iter().fold(
            view().flex_none().gap(px(1.0)).px_2().py_1p5().bg(theme().muted).border_b(px(1.0)).border_color(theme().border).test_id("time-band"),
            |v, s| v.child(band_row(w, s)),
        )
    }))
}

/// The process of the current line, when it is a Logcat line of an app whose
/// process is running: "Process   4127 · com.example.maps:remote", under the
/// Time band. Said beside the line, never written into it (ADR-0007); nothing
/// for a line of another source or of a process that is gone.
fn process_band(w: Ws) -> View {
    view().flex_none().child(dynamic(move || {
        let (Some(n), Some(sp)) = (w.selected.get(), w.file.get()) else { return view() };
        let Some(r) = sp.space.parsed(n, 1).into_iter().next() else { return view() };
        let pid = r.field("pid").0.to_string();
        if pid.is_empty() {
            return view();
        }
        let Some(name) = w.live.info.with(|m| m.get(&sp.id).and_then(|i| crate::live::ui::process_name(i, &r.source, &pid))) else { return view() };
        view()
            .flex_none()
            .px_2()
            .py_1()
            .bg(theme().muted)
            .border_b(px(1.0))
            .border_color(theme().border)
            .test_id("process-band")
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .px_1p5()
                    .child(ui("Process").flex_1().min_w(px(0.0)).truncate().font_family(sans()).text_xs().text_color(theme().muted_foreground))
                    .child(mono(format!("{pid} · {name}")).text_xs().text_color(theme().fg_2()).test_id("process-band-value")),
            )
    }))
}

/// "Since previous DB line   +1.2 s": pressed, its line becomes the current line.
fn band_row(w: Ws, s: Since) -> View {
    let to = s.mark.row();
    let id = s.kind.test_id();
    let row = view()
        .flex_row()
        .items_center()
        .gap_3()
        .px_1p5()
        .py(px(1.0))
        .rounded_md()
        .test_id(id)
        .child(ui(s.label).flex_1().min_w(px(0.0)).truncate().font_family(sans()).text_xs().text_color(theme().muted_foreground))
        .child(mono(s.mark.text()).text_xs().text_color(if to.is_some() { theme().fg_2() } else { theme().faint() }).test_id(&format!("{id}-value")));
    match to {
        Some(to) => row.cursor_pointer().hover_bg().label("Go to the line it is measured from").on_press(move || w.show_line(to)),
        None => row,
    }
}
