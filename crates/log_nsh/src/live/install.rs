//! Installing Live into the window: viewed rows, Follow, the sign-in owner, marks.

use super::*;

/// The view moved: Follow is on while its newest row shows; back there, the count of new rows goes.
pub fn viewed(w: Ws, rows: Option<(usize, usize)>) {
    if w.live.view_rows.get_untracked() != rows {
        w.live.view_rows.set(rows);
    }
    let last = rows.map(|(_, last)| last);
    let n = w.line_count();
    let at_end = n == 0 || last.is_some_and(|l| l + 1 >= n);
    if w.live.at_end.get_untracked() != at_end {
        w.live.at_end.set(at_end);
    }
    if at_end && w.live.unseen.get_untracked() != 0 {
        w.live.unseen.set(0);
    }
}

/// Follow: back to the newest row, and stay there.
pub fn follow_end(w: Ws) {
    w.list.scroll_to_end(false);
    w.live.at_end.set(true);
    w.live.unseen.set(0);
}

/// Called once by the root component: the Live commands and the picker's Device listing.
pub fn install(w: Ws) {
    register(w);
    picker::install(w);
    android::install(w);
    picker::install_leave(w);
    install_sign_in_owner(w);
    watch::install(w);
    terminal_panel::install(w);
    new_lines::install(w);
    edit::install(w);
    crate::live::copy_one_file::install(w);
}

/// Whether the Live Log Space `id` reads now (it has its files and is not Dormant).
pub(super) fn reading(id: u64) -> bool {
    read_space(id, |ls| !ls.dormant && !ls.files.is_empty()).unwrap_or(false)
}

/// The sign-in dialog belongs to the Live Log Space that asked for it: when
/// that space stops reading (its last tab closed, it was removed, or it went
/// Dormant) the dialog goes with it, its question answered Cancel. Another
/// space still waiting for the same Device takes the dialog over instead.
/// A Reload's dialog is its own to end.
pub fn install_sign_in_owner(w: Ws) {
    effect(move || {
        let Some(SignIn { device, owner: SignInOwner::Space(id) }) = w.live.signin.get() else { return };
        // Runs again when a Live Log Space starts or stops reading.
        w.live.info.with(|_| ());
        untracked(|| {
            if reading(id) {
                return;
            }
            let heir = spaces(w).into_iter().map(|(id, _)| id).find(|id| reading(*id) && read_space(*id, |ls| ls.files.iter().any(|f| f.asked && f.device == device)).unwrap_or(false));
            if let Some(next) = heir {
                w.live.signin.set(Some(SignIn { device, owner: SignInOwner::Space(next) }));
                return;
            }
            // The same as the dialog's Cancel.
            if w.dev.rt_of(&device).host_key.is_some() {
                crate::devices::trust(w, &device, false);
            } else {
                crate::devices::answer(w, &device, None);
            }
            w.live.signin.set(None);
        });
    });
}

/// What the Terminal takes before a command runs on the Live Log Space
/// `id`: each file's [`held::LiveFile::next_seq`].
pub fn mark(id: u64) -> Option<Vec<i64>> {
    read_space(id, |s| s.files.iter().map(|f| f.next_seq()).collect())
}

/// The lines of the Live Log Space `id` (or of its file `part`) that came
/// after `marks`: each one's file and place among every line it held.
pub fn lines_since(id: u64, part: Option<usize>, marks: &[i64]) -> Vec<(usize, i64)> {
    read_space(id, |s| s.lines_since(marks, part)).unwrap_or_default()
}

/// The rows of those of `lines` still held, sorted (none once they left the Live Window).
pub fn rows_held(id: u64, part: Option<usize>, lines: &[(usize, i64)]) -> Vec<usize> {
    read_space(id, |s| s.rows_held(lines, part)).unwrap_or_default()
}

/// Puts the actions lower folders trigger on the registry where they find them (`ws::live`, ticket 17).
pub(super) fn register_hooks() {
    crate::ws::live::set_hooks(crate::ws::live::Hooks {
        apply_scope,
        drop_outside,
        scope_counts,
        mark,
        lines_since,
        rows_held,
        device_of_row,
        reading_format_id,
        source_formats,
        set_format,
        set_source_format,
        set_source_formats,
        file_format_changed,
    });
}
