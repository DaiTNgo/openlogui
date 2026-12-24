//! A Log Format picked shows at once (`CONTEXT.md` rule 42): the lines on
//! screen are drawn with the new one from what is read already (a Provisional
//! Reading, `Space::read_as`), and the files are indexed again behind, the
//! result taking its place without moving the view. The last format picked is
//! the one shown: a read that ends after another pick is dropped. A Live Log
//! Space's lines are indexed by its own tick (`live/format_clock.rs`).

use crate::spaces::entry::{SpaceEntry, SpaceKind};
use crate::spaces::show::{loaded_space_untracked, put_loaded};
use crate::spaces::timeline::Space;
use crate::spaces::{Reading, SharedSpace};
use crate::ws::*;
use log_core::log_format::{FormatChoice, LogFormat};
use nsh_core::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// How long a read goes on before the loading bar and its line show: most end
/// before it, and nothing flashes.
pub(crate) const QUIET: Duration = Duration::from_millis(300);

thread_local! {
    /// The Log Format each Static Log Space of several files shown with a
    /// Provisional Reading was last read whole with: it goes back to it if the
    /// files cannot be read. (One file's is the file's own: it stays picked.)
    static READ_WITH: RefCell<HashMap<u64, Option<FormatChoice>>> = RefCell::default();
}

/// "Reading as api… 42%".
pub(crate) fn reading_line(format: Option<&LogFormat>, percent: Option<u8>) -> String {
    let name = format.map_or("Auto-detect", |f| f.name.as_str());
    match percent {
        Some(p) => format!("Reading as {name}… {p}%"),
        None => format!("Reading as {name}…"),
    }
}

/// What the Static Log Space `e`, read as `space`, is read with as it is kept
/// now, and what each of its files reads with alone.
fn wanted_of(e: &SpaceEntry, space: &Space) -> (Reading, Vec<Option<LogFormat>>) {
    let paths: Vec<PathBuf> = space.files.iter().map(|f| f.path.clone()).collect();
    Space::reading_of(&crate::formats::library(), &paths, e.format.as_ref(), &e.file_formats)
}

/// [`wanted_of`] the Log Space `id`, as it is kept now, for `space`.
pub(super) fn wanted(w: Ws, id: u64, space: &Space) -> Option<(Reading, Vec<Option<LogFormat>>)> {
    let e = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).cloned())?;
    Some(wanted_of(&e, space))
}

/// The Log Space `id` shows read as `reading` says, its files reading alone
/// with `alone`, in the same frame and with the view where it is. Gives back
/// the Scope a Live one starts on, as `put_loaded` does.
pub(crate) fn show_at_once(w: Ws, id: u64, reading: Reading, alone: Vec<Option<LogFormat>>) -> Option<crate::spaces::show::Started> {
    let kind = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| e.kind))?;
    let now = loaded_space_untracked(w, id)?.space;
    if now.files.len() != alone.len() {
        return None;
    }
    let near = w.live.view_rows().map_or(0, |(top, _)| top);
    let next = Arc::new(now.read_as(reading, alone, near));
    let shown = w.file.get_untracked().filter(|f| f.id == id);
    batch(|| {
        let started = put_loaded(w, id, kind, next.clone());
        if let Some(f) = shown {
            let space = match f.part {
                None => next,
                Some(i) => {
                    let format = next.alone_reading(i).cloned();
                    if format == f.space.reading.format {
                        return started;
                    }
                    Arc::new(f.space.read_as(Reading::of(format.clone(), next.reading.kept.clone()), vec![format], near))
                }
            };
            crate::spaces::set_file(w, Some(SharedSpace { id, space, part: f.part }));
        }
        started
    })
}

/// The Log Formats the Static Log Space `id` is kept with changed: it shows
/// with them at once, and what they changed is read again behind. Nothing is
/// read when nothing changed.
pub fn switch(w: Ws, id: u64) {
    if !w.spaces.with_untracked(|v| v.iter().any(|e| e.id == id && e.kind == SpaceKind::Static)) {
        return;
    }
    let Some(now) = loaded_space_untracked(w, id) else { return };
    let Some((reading, alone)) = wanted(w, id, &now.space) else { return };
    let whole = reading.format != now.space.reading.format || now.space.is_provisional();
    if whole && now.space.is_merged() && !now.space.is_provisional() {
        READ_WITH.with_borrow_mut(|m| m.insert(id, now.space.reading.kept.clone()));
    }
    show_at_once(w, id, reading, alone);
    crate::spaces::entry::schedule_save(w);
    // Its file Shown Alone, when that one's own format changed.
    let part = w.file.with_untracked(|f| f.as_ref().filter(|f| f.id == id && f.space.is_provisional()).and_then(|f| f.part));
    if whole {
        crate::spaces::open::load_as_kept(w, id, part);
    } else if let Some(i) = part {
        read_part(w, id, i);
    }
}

