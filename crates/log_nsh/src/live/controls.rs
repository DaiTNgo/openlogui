//! Controls on the shown Live Log Space: Pause and Resume.

use super::held::LiveSpace;
use super::pump::show_info;
use super::pump::tick_space;
use super::state::lock;
use super::state::shared;
use super::state::shown;
use super::state::with_space;
use crate::ws::*;

/// Runs `f` on the Live Log Space shown, then shows what changed at once.
pub(super) fn on_shown(w: Ws, f: impl FnOnce(&mut LiveSpace)) -> bool {
    let Some((id, _, _)) = shown(w) else { return false };
    if with_space(id, f).is_none() {
        return false;
    }
    tick_space(w, id, true);
    true
}

/// A Live control (Pause, Resume, Load more, Cancel load, Retry) on the
/// Live Log Space `id`: `f` changes where it stands, and the top bar and
/// status bar show it at once; no build is made here (the worker's next tick
/// builds what changed). `drop_build`: a build a worker made before is not
/// taken in. The space's id, if it is live.
pub(super) fn control(w: Ws, id: u64, drop_build: bool, f: impl FnOnce(&mut LiveSpace)) -> Option<u64> {
    let ls = shared(id)?;
    {
        let mut g = lock(&ls);
        if drop_build {
            g.version += 1;
        }
        f(&mut g);
    }
    show_info(w, id);
    Some(id)
}

/// [`control`] on the Live Log Space shown.
pub(super) fn control_shown(w: Ws, drop_build: bool, f: impl FnOnce(&mut LiveSpace)) -> Option<u64> {
    let (id, _, _) = shown(w)?;
    control(w, id, drop_build, f)
}

/// Pause: new lines wait, the newest Live Window of each file (what leaves is
/// counted); the view, Filter and Bottom View do not change (a build a worker is making now is not taken in).
pub fn pause(w: Ws) {
    crate::diagnostics::activity::record("live-pause", "paused".to_string());
    let name = crate::spaces::show::space_name(w);
    if control_shown(w, true, |ls| ls.pause()).is_some() {
        w.say(format!("Paused {name} — new lines wait, up to the Live Window"));
    }
}

/// Resume: a worker takes what waited at once.
pub fn resume(w: Ws) {
    crate::diagnostics::activity::record("live-pause", "resumed".to_string());
    let name = crate::spaces::show::space_name(w);
    if let Some(id) = control_shown(w, false, |ls| ls.resume()) {
        tick_space(w, id, false);
        w.say(format!("Resumed {name}"));
        if w.live.at_end.get_untracked() {
            w.list.scroll_to_end(false);
        }
    }
}

pub fn toggle_pause(w: Ws) {
    match shown(w) {
        Some((_, _, i)) if i.paused.is_some() => resume(w),
        Some(_) => pause(w),
        None => {}
    }
}

pub fn is_paused(w: Ws) -> bool {
    shown(w).is_some_and(|(_, _, i)| i.paused.is_some())
}
