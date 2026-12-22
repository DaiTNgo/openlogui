//! Up: the folder above the one listed, for this Mac and for a Device.

use nsh_icon_lucide::Lucide;
use crate::kit::list_row;
use nsh_base::theme;
use crate::files::paths as picker;
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use crate::live::open_picker::is_quick;
use crate::live::open_picker::row;
use crate::files::picker::nav;

/// The folder above the one listed, for Up: of this Mac up to `~/` or `/`,
/// of a Device up to `/`; with a pattern or a file typed, above the folder
/// it is in. None for anything else (a server, a command).
pub fn up_of(w: Ws, q: &str) -> Option<String> {
    let q = q.trim();
    if q.is_empty() || is_quick(w, q) {
        return None;
    }
    if !picker::is_local(q) {
        return crate::live::picker::up_of(w, q);
    }
    // The folder listed: the one typed, or the one a pattern or a file is in.
    let p = if q.ends_with('/') { picker::expand(q) } else { picker::split_query(q).0 };
    if picker::tilde(&p).trim_end_matches('/') == "~" {
        return None;
    }
    let parent = p.parent()?;
    Some(format!("{}/", picker::tilde(parent).trim_end_matches('/')))
}

/// The name of the folder `up` (`~/a/b/` → `b`, `web:/var/` → `var`, `/` → `/`).
fn up_name(up: &str) -> String {
    let t = up.trim_end_matches('/');
    match t.rsplit(['/', ':']).next() {
        _ if t.is_empty() || t.ends_with(':') => "/".to_string(),
        Some("") => t.to_string(),
        Some(last) => last.to_string(),
        None => t.to_string(),
    }
}

/// The `..` row on top of a folder's list: up to the folder holding it,
/// named on the right. None at `~/` or `/`, or when no folder is listed.
pub fn up_row(w: Ws) -> Option<View> {
    let up = untracked(|| up_of(w, &w.pk.q().get_untracked()))?;
    Some(row(list_row("pk-up"), Lucide::ArrowUp, theme().faint(), "..".into(), String::new(), up_name(&up)).label("Up to the folder holding this one").on_press(move || go_up(w)))
}

/// Up (⌘↑, the `..` row): to the folder holding the one listed. Back comes here again.
pub fn go_up(w: Ws) {
    let q = w.pk.q().get_untracked();
    if let Some(up) = untracked(|| up_of(w, &q)) {
        nav(w, up);
        w.pk.field().focus();
    }
}
