//! The Scope of a Log Space as the app changes it (openspec `main-view-scope`):
//! the one place a change is made, with its Undo step and its note. A Static
//! Log Space is read again under the new Scope; a Live one starts its files
//! again when the Scope keeps more, and only reads the lines that come under
//! it when it keeps less (the lines held stay until dropped).

use crate::spaces::entry::SpaceKind;
use crate::ws::Ws;
use log_core::scope::{Scope, SourceKind};

/// A Log Space was just read with a starting Scope (`spaces::show::put_loaded` gave it back):
/// a Live one keeps only lines under it from now on (a Static one was read again by `put_loaded`).
pub fn started(w: Ws, id: u64, s: crate::spaces::show::Started) {
    crate::spaces::entry::schedule_save(w);
    crate::live::apply_scope(w, id, &s.scope, false);
    redraw(w);
}

// ----- Saved Scopes ---------------------------------------------------------------

use log_core::hl_template::FormatKey;
use log_core::saved_scope_store::{self as lib, DeletedScope, NameError, ScopeId};

/// What takes back a change to the library of Saved Scopes.
#[derive(Clone, PartialEq)]
pub enum LibUndo {
    Created(ScopeId),
    Overwritten { id: ScopeId, old: Scope },
    Renamed { id: ScopeId, old: String },
    Deleted(Box<DeletedScope>),
    /// ★ was `was` before `id` took it (`None`: no ★).
    Default { id: ScopeId, was: Option<ScopeId> },
    /// ★ `was` was taken away from `key`.
    Unset { key: FormatKey, was: ScopeId },
}

/// ⌘Z of a change to the library.
pub fn put_library_back(u: LibUndo) {
    lib::update(|s| match u {
        LibUndo::Created(id) => {
            s.delete(id);
        }
        LibUndo::Overwritten { id, old } => {
            s.overwrite(id, &old);
        }
        LibUndo::Renamed { id, old } => {
            let _ = s.rename(id, &old);
        }
        LibUndo::Deleted(d) => s.restore(*d),
        LibUndo::Default { id, was } => match was {
            Some(w) => {
                s.set_default(w);
            }
            None => {
                if let Some(k) = s.formats.iter().find(|(_, f)| f.default == Some(id)).map(|(k, _)| FormatKey::from(k.clone())) {
                    s.clear_default(&k);
                }
            }
        },
        LibUndo::Unset { key, was } => {
            let _ = key;
            s.set_default(was);
        }
    });
}

/// The format key Saved Scopes of Log Space `id` hang under (None: it is not read).
pub fn format_key(w: Ws, id: u64) -> Option<FormatKey> {
    let sp = crate::spaces::show::loaded_space_untracked(w, id)?;
    Some(crate::spaces::highlights::key_of_space(&sp.space))
}

/// The Saved Scopes of the Log Space `id`'s format: (id, name, ★, matches the Scope now).
pub fn saved_list(w: Ws, id: u64) -> Vec<(ScopeId, String, bool, bool)> {
    let Some(key) = format_key(w, id) else { return Vec::new() };
    let scope = scope_of(w, id);
    lib::with(|s| {
        let star = s.default_id(&key);
        let now = s.matching(&key, &scope);
        s.scopes(&key).iter().map(|x| (x.id, x.name.clone(), star == Some(x.id), now == Some(x.id))).collect()
    })
}

fn done(w: Ws, text: String, u: LibUndo) {
    w.did(text, crate::live::Undo::SavedScopes(u));
}

/// "Save current Scope…": the conditions of Log Space `id` (sources aside) saved as `name`.
pub fn save_current(w: Ws, id: u64, name: &str) -> Result<(), NameError> {
    let Some(key) = format_key(w, id) else { return Err(NameError::Empty) };
    let scope = scope_of(w, id);
    let made = lib::update(|s| s.create(&key, name, &scope))?;
    done(w, format!("Saved Scope “{}” saved", short(name.trim())), LibUndo::Created(made));
    Ok(())
}

