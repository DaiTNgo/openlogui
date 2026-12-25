//! The places the palette finds besides commands: Log Spaces and Recent Opens, read from what
//! `spaces/` and `live/` export.

use super::rank::words_of;
use crate::files::paths::Recent;
use crate::kit::plural;
use crate::live::open_picker::{cannot_open, is_archive_name, recent_name, reopen, went_into};
use crate::spaces::entry::SpaceEntry;
use crate::ws::Ws;
use nsh_core::prelude::*;
use nsh_icon::Icon;
use nsh_icon_lucide::Lucide;
use log_core::files::archives::{UnpackedFrom, unpacked_from};
use std::path::PathBuf;

/// Where Enter or a press on a row goes.
#[derive(Clone, PartialEq)]
pub(super) enum Place {
    /// A Log Space, by its id: its tab shows.
    Space(u64),
    /// A Recent Open: it opens again.
    Recent(Recent),
}

/// A place found by its name, as its row shows it. A list equal to the last is not drawn again (a Live batch).
#[derive(Clone, PartialEq)]
pub(super) struct Found {
    pub place: Place,
    /// Names its row (test id `pal-<key>`).
    pub key: String,
    pub name: String,
    /// The faint words after the name.
    pub detail: String,
    pub glyph: Option<Icon>,
    /// The Log Spaces a Recent Open went into: it is left out while one of them is listed (one log, one row).
    pub went_into: Vec<u64>,
}

/// Every place, by group, each in the order that breaks a tie.
#[derive(Clone, PartialEq, Default)]
pub(super) struct Places {
    pub spaces: Vec<Found>,
    pub recent: Vec<Found>,
}

/// The places to search: none while nothing is typed, so an empty field reads no Log Space.
pub(super) fn now(w: Ws) -> Places {
    if words_of(&w.palette.q.get()).is_empty() {
        return Places::default();
    }
    let recent = w.recent.get();
    w.palette.unpacked.with(|unpacked| {
        w.spaces.with(|entries| Places {
            spaces: entries.iter().map(space).collect(),
            recent: recent.iter().enumerate().map(|(i, r)| recent_open(i, r, entries, unpacked)).collect(),
        })
    })
}

/// What the register says of the Archives in Recent: it reads the disk, so it is asked
/// once as the palette opens, not for each key typed, and off the UI thread (an Archive may be
/// on a share that does not answer). Until it answers, the last answer stands.
pub(super) fn ask_unpacked(w: Ws) {
    let archives: Vec<PathBuf> = w.recent.with_untracked(|v| v.iter().filter(|r| r.device.is_none()).flat_map(|r| r.paths.iter()).filter(|p| is_archive_name(&p.to_string_lossy())).cloned().collect());
    if archives.is_empty() {
        return;
    }
    w.root.run(|| {
        spawn(async move {
            if let Ok(found) = blocking(move || unpacked_from(&archives)).await {
                w.palette.unpacked.set(found);
            }
        })
    });
}

/// A Log Space.
fn space(e: &SpaceEntry) -> Found {
    let files = e.loaded.as_ref().map_or(e.sources.len(), |sp| sp.files.len());
    Found {
        place: Place::Space(e.id),
        key: format!("space-{}", e.id),
        name: e.name.clone(),
        detail: if e.kind.is_live() { "Live".to_string() } else { plural(files, "file") },
        // As its row in the Log Spaces dock.
        glyph: Some(if files > 1 { Lucide::Archive } else { Lucide::File }),
        went_into: Vec::new(),
    }
}

/// Recent entry `i`.
fn recent_open(i: usize, r: &Recent, entries: &[SpaceEntry], unpacked: &UnpackedFrom) -> Found {
    Found {
        place: Place::Recent(r.clone()),
        key: format!("recent-{i}"),
        name: recent_name(r),
        detail: format!("{} · {}", r.verb.label(), r.place()),
        glyph: None,
        went_into: entries.iter().filter(|e| went_into(r, e, unpacked)).map(|e| e.id).collect(),
    }
}

/// Goes there: a Log Space's tab shows, as `workspace.show` does; a Recent Open does what
/// one click in the picker's Recent does.
pub(super) fn go(w: Ws, place: &Place) {
    match place {
        Place::Space(id) => {
            crate::spaces::agent_groups::follow_off(w);
            crate::live::open_entry::open_entry(w, *id, None);
        }
        Place::Recent(r) => match cannot_open(w, r) {
            Some(why) => w.say(why),
            None => reopen(w, r.clone()),
        },
    }
}
