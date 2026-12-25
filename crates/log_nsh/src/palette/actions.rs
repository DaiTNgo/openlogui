//! What the palette does: open, close, run a command, jump to a setting.

use crate::ws::SettingsJump;
use crate::command::Command;
use crate::command::ctx::Ctx;
use super::card::Row;
use super::places;
use super::places::Place;
use super::card::pickable;
use super::card::rows;
use super::state::MAX_RECENT;
use super::state::save_recent;
use crate::ws::*;
use nsh_core::prelude::*;

pub fn open(w: Ws) {
    let p = w.palette;
    crate::files::picker::actions::close_picker(w);
    p.q.set(String::new());
    p.sel.set(0);
    p.open.set(true);
    places::ask_unpacked(w);
}

/// Closing forgets what was typed.
pub fn close(w: Ws) {
    w.palette.open.set(false);
    w.palette.refused.set(None);
    w.palette.q.set(String::new());
}

pub(super) fn toggle(w: Ws) {
    if w.palette.open.get() { close(w) } else { open(w) }
}

/// Runs `c` from the palette: it closes, and `c` becomes the newest of Recently used. A command with nothing to do
/// now leaves it open: its row says why.
pub fn run(w: Ws, c: &Command) {
    if c.refuses.is_some_and(|f| untracked(|| f(w)).is_some()) {
        w.palette.refused.set(Some(c.clone()));
        return;
    }
    close(w);
    let mut r = w.palette.recent.get();
    r.retain(|id| *id != *c.id);
    r.insert(0, c.id.to_string());
    r.truncate(MAX_RECENT);
    save_recent(&r);
    w.palette.recent.set(r);
    // What it could not do, it said (or there was nothing to say).
    let _ = c.call(&Ctx::shown(w));
}

/// Goes to a place from the palette: it closes first. Under the window's owner,
/// as what opens may outlive the row pressed. Not kept in Recently used (commands only).
pub(super) fn run_place(w: Ws, place: &Place) {
    close(w);
    w.root.run(|| places::go(w, place));
}

/// Opens the Settings tab where `to` says.
pub fn to_settings(w: Ws, to: SettingsJump) {
    close(w);
    w.palette.jump.set(Some(to));
    crate::ws::show_page(w, Page::Settings);
}

fn run_row(w: Ws, r: &Row) {
    match r {
        Row::Cmd(c, _) => run(w, c),
        Row::Set(s, _) => to_settings(w, SettingsJump::Setting(s.key)),
        Row::Place(f, _) => run_place(w, &f.place),
        Row::Head(_) => {}
    }
}

pub(super) fn run_selected(w: Ws) {
    let (rows, _, _) = rows(w);
    let pick = pickable(&rows);
    if let Some(r) = pick.get(w.palette.sel.get()).or(pick.first()) {
        run_row(w, &r.clone());
    }
}
