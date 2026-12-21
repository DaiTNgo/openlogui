//! The window's view as a Log Space's [`ViewState`]: the view shown now captured, a kept view shown again,
//! the view a new Log Space starts with. It reads and sets the signals of the Search, Filter, Focus Tabs,
//! Bottom View and columns, so it is the view's, not the model's (`spaces::entry` holds the data).

use crate::spaces::entry::ViewState;
use crate::ws::Ws;
use log_core::focus_tab::FTab;
use log_core::view_cols::Cols;
use log_core::workspace::ViewMode;
use nsh_core::prelude::*;

impl ViewState {
    /// The view of a new Log Space: no Search, Filter or Highlights, one
    /// Focus Tab; its own columns: every column of its Log Format on, SOURCE as Settings'
    /// Source Column says, no Detected Field.
    pub fn fresh(w: Ws) -> Self {
        ViewState { focus_tabs: vec![FTab::new(1)], cols: Self::starting_cols(w), ..ViewState::default() }
    }

    /// The view a new Log Space starts with: while no Log Space shows, the
    /// window's view as it is with a new Log Space's columns, and no Search
    /// and one empty Focus Tab; else [`ViewState::fresh`].
    pub fn for_new(w: Ws) -> Self {
        if w.file.with_untracked(|f| f.is_none()) {
            let mut v = ViewState { cols: Self::starting_cols(w), det_cols: Vec::new(), ..ViewState::capture(w) };
            v.forget_session();
            v
        } else {
            ViewState::fresh(w)
        }
    }

    /// A new Log Space's columns.
    pub(crate) fn starting_cols(w: Ws) -> Cols {
        Cols::starting(w.set.prefs().with_untracked(|p| p.switch("sourceCol")))
    }

    /// The view shown now.
    pub fn capture(w: Ws) -> Self {
        let (focus_tabs, focus_active) = crate::focus::tabs::kept_tabs(w);
        ViewState {
            query: w.query.get_untracked(),
            regex: w.regex.get_untracked(),
            filter: w.fh.filter.get_untracked(),
            time_from: w.time_from.get_untracked(),
            time_to: w.time_to.get_untracked(),
            filter_columns: w.fh.shown.get_untracked(),
            rules: Vec::new(),
            focus_tabs,
            focus_active,
            bottom_shown: w.focus_open.get_untracked(),
            bottom_auto_done: w.bottom.auto_done().get_untracked(),
            mode: ViewMode::Parsed,
            cols: w.cols.get_untracked(),
            det_cols: w.det_cols.get_untracked(),
            log_name_column: false,
        }
    }

    /// Shows this view: sets the window's signals from it.
    pub fn apply(&self, w: Ws) {
        // Its Search and Filter put back are not the user's first ones (the
        // Bottom View does not show by itself for them).
        crate::bottom::restore(w, self.bottom_shown, self.bottom_auto_done, || {
            let fh = w.fh;
            fh.filter.set(self.filter.clone());
            fh.shown.set(self.filter_columns.clone());
            fh.open.set(Vec::new());
            fh.find.set(Vec::new());
            fh.adding.set(false);
            w.time_from.set(self.time_from.clone());
            w.time_to.set(self.time_to.clone());
            // SOURCE never switched in this view's Columns follows Settings' Source Column.
            let mut cols = self.cols.clone();
            if !cols.source_own {
                cols.source = Self::starting_cols(w).source;
            }
            w.cols.set(cols);
            w.det_cols.set(self.det_cols.clone());
            crate::focus::tabs::put_tabs(w, self.focus_tabs.clone(), self.focus_active);
            // The view bar's Search is the Log Space's.
            w.query.set(self.query.clone());
            w.regex.set(self.regex);
        });
    }
}
