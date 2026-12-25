//! Under the text of a Record Row, what its line says once for all its records: resource and instrumentation
//! scope (ADR-0055). They are not in the row's text: the line is read and parsed again when the Inspector asks,
//! off the UI thread. Their text can be selected and copied, not marked.

use super::band::LOOK_AFTER;
use super::panel::{Block, Look, piece, pretty_on};
use crate::bottom::FpTab;
use crate::kit::*;
use crate::kit::tokens::AppTheme;
use crate::marks::CellAt;
use crate::spaces::Build;
use crate::ws::*;
use log_core::pretty_json::{self, Piece, PrettyRow};
use nsh_base::theme;
use nsh_core::prelude::*;
use std::rc::Rc;
use std::sync::Arc;

/// What a Record Row is called, in its Gutter's label and in the Inspector.
pub(crate) fn record_said(line: usize, record: u32, of: u32) -> String {
    format!("Line {line}, record {record} of {of}")
}

/// Which line of which file of a build: the same for every record of a line.
#[derive(Clone, Copy, PartialEq, Eq)]
struct OfLine {
    build: Build,
    file: usize,
    line: usize,
}

/// The JSON of the resource and scope a record is under.
#[derive(Clone, PartialEq)]
struct Around {
    resource: Option<Arc<str>>,
    scope: Option<Arc<str>>,
}

/// The resource and scope of the block's head when it is a record; nothing for
/// any other line. What was read stays up while another record of the same
/// line is read, and goes when it is the same, so nothing moves or is drawn
/// again. A read for a row no longer current is dropped.
pub(super) fn around(w: Ws, block: Memo<Block>) -> View {
    let head: Memo<Option<(usize, OfLine)>> = computed(move || {
        let (build, rows) = block.get()?;
        let row = *rows.first()?;
        let sp = w.file.get_untracked()?;
        sp.space.record_number(row)?;
        let (file, _) = sp.space.at(row)?;
        let (line, _) = sp.space.numbering(row)?;
        Some((row, OfLine { build, file, line }))
    });
    // What was read last, and for which line and row.
    let looked: Signal<Option<(OfLine, usize, Around)>> = signal(None);
    let seq = signal(0u64);
    effect(move || {
        let head = head.get();
        let seen = crate::bottom::in_sight(w, FpTab::Inspector);
        untracked(|| {
            let g = seq.get() + 1;
            seq.set(g);
            let (Some((row, of)), true, Some(sp)) = (head, seen, w.file.get_untracked()) else { return };
            if looked.with(|l| l.as_ref().is_some_and(|(o, r, _)| *o == of && *r == row)) {
                return;
            }
            // A key held down moves on before this: a line of thousands of records is not read for each step.
            set_timeout(LOOK_AFTER, move || {
                if seq.try_get() != Some(g) {
                    return;
                }
                spawn(async move {
                    let space = sp.space.clone();
                    let Ok(read) = blocking(move || {
                        let line = space.record_line(row).ok().flatten()?;
                        let part = |r: Option<std::ops::Range<usize>>| r.map(|r| Arc::<str>::from(&line.text[r]));
                        Some(Around { resource: part(line.resource.clone()), scope: part(line.scope.clone()) })
                    })
                    .await
                    else {
                        return;
                    };
                    if seq.try_get() == Some(g) {
                        looked.try_set(read.map(|a| (of, row, a)));
                    }
                });
            });
        });
    });
    let shown: Memo<Option<Around>> = computed(move || {
        let (_, of) = head.get()?;
        looked.with(|l| l.as_ref().filter(|(o, ..)| *o == of).map(|(_, _, a)| a.clone()))
    });
    view().flex_none().child(dynamic(move || {
        let Some(a) = shown.get() else { return view() };
        let mut out = view().pr_3p5().pb_2p5().gap_2().test_id("inspector-around");
        let mut hits = 0usize;
        if let Some(json) = a.resource {
            out = out.child(part(w, head, "resource", "Resource", json, &mut hits));
        }
        if let Some(json) = a.scope {
            out = out.child(part(w, head, "scope", "Instrumentation scope", json, &mut hits));
        }
        out
    }))
}

/// One of them: its heading, and its JSON painted as the record's text is, but
/// for Markers. Pretty lays it out the same way.
fn part(w: Ws, head: Memo<Option<(usize, OfLine)>>, name: &'static str, title: &'static str, json: Arc<str>, hits: &mut usize) -> View {
    let pretty = pretty_on(w);
    let syntax = w.set.prefs().with(|p| p.switch("syntaxColor"));
    let pal = crate::kit::tokens::Palette::now();
    let hl = w.search.found().with(|f| f.compiled.clone());
    let look = Look::of(&pal, &json, syntax, hl.as_deref(), Vec::new());
    let shown = if pretty { pretty_json::rows(&json) } else { vec![PrettyRow { range: 0..json.len(), depth: 0 }] };
    let mut pieces = Vec::new();
    let mut texts = view().pl(px(super::panel::GUTTER_W));
    for (k, p) in shown.iter().enumerate() {
        pieces.push(Piece { line: 0, range: p.range.clone() });
        let t = piece(&json, p.range.clone(), &look, "inspector-around-hit", hits).continues_text(k > 0).whitespace_normal().test_id(&format!("inspector-{name}-{k}"));
        texts = texts.child(view().pl(px(p.depth as f32 * super::panel::INDENT)).child(t));
    }
    let pieces = Rc::new(pieces);
    // Its own selection: ⌘C copies the stored text; there is no row to paint it on.
    let cell = if name == "resource" { "inspector-resource" } else { "inspector-scope" };
    let texts = texts
        .selectable(true)
        .on_text_selection_change(move |e: &TextSelectionEvent| {
            let Some((row, _)) = head.get_untracked() else { return };
            let text = pretty_json::picked(&[&*json], &pieces, &e.text, e.start).map_or_else(|| e.text.to_string(), |p| p.text);
            crate::marks::markers::text_selected(w, row, cell, "", CellAt::Outside, &text, None);
        })
        .test_id(&format!("inspector-{name}-text"));
    view().gap_1().child(heading(title).select_none().pl(px(super::panel::GUTTER_W)).test_id(&format!("inspector-{name}-head"))).child(texts)
}
