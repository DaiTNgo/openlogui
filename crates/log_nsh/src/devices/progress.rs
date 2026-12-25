//! What a bar says of Transfers (the status bar of a Device's tab, and the title bar): the phase, what
//! is under way and how far the run is. No window: [`super::transfers_chip`] draws it.

use super::{Transfer, base};
use crate::kit::plural;
use log_core::units::format_bytes;
use std::cell::Cell;

/// What the Transfers of one Device (the status bar) or of several (the title bar) say.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Phase {
    Running,
    /// Ended well a moment ago.
    Done,
    /// Failed, and not seen in the Transfers panel yet.
    Failed,
}

#[derive(Clone, PartialEq, Debug)]
pub(super) struct Progress {
    pub(super) phase: Phase,
    /// All up, all down, or `None`: both.
    pub(super) up: Option<bool>,
    /// `app.log`, `3 files`, `Install shop.apk`.
    pub(super) what: String,
    pub(super) pct: u8,
    speed: Option<u64>,
    /// The Transfers it speaks of, by id (unique across Devices: one counter gives them).
    pub(super) ids: Vec<u64>,
}

impl Progress {
    /// The whole of it, for the tooltip and screen readers (with no number that ticks).
    pub(super) fn said(&self) -> String {
        let doing = match (self.phase, self.up) {
            (Phase::Failed, _) => return self.what.clone(),
            (Phase::Running, Some(true)) => "Uploading",
            (Phase::Running, Some(false)) => "Downloading",
            (Phase::Running, None) => "Transferring",
            (Phase::Done, Some(true)) => "Uploaded",
            (Phase::Done, Some(false)) => "Downloaded",
            (Phase::Done, None) => "Transferred",
        };
        format!("{doing} {}", self.what)
    }

    /// The percentage, and the speed where there is room.
    pub(super) fn numbers(&self, speed: bool) -> String {
        match self.speed.filter(|_| speed) {
            Some(b) => format!("{}% · {}/s", self.pct, format_bytes(b)),
            None => format!("{}%", self.pct),
        }
    }
}

/// How many files a Transfer is: a folder's, else one.
fn files_in(t: &Transfer) -> usize {
    t.files.map_or(1, |(_, n)| n)
}

fn what_of(ts: &[&Transfer]) -> String {
    match ts {
        [t] if t.remote.is_empty() => t.what.clone(),
        [t] => base(&t.remote),
        _ => plural(ts.iter().map(|t| files_in(t)).sum::<usize>(), "file"),
    }
}

/// The whole progress of `ts`: by bytes when every size is known, else the mean of theirs.
fn pct_of(ts: &[&Transfer]) -> u8 {
    let pct = if ts.iter().all(|t| t.total > 0) {
        let (done, total) = ts.iter().fold((0u128, 0u128), |(d, n), t| (d + u128::from(if t.finished { t.total } else { t.done.min(t.total) }), n + u128::from(t.total)));
        done * 100 / total.max(1)
    } else {
        ts.iter().map(|t| u128::from(t.pct())).sum::<u128>() / ts.len().max(1) as u128
    };
    pct.min(100) as u8
}

/// A failure not seen in its Transfers panel yet (`seen`: the Device's `fails_seen`).
fn unseen_failure(t: &Transfer, seen: &[u64]) -> bool {
    t.finished && !t.cancelled && t.error.is_some() && !seen.contains(&t.id)
}

/// The failures of `ts` not seen yet, as a bar says them.
pub(super) fn failure(ts: &[&Transfer], seen: &[u64]) -> Option<Progress> {
    let ids: Vec<u64> = ts.iter().filter(|t| unseen_failure(t, seen)).map(|t| t.id).collect();
    (!ids.is_empty()).then(|| Progress { phase: Phase::Failed, up: None, what: format!("{} failed", plural(ids.len(), "transfer")), pct: 0, speed: None, ids })
}

