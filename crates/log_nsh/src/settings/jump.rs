//! Where the Command Palette asked Settings to go ([`SettingsJump`]).

use crate::settings::actions::listen;
use crate::settings::state::Listen;
use crate::settings::show_page_on;
use crate::ws::{SettingsJump, Ws};
use log_core::keymap;
use log_core::prefs::{self, SetPage};

/// Goes where `to` says: a setting's page, a search, or a command of the Keymap page waiting for its keys.
pub(crate) fn follow_jump(w: Ws, to: SettingsJump) {
    let s = w.set;
    // A row left waiting on the Keymap page must not take the next key pressed.
    listen(w, None);
    match to {
        SettingsJump::Setting(key) => match prefs::def_of(key) {
            Some(d) => show_page_on(w, d.page),
            None => s.q.set(key.to_string()),
        },
        SettingsJump::Search(q) => s.q.set(q),
        SettingsJump::Rebind(id) => {
            show_page_on(w, SetPage::Keymap);
            s.only_changed.set(false);
            match keymap_command(w, &id) {
                Some(c) => {
                    s.keys_q.set(c.name().to_string());
                    listen(w, Some(Listen::Add(c)));
                }
                None => {
                    s.keys_q.set(String::new());
                    s.key_note.set("That command has no shortcut to change here.".to_string());
                }
            }
        }
    }
}

/// The Keymap's command `name` names: a Command of the Command Palette by its id (one with a Keymap
/// command), or the Keymap's own id.
pub(crate) fn keymap_command(w: Ws, name: &str) -> Option<keymap::Command> {
    let by_palette = w.palette.commands().with_untracked(|v| v.iter().find(|c| *c.id == *name).and_then(|c| c.keymap));
    by_palette.or_else(|| keymap::Command::ALL.iter().copied().find(|k| k.id() == name))
}
