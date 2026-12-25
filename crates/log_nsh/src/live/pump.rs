//! The pump: the tick, taking in a build, keeping the place, the sign-in.

use crate::spaces::{CONTENTS_LABELS, RULER_BUCKETS, SharedSpace};
use crate::devices::sign_in_ask::SignIn;
use crate::devices::sign_in_ask::SignInOwner;
use crate::kit::os_words::shown_source_here;
use crate::live::browser;
use crate::live::call;
use crate::live::new_lines;
use crate::live::picker;
use crate::live::sources;
use crate::live::terminal;
use crate::spaces::entry::SpaceKind;
use log_core::device::Follow;
use std::sync::Arc;
use std::time::Instant;
use super::TICK;
use super::anchors::anchor_from;
use super::anchors::follow_bookmarks;
use super::held::LiveSpace;
use super::held::Prepared;
use super::lifecycle::is_asleep;
use super::lifecycle::stop;
use super::state::BUSY;
use super::state::FileInfo;
use super::state::Info;
use super::state::SLEEPING_MARKS;
use super::state::SPACES;
use super::state::SYNC_TICKS;
use super::state::Shared;
use super::state::flags;
use super::state::lock;
use super::state::read_space;
use super::state::shared;
use super::state::sign_ins;
use super::watch::reads_now;
use crate::ws::*;
use nsh_core::prelude::*;

/// Starts the pump (once per window).
pub(super) fn start(w: Ws) {
    if w.live.running.get_untracked() {
        return;
    }
    w.live.running.set(true);
    w.root.run(|| {
        set_interval(TICK, move || tick(w));
    });
}

/// Every [`TICK`]: a Live Log Space no tab has stops (closing its last tab
/// stops it at once; this catches a space removed with its tabs); those
/// that read now ([`reads_now`]) are pumped and built, the others read
/// nothing (rule 44).
pub(super) fn tick(w: Ws) {
    let ids: Vec<u64> = SPACES.with(|s| s.borrow().keys().copied().collect());
    let open: Vec<u64> = w.tabs.with_untracked(|v| v.iter().map(|t| t.space).collect());
    for id in ids {
        if !open.contains(&id) {
            stop(w, id);
        }
    }
    for id in settle_reads(w) {
        tick_space(w, id, false);
    }
    // The latest URL of each tab read is kept now and then, not at every change.
    if SYNC_TICKS.with(|c| {
        c.set(c.get().wrapping_add(1));
        c.get() % SYNC_EVERY == 0
    }) {
        browser::sync_last_urls(w);
    }
}

/// How many ticks pass between two times the latest URLs of the tabs read are kept (about a second).
pub(super) const SYNC_EVERY: u32 = 8;

/// Which Live Log Spaces with a tab read now, made so at once: one no tab
/// reads has its sources Paused ([`hide`]), one read again has them
/// Resumed ([`wake`]). Returns those that read.
pub(crate) fn settle_reads(w: Ws) -> Vec<u64> {
    let ids: Vec<u64> = SPACES.with(|s| s.borrow().keys().copied().collect());
    let open: Vec<u64> = w.tabs.with_untracked(|v| v.iter().map(|t| t.space).collect());
    let mut reading = Vec::new();
    // A Dormant one reads nothing until it is chosen again (`reopen`).
    for id in ids.into_iter().filter(|id| open.contains(id) && !is_asleep(*id)) {
        if reads_now(w, id).is_some() {
            wake(w, id);
            // It reads again: its New Lines Sign goes.
            new_lines::seen(w, id);
            reading.push(id);
        } else {
            hide(w, id);
        }
    }
    reading
}

/// No tab reads the Live Log Space `id` now: its sources stop reading (they
/// are Paused, keeping where they stand and the connection), and its Live
/// Globs stop looking for new files. Once.
pub(super) fn hide(w: Ws, id: u64) {
    // Asked at each tick: the lock is taken only to change it.
    if flags(id).is_none_or(|f| f.hidden()) {
        return;
    }
    let Some(ls) = shared(id) else { return };
    if !lock(&ls).set_hidden(true) {
        return;
    }
    log::info!("Live Log Space {id} stopped reading: no tab reads it (rule 44)");
    // What its files are now: from here, one that changes gives its tab the New Lines Sign.
    new_lines::left(w, id);
    crate::live::warm::check_soon(w);
}