/// Applies Saved Scope `sid` to Log Space `id`: it replaces the conditions (the source ticks stay), columns the view lacks are left out and counted.
pub fn apply_saved(w: Ws, id: u64, sid: ScopeId) -> bool {
    let Some(saved) = lib::with(|s| s.get(sid).cloned()) else { return false };
    let cols: Vec<String> = w.hl.columns().get_untracked().iter().map(|c| c.key.clone()).collect();
    let left_out = std::cell::Cell::new(0usize);
    let name = saved.name.clone();
    change(
        w,
        id,
        |s| left_out.set(s.replace_but_sources(&saved.scope, |c| c == "message" || cols.iter().any(|k| k == c))),
        |outside| {
            let mut t = format!("Applied Saved Scope “{}”", short(&name));
            if left_out.get() > 0 {
                t += &format!(" · {} not in this view, left out", crate::kit::plural(left_out.get(), "column"));
            }
            if outside > 0 {
                t += &format!(" · {} held stay", crate::kit::plural(outside as usize, "line"));
            }
            t
        },
    )
}

/// Overwrite Saved Scope `sid` with the Scope of Log Space `id`.
pub fn overwrite_saved(w: Ws, id: u64, sid: ScopeId) -> bool {
    let scope = scope_of(w, id);
    let name = lib::with(|s| s.get(sid).map(|x| x.name.clone())).unwrap_or_default();
    match lib::update(|s| s.overwrite(sid, &scope)) {
        Some(old) => {
            done(w, format!("Saved Scope “{}” overwritten", short(&name)), LibUndo::Overwritten { id: sid, old });
            true
        }
        None => false,
    }
}

pub fn rename_saved(w: Ws, sid: ScopeId, name: &str) -> Result<(), NameError> {
    let old = lib::update(|s| s.rename(sid, name))?;
    done(w, format!("Saved Scope renamed to “{}”", short(name.trim())), LibUndo::Renamed { id: sid, old });
    Ok(())
}

pub fn delete_saved(w: Ws, sid: ScopeId) -> bool {
    match lib::update(|s| s.delete(sid)) {
        Some(d) => {
            let name = d.saved.name.clone();
            done(w, format!("Saved Scope “{}” deleted", short(&name)), LibUndo::Deleted(Box::new(d)));
            true
        }
        None => false,
    }
}

/// ★ on or off for Saved Scope `sid`.
pub fn set_default_saved(w: Ws, sid: ScopeId, on: bool) -> bool {
    let Some((key, name)) = lib::with(|s| s.get(sid).map(|x| (s.formats.iter().find(|(_, f)| f.scopes.iter().any(|y| y.id == sid)).map(|(k, _)| FormatKey::from(k.clone())), x.name.clone()))).and_then(|(k, n)| Some((k?, n))) else { return false };
    if on {
        let Some(was) = lib::update(|s| s.set_default(sid)) else { return false };
        done(w, format!("“{}” is the default Scope for new Log Spaces of this format", short(&name)), LibUndo::Default { id: sid, was });
    } else {
        if !lib::update(|s| s.clear_default(&key)) {
            return false;
        }
        done(w, format!("“{}” is not the default Scope any more", short(&name)), LibUndo::Unset { key, was: sid });
    }
    true
}

/// The longest value a label shows before "…".
const LABEL_MAX: usize = 40;

/// The Scope of Log Space `id` (empty when there is no such Log Space).
pub fn scope_of(w: Ws, id: u64) -> Scope {
    w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| e.scope.clone())).unwrap_or_default()
}

/// [`scope_of`], tracked: a view using it is made again when the Scope changes.
pub fn scope_tracked(w: Ws, id: u64) -> Scope {
    w.spaces.with(|v| v.iter().find(|e| e.id == id).map(|e| e.scope.clone())).unwrap_or_default()
}

/// `text` cut at `LABEL_MAX` characters with "…" (the condition keeps the whole).
pub fn short(text: &str) -> String {
    if text.chars().count() <= LABEL_MAX {
        return text.to_string();
    }
    let cut: String = text.chars().take(LABEL_MAX).collect();
    format!("{}…", cut.trim_end())
}

/// What the Scope of Log Space `id` is changed by `f` to, with an Undo step
/// and a note: `said` gets how many lines held lie outside the new Scope.
/// `false`: nothing changed (or there is no such Log Space).
pub fn change(w: Ws, id: u64, f: impl FnOnce(&mut Scope), said: impl FnOnce(u64) -> String) -> bool {
    let Some((before, outside)) = change_quiet(w, id, f) else { return false };
    w.did(said(outside), crate::live::Undo::Scope { id, before });
    true
}

