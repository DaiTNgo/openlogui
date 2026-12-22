//! The Command Palette's commands for the Commands dock.

use crate::command::args::{Arg, ArgKind};
use crate::command::ctx::Ctx;
use crate::command::Command;
use crate::ws::{Page, Ws};
use nsh_core::prelude::*;
use serde_json::{Value, json};
use crate::commands::agent;
use crate::commands::import_file;
use crate::commands::model;
use crate::commands::new_command;
use crate::commands::set_name_ok;
use crate::commands::set_taken;
use crate::commands::show_dock;
use crate::commands::store;
use crate::commands::try_change;

/// What Add Set… takes instead of its panel.
const ADD_SET_ARGS: &[Arg] = &[
    Arg::required("name", ArgKind::Text, "The new Set's name (letters, digits, spaces, - _ .): its file in the config folder's command-sets."),
    Arg::optional("devices", ArgKind::Texts, "The Devices its commands run on, by name (none: every Device)."),
];

/// Add Set…: a new named Set `name`, used in this Project and run on
/// `devices`. Without, the Commands dock shows its Add Set panel; its
/// Create Set calls this again with what was typed and ticked.
pub(crate) fn add_set(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let Some(name) = cx.text("name").map(|n| n.trim().to_string()) else {
        show_dock(w);
        w.cmds.add_open.set(true);
        return Ok(Value::Null);
    };
    if !set_name_ok(&name) {
        return Err(format!("\"{name}\" cannot be a Set's name: letters, digits, spaces, - _ and ., not first"));
    }
    if set_taken(w, &name) {
        return Err(format!("You have a Set named {name} already"));
    }
    let devs: Vec<String> = cx.arg("devices").and_then(Value::as_array).map(|a| a.iter().filter_map(|d| d.as_str().map(str::to_string)).collect()).unwrap_or_default();
    if let Some(d) = devs.iter().find(|d| w.dev.get(d).is_none()) {
        return Err(format!("there is no Device \"{d}\""));
    }
    let Some(root) = w.cmds.loaded().with(|l| l.root.clone()) else {
        return Err(format!("No Project here yet: open a log file from {} first", crate::kit::os_words::this_computer_lower_here()));
    };
    let f = model::sets_dir().join(format!("{name}.toml"));
    let f2 = f.clone();
    try_change(w, &[&f], format!("Made the Set {name} in {}", crate::commands::project_name(w)), || store::create(&f2, &[root], &devs))?;
    Ok(json!({ "set": name, "devices": devs }))
}

/// What Import Set from a File… takes instead of the open dialog.
const IMPORT_ARGS: &[Arg] = &[Arg::required("paths", ArgKind::Paths, "`.toml` files of commands on this computer (as Export file… writes them); each becomes a named Set used in this Project.")];

/// Import Set from a File…: each of `paths` becomes a named Set used in
/// this Project. Without, the system's dialog for `.toml` files; it calls
/// this again with the files picked.
fn import_sets(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let Some(paths) = cx.arg("paths").and_then(Value::as_array).map(|a| a.iter().filter_map(|p| p.as_str().map(str::to_string)).collect::<Vec<_>>()) else {
        import_dialog(w);
        return Ok(Value::Null);
    };
    let (mut made, mut errors) = (Vec::new(), Vec::new());
    for p in paths {
        match import_file(w, &crate::files::paths::expand(p.trim())) {
            Ok(name) => made.push(name),
            Err(e) => {
                // The user's run says it, as a drop on the dock does.
                if cx.actor.is_none() {
                    w.say(e.clone());
                }
                errors.push(e);
            }
        }
    }
    if made.is_empty() {
        return Err(errors.join("; "));
    }
    Ok(json!({ "imported": made, "errors": errors }))
}

/// Import…: the system's dialog for `.toml` files.
pub fn import_dialog(w: Ws) {
    w.root.run(|| {
        spawn(async move {
            let dialog = nsh_core::file_dialog::OpenDialog::files().multiple(true).title("Import commands").button_label("Import");
            if let Ok(Some(paths)) = nsh_core::element::pick_paths(dialog).await {
                let paths: Vec<String> = paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
                let _ = import_sets(&Ctx::shown(w).with_args(json!({ "paths": paths })));
            }
        })
    });
}

// ----- ⌘K ---------------------------------------------------------------------

/// The Command Palette's commands for the Commands dock. The dock and the
/// Sets are the window's and the app's, not a View's: whatever the View.
pub fn install(w: Ws) {
    // A Commands tab closed: its run stops, the Devices it connected are let go.
    let open = std::cell::RefCell::new(w.pages.get_untracked());
    effect(move || {
        let now = w.pages.get();
        let gone: Vec<String> = open.borrow().iter().filter(|p| !now.contains(p)).filter_map(|p| if let Page::Command(n) = p { Some(n.clone()) } else { None }).collect();
        *open.borrow_mut() = now;
        untracked(|| gone.iter().for_each(|n| super::run::closed(w, n)));
    });
    w.palette.add(Command::shared("commands.new", "Commands", "New Command", new_command));
    w.palette.add(Command { asks: true, args: ADD_SET_ARGS, ..Command::view("commands.add_set", "Commands", "Add Set…", add_set) });
    w.palette.add(Command { asks: true, args: IMPORT_ARGS, ..Command::view("commands.import", "Commands", "Import Set from a File…", import_sets) });
    w.palette.add(Command::shared("commands.manage", "Commands", "Manage Commands", show_dock));
    // What agents do with them: pin, move, copy, delete, Use here (never a step).
    agent::install(w);
}
