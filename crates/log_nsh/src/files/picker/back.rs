//! Back and Up: where the picker was before.

use nsh_icon_lucide::Lucide;
use crate::kit::*;
use nsh_base::theme;
use crate::files::paths as picker;
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use super::*;

// ----- Back: where the picker was before ------------------------------------------

/// Goes to `q` (a folder, a Device, ...), so that Back comes here again.
pub fn nav(w: Ws, q: impl Into<String>) {
    let q = q.into();
    let cur = w.pk.q.get_untracked();
    if cur != q {
        w.pk.opt.back.update(|b| b.push(cur));
    }
    w.pk.opt.pop.set(None);
    w.pk.q.set(q);
}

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
    let up = untracked(|| up_of(w, &w.pk.q.get_untracked()))?;
    Some(row(Lucide::ArrowUp, theme().faint(), "..".into(), String::new(), up_name(&up)).label("Up to the folder holding this one").test_id("pk-up").on_press(move || go_up(w)))
}

/// Up (⌘↑, the `..` row): to the folder holding the one listed. Back comes here again.
pub fn go_up(w: Ws) {
    let q = w.pk.q.get_untracked();
    if let Some(up) = untracked(|| up_of(w, &q)) {
        nav(w, up);
        w.pk.field.focus();
    }
}

/// Back: where the picker was before the last step, else its start list.
pub fn go_back(w: Ws) {
    // Quick Connect with nothing typed: back to the start list.
    if w.pk.opt.quick.get_untracked() && w.pk.q.get_untracked().trim().is_empty() {
        w.pk.opt.quick.set(false);
        w.pk.field.focus();
        return;
    }
    let mut b = w.pk.opt.back.get_untracked();
    let prev = b.pop().unwrap_or_default();
    w.pk.opt.back.set(b);
    w.pk.opt.pop.set(None);
    w.pk.q.set(prev);
    w.pk.field.focus();
}