/// [`change`] with no note and no Undo step of its own: the Scope as it was
/// and how many lines held lie outside the new one, for a caller that puts
/// the step in a bigger one (View Settings pasted). `None`: nothing changed.
pub fn change_quiet(w: Ws, id: u64, f: impl FnOnce(&mut Scope)) -> Option<(Scope, u64)> {
    if !w.spaces.with_untracked(|v| v.iter().any(|e| e.id == id)) {
        return None;
    }
    let before = scope_of(w, id);
    let mut next = before.clone();
    f(&mut next);
    if next == before {
        return None;
    }
    let outside = set(w, id, &before, next);
    Some((before, outside))
}

/// Log Space `id` takes Scope `next`, which replaces `before`. Returns how
/// many lines it holds that the Scope does not keep.
fn set(w: Ws, id: u64, before: &Scope, next: Scope) -> u64 {
    let widen = next.may_keep_more_than(before);
    let (kind, shown) = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| (e.kind, e.loaded.is_some()))).unwrap_or((SpaceKind::Static, false));
    crate::spaces::update_entries(w, |v| {
        if let Some(e) = v.iter_mut().find(|e| e.id == id) {
            e.scope = next.clone();
        }
    });
    crate::spaces::entry::schedule_save(w);
    match kind {
        SpaceKind::Live => {
            let n = crate::live::apply_scope(w, id, &next, widen);
            redraw(w);
            n
        }
        SpaceKind::Static => {
            // Read again from its files, under the new Scope; a Log Space no tab shows reads so when it opens.
            if shown {
                crate::spaces::open::load_planned(w, id, false, std::rc::Rc::new(|e: &crate::spaces::entry::SpaceEntry| Some(e.clone())));
            }
            0
        }
    }
}

/// ⌘Z of a change: the conditions as they were.
pub fn put_scope_back(w: Ws, id: u64, before: Scope) {
    let now = scope_of(w, id);
    if now != before {
        set(w, id, &now, before);
    }
}

/// `"tag “chatty”"`: how a note names a value of a column.
fn named(column: &str, value: &str) -> String {
    format!("{column} “{}”", short(value))
}

/// The note of a change that keeps fewer lines: from now on, with the
/// lines held that stay.
fn not_kept(what: String, outside: u64) -> String {
    match outside {
        0 => format!("Not kept from now: {what}"),
        n => format!("Not kept from now: {what} · {} held stay", crate::kit::plural(n as usize, "line")),
    }
}

/// "Hide tag “chatty”" from a cell: Filter Value `value` of column `key` (shown as `column`) is hidden in the Scope.
pub fn hide_value(w: Ws, id: u64, key: &str, column: &str, value: &str) -> bool {
    let what = named(column, value);
    change(w, id, |s| s.set_value(key, value, log_core::filter::ValueState::Hide), move |n| not_kept(what, n))
}

/// "Stop hiding tag “chatty”": the value is Off again in the Scope.
pub fn stop_hiding_value(w: Ws, id: u64, key: &str, column: &str, value: &str) -> bool {
    let what = named(column, value);
    change(w, id, |s| s.set_value(key, value, log_core::filter::ValueState::Off), move |_| format!("Keeping {what} again"))
}

/// "Hide lines containing “…”" from a selection in a MESSAGE cell.
pub fn hide_text(w: Ws, id: u64, text: &str) -> bool {
    let what = format!("lines containing “{}”", short(text.trim()));
    change(w, id, |s| {
        s.add_hidden_custom("message", text);
    }, move |n| not_kept(what, n))
}

/// "Show all lines": the Scope off, its conditions kept.
pub fn show_all_lines(w: Ws, id: u64) -> bool {
    change(w, id, Scope::show_all, |_| "Scope off: every new line is kept".to_string())
}

/// Clear all of the Scope section: every condition but the ticks of the sources.
pub fn clear_all(w: Ws, id: u64) -> bool {
    change(w, id, Scope::clear_all_but_sources, |_| "Cleared the Scope".to_string())
}

/// "Drop N lines": the lines held outside the Scope go at once. Returns how many.
pub fn drop_outside(w: Ws, id: u64) -> u64 {
    let n = match w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| e.kind)) {
        Some(SpaceKind::Live) => crate::live::drop_outside(id),
        _ => 0,
    };
    if n > 0 {
        w.say(format!("Dropped {}", crate::kit::plural(n as usize, "line")));
    }
    redraw(w);
    n
}

/// The Main View's rows are drawn again: the Scope changed, so which lines are held outside it did.
fn redraw(w: Ws) {
    w.live.scope_epoch.update(|n| *n += 1);
}

/// What the chip on the Main View's view bar says, and the counts the Scope
/// panel's notice words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chip {
    pub text: String,
    /// The chip's tooltip: the conditions and the counts in words.
    pub tip: String,
    pub dropped: u64,
    /// Lines held outside the Scope, which the panel offers to drop.
    pub outside: u64,
}