/// What a bar shows of `said`, the Transfers it speaks of. They are among `all`, those its run is of (the status
/// bar: one Device's, both; the title bar: every Device's, but it does not speak of the Device shown).
/// `from` is the first Transfer of the run now going on: those of it that ended still count, so the percentage
/// does not fall as each file ends. It is forgotten once nothing of `all` runs.
pub(super) fn progress(all: &[&Transfer], said: &[&Transfer], seen: &[u64], from: &Cell<Option<u64>>, now: u64) -> Option<Progress> {
    let first = all.iter().filter(|t| t.running()).map(|t| t.id).min();
    let start = match (from.get(), first) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    from.set(start);
    let good = |t: &&Transfer| !t.editing && !t.cancelled && t.error.is_none();
    let run: Vec<&Transfer> = said.iter().copied().filter(|t| start.is_some_and(|s| t.id >= s)).filter(good).collect();
    let up = |ts: &[&Transfer]| ts.first().map(|t| t.up).filter(|up| ts.iter().all(|t| t.up == *up));
    let ids = |ts: &[&Transfer]| ts.iter().map(|t| t.id).collect::<Vec<_>>();
    if said.iter().any(|t| t.running()) {
        let speeds: Vec<u64> = said.iter().filter(|t| t.running() && !t.waiting).filter_map(|t| t.speed(now)).collect();
        return Some(Progress { phase: Phase::Running, up: up(&run), what: what_of(&run), pct: pct_of(&run), speed: (!speeds.is_empty()).then(|| speeds.iter().sum()), ids: ids(&run) });
    }
    let over = || {
        if first.is_none() {
            from.set(None);
        }
    };
    if let Some(failed) = failure(said, seen) {
        over();
        return Some(failed);
    }
    if said.iter().any(|t| t.fresh) {
        let ended: Vec<&Transfer> = if run.is_empty() { said.iter().copied().filter(|t| t.fresh).collect() } else { run };
        return Some(Progress { phase: Phase::Done, up: up(&ended), what: what_of(&ended), pct: 100, speed: None, ids: ids(&ended) });
    }
    over();
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bar that speaks of all the Transfers of its run.
    fn progress<T: std::borrow::Borrow<Transfer>>(all: &[T], seen: &[u64], from: &Cell<Option<u64>>, now: u64) -> Option<Progress> {
        let all: Vec<&Transfer> = all.iter().map(std::borrow::Borrow::borrow).collect();
        super::progress(&all, &all, seen, from, now)
    }

    fn t(id: u64, up: bool, done: u64, total: u64) -> Transfer {
        Transfer { id, up, done, total, remote: format!("/var/log/{id}.log"), ..Transfer::default() }
    }
    fn ended(t: Transfer) -> Transfer {
        Transfer { finished: true, fresh: true, ..t }
    }

    #[test]
    fn one_file_is_named_and_many_are_counted() {
        let from = Cell::new(None);
        let one = progress(&[t(1, false, 62, 100)], &[], &from, 0).unwrap();
        assert_eq!((one.phase, one.up, one.what.as_str(), one.pct), (Phase::Running, Some(false), "1.log", 62));
        assert_eq!(one.said(), "Downloading 1.log");
        let folder = Transfer { files: Some((0, 3)), ..t(2, true, 0, 100) };
        let both = progress(&[t(1, false, 100, 100), folder], &[], &from, 0).unwrap();
        assert_eq!((both.up, both.what.as_str(), both.pct), (None, "4 files", 50));
    }

    #[test]
    fn the_percentage_does_not_fall_as_a_file_ends() {
        let from = Cell::new(None);
        let old = Transfer { fresh: false, ..ended(t(1, true, 900, 900)) };
        assert_eq!(progress(&[old.clone(), t(2, true, 90, 100), t(3, true, 0, 100)], &[], &from, 0).unwrap().pct, 45);
        let next = progress(&[old.clone(), ended(t(2, true, 100, 100)), t(3, true, 0, 100)], &[], &from, 0).unwrap();
        assert_eq!((next.pct, next.what.as_str()), (50, "2 files"), "the file that ended still counts, one of an earlier run does not");
        let done = progress(&[old.clone(), ended(t(2, true, 100, 100)), ended(t(3, true, 100, 100))], &[], &from, 0).unwrap();
        assert_eq!((done.phase, done.said().as_str()), (Phase::Done, "Uploaded 2 files"));
        assert_eq!(progress(&[old], &[], &from, 0), None);
        assert_eq!(from.get(), None, "the next run starts afresh");
    }

    #[test]
    fn a_failure_stays_until_seen_and_a_cancel_says_nothing() {
        let from = Cell::new(None);
        let bad = Transfer { finished: true, error: Some("No space".into()), ..t(1, true, 5, 10) };
        assert_eq!(progress(&[bad.clone()], &[], &from, 0).unwrap().what, "1 transfer failed");
        assert_eq!(progress(&[bad], &[1], &from, 0), None);
        assert_eq!(progress(&[Transfer { finished: true, cancelled: true, ..t(2, true, 5, 10) }], &[], &from, 0), None);
    }

    #[test]
    fn several_devices_are_one_sum() {
        let from = Cell::new(None);
        let (a, b) = (vec![t(1, false, 100, 100)], vec![t(2, false, 0, 300)]);
        let all: Vec<&Transfer> = a.iter().chain(&b).collect();
        let both = progress(&all, &[], &from, 0).unwrap();
        assert_eq!((both.what.as_str(), both.pct, both.ids), ("2 files", 25, vec![1, 2]));
        let bad = Transfer { finished: true, error: Some("No space".into()), ..t(3, true, 5, 10) };
        assert_eq!(progress(&[&bad], &[], &Cell::new(None), 0).unwrap().ids, vec![3]);
    }
}
