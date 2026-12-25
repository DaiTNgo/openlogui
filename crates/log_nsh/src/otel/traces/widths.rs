//! The splitters between the trace list, the waterfall and the details, and the widths kept.

use crate::otel::traces::Fitted;
use crate::otel::traces::Split;
use crate::otel::traces::Tab;
use crate::otel::traces::Widths;
use crate::otel::traces::drag_range;
use crate::otel::traces::dragged;
use crate::kit::*;
use crate::ws::*;
use log_core::files::config_file::ConfigFile;
use nsh_core::prelude::*;

// ----- the splitters --------------------------------------------------------------------

/// A splitter's strip: the Column Header handle's (`kit::strip`).
pub(super) const SPLIT_W: f32 = crate::kit::HANDLE_W;

/// The config file the widths are kept in, for the whole app.
fn file() -> ConfigFile {
    ConfigFile::named("otel_tab.tsv", "OpenTelemetry widths").lines(|line| line.split_once('\t').is_some_and(|(k, _)| matches!(k.trim(), "list" | "detail" | "name")))
}

/// The widths kept from before (the defaults when there are none).
pub fn load_widths() -> Widths {
    Widths::from_text(&file().text())
}

pub(super) fn set_width(w: Ws, s: Split, v: f32) {
    let was = w.bottom.otel_widths().get_untracked();
    let now = was.with(s, v);
    if now != was {
        w.bottom.set_otel_widths(now);
        file().save(&now.to_text());
    }
}

impl Fitted {
    pub(super) fn width(&self, s: Split) -> f32 {
        match s {
            Split::List => self.list,
            Split::Detail => self.detail,
            Split::Name => self.name,
        }
    }
}

/// A splitter held: which, and how far it may go.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Held {
    pub(super) split: Split,
    pub(super) range: (f32, f32),
}

/// Where in the parts' row splitter `s` is when its part is `v` wide.
pub(super) fn split_x(tab: Tab, s: Split, v: f32) -> f32 {
    match s {
        Split::List => v,
        Split::Detail => tab.avail.get() - v,
        // The waterfall's rows: past the list and its line, their padding, the names, half their gap.
        Split::Name => tab.fitted.get().list + 1.0 + sp::MD + v + sp::SM / 2.0,
    }
}

/// The drag of splitter `s`.
fn drag(w: Ws, tab: Tab, s: Split) -> Drag {
    split_drag(
        tab.held,
        tab.guide,
        move || {
            let f = tab.fitted.get_untracked();
            (Held { split: s, range: drag_range(s, tab.avail.get_untracked(), &f) }, f.width(s))
        },
        move |h, start, dx| dragged(s, start, dx, h.range),
        move |_, now| set_width(w, s, now),
    )
}

pub(super) fn splitter(w: Ws, tab: Tab, s: Split, id: &'static str, label: &'static str) -> View {
    split_strip(&drag(w, tab, s), move || set_width(w, s, Widths::default().get(s)))
        .left(move || Length::from(px(split_x(tab, s, tab.fitted.get().width(s)) - SPLIT_W / 2.0)))
        .label(label)
        .test_id(id)
}

/// While a splitter is held: the guide line where its part would end, with
/// the width it stands for.
pub(super) fn guide(tab: Tab) -> impl IntoElement {
    when(move || tab.held.with(|h| h.is_some()), move || {
        let s = tab.held.with_untracked(|h| h.map_or(Split::List, |h| h.split));
        guide_line("otel-split-guide", move || split_x(tab, s, tab.guide.get()), size::text_h(size::ROW_H) + sp::SM, move || tab.guide.get())
    })
}