/// The Log Space `id` is read whole with the Log Format it is kept with.
pub(super) fn settled(id: u64) {
    READ_WITH.with_borrow_mut(|m| m.remove(&id));
}

/// The Log Space `id` is kept, and shows, with the Log Format it was last read whole with.
pub(super) fn put_back(w: Ws, id: u64) {
    let Some(format) = READ_WITH.with_borrow_mut(|m| m.remove(&id)) else { return };
    crate::spaces::update_entries(w, |v| {
        if let Some(e) = v.iter_mut().find(|e| e.id == id) {
            e.format = format;
        }
    });
    crate::spaces::entry::schedule_save(w);
    let Some(now) = loaded_space_untracked(w, id) else { return };
    if let Some((reading, alone)) = wanted(w, id, &now.space) {
        show_at_once(w, id, reading, alone);
    }
}

/// File `i` of the Log Space `id`, Shown Alone, is read again with its Log Format.
fn read_part(w: Ws, id: u64, i: usize) {
    let Some(space) = loaded_space_untracked(w, id).map(|s| s.space) else { return };
    let format = space.alone_reading(i).cloned();
    w.root.run(|| {
        spawn(async move {
            let of = space.clone();
            let mut job = blocking(move || of.alone(i));
            let line = reading_line(format.as_ref(), None);
            // Its Log Space is still the one read then, so its format is the last picked.
            let ours = || loaded_space_untracked(w, id).is_some_and(|s| Arc::ptr_eq(&s.space, &space));
            let read = tokio::select! {
                r = &mut job => r,
                _ = timer(QUIET) => {
                    if ours() {
                        crate::spaces::set_status(w, line.clone());
                    }
                    job.await
                }
            };
            if w.status.get_untracked() == line {
                crate::spaces::set_status(w, String::new());
            }
            if let (Ok(Some(alone)), true) = (read, ours()) {
                take_in(w, id, Some(i), alone);
            }
        })
    });
}

/// The Log Space `id` was read again while its file `i` shows alone: `ready`
/// when the file was read with it, else it is read now if it must be.
pub(super) fn part_after(w: Ws, id: u64, i: usize, ready: bool) {
    let provisional = w.file.with_untracked(|f| f.as_ref().is_some_and(|f| f.space.is_provisional()));
    let Some(space) = loaded_space_untracked(w, id).map(|s| s.space).filter(|_| provisional) else { return };
    if !ready || space.alone_needs_read(i) {
        read_part(w, id, i);
    } else if let Some(alone) = space.alone(i) {
        take_in(w, id, Some(i), alone);
    }
}

/// `space` takes the place of what shows of the Log Space `id` (its file
/// `part` alone), if that shows still: the same lines, so the line at the top
/// of the view and the selected ones stay, wherever the new order put them.
pub(super) fn take_in(w: Ws, id: u64, part: Option<usize>, space: Arc<Space>) {
    let Some(before) = w.file.get_untracked().filter(|f| f.id == id && f.part == part) else { return };
    let before = before.space;
    let to = |n: usize| moved_to(&before, &space, n);
    let top = w.live.view_rows().map(|(top, _)| top).filter(|&t| t < before.len());
    let new_top = top.and_then(to);
    let selected = w.selected.get_untracked();
    let new_selected = selected.and_then(to);
    let lines = w.marks.lines().get_untracked();
    let stay = new_selected == selected && lines.iter().all(|&n| to(n) == Some(n));
    batch(|| {
        crate::spaces::set_stats(w, Some(space.stats.clone()));
        crate::spaces::set_file(w, Some(SharedSpace { id, space: space.clone(), part }));
        if !stay {
            w.marks.clear_selection();
            w.selected.set(new_selected);
        }
    });
    if let Some(n) = new_top.filter(|_| new_top != top) {
        w.list.scroll_to_index(n as u32, percentage(0.0), px(0.0), false);
    }
}

/// The row of `now` of the line at row `n` of `before`.
fn moved_to(before: &Space, now: &Space, n: usize) -> Option<usize> {
    let line = super::keep_line::place_of(before, n)?;
    if super::keep_line::place_of(now, n) == Some(line) {
        return Some(n);
    }
    super::keep_line::row_for(now, line)
}
