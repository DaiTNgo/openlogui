//! Says when a config file did not read: what it holds (Devices, settings, Templates…) is missing
//! from the app, and the next save keeps the file as `.bad` (`log_core::damaged`). And when the
//! saved Log Spaces are a newer version's, which this one does not write over (`spaces::store`).

use crate::spaces::store;
use crate::ws::{ToastAction, Ws};
use log_core::damaged::{self, Damaged};
use log_core::fail::file_name;
use nsh_core::prelude::*;
use std::time::Duration;

/// Some files are first read later than the start (the Saved Scopes, the known hosts), and a newer
/// version may write the Log Spaces while this one runs.
const LOOK: Duration = Duration::from_secs(2);

const NEWER: &str = "The saved Log Spaces are from a newer version of the app, so this version does not save over them: Log Spaces opened or changed here are not kept.";

/// What was said, in the one note there is.
#[derive(Default)]
struct Said {
    damaged: Vec<Damaged>,
    newer: bool,
}

/// Says what was found so far, then what is found later.
pub fn install(w: Ws) {
    let mut said = Said::default();
    look(w, &mut said);
    later(w, said);
}

fn later(w: Ws, mut said: Said) {
    set_timeout(LOOK, move || {
        look(w, &mut said);
        later(w, said);
    });
}

/// What is found later is said with what was said before.
fn look(w: Ws, said: &mut Said) {
    let new = damaged::take();
    let newer = store::left_to_newer() && !said.newer;
    if new.is_empty() && !newer {
        return;
    }
    said.newer |= newer;
    for d in new {
        said.damaged.retain(|a| a.file != d.file);
        said.damaged.push(d);
    }
    let file = said.damaged.last().map_or_else(store::spaces_file, |d| d.file.clone());
    w.say_until(text(said), ToastAction::Reveal { folder: file });
}

fn text(said: &Said) -> String {
    let damaged = match &said.damaged[..] {
        [] => None,
        [one] => Some(format!("Could not read {} ({}): what it holds is not in the app. The next save keeps it as a .bad file.", file_name(&one.file), one.why)),
        many => {
            let names = many.iter().map(|d| file_name(&d.file)).collect::<Vec<_>>().join(", ");
            Some(format!("Could not read {names}: what they hold is not in the app. The next save keeps each as a .bad file."))
        }
    };
    let newer = said.newer.then(|| NEWER.to_string());
    [newer, damaged].into_iter().flatten().collect::<Vec<_>>().join(" ")
}
