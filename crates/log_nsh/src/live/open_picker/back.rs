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
    let p = if picker::ends_in_sep(q, picker::Platform::current()) { picker::expand(q) } else { picker::split_query(q).0 };
    if picker::tilde(&p).trim_end_matches('/') == "~" {
        return None;
    }
    let parent = p.parent()?;
    Some(up_text(&picker::tilde(parent), picker::Platform::current()))
}

/// The folder `parent` as the field gets it, ending in one `/`: `C:\` is `C:/`.
fn up_text(parent: &str, platform: picker::Platform) -> String {
    format!("{}/", parent.trim_end_matches(|c| is_sep(c, platform)))
}

/// Whether `c` separates the parts of a path of this computer.
fn is_sep(c: char, platform: picker::Platform) -> bool {
    c == '/' || (c == '\\' && platform == picker::Platform::Windows)
}

/// The name of the folder `up` (`~/a/b/` → `b`, `web:/var/` → `var`, `/` → `/`; on
/// Windows `C:\a\b/` → `b`, `C:/` → `C:`).
fn up_name(up: &str, platform: picker::Platform) -> String {
    let t = up.trim_end_matches(|c| is_sep(c, platform));
    if platform == picker::Platform::Windows && matches!(t.as_bytes(), [d, b':'] if d.is_ascii_alphabetic()) {
        return t.to_string();
    }
    match t.rsplit(|c| c == ':' || is_sep(c, platform)).next() {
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
    Some(row(list_row("pk-up"), Lucide::ArrowUp, theme().faint(), "..".into(), String::new(), up_name(&up, picker::Platform::current())).label("Up to the folder holding this one").tooltip(crate::kit::overlay::tip(crate::kit::with_key("Up one folder", &crate::kit::key_label("mod+up")))).on_press(move || go_up(w)))
}

/// Up (⌘↑, the `..` row): to the folder holding the one listed. Back comes here again.
pub fn go_up(w: Ws) {
    let q = w.pk.q().get_untracked();
    if let Some(up) = untracked(|| up_of(w, &q)) {
        nav(w, up);
        w.pk.field().focus();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use picker::Platform::{Linux, MacOs, Windows};

    #[test]
    fn the_folder_above_is_named_by_its_last_part() {
        for p in [MacOs, Linux, Windows] {
            assert_eq!(up_name("~/a/b/", p), "b");
            assert_eq!(up_name("web:/var/", p), "var");
            assert_eq!(up_name("web:/", p), "/");
            assert_eq!(up_name("/", p), "/");
        }
        assert_eq!(up_name("C:\\logs\\app/", Windows), "app");
        assert_eq!(up_name("C:/", Windows), "C:");
        assert_eq!(up_name("~/a\\b/", MacOs), "a\\b", "`\\` is part of a name there");
        assert_eq!(up_text("C:\\", Windows), "C:/");
        assert_eq!(up_text("C:\\logs", Windows), "C:\\logs/");
        assert_eq!(up_text("/", MacOs), "/");
    }
}
