//! The Transfers of all Devices in the title bar, while their own place is out of sight: those of the Device
//! whose tab is shown are left out (its panel and status bar say them). There only when there is something
//! to say: failed and not seen (said before what runs), running, or ended well a moment ago. A press opens the
//! Transfers of the Device named. The run's percentage is of every Device's Transfers since it began.
//! What failures are seen is kept by that Device's status bar (`Rt::fails_seen`).

use super::progress::{Phase, Progress, failure, progress};
use super::transfers_chip::{chip_label, chip_mark, show_transfers, transfers_chip};
use super::{Rt, Transfer};
use crate::files::paths::now_ms;
use crate::kit::*;
use crate::ws::*;
use nsh_core::element::announce_for_accessibility;
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

/// What the item shows: read through one memo, so that a chunk that changes none of it redraws nothing.
#[derive(Clone, PartialEq, Debug, Default)]
struct Shown {
    /// The Device left out: the one whose tab is shown.
    skip: Option<String>,
    said: Option<Said>,
}

/// What there is to say.
#[derive(Clone, PartialEq, Debug)]
struct Said {
    progress: Progress,
    /// The whole of it, with no number that ticks.
    words: String,
    /// The Device a press opens.
    target: String,
}

fn shown(all: &BTreeMap<String, Rt>, skip: Option<String>, from: &Cell<Option<u64>>, now: u64) -> Shown {
    let left_out = skip.as_deref();
    let others = move || all.iter().filter(move |(n, _)| left_out != Some(n.as_str()));
    let every: Vec<&Transfer> = all.values().flat_map(|rt| &rt.transfers).collect();
    let said: Vec<&Transfer> = others().flat_map(|(_, rt)| &rt.transfers).collect();
    // Ids are unique across Devices, so what each has seen is one list.
    let seen: Vec<u64> = others().flat_map(|(_, rt)| rt.fails_seen.iter().copied()).collect();
    // Called before a failure is looked for: it keeps where the run began.
    let run = progress(&every, &said, &seen, from, now);
    let said = failure(&said, &seen).or(run).and_then(|p| {
        let devices: Vec<&str> = others().filter(|(_, rt)| rt.transfers.iter().any(|t| p.ids.contains(&t.id))).map(|(n, _)| n.as_str()).collect();
        // Of those spoken of: the one still running, then the one that started last.
        let target = others()
            .flat_map(|(n, rt)| rt.transfers.iter().map(move |t| (n, t)))
            .filter(|(_, t)| p.ids.contains(&t.id))
            .max_by_key(|(_, t)| (t.running(), t.started_ms, t.id))
            .map(|(n, _)| n.clone())?;
        let words = words(&p, &devices);
        Some(Said { progress: p, words, target })
    });
    Shown { skip, said }
}

/// `Downloading build.tar.gz from prod-2`: what is said, and of which Devices.
fn words(p: &Progress, devices: &[&str]) -> String {
    let at = match devices {
        [one] => one.to_string(),
        many => plural(many.len(), "Device"),
    };
    let with = match (p.phase, p.up) {
        (Phase::Failed, _) => "on",
        (_, Some(true)) => "to",
        (_, Some(false)) => "from",
        (_, None) => "with",
    };
    format!("{} {with} {at}", p.said())
}

/// The mark: several Devices are read here, so what runs has no direction.
fn mark(p: &Progress) -> nsh_icon::Icon {
    if p.phase == Phase::Running { Lucide::ArrowDownUp } else { chip_mark(p) }
}

