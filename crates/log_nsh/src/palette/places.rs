//! The places the palette finds besides commands: Log Spaces and Recent Opens. They come from
//! `shell/` as rows with their action (R1: the palette knows no feature).

use super::rank::words_of;
use crate::ws::Ws;
use nsh_icon::Icon;
use std::rc::Rc;

/// Where the places come from (`Palette::set_places`).
pub(crate) type Source = fn(Ws) -> Places;

/// The places to search: none while nothing is typed, so an empty field reads no Log Space.
pub(super) fn now(w: Ws) -> Places {
    if words_of(&w.palette.q.get()).is_empty() {
        return Places::default();
    }
    w.palette.places.get().map(|source| source(w)).unwrap_or_default()
}

/// A place found by its name.
#[derive(Clone)]
pub struct Place {
    /// Names its row (test id `pal-<key>`), and what a [`Place::went_into`] points at.
    pub key: String,
    pub name: String,
    /// The faint words after the name.
    pub detail: String,
    pub glyph: Option<Icon>,
    /// The keys of the places it went into: it is left out while one of them is listed (one log, one row).
    pub went_into: Vec<String>,
    /// What tells apart two places of the same words that do different things.
    pub what: String,
    /// What Enter or a press does, after the palette closed.
    pub go: Rc<dyn Fn(Ws)>,
}

/// By what shows and what it does: a list equal to the last is not drawn again (a Live batch).
impl PartialEq for Place {
    fn eq(&self, o: &Self) -> bool {
        self.key == o.key && self.name == o.name && self.detail == o.detail && self.glyph == o.glyph && self.went_into == o.went_into && self.what == o.what
    }
}

/// Every place, by group, each in the order that breaks a tie.
#[derive(Clone, PartialEq, Default)]
pub struct Places {
    pub spaces: Vec<Place>,
    pub recent: Vec<Place>,
}
