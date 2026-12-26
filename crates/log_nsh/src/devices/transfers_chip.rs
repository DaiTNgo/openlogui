//! The Transfers chip, one for the status bar of a Device's tab and for the title bar: the colors and mark
//! of a [`Phase`], its name, its tooltip and its label. Each bar gives its size and what a press does.

use super::progress::{Phase, Progress};
use super::{DPanel, View as DView};
use crate::kit::overlay::tip_live;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::kit::Appearance;
use crate::ws::*;
use nsh_base::theme;
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;

/// The most characters of a file's name beside its progress.
const NAME_CHARS: usize = 28;

/// The label: when `short` (a narrow bar) only the percentage of what runs, else what it is of.
pub(super) fn chip_label(p: &Progress, short: bool) -> String {
    match (short, p.phase) {
        (true, Phase::Running) => p.numbers(false),
        (true, _) => String::new(),
        (false, Phase::Done) => cut_middle(&p.said(), NAME_CHARS + "Downloaded ".len()),
        (false, _) => cut_middle(&p.what, NAME_CHARS),
    }
}

/// The mark: the outcome, else the direction of what runs.
pub(super) fn chip_mark(p: &Progress) -> nsh_icon::Icon {
    match (p.phase, p.up) {
        (Phase::Done, _) => Lucide::Check,
        (Phase::Failed, _) => Lucide::CircleAlert,
        (_, Some(true)) => Lucide::Upload,
        (_, Some(false)) => Lucide::Download,
        (_, None) => Lucide::ArrowDownUp,
    }
}

/// The chip made of `face` (its label, id and size). `words`: the whole of it with no number that ticks,
/// its name and tooltip.
pub(super) fn transfers_chip(face: Btn, phase: Phase, mark: fn(&Progress) -> nsh_icon::Icon, now: Memo<Option<Progress>>, words: Memo<String>, press: impl Fn() + 'static) -> View {
    let color = move || match phase {
        Phase::Running => theme().fg_2(),
        Phase::Done => theme().ok_text(),
        Phase::Failed => theme().destructive,
    };
    let tip = move || {
        let words = words.get();
        SharedString::from(match now.with(|p| p.as_ref().filter(|p| p.phase == Phase::Running).map(|p| p.numbers(true))) {
            Some(numbers) => format!("{words} · {numbers}"),
            None => words,
        })
    };
    face.appearance(Appearance::Subtle)
        .label_color(color)
        .name(move || SharedString::from(format!("{} — show Transfers", words.get())))
        .media(move || {
            view().child(dynamic(move || {
                let mark = now.with(|p| p.as_ref().map_or(Lucide::ArrowDownUp, mark));
                icon(mark, size::ICON_SM).text_color(if phase == Phase::Running { theme().primary } else { color() })
            }))
        })
        .on_press(press)
        .tooltip(tip_live(tip))
}

/// A press on the chip: the right dock of `name`'s tab shows the Transfers.
pub(super) fn show_transfers(w: Ws, name: &str) {
    w.dev.update(name, |rt| {
        rt.dock = true;
        rt.panel = DPanel::Transfers;
        rt.view = DView::Shell;
    });
    super::conn::dock_asked(w, name);
}
