//! Installing Live into the window: viewed rows, Follow, the sign-in owner, marks.

use crate::devices::sign_in_ask::SignIn;
use crate::devices::sign_in_ask::SignInOwner;
use crate::live::android;
use crate::live::edit;
use crate::live::lifecycle;
use crate::live::new_lines;
use crate::live::picker;
use crate::live::terminal_panel;
use crate::live::watch;
use super::cmds::register;
use super::files::retry_space;
use super::state::read_space;
use super::state::spaces;
use super::state::reconnects_unasked;
use crate::ws::*;
use nsh_core::element::network;
use nsh_core::geometry::Points;
use nsh_core::prelude::*;
use std::cell::Cell;

/// The view moved: Follow is on while its newest row shows; back there, the count of new rows goes.
pub fn viewed(w: Ws, rows: Option<(usize, usize)>) {
    if w.live.view_rows.get_untracked() != rows {
        w.live.view_rows.set(rows);
    }
    let last = rows.map(|(_, last)| last);
    // The rows the list has: fewer than the build's in the frame after a trim.
    let n = w.file.with(|f| f.as_ref().map_or(0, |f| w.live.list_rows(f.space.lineage(), f.space.len())));
    let mut at_end = n == 0 || last.is_some_and(|l| l + 1 >= n);
    let shown = w.file.with_untracked(|f| f.as_ref().map(|f| f.id));
    let left = w.live.left_end.get_untracked();
    if let (Some(l), true) = (last, left.is_some() && left == shown) {
        // Still within a row of the end (where `follow_end` would take it back): not following.
        if l + 2 >= n {
            at_end = false;
        } else {
            w.live.left_end.set(None);
        }
    }
    if w.live.at_end.get_untracked() != at_end {
        w.live.at_end.set(at_end);
    }
    if at_end && w.live.unseen.get_untracked() != 0 {
        w.live.unseen.set(0);
    }
}

/// Follow: back to the newest row, and stay there.
pub fn follow_end(w: Ws) {
    w.live.left_end.set(None);
    w.list.scroll_to_end(false);
    w.live.at_end.set(true);
    w.live.unseen.set(0);
}

/// The keys moved up from a Live Log Space that follows: Follow goes off, though its
/// last row may still be in sight.
pub fn leave_end(w: Ws) {
    let Some(id) = w.file.with_untracked(|f| f.as_ref().map(|f| f.id)) else { return };
    if w.live.at_end.get_untracked() && w.live.info.with_untracked(|m| m.contains_key(&id)) {
        w.live.left_end.set(Some(id));
        w.live.at_end.set(false);
    }
}

/// How near its end a list of lines stays at it as lines come: a row. The Main View (`main`)
/// not at all after [`leave_end`].
pub fn follow_within(w: Ws, main: bool, row_h: f32) -> Memo<Option<Points>> {
    computed(move || {
        let left = main && w.live.left_end.get().is_some_and(|id| w.file.with(|f| f.as_ref().is_some_and(|f| f.id == id)));
        (!left).then(|| px(row_h))
    })
}

/// Called once by the root component: the Live commands and the picker's Device listing.
pub fn install(w: Ws) {
    register(w);
    lifecycle::install_use(w);
    picker::install(w);
    android::install(w);
    picker::install_leave(w);
    install_sign_in_owner(w);
    watch::install(w);
    terminal_panel::install(w);
    new_lines::install(w);
    edit::install(w);
    crate::live::copy_one_file::install(w);
    install_network_return(w);
}

/// The network comes back (no link, then any link): every Live Log Space that
/// [`reconnects_unasked`] does what Reconnect does, not waiting for its next
/// try. A link says nothing about the host being reachable: a try that
/// fails goes on as before.
fn install_network_return(w: Ws) {
    let online = Cell::new(true);
    effect(move || {
        let now = network().online();
        // It runs for every change of the link; only the return counts.
        if online.replace(now) || !now {
            return;
        }
        untracked(|| {
            let waiting: Vec<u64> = w.live.info.with_untracked(|m| m.iter().filter(|(_, i)| reconnects_unasked(i)).map(|(id, _)| *id).collect());
            for id in waiting {
                retry_space(w, id);
            }
        });
    });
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
