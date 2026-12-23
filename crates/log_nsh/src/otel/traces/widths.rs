//! The splitters between the trace list, the waterfall and the details, and the widths kept.

use crate::otel::traces::Fitted;
use crate::otel::traces::Split;
use crate::otel::traces::Tab;
use crate::otel::traces::Widths;
use crate::otel::traces::drag_range;
use crate::otel::traces::dragged;
use nsh_core::Cursor;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;

// ----- the splitters --------------------------------------------------------------------

/// The config file the widths are kept in, for the whole app.
pub(super) const WIDTHS_FILE: &str = "otel_tab.tsv";
/// A splitter's strip: the Column Header handle's (`kit::strip`).
pub(super) const SPLIT_W: f32 = crate::kit::HANDLE_W;
/// A width less than this away from the one shown is not a change (a click).
pub(super) const MOVED: f32 = 0.5;

/// The widths kept from before (the defaults when there are none).
pub fn load_widths() -> Widths {
    log_core::files::config_file::read(WIDTHS_FILE).map(|t| Widths::from_text(&t)).unwrap_or_default()
}

pub(super) fn set_width(w: Ws, s: Split, v: f32) {
    let was = w.bottom.otel_widths().get_untracked();
    let now = was.with(s, v);
    if now != was {
        w.bottom.set_otel_widths(now);
        log_core::files::config_file::write(WIDTHS_FILE, &now.to_text());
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

/// A splitter held: which, the width it had, and how far it may go.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Held {
    pub(super) split: Split,
    pub(super) start: f32,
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

/// The drag of splitter `s`. Only the guide moves: no width is set and no row
/// drawn again until it is let go.
fn drag(w: Ws, tab: Tab, s: Split) -> Drag {
    Drag::new(
        Cursor::ColResize,
        move || {
            let f = tab.fitted.get_untracked();
            let start = f.width(s);
            tab.guide.set(start);
            tab.held.set(Some(Held { split: s, start, range: drag_range(s, tab.avail.get_untracked(), &f) }));
            true
        },
        move |dx, _| {
            let Some(h) = tab.held.get_untracked() else { return };
            let now = dragged(s, h.start, dx, h.range);
            if tab.guide.get_untracked() != now {
                tab.guide.set(now);
            }
        },
        move |kept| {
            // The whole tab may be gone, its signals with it.
            let Some(h) = tab.held.try_get().flatten() else { return };
            tab.held.set(None);
            let now = tab.guide.get_untracked();
            if kept && (now - h.start).abs() >= MOVED {
                set_width(w, s, now);
            }
        },
    )
}

pub(super) fn splitter(w: Ws, tab: Tab, s: Split, id: &'static str, label: &'static str) -> View {
    drag(w, tab, s)
        .strip()
        .left(move || Length::from(px(split_x(tab, s, tab.fitted.get().width(s)) - SPLIT_W / 2.0)))
        .label(label)
        .test_id(id)
        .on_press(move |e: &PressEvent| {
            if e.clicks == 2 {
                set_width(w, s, Widths::default().get(s));
            }
        })
}

/// While a splitter is held: the guide line where its part would end, with
/// the width it stands for.
pub(super) fn guide(tab: Tab) -> impl IntoElement {
    when(move || tab.held.with(|h| h.is_some()), move || {
        let s = tab.held.with_untracked(|h| h.map_or(Split::List, |h| h.split));
        guide_line("otel-split-guide", move || split_x(tab, s, tab.guide.get()), size::ROW_H + sp::SM, move || tab.guide.get())
    })
}