/// The item of the title bar, before the palette button: it grows into the empty middle. Below `Medium`, by the
/// title bar's own width, only the icon and the percentage stay.
pub(crate) fn title_item(w: Ws, width: BarWidth) -> View {
    let devs = w.dev;
    let from = Cell::new(None);
    let now = computed(move || {
        // One in a window of its own is said here too: that window may be out of sight.
        let skip = w.page.with(|p| match p {
            Some(Page::Device(n)) => Some(n.clone()),
            _ => None,
        });
        devs.rt().with(|all| shown(all, skip, &from, now_ms()))
    });
    let progress = computed(move || now.with(|s| s.said.as_ref().map(|s| s.progress.clone())));
    let words = computed(move || now.with(|s| s.said.as_ref().map(|s| s.words.clone()).unwrap_or_default()));
    let phase = computed(move || progress.with(|p| p.as_ref().map(|p| p.phase)));
    let compact = width.below(BarTier::Medium);
    // Screen readers hear the start, the end and a failure, not each percent. A change of tab, which changes
    // whose Transfers are counted, says nothing. Each further failure is said too, while the first is not seen.
    let last = RefCell::new(None::<(Option<String>, Option<(Phase, usize)>)>);
    effect(move || {
        let heard = |s: &Said| (s.progress.phase, if s.progress.phase == Phase::Failed { s.progress.ids.len() } else { 0 });
        let next = now.with(|s| (s.skip.clone(), s.said.as_ref().map(heard)));
        let before = last.replace(Some(next.clone()));
        if next.1.is_some() && before.is_some_and(|b| b.0 == next.0 && b.1 != next.1) {
            announce_for_accessibility(untracked(|| words.get()));
        }
    });
    view().flex_none().child(dynamic(move || {
        let Some(phase) = phase.get() else { return view() };
        let short = compact.get();
        let label = move || {
            SharedString::from(progress.with(|p| {
                p.as_ref().map_or_else(String::new, |p| match (short, p.phase) {
                    (false, Phase::Running) => format!("{} · {}", p.numbers(false), chip_label(p, false)),
                    _ => chip_label(p, short),
                })
            }))
        };
        let mut face = btn(label, "title-xchip").size(BtnSize::Medium);
        // Monospace, so its digits are tabular.
        if phase == Phase::Running {
            face = face.mono();
        }
        transfers_chip(face, phase, mark, progress, words, move || {
            let Some(name) = now.with_untracked(|s| s.said.as_ref().map(|s| s.target.clone())) else { return };
            show_transfers(w, &name);
            show_page(w, Page::Device(name));
        })
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn up(id: u64, started_ms: u64) -> Transfer {
        Transfer { id, up: true, total: 100, done: 50, started_ms, remote: format!("/srv/{id}.bin"), ..Transfer::default() }
    }
    fn rt(transfers: Vec<Transfer>) -> Rt {
        // Not a struct literal: some of its fields are the Devices' own.
        let mut rt = Rt::default();
        rt.transfers = transfers;
        rt
    }

    /// The words and the Device a press opens.
    fn said(s: &Shown) -> (&str, &str) {
        s.said.as_ref().map_or(("", ""), |s| (s.words.as_str(), s.target.as_str()))
    }

    #[test]
    fn the_run_keeps_its_start_while_its_device_is_shown() {
        let from = Cell::new(None);
        let ended = |id| Transfer { finished: true, done: 100, ..up(id, 10) };
        let mut all = BTreeMap::from([("a".to_string(), rt(vec![up(1, 10), up(2, 10)]))]);
        shown(&all, None, &from, 0);
        all.insert("a".to_string(), rt(vec![ended(1), up(2, 10)]));
        assert_eq!(shown(&all, Some("a".into()), &from, 0).said, None);
        assert_eq!(shown(&all, None, &from, 0).said.unwrap().progress.pct, 75);
        all.insert("a".to_string(), rt(vec![ended(1), ended(2)]));
        assert_eq!(shown(&all, Some("a".into()), &from, 0).said, None);
        assert_eq!(from.get(), None, "nothing runs: the run is over");
    }

    #[test]
    fn a_failure_is_said_before_what_runs() {
        let bad = Transfer { finished: true, error: Some("No space".into()), ..up(1, 10) };
        let mut all = BTreeMap::from([("a".to_string(), rt(vec![bad])), ("b".to_string(), rt(vec![up(2, 20)]))]);
        let s = shown(&all, None, &Cell::new(None), 0);
        assert_eq!(said(&s), ("1 transfer failed on a", "a"));
        all.get_mut("a").unwrap().fails_seen = vec![1];
        let s = shown(&all, None, &Cell::new(None), 0);
        assert_eq!(said(&s), ("Uploading 2.bin to b", "b"));
    }

    #[test]
    fn the_shown_device_is_left_out_and_a_failure_is_opened_first() {
        let bad = Transfer { finished: true, error: Some("No space".into()), ..up(1, 10) };
        let mut all = BTreeMap::from([("a".to_string(), rt(vec![up(2, 20)])), ("b".to_string(), rt(vec![up(3, 30)]))]);
        let s = shown(&all, None, &Cell::new(None), 0);
        assert_eq!(said(&s), ("Uploading 2 files to 2 Devices", "b"));
        let s = shown(&all, Some("b".into()), &Cell::new(None), 0);
        assert_eq!(said(&s), ("Uploading 2.bin to a", "a"));
        all.insert("c".to_string(), rt(vec![bad]));
        assert_eq!(said(&shown(&all, None, &Cell::new(None), 0)).1, "c");
        all.get_mut("c").unwrap().fails_seen = vec![1];
        assert_eq!(said(&shown(&all, None, &Cell::new(None), 0)).1, "b");
    }
}
