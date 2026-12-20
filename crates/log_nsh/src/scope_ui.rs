//! The Scope of a Log Space as the app changes it (openspec `main-view-scope`):
//! the one place a change is made, with its Undo step and its note. A Static
//! Log Space is read again under the new Scope; a Live one starts its files
//! again when the Scope keeps more, and only reads the lines that come under
//! it when it keeps less (the lines held stay until "Drop them now").

use crate::saved::SpaceKind;
use crate::state::{Undo, Ws};
use log_core::scope::{Scope, SourceKind};

/// The hint under the Filter header.
pub const FILTER_HINT: &str = log_core::scope::FILTER_HINT;

/// A Scope a Log Space was given when it was first read.
pub struct Started {
    pub live: bool,
    pub scope: Scope,
}

/// The Scope a new Log Space reading with `key` starts on: the ★ Saved Scope of the format, else none.
pub fn starting(key: &crate::hl_template::FormatKey) -> Scope {
    crate::saved_scope_store::with(|s| s.default_scope(key).map(|d| d.scope.clone())).unwrap_or_default()
}

/// A Log Space was just read with a starting Scope: Live ones keep only lines under it from now on;
/// Static ones are read again under it.
pub fn started(w: Ws, id: u64, s: Started) {
    crate::saved::schedule_save(w);
    if s.live {
        crate::live::apply_scope(w, id, &s.scope, false);
    } else if w.spaces.with_untracked(|v| v.iter().any(|e| e.id == id && e.loaded.is_some())) {
        w.load_planned(id, false, std::rc::Rc::new(|e: &crate::saved::SpaceEntry| Some(e.clone())));
    }
}

// ----- Saved Scopes ---------------------------------------------------------------

