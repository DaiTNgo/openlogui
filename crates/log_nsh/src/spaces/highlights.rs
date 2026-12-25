//! What a Log Space keeps of its Highlights, and what follows from the Highlight Template library: the
//! key it is kept under (its format), where it starts, and what a Template deleted (or given back) does to
//! the Log Spaces that followed it. The state is the entry's (`SpaceEntry::highlights`), so
//! `highlight/of_view.rs` writes it, and the effect below saves it (the Highlight folder sits below the Log Spaces).

use crate::spaces::entry::{SpaceEntry, schedule_save};
use crate::spaces::timeline::Space;
use crate::ws::*;
use log_core::hl_template::{FormatKey, SpaceHighlights};
use log_core::hl_template_store as templates;
use nsh_core::prelude::*;

/// The write of the Highlight state the Log Spaces keep, for `highlight/`'s fns (they sit below the Log Spaces
/// and take it as a parameter, [`crate::highlight::of_view::Put`]).
pub fn put(w: Ws, f: &mut dyn FnMut(u64, &mut SpaceHighlights)) {
    crate::spaces::update_entries(w, |v| {
        for e in v.iter_mut() {
            f(e.id, &mut e.highlights);
        }
    });
}

/// The key Templates of a Log Space are kept under: the format it reads with
/// (the Log Space's Log Format in one of several files, the File's Own Log
/// Format in one of a single file); Auto-detect when it has none. A file
/// Shown Alone has no key of its own: it uses its Log Space's.
pub fn key_of_space(space: &Space) -> FormatKey {
    FormatKey::of_format(space.reading.format.as_ref().map(|f| f.id.as_str()))
}

impl SpaceEntry {
    /// The key Templates of this Log Space are kept under ([`key_of_space`] when it is read).
    pub fn format_key(&self) -> FormatKey {
        match &self.loaded {
            Some(sp) => key_of_space(sp),
            // Not read now: the format of the Template it is tied to, if any.
            None => self.highlights.linked_template().and_then(|t| templates::with(|s| s.key_of(t))).unwrap_or(FormatKey::AutoDetect),
        }
    }
}


/// A new Log Space `e` read as `space`: its Highlights follow the ★ of the format it reads with (an empty own list when there is none).
pub fn start_highlights(e: &mut SpaceEntry, space: &Space) {
    let key = key_of_space(space);
    e.highlights = templates::with(|s| SpaceHighlights::starting(s, &key));
}

/// The Log Space `e` was read (again) as `space`. The first reading of a
/// Log Space made unread starts on the ★ ([`crate::spaces::fresh::mark_fresh`]); else a state that
/// points at a Template the library does not have is repaired, and one tied
/// to a Template of another format than the one it reads with now moves:
/// following goes to the ★ of the new format (an empty own list when it has
/// none), an own list stays and forgets its Template (spec
/// `highlight-template`, "Đổi format của Log Space").
pub fn reading_changed(e: &mut SpaceEntry, space: &Space) {
    let key = key_of_space(space);
    let fresh = super::fresh::take(e.id);
    templates::with(|s| {
        if fresh {
            e.highlights = SpaceHighlights::starting(s, &key);
            // The Scope starts on the ★ Saved Scope of the format too (a Log Space that has its own keeps it).
            if e.scope.is_empty() {
                e.scope = log_core::saved_scope_store::starting(&key);
            }
            return;
        }
        let mut h = e.highlights.clone();
        h.normalize(s);
        if h.linked_template().and_then(|t| s.key_of(t)).is_some_and(|k| k != key) {
            h.switch_format(s, &key);
        }
        if h != e.highlights {
            e.highlights = h;
        }
    });
}

/// A change to a Log Space's Highlight state (written by `highlight/`, which sits below the Log Spaces and
/// calls nothing of them) is saved with `spaces.json`. Called once, by the root component.
pub fn save_when_changed(w: Ws) {
    let held = computed(move || {
        let _t = crate::diagnostics::probe::timed("spaces.highlights");
        w.spaces.with(|v| v.iter().map(|e| (e.id, e.highlights.clone())).collect::<Vec<_>>())
    });
    effect(move || {
        let _ = held.get();
        untracked(|| schedule_save(w));
    });
}