/// A tab reads the Live Log Space `id` again: its sources read on from
/// where they stopped (what was written meanwhile comes with the next
/// pumps, nothing lost or twice), and its Live Globs look once at once.
pub(super) fn wake(w: Ws, id: u64) {
    if flags(id).is_none_or(|f| !f.hidden()) {
        return;
    }
    let Some(ls) = shared(id) else { return };
    if !lock(&ls).set_hidden(false) {
        return;
    }
    log::info!("Live Log Space {id} reads again: catching up");
    picker::rescan(w, id);
}

/// Whether the Live Log Space `id` reads nothing now (its tab was left).
pub fn is_hidden(id: u64) -> bool {
    flags(id).is_some_and(|f| f.hidden())
}

/// Reads what the sources of space `id` sent, builds the space again if it
/// changed (adding the new rows), and tells the UI. `first` (the space was
/// just made, or the user changed it): builds it now, on this thread, from
/// what it holds; else a worker pumps and builds it, and the UI thread takes
/// in the build when it is ready (a space a worker has now is passed over).
pub(super) fn tick_space(w: Ws, id: u64, first: bool) {
    let Some(ls) = shared(id) else { return };
    if first {
        let (prepared, waits) = {
            let g = lock(&ls);
            (g.prepare(RULER_BUCKETS, CONTENTS_LABELS), g.needs_ui())
        };
        take_in(w, id, &ls, true, prepared, waits);
        return;
    }
    if !BUSY.with(|b| b.borrow_mut().insert(id)) {
        crate::diagnostics::probe::hop("tick skipped: BUSY");
        return;
    }
    crate::diagnostics::probe::hop("tick: worker starts");
    // The File View shown, made on the worker too.
    let part = w.file.with_untracked(|f| f.as_ref().filter(|f| f.id == id).and_then(|f| f.part));
    w.root.run(|| {
        spawn(async move {
            // Not busy any more, whatever happens to the task.
            struct Done(u64);
            impl Drop for Done {
                fn drop(&mut self) {
                    let id = self.0;
                    let _ = BUSY.try_with(|b| b.borrow_mut().remove(&id));
                }
            }
            let _done = Done(id);
            let worker = ls.clone();
            let Ok((changed, prepared, waits)) = blocking(move || {
                // Lines whose Log Format changed are indexed again first, the lock let go.
                log_core::live_space::reread(|f| f(&mut lock(&worker)));
                // Locked only to pump and take what the build is made of: the
                // build itself is made with the lock let go, so Pause, Clear,
                // Close and the Terminal do not wait on it.
                let (changed, plan, waits, saves) = {
                    let mut g = lock(&worker);
                    crate::diagnostics::probe::hop("worker: locked");
                    let changed = g.pump();
                    crate::diagnostics::probe::hop(if changed { "pump done (changed)" } else { "pump done (nothing)" });
                    let plan = g.plan();
                    crate::diagnostics::probe::hop(if plan.is_some() { "plan made" } else { "plan none" });
                    let saves = g.take_checkpoint_saves();
                    (changed, plan, g.needs_ui(), saves)
                };
                // The Checkpoints go to disk with the lock let go.
                for save in saves {
                    save.write();
                }
                let prepared = plan.map(|p| p.build(RULER_BUCKETS, CONTENTS_LABELS));
                crate::diagnostics::probe::hop("build done");
                if let (Some(p), Some(i)) = (&prepared, part) {
                    let _ = p.space.alone(i);
                }
                (changed, prepared, waits)
            })
            .await
            else {
                return;
            };
            // Stopped meanwhile (or stopped and followed again: another space).
            if !shared(id).is_some_and(|now| Arc::ptr_eq(&now, &ls)) {
                return;
            }
            crate::diagnostics::probe::hop("UI: take_in called");
            take_in(w, id, &ls, changed, prepared, waits);
            crate::diagnostics::probe::hop("UI: take_in returned");
        })
    });
}

