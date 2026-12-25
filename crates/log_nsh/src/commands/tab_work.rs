//! What tells work in a Commands tab from a look at it.

use super::state::Draft;
use crate::ws::Ws;
use nsh_core::prelude::*;

/// What the Commands tab of a command holds, to tell whether the user worked in it.
#[derive(Clone)]
pub(crate) struct TabWork {
    draft: Draft,
    /// Its last run, which stays when the tab closes: only a new one is work.
    run: Option<u64>,
    busy: bool,
}

impl TabWork {
    /// Tracked.
    pub fn now(w: Ws, page: &str) -> Option<Self> {
        let draft = w.cmds.drafts.with(|m| m.get(page).cloned())?;
        let (run, running) = w.cmds.runs.with(|m| m.get(page).map_or((None, false), |r| (Some(r.id), r.running())));
        let busy = running || draft.waits || !draft.bad.is_empty() || draft.picking.is_some() || draft.asking.is_some() || draft.confirm.is_some();
        Some(TabWork { draft, run, busy })
    }

    /// Whether it runs, asks or was changed since `was`. Another command of the same name (another Set's) is no change.
    pub fn worked(&self, was: Option<&TabWork>) -> bool {
        self.busy || was.is_some_and(|b| b.draft.file == self.draft.file && (!b.draft.same_text(&self.draft) || b.run != self.run))
    }
}
