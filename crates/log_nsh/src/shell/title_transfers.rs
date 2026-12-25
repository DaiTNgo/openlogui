//! The Transfers of all Devices in the title bar, while their own place is out of sight: those of the Device
//! whose tab is shown are left out (its panel and status bar say them). There only when there is something
//! to say: failed and not seen (said before what runs), running, or ended well a moment ago. A press opens the
//! Transfers of the Device named. The run's percentage is of every Device's Transfers since it began.
//! What failures are seen is kept by that Device's status bar (`Rt::fails_seen`).

use crate::devices::status_bar::{Phase, Progress, failure, progress, show_transfers};
use crate::devices::{Rt, Transfer};
use crate::files::paths::now_ms;
use crate::kit::overlay::tip_live;
use crate::kit::tokens::AppTheme;
use crate::kit::Appearance;
use crate::kit::*;
use crate::ws::*;
use nsh_base::theme;
use nsh_core::element::announce_for_accessibility;
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

/// The most characters of a file's name beside its percentage.
const NAME_CHARS: usize = 28;

/// What the item shows: read through one memo, so that a chunk that changes none of it redraws nothing.
#[derive(Clone, PartialEq, Debug, Default)]
struct Shown {
    /// The Device left out: the one whose tab is shown.
    skip: Option<String>,
    progress: Option<Progress>,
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
    let Some(p) = failure(&said, &seen).or(run) else { return Shown { skip, ..Shown::default() } };
    let devices: Vec<&str> = others().filter(|(_, rt)| rt.transfers.iter().any(|t| p.ids.contains(&t.id))).map(|(n, _)| n.as_str()).collect();
    // Of those spoken of: the one still running, then the one that started last.
    let target = others()
        .flat_map(|(n, rt)| rt.transfers.iter().map(move |t| (n, t)))
        .filter(|(_, t)| p.ids.contains(&t.id))
        .max_by_key(|(_, t)| (t.running(), t.started_ms, t.id))
        .map(|(n, _)| n.clone())
        .unwrap_or_default();
    let words = words(&p, &devices);
    Shown { skip, progress: Some(p), words, target }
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

/// The item, before the palette button: it grows into the empty middle of the bar. Below `Medium`, by the
/// title bar's own width, only the icon and the percentage stay.
pub(super) fn item(w: Ws, width: BarWidth) -> View {
    let devs = w.dev;
    let from = Cell::new(None);
    let now = computed(move || {
        let skip = w.page.with(|p| match p {
            Some(Page::Device(n)) => Some(n.clone()),
            _ => None,
        });
        devs.rt().with(|all| shown(all, skip, &from, now_ms()))
    });
    let phase = computed(move || now.with(|s| s.progress.as_ref().map(|p| p.phase)));
    let compact = width.below(BarTier::Medium);
    // Screen readers hear the start, the end and a failure, not each percent. A change of tab, which changes
    // whose Transfers are counted, says nothing.
    // Each further failure is said too, while the first is not seen.
    let last = RefCell::new(None::<(Option<String>, Option<(Phase, usize)>)>);
    effect(move || {
        let said = |p: &Progress| (p.phase, if p.phase == Phase::Failed { p.ids.len() } else { 0 });
        let next = now.with(|s| (s.skip.clone(), s.progress.as_ref().map(said)));
        let before = last.replace(Some(next.clone()));
        if next.1.is_some() && before.is_some_and(|b| b.0 == next.0 && b.1 != next.1) {
            announce_for_accessibility(untracked(|| now.with(|s| s.words.clone())));
        }
    });
    view().flex_none().child(dynamic(move || {
        let Some(phase) = phase.get() else { return view() };
        let short = compact.get();
        let get = move |f: &dyn Fn(&Progress) -> String| now.with(|s| SharedString::from(s.progress.as_ref().map(f).unwrap_or_default()));
        let label = move || {
            get(&|p| match (short, p.phase) {
                (true, Phase::Running) => p.numbers(false),
                (true, _) => String::new(),
                (false, Phase::Running) => format!("{} · {}", p.numbers(false), cut_middle(&p.what, NAME_CHARS)),
                (false, Phase::Done) => cut_middle(&p.said(), NAME_CHARS + "Downloaded ".len()),
                (false, Phase::Failed) => p.what.clone(),
            })
        };
        let said = move || now.with(|s| SharedString::from(format!("{} — show Transfers", s.words)));
        let color = move || match phase {
            Phase::Running => theme().fg_2(),
            Phase::Done => theme().ok_text(),
            Phase::Failed => theme().destructive,
        };
        let tip = move || {
            now.with(|s| {
                SharedString::from(match s.progress.as_ref().filter(|p| p.phase == Phase::Running) {
                    Some(p) => format!("{} · {}", s.words, p.numbers(true)),
                    None => s.words.clone(),
                })
            })
        };
        let mut chip = btn(label, "title-xchip").appearance(Appearance::Subtle).size(BtnSize::Medium).label_color(color).name(said).media(move || {
            view().child(dynamic(move || {
                let mark = match phase {
                    Phase::Running => Lucide::ArrowDownUp,
                    _ => now.with(|s| s.progress.as_ref().map_or(Lucide::ArrowDownUp, Progress::icon)),
                };
                icon(mark, size::ICON_SM).text_color(if phase == Phase::Running { theme().primary } else { color() })
            }))
        });
        // Monospace, so its digits are tabular.
        if phase == Phase::Running {
            chip = chip.mono();
        }
        chip.on_press(move || {
            let name = now.with_untracked(|s| s.target.clone());
            show_transfers(w, &name);
            show_page(w, Page::Device(name));
        })
        .tooltip(tip_live(tip))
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

    #[test]
    fn the_run_keeps_its_start_while_its_device_is_shown() {
        let from = Cell::new(None);
        let ended = |id| Transfer { finished: true, done: 100, ..up(id, 10) };
        let mut all = BTreeMap::from([("a".to_string(), rt(vec![up(1, 10), up(2, 10)]))]);
        shown(&all, None, &from, 0);
        all.insert("a".to_string(), rt(vec![ended(1), up(2, 10)]));
        assert_eq!(shown(&all, Some("a".into()), &from, 0).progress, None);
        assert_eq!(shown(&all, None, &from, 0).progress.unwrap().pct, 75);
        all.insert("a".to_string(), rt(vec![ended(1), ended(2)]));
        assert_eq!(shown(&all, Some("a".into()), &from, 0).progress, None);
        assert_eq!(from.get(), None, "nothing runs: the run is over");
    }

    #[test]
    fn a_failure_is_said_before_what_runs() {
        let bad = Transfer { finished: true, error: Some("No space".into()), ..up(1, 10) };
        let mut all = BTreeMap::from([("a".to_string(), rt(vec![bad])), ("b".to_string(), rt(vec![up(2, 20)]))]);
        let s = shown(&all, None, &Cell::new(None), 0);
        assert_eq!((s.words.as_str(), s.target.as_str()), ("1 transfer failed on a", "a"));
        all.get_mut("a").unwrap().fails_seen = vec![1];
        let s = shown(&all, None, &Cell::new(None), 0);
        assert_eq!((s.words.as_str(), s.target.as_str()), ("Uploading 2.bin to b", "b"));
    }

    #[test]
    fn the_shown_device_is_left_out_and_a_failure_is_opened_first() {
        let bad = Transfer { finished: true, error: Some("No space".into()), ..up(1, 10) };
        let mut all = BTreeMap::from([("a".to_string(), rt(vec![up(2, 20)])), ("b".to_string(), rt(vec![up(3, 30)]))]);
        let s = shown(&all, None, &Cell::new(None), 0);
        assert_eq!((s.words.as_str(), s.target.as_str()), ("Uploading 2 files to 2 Devices", "b"));
        let s = shown(&all, Some("b".into()), &Cell::new(None), 0);
        assert_eq!((s.words.as_str(), s.target.as_str()), ("Uploading 2.bin to a", "a"));
        all.insert("c".to_string(), rt(vec![bad]));
        assert_eq!(shown(&all, None, &Cell::new(None), 0).target, "c");
        all.get_mut("c").unwrap().fails_seen = vec![1];
        assert_eq!(shown(&all, None, &Cell::new(None), 0).target, "b");
    }
}