/// On the UI thread: takes in a build of space `id` (Bookmarks follow their
/// lines), shows it, and updates what the top bar and status bar show.
/// `waits`: a file waits on a lost connection or a sign-in (it shows on
/// every tick). An idle tick (nothing new, nothing built, nothing waiting)
/// does nothing. What a source says that its status does not (a Problem)
/// shows in the view, as a Break or in the lost strip, never in the toast:
/// an Undo there stays (reactive-overlay-close 04).
pub(super) fn take_in(w: Ws, id: u64, ls: &Shared, changed: bool, prepared: Option<Prepared>, waits: bool) {
    // Gone Dormant while its build was made: nothing to show.
    if lock(ls).dormant {
        return;
    }
    let has_info = w.live.info.with_untracked(|m| m.contains_key(&id));
    if !changed && prepared.is_none() && !waits && has_info && w.live.signin.with_untracked(Option::is_none) {
        return;
    }
    let tried = prepared.is_some();
    if changed || tried {
        // An Agent Tab's call waits until nothing more comes (`call::caught_up`).
        call::fed(id);
    }
    // A file whose Remote Cache could not be written says so, once.
    for notice in lock(ls).take_notices() {
        w.say(notice);
    }
    let (built, kept) = match prepared {
        Some(p) => {
            let mut g = lock(ls);
            // Woken from Dormant: its Bookmarks as they were anchored then.
            let slept = SLEEPING_MARKS.with(|m| m.borrow_mut().remove(&id));
            let anchored = match &slept {
                Some(a) => a.clone(),
                // Only rows added: every Bookmark keeps its rows. Rows merged in: those above keep theirs.
                None if g.rows_move(&p) => anchor_from(w, id, &g, g.rows_stand(&p)),
                None => Vec::new(),
            };
            crate::diagnostics::probe::hop("take_in: anchored");
            let built = g.commit(p);
            let kept = if built.is_some() { follow_bookmarks(w, id, &g, anchored, true) } else { None };
            if built.is_none() && let Some(a) = slept {
                SLEEPING_MARKS.with(|m| m.borrow_mut().insert(id, a));
            }
            (built, kept)
        }
        None => (None, None),
    };
    // A build the space changed under is dropped: what it says of its files
    // waits for the next build (it would not match the rows shown).
    let stale = tried && built.is_none();
    crate::diagnostics::probe::hop("take_in: committed and bookmarks followed");
    sign_in(w, id);
    // Set out of the Live Log Space's lock: what it wakes may read it.
    if let Some(kept) = kept {
        w.marks.replace_kept(kept);
    }
    let fresh = built.is_some();
    // One round of notifications for the batch: a region that reads the Log Space and its
    // Info (`shown`) runs once, not once per write.
    batch(|| {
        if let Some(space) = built {
            let shared = SharedSpace { id, space: space.clone(), part: None };
            crate::diagnostics::probe::hop("take_in: batch begins");
            if let Some(started) = crate::spaces::show::put_loaded(w, id, SpaceKind::Live, space.clone()) {
                crate::live::scope::started(w, id, started);
            }
            // The tab shown takes the new build without moving: the list keeps the
            // line in view where it is (its rows are keyed by line), and the
            // selection follows its lines (live-keep-place).
            crate::diagnostics::probe::hop("take_in: put_loaded done");
            let shown_before = w.file.with_untracked(|f| f.as_ref().filter(|f| f.id == id).map(|f| f.space.clone()));
            let showing = w.file.with_untracked(|f| f.as_ref().filter(|f| f.id == id).map(|f| f.part));
            let mut shown_now = None;
            match showing {
                Some(None) => {
                    crate::spaces::set_stats(w, Some(space.stats.clone()));
                    shown_now = Some(space.clone());
                    crate::spaces::set_file(w, Some(shared));
                }
                Some(Some(i)) => {
                    if let Some(alone) = space.alone(i) {
                        crate::spaces::set_stats(w, Some(alone.stats.clone()));
                        shown_now = Some(alone.clone());
                        crate::spaces::set_file(w, Some(SharedSpace { id, space: alone, part: Some(i) }));
                    }
                }
                None => {}
            }
            crate::diagnostics::probe::hop("take_in: file set");
            if let (Some(before), Some(now)) = (shown_before, shown_now) {
                keep_place(w, &before, &now);
            }
            crate::diagnostics::probe::hop("take_in: keep_place done");
        }
        if !has_info || (!stale && (changed || waits || fresh)) {
            show_info(w, id);
        }
    });
}

