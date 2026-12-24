//! Log Format, Clock Offset and raw time of a Live Log Space.

use std::collections::BTreeMap;
use super::order::keep_clock;
use super::pump::tick_space;
use super::state::read_space;
use super::state::with_space;
use crate::ws::*;
use nsh_core::prelude::*;

/// Clear: the lines received so far leave the view; the files are unchanged.
/// Rename… on a Live Log Space or one of its files: the space is built
/// again from the lines held, under the new name. `false` when `t` is not live.
pub fn rename(w: Ws, t: crate::spaces::actions::Target, new: String) -> bool {
    use crate::spaces::actions::Target;
    let (id, file) = match t {
        Target::Space(id) => (id, None),
        Target::File(id, i) => (id, Some(i)),
    };
    if !with_space(id, |ls| ls.rename(file, new.clone())).unwrap_or(false) {
        return false;
    }
    tick_space(w, id, true);
    if w.file.with_untracked(|f| f.as_ref().is_some_and(|f| f.id == id)) {
        if let Some(name) = crate::spaces::show::name_of(w, id) {
            crate::spaces::set_shown_name(w, name);
        }
    }
    true
}

/// The Log Format of the Live Log Space `id` becomes `choice`: its files
/// are read again with it while it has several. `false` when it is not live.
pub fn set_format(w: Ws, id: u64, choice: log_core::log_format::FormatChoice) -> bool {
    let done = with_space(id, |ls| {
        ls.format = Some(choice);
        ls.apply_format_soon();
    });
    if done.is_none() {
        return false;
    }
    format_changed(w, id);
    true
}

/// Up to this many rows are built again on the UI thread (a few milliseconds).
const BUILD_AT_ONCE: usize = 2_000;

/// How often the progress of a Log Space read with another Log Format is looked at.
const PROGRESS_TICK: std::time::Duration = std::time::Duration::from_millis(120);

/// The Log Formats of the Live Log Space `id` changed: what shows takes them
/// at once, and its lines are indexed and built again by its tick, off the UI
/// thread (`LiveSpace::rereads`). One of few lines is built here.
pub(super) fn format_changed(w: Ws, id: u64) {
    let few = crate::spaces::show::loaded_space_untracked(w, id).is_none_or(|s| s.space.len() <= BUILD_AT_ONCE);
    let reads = read_space(id, |ls| (ls.reading().clone(), ls.alone_formats(), ls.reread_percent().is_some()));
    let Some((reading, alone, rereads)) = reads else { return };
    if few && !rereads {
        tick_space(w, id, true);
        return;
    }
    let format = reading.format.clone();
    if let Some(started) = crate::spaces::format_switch::show_at_once(w, id, reading, alone) {
        crate::live::scope::started(w, id, started);
    }
    tick_space(w, id, false);
    if rereads {
        say_progress(w, id, format);
    }
}

/// The loading bar and "Reading as ‹format›… 42%" while the lines of the Live
/// Log Space `id` are indexed again as `format`, once that took a moment.
fn say_progress(w: Ws, id: u64, format: Option<log_core::log_format::LogFormat>) {
    use crate::spaces::format_switch::{QUIET, reading_line};
    w.root.run(|| {
        spawn(async move {
            let mut said: Option<String> = None;
            timer(QUIET).await;
            // Until it is done, stopped, or another format is picked.
            while let Some(Some(percent)) = read_space(id, |ls| (ls.reading().format == format).then(|| ls.reread_percent()).flatten()) {
                let line = reading_line(format.as_ref(), Some(percent));
                crate::spaces::set_load_pct(w, Some(percent));
                crate::spaces::set_status(w, line.clone());
                said = Some(line);
                timer(PROGRESS_TICK).await;
            }
            if said.is_some_and(|line| w.status.get_untracked() == line) {
                crate::spaces::set_status(w, String::new());
                crate::spaces::set_load_pct(w, None);
            }
        })
    });
}