/// The chip of Log Space `id`: none while its Scope has no condition.
pub fn chip(w: Ws, id: u64) -> Option<Chip> {
    let scope = scope_of(w, id);
    if scope.is_empty() {
        return None;
    }
    let (outside, dropped) = crate::live::scope_counts(id).map(|(o, d, _)| (o, d)).unwrap_or((0, 0));
    Some(chip_text(&scope, dropped, outside))
}

/// How many conditions the Scope of Log Space `id` hides by: what the narrow chip says.
pub fn hidden_count(w: Ws, id: u64) -> usize {
    scope_of(w, id).condition_count()
}

/// The words of the chip for `scope`, `dropped` lines dropped and `outside` held outside it.
pub fn chip_text(scope: &Scope, dropped: u64, outside: u64) -> Chip {
    if scope.off {
        return Chip { text: "Scope off".to_string(), tip: "Every new line is kept".to_string(), dropped: 0, outside: 0 };
    }
    let text = format!("Scope · {}", scope.condition_count());
    let mut tip = format!("{} hidden", scope.condition_count());
    if dropped > 0 {
        tip.push_str(&format!(" · {} dropped", counted(dropped)));
    }
    if outside > 0 {
        tip.push_str(&format!(" · {} held outside", crate::kit::grouped(outside)));
    }
    Chip { text, tip, dropped, outside }
}

/// The Scope panel's notice: what the Scope did to the lines read. None while it did nothing.
pub fn notice(dropped: u64, outside: u64) -> Option<String> {
    let mut said = Vec::new();
    if outside > 0 {
        let (are, them) = if outside == 1 { ("is", "It stays, muted, until you drop it.") } else { ("are", "They stay, muted, until you drop them.") };
        said.push(format!("{} read earlier {are} outside the Scope. {them}", counted(outside)));
    }
    if dropped > 0 {
        said.push(format!("{} dropped.", counted(dropped)));
    }
    (!said.is_empty()).then(|| said.join(" "))
}

/// "1 line", "1,204 lines".
pub fn counted(n: u64) -> String {
    format!("{} {}", crate::kit::grouped(n), if n == 1 { "line" } else { "lines" })
}

/// The kinds of source Log Space `id` has: what the Scope's hint names.
pub fn kinds(w: Ws, id: u64) -> Vec<SourceKind> {
    if let Some((_, _, kinds)) = crate::live::scope_counts(id) {
        return kinds;
    }
    let local = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| e.sources.iter().any(|s| s.local_path().is_some())));
    if local.unwrap_or(false) { vec![SourceKind::LocalFile] } else { Vec::new() }
}

/// The hint under the Scope header, naming only the kinds of source the Log Space has.
pub fn hint(w: Ws, id: u64) -> String {
    log_core::scope::scope_hint(&kinds(w, id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use log_core::filter::ValueState;

    #[test]
    fn a_long_value_is_cut_in_a_label_and_not_in_the_condition() {
        let long = "x".repeat(60);
        assert_eq!(short("chatty"), "chatty");
        assert_eq!(short(&long).chars().count(), 41);
        assert!(short(&long).ends_with('…'));
    }

    #[test]
    fn the_chip_counts_conditions_drops_and_what_is_held_outside() {
        let mut s = Scope::default();
        s.set_value("module", "chatty", ValueState::Hide);
        s.set_value("module", "BufferQueue", ValueState::Hide);
        s.add_hidden_custom("message", "heartbeat");
        let c = chip_text(&s, 18_204, 0);
        assert_eq!(c.text, "Scope · 3");
        assert_eq!(c.tip, format!("3 hidden · {} lines dropped", crate::kit::grouped(18_204)));
        assert_eq!(notice(c.dropped, c.outside), Some(format!("{} lines dropped.", crate::kit::grouped(18_204))));
        let c = chip_text(&s, 0, 1204);
        assert_eq!(c.outside, 1204);
        assert!(c.tip.ends_with(&format!("· {} held outside", crate::kit::grouped(1204))), "{}", c.tip);
        assert!(notice(0, 1).unwrap().starts_with("1 line read earlier is outside"));
        assert_eq!(notice(0, 0), None);
        s.show_all();
        let c = chip_text(&s, 5, 5);
        assert_eq!((c.text.as_str(), c.dropped, c.outside), ("Scope off", 0, 0));
    }
}