/// The rows a new build of the Log Space shown moved (`before` was shown,
/// `now` is): the selection, the Line Selection and where a Shift-click
/// starts follow their lines by [`crate::spaces::timeline::Space::row_key`]. A selected
/// line no longer held goes to the oldest line held; a Line Selection loses
/// its lines that left, and is cleared when none is left. With Follow off, a line in view that left the Live Window takes
/// the view to the oldest line held, and only the rows that came below the
/// view count as new. (The list itself keeps the line in view where it is:
/// its rows are keyed by the same key, `grid`.) A build that only added rows
/// at the end (the same lineage) moves nothing, and one that merged lines in
/// above the end moves no row before them (`rows_shared_with`). When rows moved
/// the list takes the change in two steps ([`hold_list`]), and the Focus's lines
/// are renumbered at once.
pub(super) fn keep_place(w: Ws, before: &crate::spaces::timeline::Space, now: &crate::spaces::timeline::Space) {
    let following = w.live.at_end.get_untracked();
    if before.lineage() == now.lineage() {
        let grew = now.len().saturating_sub(before.len());
        if !following && grew > 0 {
            w.live.unseen.set(w.live.unseen.get_untracked() + grew);
        }
        return;
    }
    let moved = now.rows_moved(before);
    if let Some(m) = &moved {
        hold_list(w, m, before, now, following);
        w.fp.rows_moved(m, now.lineage());
        if !following {
            w.live.read_at.keep(w.list, |n| if n < before.len() { m.now_at(n) } else { None });
        }
    }
    let selected = w.selected.get_untracked();
    let lines = w.marks.lines().get_untracked();
    let anchor = w.marks.anchor().get_untracked();
    let text_row = w.marks.text_sel().with_untracked(|t| t.as_ref().map(|t| t.row));
    let copied_row = w.marks.sel_text_row();
    let view = w.live.view_rows.get_untracked().filter(|_| !following);
    // The rows asked about, by their line.
    let asked: Vec<usize> = selected.into_iter().chain(lines.iter().copied()).chain(anchor).chain(text_row).chain(copied_row).chain(view.into_iter().flat_map(|(a, b)| a..=b)).collect();
    if asked.is_empty() {
        return;
    }
    // Rows ..same did not move; the others are looked for from there on.
    let same = now.rows_shared_with(before.lineage()).unwrap_or(0).min(before.len());
    let known = |r: usize| match &moved {
        _ if r < same => Some(Some(r)),
        // Told by its key too: a line whose time was read again may be elsewhere.
        Some(m) => match m.now_at(r) {
            Some(n) if now.row_key(n) != before.row_key(r) => None,
            to => Some(to),
        },
        None => None,
    };
    let keys: std::collections::HashMap<(u64, i64), usize> = asked.iter().filter(|&&r| known(r).is_none()).filter_map(|&r| Some((before.row_key(r)?, usize::MAX))).collect();
    let rows = rows_from(now, same, keys);
    let to = |r: usize| known(r).unwrap_or_else(|| before.row_key(r).and_then(|k| rows.get(&k).copied()).filter(|&n| n != usize::MAX));
    // The oldest line held, for a line that left.
    let oldest = (now.len() > 0).then_some(0);
    if let Some(r) = selected {
        let n = to(r).or(oldest);
        if n != selected {
            w.selected.set(n);
        }
    }
    if !lines.is_empty() {
        // Its lines that left go from it; none left, it is cleared.
        let mut moved: Vec<usize> = lines.iter().filter_map(|&r| to(r)).collect();
        moved.sort_unstable();
        moved.dedup();
        if moved != lines {
            w.marks.select_lines(moved);
        }
    }
    if let Some(r) = anchor {
        let n = to(r).or(oldest);
        if n != anchor {
            w.marks.set_anchor(n);
        }
    }
    if let Some(r) = text_row {
        match to(r) {
            Some(n) if n != r => w.marks.edit_text_sel(|t| {
                if let Some(t) = t {
                    t.row = n;
                }
            }),
            Some(_) => {}
            None => w.marks.edit_text_sel(|t| *t = None),
        }
    }
    if let Some(r) = copied_row {
        w.marks.move_sel_text(to(r));
    }
    if let Some((top, last)) = view {
        if (top..=last).any(|r| to(r).is_none() && before.row_key(r).is_some()) {
            // A line in view left the Live Window (its file's oldest go first, so
            // what was read is going): to the oldest line held, under the Break
            // that says older lines left.
            w.list.scroll_to_offset(px(0.0), false);
        }
        // New rows below the view only: those merged in above are not new to read.
        let below = |len: usize, at: usize| len.saturating_sub(at + 1);
        let grew = match to(last) {
            Some(n) => below(now.len(), n).saturating_sub(below(before.len(), last)),
            None => now.len().saturating_sub(before.len()),
        };
        if grew > 0 {
            w.live.unseen.set(w.live.unseen.get_untracked() + grew);
        }
    }
}