/// The Source File's Log Format of the file `key` (its `format_key()`, the
/// file's name) in the Live Log Space `id`: None when it has none, or the
/// space is not live.
pub fn source_format(id: u64, key: &str) -> Option<log_core::log_format::FormatChoice> {
    read_space(id, |ls| ls.source_formats.get(key).cloned()).flatten()
}

/// Every Source File's Log Format of the Live Log Space `id`, by file name
/// (None: it is not live).
pub fn source_formats(id: u64) -> Option<BTreeMap<String, log_core::log_format::FormatChoice>> {
    read_space(id, |ls| ls.source_formats.clone())
}

/// The file `key` of the Live Log Space `id` reads with `choice` when Shown
/// Alone from now on; kept with the Log Space (`spaces.json`) and across
/// reconnects. The space is built again; what the whole Log Space shows
/// does not change (`apply_format` does not use it). `false` when it is not live.
pub fn set_source_format(w: Ws, id: u64, key: &str, choice: log_core::log_format::FormatChoice) -> bool {
    adopt_upgraded_formats(w, id);
    let Some(map) = with_space(id, |ls| {
        ls.set_source_format(key, choice);
        ls.source_formats.clone()
    }) else {
        return false;
    };
    keep_source_formats(w, id, map);
    format_changed(w, id);
    true
}

/// Puts every Source File's Log Format of the Live Log Space `id` back to
/// `formats` (an Undo of a Log Format chosen with "every file", which wrote
/// them all). `false` when it is not live.
pub fn set_source_formats(w: Ws, id: u64, formats: BTreeMap<String, log_core::log_format::FormatChoice>) -> bool {
    adopt_upgraded_formats(w, id);
    let Some(map) = with_space(id, |ls| {
        ls.replace_source_formats(formats);
        ls.source_formats.clone()
    }) else {
        return false;
    };
    keep_source_formats(w, id, map);
    format_changed(w, id);
    true
}

/// A Live Log Space from an older version is given its Source File's Log
/// Formats when it is first read (`SpaceEntry::upgrade_file_formats`), which
/// can be after the space was made from its entry: the space takes them then.
pub(super) fn adopt_upgraded_formats(w: Ws, id: u64) {
    let kept = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| e.live_file_formats.clone())).unwrap_or_default();
    if !kept.is_empty() {
        with_space(id, |ls| {
            if ls.source_formats.is_empty() {
                ls.replace_source_formats(kept);
            }
        });
    }
}

/// The Source File's Log Formats of the Live Log Space `id` go in its
/// entry, which is saved (`SpaceEntry::live_file_formats`).
pub(super) fn keep_source_formats(w: Ws, id: u64, map: BTreeMap<String, log_core::log_format::FormatChoice>) {
    crate::spaces::update_entries(w, |v| {
        if let Some(e) = v.iter_mut().find(|e| e.id == id) {
            e.live_file_formats = map;
        }
    });
}

/// The Clock Offset of `device` in the Live Log Space `id` is now `ms`
/// (rounded to 100 ms, within ±1 hour; 0 takes it away): kept with the Log
/// Space (`spaces.json`) and the rows ordered again. Returns the offset
/// kept (None: the space is not live).
#[allow(dead_code)] // for multi-device-live-space 4.2 (Sources)
pub fn set_clock_offset(w: Ws, id: u64, device: &str, ms: i64) -> Option<i64> {
    let (now, all) = with_space(id, |ls| {
        ls.set_clock_offset(device, ms);
        (ls.clock_offset(device), ls.clock_offsets.clone())
    })?;
    keep_clock(w, id, Some(all), None);
    tick_space(w, id, true);
    Some(now)
}

/// "Giờ như trong file" of the Live Log Space `id` is now `raw`: its rows
/// show and sort by the time in the file, the offsets kept. `false` when it is not live.
#[allow(dead_code)] // for multi-device-live-space 4.2 (Sources)
pub fn set_raw_time(w: Ws, id: u64, raw: bool) -> bool {
    if with_space(id, |ls| ls.set_raw_time(raw)).is_none() {
        return false;
    }
    keep_clock(w, id, None, Some(raw));
    tick_space(w, id, true);
    true
}
