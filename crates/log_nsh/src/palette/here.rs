//! What a View offers a Command now: the part of [`Here`] that reads the window.

use crate::command::{Command, Here};
use crate::ws::*;

/// What View `view` offers: the View shown is a log tab while no page
/// covers it; an Agent Tab in the background always is (tracked: the
/// palette's list follows it).
pub fn here(w: Ws, view: ViewId) -> Here {
    let shown = w.shown.get() == view;
    if shown {
        let in_log = w.page.with(|p| p.is_none());
        let live = in_log && crate::live::shown(w).is_some_and(|(_, part, _)| part.is_none());
        // The Terminal's commands only where there is a Terminal.
        let term = in_log && crate::live::console::has_terminal(w);
        let log_terminal = in_log && crate::live::terminal_panel::is_here(w);
        return Here { shown, in_log, live, term, log_terminal };
    }
    // The user's View while an Agent Tab shows: kept in its Log Space, nothing runs on it.
    // (An Agent Tab's View is one of the window's `views`, `ws/`'s state.)
    let Some(file) = w.views.with_untracked(|v| v.iter().find(|v| v.id == view).map(|v| v.file)).filter(|_| !view.is_user()) else { return Here::default() };
    let Some((id, part)) = file.with(|f| f.as_ref().map(|f| (f.id, f.part))) else { return Here { in_log: true, ..Here::default() } };
    let live = part.is_none() && crate::live::is_live(w, id);
    let term = crate::live::devices_of(w, id).iter().any(|d| w.dev.list().with(|l| crate::terminal::shell_device(d, l)).is_some());
    Here { shown, in_log: true, live, term, log_terminal: false }
}

/// Whether Command `c` can run on View `view` (the one shown, or an Agent
/// Tab's): the Command Palette lists only these on the View shown, and
/// MCP's `run_command` refuses the others with the reason.
pub fn available(w: Ws, view: ViewId, c: &Command) -> Result<(), &'static str> {
    here(w, view).allows(c)
}