/// Rows of `before` moved: lines left (a trim), or new ones came in among them (by time, from a file
/// behind the others). The list keeps the lines in view, their cells, a drag and an open menu only
/// where it finds each line again, and it looks near where the change in count says it went: other
/// new rows below in the same step hide that past 256 of them, and following a trim it would stay at
/// the lines it showed, not at the end. So the list takes it in two: first as many more or fewer rows
/// as the line held moved (the one at the top; following, the last one), a frame later the rest, as in any batch.
fn hold_list(w: Ws, moved: &log_core::space::Moved, before: &crate::spaces::timeline::Space, now: &crate::spaces::timeline::Space, following: bool) {
    let Some((top, last)) = w.live.view_rows.get_untracked() else { return };
    let gone = |r: usize| before.row_key(r).is_some() && moved.now_at(r).is_none();
    let line = if following { last } else { top };
    let (Some(at), false) = (moved.now_at(line), (top..=last).any(gone)) else {
        // Lines in view left. Not following, `keep_place` goes to the oldest line held.
        if following {
            w.list.scroll_to_end(false);
        }
        return;
    };
    let had = w.live.held_list.get_untracked().filter(|h| h.0 == before.lineage()).map_or(before.len(), |h| h.1);
    let rows = (had + at).saturating_sub(line);
    // The new rows are all below: as any batch. Or none is below: one step says it.
    if (at == line && !moved.trimmed()) || rows <= at || rows >= now.len() {
        return;
    }
    let held = Some((now.lineage(), rows));
    w.live.held_list.set(held);
    w.root.run(|| {
        set_timeout(std::time::Duration::from_millis(16), move || {
            if w.live.held_list.get_untracked() == held {
                w.live.held_list.set(None);
            }
        });
    });
}

/// The row of `now` of each line in `keys` (`usize::MAX` for one it no
/// longer holds): one pass over its rows.
pub(super) fn rows_now(now: &crate::spaces::timeline::Space, keys: std::collections::HashMap<(u64, i64), usize>) -> std::collections::HashMap<(u64, i64), usize> {
    rows_from(now, 0, keys)
}

/// [`rows_now`] over the rows from `from` on.
fn rows_from(now: &crate::spaces::timeline::Space, from: usize, mut keys: std::collections::HashMap<(u64, i64), usize>) -> std::collections::HashMap<(u64, i64), usize> {
    let mut left = keys.len();
    for n in from..now.len() {
        if left == 0 {
            break;
        }
        if let Some(k) = now.row_key(n) {
            if let Some(slot) = keys.get_mut(&k) {
                if *slot == usize::MAX {
                    *slot = n;
                    left -= 1;
                }
            }
        }
    }
    keys
}

