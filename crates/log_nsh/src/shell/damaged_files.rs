//! Says when a config file did not read: what it holds (Devices, settings, Templates…) is missing
//! from the app, and the next save keeps the file as `.bad` (`log_core::damaged`).

use crate::ws::{ToastAction, Ws};
use log_core::damaged::{self, Damaged};
use log_core::fail::file_name;
use nsh_core::prelude::*;
use std::time::Duration;

/// Some files are first read later than the start (the Saved Scopes, the known hosts).
const LOOK: Duration = Duration::from_secs(2);

/// Says the files found so far, then those found later.
pub fn install(w: Ws) {
    let mut all = Vec::new();
    look(w, &mut all);
    later(w, all);
}

fn later(w: Ws, mut all: Vec<Damaged>) {
    set_timeout(LOOK, move || {
        look(w, &mut all);
        later(w, all);
    });
}

/// `all`: every file said; one found later is said with those before it, as there is one note.
fn look(w: Ws, all: &mut Vec<Damaged>) {
    let new = damaged::take();
    if new.is_empty() {
        return;
    }
    for d in new {
        all.retain(|a| a.file != d.file);
        all.push(d);
    }
    let last = &all[all.len() - 1];
    w.say_until(said(all), ToastAction::Reveal { folder: last.file.clone() });
}

fn said(all: &[Damaged]) -> String {
    match all {
        [one] => {
            let name = file_name(&one.file);
            format!("Could not read {name} ({}): what it holds is not in the app. The next save keeps it as a .bad file.", one.why)
        }
        many => {
            let names = many.iter().map(|d| file_name(&d.file)).collect::<Vec<_>>().join(", ");
            format!("Could not read {names}: what they hold is not in the app. The next save keeps each as a .bad file.")
        }
    }
}
