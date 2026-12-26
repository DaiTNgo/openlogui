//! Compare — Compare tab (Runs of a log side by side).
//! Belongs here: the Compare tab, its picker, the Runs and the diff engine.
//! Not here: the Main View's rows → `view/`; Runs of a Live Log Space → `live/`.
//!
//! Compare (spec `log-compare`, ADR-0036): a tab of its own that sets two
//! Runs of a log side by side like git diff. A Run is cut from a Log Space
//! at the lines a Start Keyword matches; the matching and the differences
//! are `log_core::compare`.
//!
//! - [`build`]: reads a Log Space (off the UI thread): its Runs, and the
//!   lines of one Run that pass the Filter.
//! - [`picker`]: the card that chooses the two sides ("Compare…").
//! - [`view`]: the tab (`Page::Compare`), its top line, rows and keys.
//!
//! The tab is a page with no row on the sidebar. What it keeps (its two
//! sides) is in `spaces.json` (`SpacesFile::compares`); what it has worked
//! out is for the run of the app. A Log Space it uses that is removed closes
//! it, and Undo opens it again. A side that is a Live Log Space is a
//! snapshot: "New lines · Update" reads it again.

mod build;
pub(crate) mod cmds;
pub(crate) mod picker;
pub(crate) mod view;

use crate::ws::*;
use nsh_core::prelude::*;

mod actions;
mod state;

pub(crate) use actions::{close_using, closed, compute, has_new_lines, label, next_id, open, open_line, restore, shown, step, with_space};
pub use actions::Undo;
pub(crate) use state::{Built, Compares, Outcome, Pane, Phase, Tab};

/// The picker's effects: called once, by the root component.
pub fn install(w: Ws) {
    picker::install(w);
    // A Compare tab shows (also one put back from the last run): it reads its Log Spaces now.
    effect(move || {
        if let Some(Page::Compare(id)) = w.page.get() {
            untracked(|| shown(w, id));
        }
    });
    // Or in a window of its own, where it can go before it ever showed.
    effect(move || {
        for p in w.windows.pages() {
            if let Page::Compare(id) = p {
                untracked(|| shown(w, id));
            }
        }
    });
    // A Compare tab closed (its x, or its Log Space removed): its spec and result go.
    let open = std::cell::RefCell::new(w.pages.get_untracked());
    effect(move || {
        let now = w.pages.get();
        let gone: Vec<u64> = open.borrow().iter().filter(|p| !now.contains(p)).filter_map(|p| if let Page::Compare(id) = p { Some(*id) } else { None }).collect();
        *open.borrow_mut() = now;
        untracked(|| gone.into_iter().for_each(|id| closed(w, id)));
    });
}