/// What the top bar and status bar show of the Live Log Space `id`, against
/// the build shown now.
pub(super) fn show_info(w: Ws, id: u64) {
    let space = crate::spaces::show::loaded_space_untracked(w, id).map(|s| s.space);
    let Some(info) = read_space(id, |ls| info_of(ls, space.as_deref())) else { return };
    if w.live.info.with_untracked(|m| m.get(&id) != Some(&info)) {
        // A Terminal Log Space is named after the command it runs.
        terminal::sync_name(w, id, &info);
        if let Some(state) = info.files.iter().find(|f| f.what == Follow::Terminal).and_then(|f| f.terminal.as_ref()) {
            terminal::track_running(id, state);
            terminal::command_seen(w, id, state);
        }
        w.live.info.update(|m| {
            m.insert(id, info);
        });
    }
}

/// A file that cannot read until the user signs in to its Device (a password,
/// a host key to trust, a one-time code) connects the Device, which asks in a
/// dialog ([`ui::sign_in_overlay`]); when it is connected the files read again.
pub(super) fn sign_in(w: Ws, id: u64) {
    let asks = sign_ins(id, |ls| ls.take_sign_ins()).unwrap_or_default();
    for device in asks {
        if w.dev.get(&device).is_none() || matches!(w.dev.rt_of(&device).conn, crate::devices::Conn::Connecting | crate::devices::Conn::On) {
            continue;
        }
        w.live.signin.set(Some(SignIn { device: device.clone(), owner: SignInOwner::Space(id) }));
        crate::devices::connect_quiet(w, &device);
    }
    // Connected meanwhile (here or by the Device's tab): the files that waited read again.
    let on: Vec<String> = read_space(id, |ls| ls.files.iter().filter(|f| f.asked).map(|f| f.device.clone()).collect()).unwrap_or_default();
    for device in on {
        if w.dev.rt_of(&device).conn == crate::devices::Conn::On {
            sign_ins(id, |ls| ls.signed_in(&device));
        }
    }
    if let Some(SignIn { device: n, .. }) = w.live.signin.get_untracked() {
        if w.dev.rt_of(&n).conn != crate::devices::Conn::Connecting {
            w.live.signin.set(None);
        }
    }
}

pub(super) fn info_of(ls: &LiveSpace, space: Option<&crate::spaces::timeline::Space>) -> Info {
    let breaks = space.map(|s| ls.break_rows(s)).unwrap_or_default();
    let now = Instant::now();
    Info {
        paused: ls.paused.clone(),
        waiting: ls.waiting(),
        left: ls.left_waiting(),
        files: ls
            .files
            .iter()
            .enumerate()
            .map(|(i, f)| FileInfo {
                offset_ms: ls.offset_for_row(i),
                name: f.name.clone(),
                device: f.device.clone(),
                label: shown_source_here(&f.label()),
                what: f.what.clone(),
                live: f.status == log_core::live::SourceStatus::Live,
                status: f.status_label(),
                state: f.status.clone(),
                top: f.top(&ls.limits),
                lost: f.lost.as_ref().map(|l| (l.at.clone(), l.tries, l.next.saturating_duration_since(now).as_secs_f32().ceil() as u64)),
                why: f.lost.as_ref().and_then(|l| l.why.clone()),
                held: f.held(),
                errors: f.errors,
                arrival: f.arrival_time(),
                processes: f.processes.clone(),
                terminal: f.terminal.as_ref().map(|l| l.state()),
            })
            .collect(),
        offsets: sources::devices_in(ls).into_iter().map(|d| (d.clone(), ls.clock_offset(&d))).collect(),
        raw_time: ls.raw_time,
        order: Some(ls.order),
        breaks: Arc::new(breaks),
        trailing: ls.trailing_breaks(),
        can_load_more: ls.can_load_more(),
        limits: ls.limits,
    }
}