use crate::hl_template::FormatKey;
use crate::saved_scope_store::{self as lib, DeletedScope, NameError, ScopeId};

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
    let sp = w.loaded_space_untracked(id)?;
    Some(crate::hl_ui::key_of_space(&sp.space))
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
    w.did(text, Undo::SavedScopes(u));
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
    let cols: Vec<String> = w.fh.columns.get_untracked().iter().map(|c| c.key.clone()).collect();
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
    w.did(said(outside), Undo::Scope { id, before });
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
    w.spaces.update(|v| {
        if let Some(e) = v.iter_mut().find(|e| e.id == id) {
            e.scope = next.clone();
        }
    });
    crate::saved::schedule_save(w);
    match kind {
        SpaceKind::Live => crate::live::apply_scope(w, id, &next, widen),
        SpaceKind::Static => {
            // Read again from its files, under the new Scope; a Log Space no tab shows reads so when it opens.
            if shown {
                w.load_planned(id, false, std::rc::Rc::new(|e: &crate::saved::SpaceEntry| Some(e.clone())));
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

// ----- Keeping the current line when the rows are read again ------------------------

/// A line by its place in its file: the file (its place in the Log Space) and
/// its number there (1-based, the lines the Scope dropped counted), which
/// does not change when the Scope does.
pub type Place = (usize, usize);

/// How many rows [`nearest_row`] looks through one by one (about a tenth of a
/// second); a longer list of rows is bisected.
const SCAN_CAP: usize = 1_000_000;

/// Row `n` of `space` as a [`Place`] (None: its file is not read as a whole).
pub fn place_of(space: &crate::space::Space, n: usize) -> Option<Place> {
    let (file, _) = space.place(n)?;
    let (number, _) = space.numbering(n)?;
    Some((file, number))
}

/// The row of `space` for `want`, or for the nearest kept line after it in
/// the same file (the line itself if it is kept). With none after it, the
/// nearest kept line before it.
pub fn row_for(space: &crate::space::Space, want: Place) -> Option<usize> {
    nearest_row(space.len(), |n| place_of(space, n), want, SCAN_CAP)
}

/// The row of the line `want` among `len` rows whose [`Place`] `at` gives:
/// the row with that number, else the row of the smallest number above it,
/// else the one of the largest number below it. Rows of other files are
/// passed over. Up to `scan_cap` rows are looked through one by one (the
/// rows of a Log Space may not be in line order: merged by time); more are
/// taken to be one file in line order, either way round, and bisected.
pub fn nearest_row(len: usize, at: impl Fn(usize) -> Option<Place>, want: Place, scan_cap: usize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let num = |n: usize| at(n).filter(|p| p.0 == want.0).map(|p| p.1);
    if len > scan_cap {
        let (first, last) = (num(0)?, num(len - 1)?);
        return bisect(len, &num, want.1, first <= last);
    }
    // (number, row) of the smallest number at or after `want`, and of the largest below it.
    let (mut after, mut before): (Option<(usize, usize)>, Option<(usize, usize)>) = (None, None);
    for n in 0..len {
        let Some(x) = num(n) else { continue };
        if x >= want.1 {
            if after.is_none_or(|(m, _)| x < m) {
                after = Some((x, n));
            }
        } else if before.is_none_or(|(m, _)| x > m) {
            before = Some((x, n));
        }
    }
    after.or(before).map(|(_, n)| n)
}

/// [`nearest_row`] for rows of one file in line order (`ascending`, or
/// from the largest number down). None: the rows are not in that order.
fn bisect(len: usize, num: &impl Fn(usize) -> Option<usize>, want: usize, ascending: bool) -> Option<usize> {
    // The first row that is "ahead": ascending, number >= want; descending, number < want.
    let (mut lo, mut hi) = (0, len);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let x = num(mid)?;
        if if ascending { x >= want } else { x < want } {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    if ascending {
        if lo == len {
            // Every line is below it: the last one.
            return (num(len - 1)? < want).then_some(len - 1);
        }
        (num(lo)? >= want && (lo == 0 || num(lo - 1)? < want)).then_some(lo)
    } else if lo == 0 {
        // Every line is below it: the largest, the first.
        (num(0)? < want).then_some(0)
    } else {
        (num(lo - 1)? >= want && (lo == len || num(lo)? < want)).then_some(lo - 1)
    }
}

/// The selected line of the view shown, if it is Log Space `id` (file `part`)
/// about to be read again: kept by its place in its file across the read.
pub fn line_before(w: Ws, id: u64, part: Option<usize>) -> Option<Place> {
    if w.view_key() != Some((id, part)) {
        return None;
    }
    let n = w.selected.get_untracked()?;
    w.file.with_untracked(|f| f.as_ref().and_then(|f| place_of(&f.space, n)))
}

/// The view shown has just been read again: its line `keep` (from
/// [`line_before`]) is selected and brought into sight if the Scope still
/// keeps it, else the nearest kept line after it.
pub fn line_after(w: Ws, keep: Option<Place>) {
    let Some(want) = keep else { return };
    if let Some(n) = w.file.with_untracked(|f| f.as_ref().and_then(|f| row_for(&f.space, want))) {
        w.show_line(n);
    }
}

// ----- Go to line -----------------------------------------------------------------

/// Where "Go to line" `line` goes in `len` rows whose [`Place`] `at` gives,
/// the line looked for in file `file`: the row and the line number it shows.
/// A line the Scope did not keep goes to the next kept line (the number
/// shown is then above `line`); past the last kept line, to the last.
pub fn line_stop(len: usize, at: impl Fn(usize) -> Option<Place>, file: usize, line: usize) -> Option<(usize, usize)> {
    let row = nearest_row(len, &at, (file, line), SCAN_CAP)?;
    Some((row, at(row)?.1))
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

/// "Drop them now": the lines held outside the Scope go at once. Returns how many.
pub fn drop_outside(w: Ws, id: u64) -> u64 {
    let n = match w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| e.kind)) {
        Some(SpaceKind::Live) => crate::live::drop_outside(id),
        _ => 0,
    };
    if n > 0 {
        w.say(format!("Dropped {}", crate::kit::plural(n as usize, "line")));
    }
    n
}

/// What the chip on the Main View's view bar says, and whether it offers
/// "Drop them now".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chip {
    pub text: String,
    pub drop: Option<u64>,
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

/// The words of the chip for `scope`, `dropped` lines dropped and `outside` held outside it.
pub fn chip_text(scope: &Scope, dropped: u64, outside: u64) -> Chip {
    if scope.off {
        return Chip { text: "Scope off".to_string(), drop: None };
    }
    let mut text = format!("Scope · {} hidden", scope.condition_count());
    if dropped > 0 {
        text.push_str(&format!(" · {} {} dropped", crate::prefs::grouped(dropped), if dropped == 1 { "line" } else { "lines" }));
    }
    if outside > 0 {
        text.push_str(&format!(" · {} held outside", crate::prefs::grouped(outside)));
    }
    Chip { text, drop: (outside > 0).then_some(outside) }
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

    /// The rows of one file 0 numbered `numbers` (the lines the Scope kept).
    fn rows(numbers: &[usize]) -> impl Fn(usize) -> Option<Place> + '_ {
        move |n| numbers.get(n).map(|&x| (0, x))
    }

    #[test]
    fn the_current_line_stays_when_it_is_still_kept_else_the_next_kept_one() {
        // Lines 1, 2, 3, 7, 8, 20 are kept.
        let kept = [1, 2, 3, 7, 8, 20];
        let go = |want: usize| nearest_row(kept.len(), rows(&kept), (0, want), 1000);
        assert_eq!(go(7), Some(3), "still kept: the same line");
        assert_eq!(go(5), Some(3), "not kept: the next kept line");
        assert_eq!(go(9), Some(5));
        assert_eq!(go(1), Some(0));
        assert_eq!(go(99), Some(5), "none after it: the last kept line");
        let bisected = |want: usize| nearest_row(kept.len(), rows(&kept), (0, want), 0);
        for want in [0, 1, 4, 5, 7, 8, 9, 20, 99] {
            assert_eq!(bisected(want), go(want), "{want}: bisecting finds what scanning finds");
        }
        assert_eq!(nearest_row(0, rows(&[]), (0, 1), 1000), None);
    }

    #[test]
    fn rows_from_the_newest_line_down_are_found_too() {
        let kept = [20, 8, 7, 3, 2, 1];
        let go = |want: usize| nearest_row(kept.len(), rows(&kept), (0, want), 1000);
        let bisected = |want: usize| nearest_row(kept.len(), rows(&kept), (0, want), 0);
        for want in [0, 1, 4, 5, 7, 8, 9, 20, 99] {
            assert_eq!(bisected(want), go(want), "{want}: bisecting finds what scanning finds");
        }
        assert_eq!(go(7), Some(2));
        assert_eq!(go(5), Some(2), "the smallest kept number above it: 7");
        assert_eq!(go(99), Some(0), "none after it: the last kept line, the first row");
        assert_eq!(go(0), Some(5));
    }

    #[test]
    fn rows_in_no_order_are_scanned_and_other_files_passed_over() {
        // File 0: lines 5, 9 and 2 in time order; file 1: 6.
        let at = |n: usize| [(0, 5), (1, 6), (0, 9), (0, 2)].get(n).copied();
        assert_eq!(nearest_row(4, at, (0, 9), 1000), Some(2));
        assert_eq!(nearest_row(4, at, (0, 6), 1000), Some(2), "file 1's line 6 is not file 0's");
        assert_eq!(nearest_row(4, at, (0, 3), 1000), Some(0));
        assert_eq!(nearest_row(4, at, (0, 99), 1000), Some(2), "none after it: the largest below");
    }

    #[test]
    fn go_to_line_says_which_line_it_went_to() {
        let kept = [1, 2, 3, 7, 8, 20];
        assert_eq!(line_stop(kept.len(), rows(&kept), 0, 3), Some((2, 3)));
        assert_eq!(line_stop(kept.len(), rows(&kept), 0, 5), Some((3, 7)));
        assert_eq!(line_stop(kept.len(), rows(&kept), 0, 21), Some((5, 20)));
    }

    #[test]
    fn the_chip_counts_conditions_drops_and_what_is_held_outside() {
        let mut s = Scope::default();
        s.set_value("module", "chatty", ValueState::Hide);
        s.set_value("module", "BufferQueue", ValueState::Hide);
        s.add_hidden_custom("message", "heartbeat");
        let c = chip_text(&s, 18_204, 0);
        assert_eq!(c, Chip { text: format!("Scope · 3 hidden · {} lines dropped", crate::prefs::grouped(18_204)), drop: None });
        let c = chip_text(&s, 0, 1204);
        assert_eq!(c.drop, Some(1204));
        assert!(c.text.ends_with(&format!("· {} held outside", crate::prefs::grouped(1204))), "{}", c.text);
        s.show_all();
        assert_eq!(chip_text(&s, 5, 5), Chip { text: "Scope off".into(), drop: None });
    }
}
