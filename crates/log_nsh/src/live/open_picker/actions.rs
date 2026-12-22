//! The Open picker's actions that reach the Device part and the Log Spaces (⌘O).

use crate::ws::*;
use nsh_core::prelude::*;
use crate::files::picker::actions::{close_picker, pk_local};
use crate::live::open_picker::browsed;
use crate::live::open_picker::follow_dest;
use crate::live::open_picker::go_local;

pub fn pk_go(w: Ws) {
    // A Device typed: Follow (or Copy whole).
    if !w.pk.q().get().trim().is_empty() && !pk_local(w) {
        crate::live::picker::go(w);
        return;
    }
    go_local(w);
}

/// "Browse this Mac…": the system's open dialog. The files picked follow the
/// picker's Open / Follow switch as it was when pressed: Follow follows them
/// (into the Live Log Space picked, or a new one), Open opens them as they are.
pub fn browse_mac(w: Ws) {
    let Ws { root, .. } = w;
    let follow = w.pk.opt().follow_local().get_untracked();
    let into = follow_dest(w).filter(|_| follow);
    let close_picker = move || close_picker(w);
    close_picker();
    root.run(|| spawn(async move {
        let dialog = nsh_core::file_dialog::OpenDialog::files().multiple(true).title(if follow { "Follow log files" } else { "Open log files" }).button_label(if follow { "Follow" } else { "Open" });
        if let Ok(Some(paths)) = nsh_core::element::pick_paths(dialog).await {
            browsed(w, paths, follow, into);
        }
    }));
}
