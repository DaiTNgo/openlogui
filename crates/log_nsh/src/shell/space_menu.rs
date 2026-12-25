//! The menu of a Log Space's row or one of its files in the sidebar (and the hovered row's ⋯): Compare…, then what applies to
//! the file or space (Live's own items, Reload, Locate…, Reveal, Copy path, Log Format, Order, Rename…, Remove). It composes
//! compare, live, devices and formats, so it is the window's; the actions it runs are the features'.

use crate::spaces::actions::{Item, Target};
use crate::spaces::ask::Place;
use crate::ws::*;
use nsh_core::element::desktop::{MenuItem, popup_menu, popup_menu_at};
use nsh_core::geometry::{Point, Points};
use nsh_core::prelude::*;

/// The menu of `t`, in the order it shows: Compare… first on a Log
/// Space's row (the Log Space is the left side of the picker). `asks`: where its questions show.
pub fn menu_items(w: Ws, t: Target, asks: Place) -> Vec<Item> {
    let mut items = menu_items_of(w, t, asks);
    if let Target::Space(id) = t {
        if let Some(first) = items.first_mut() {
            first.sep = true;
        }
        items.insert(0, Item { sub: None, label: "Compare…", sep: false, run: Box::new(move || crate::compare::picker::open(w, Some(id))) });
    }
    items
}

fn menu_items_of(w: Ws, t: Target, asks: Place) -> Vec<Item> {
    // A Live Log Space has its own: Follow other files…, Reconnect, Open Device, Download…
    if let Some(items) = crate::live::ui::menu_items(w, t, asks, crate::shell::close::remove_space) {
        return items;
    }
    let mut out: Vec<Item> = Vec::new();
    let id = match t {
        Target::Space(id) | Target::File(id, _) => id,
    };
    // The row of a Static Log Space (open or not): Add files… into it.
    let is_static = w.spaces.with(|v| v.iter().any(|e| e.id == id && e.kind == crate::spaces::entry::SpaceKind::Static));
    if matches!(t, Target::Space(_)) && is_static {
        out.push(Item { sub: None, label: "Add files…", sep: false, run: Box::new(move || crate::files::picker::actions::open_picker_into(w, id)) });
    }
    let Some(sp) = crate::spaces::show::loaded_space(w, id) else {
        // Not read now (no tab): only what needs no file. A Live Glob can
        // be stopped or resumed (Edit glob… needs its files read).
        out.extend(crate::live::ui::glob_items(w, id, crate::live::edit::globs(w, id)).into_iter().filter(|it| !it.label.starts_with("Edit")));
        if crate::spaces::show::name_of(w, id).is_some() {
            let sep = !out.is_empty();
            out.push(Item { sub: None, label: "Rename…", sep, run: Box::new(move || crate::spaces::ask::rename(w, Target::Space(id), asks)) });
            out.push(Item { sub: None, label: "Remove Log Space", sep: false, run: Box::new(move || crate::shell::close::remove_space(w, id)) });
        }
        return out;
    };
    let many = sp.space.files.len() > 1;
    // The file the item acts on: the file row's, or a one-file space's only file.
    let file = match t {
        Target::File(_, i) => sp.space.files.get(i),
        Target::Space(_) if !many => sp.space.files.first(),
        Target::Space(_) => None,
    };
    // A file not found when the space was read: Locate… it, or take it out.
    if let Some(f) = file.filter(|f| f.missing) {
        let i = match t {
            Target::File(_, i) => i,
            Target::Space(_) => 0,
        };
        let name = f.name.clone();
        let mut sep = !out.is_empty();
        // A Remote Copy no longer there: Reload reads it again from its Device.
        if crate::spaces::remote_copies::remote_copy_of(w, id, i).is_some() {
            out.push(Item { sub: None, label: "Reload", sep, run: Box::new(move || crate::spaces::remote_copies::reload_copies(w, id, vec![i])) });
            sep = false;
        }
        out.push(Item { sub: None, label: "Locate…", sep, run: Box::new(move || crate::spaces::actions::locate_file(w, id, i, name.clone())) });
        let sep = true;
        match t {
            Target::File(id, i) if many => out.push(Item { sub: None, label: "Remove from Log Space", sep, run: Box::new(move || crate::spaces::actions::remove_file(w, id, i)) }),
            _ => out.push(Item { sub: None, label: "Remove Log Space", sep, run: Box::new(move || crate::shell::close::remove_space(w, id)) }),
        }
        return out;
    }
    let file = file.map(|f| (f.path.clone(), f.name.clone()));
    // The File group: a line above it when Add files… is there.
    let group = out.len();
    // Remote Copies (the file's, or a Log Space's): Reload reads them again from their Device.
    let copies: Vec<usize> = match t {
        Target::File(_, i) => vec![i],
        Target::Space(_) => (0..sp.space.files.len()).collect(),
    }
    .into_iter()
    .filter(|&i| crate::spaces::remote_copies::remote_copy_of(w, id, i).is_some())
    .collect();
    if !copies.is_empty() {
        out.push(Item { sub: None, label: "Reload", sep: false, run: Box::new(move || crate::spaces::remote_copies::reload_copies(w, id, copies.clone())) });
    }
    if let (Target::File(_, i), Some((path, name))) = (t, file.clone()) {
        out.push(Item {
            sub: None,
            label: "Open in new Log Space",
            sep: false,
            // The file keeps the Log Format it reads alone with here (ADR-0029).
            run: Box::new(move || crate::live::format_apply::open_file_in_new_space(w, id, i, path.clone(), name.clone())),
        });
    }
    // An Unpacked File is a plain local file: Finder shows it, not its Archive.
    if let Some((path, name)) = file {
        out.push(Item {
            sub: None,
            label: crate::kit::os_words::reveal_label_here(),
            sep: false,
            run: Box::new(move || {
                let (path, name) = (path.clone(), name.clone());
                w.root.run(|| spawn(async move {
                    match nsh_core::element::reveal_path(path).await {
                        Ok(()) => w.say(crate::kit::os_words::revealed_here(&name)),
                        Err(e) => w.say(format!("Could not show {name}: {e}")),
                    }
                }));
            }),
        });
    }
    if let Some(path) = match t {
        Target::File(_, i) => sp.space.files.get(i).map(|f| f.path.clone()),
        Target::Space(_) if !many => sp.space.files.first().map(|f| f.path.clone()),
        Target::Space(_) => None,
    } {
        out.push(Item {
            sub: None,
            label: "Copy path",
            sep: false,
            run: Box::new(move || {
                let text = path.display().to_string();
                let _ = set_clipboard_text(text.clone());
                w.say(format!("Copied {text}"));
            }),
        });
    }
    // Log Format ▸: a file's own (a Log Space of one file), a Log Space's of several files (ADR-0022) or what a file of one reads alone with (ADR-0029), picked from the list.
    let formats = match t {
        Target::Space(id) if many => Some(crate::live::format_apply::space_format_items(w, id, asks)),
        // A file of a Log Space of several files: the format it reads alone with here (ADR-0029).
        Target::File(id, i) if many => sp.space.files.get(i).map(|_| crate::live::format_apply::source_format_items(w, id, i)),
        Target::File(_, i) => sp.space.files.get(i).map(|f| crate::live::format_apply::file_format_items(w, &f.path)),
        Target::Space(_) => sp.space.files.first().map(|f| crate::live::format_apply::file_format_items(w, &f.path)),
    };
    if let Some(sub) = formats {
        out.push(Item { sub: Some(sub), label: "Log Format", sep: false, run: Box::new(|| {}) });
    }
    // Order ▸ and Sort files by ▸: on the space's row, when it has several files.
    if matches!(t, Target::Space(_)) {
        out.extend(crate::live::space_ops::order_items(w, id, sp.space.files.len()));
    }
    if group > 0 {
        if let Some(first) = out.get_mut(group) {
            first.sep = true;
        }
    }
    let sep = !out.is_empty();
    let rename_t = match t {
        Target::File(id, i) if many => Target::File(id, i),
        Target::Space(id) | Target::File(id, _) => Target::Space(id),
    };
    out.push(Item { sub: None, label: "Rename…", sep, run: Box::new(move || crate::spaces::ask::rename(w, rename_t, asks)) });
    match t {
        Target::File(id, i) if many => out.push(Item { sub: None, label: "Remove from Log Space", sep: false, run: Box::new(move || crate::spaces::actions::remove_file(w, id, i)) }),
        Target::Space(id) | Target::File(id, _) => out.push(Item { sub: None, label: "Remove Log Space", sep: false, run: Box::new(move || crate::shell::close::remove_space(w, id)) }),
    }
    out
}

/// What the Log Spaces menu's questions run (`live` is above `spaces`).
pub(crate) const ASKS: crate::spaces::ask::Runs = crate::spaces::ask::Runs {
    rename: crate::live::space_group::rename,
    every: crate::live::format_apply::apply_every,
    kept: crate::live::format_apply::every_kept,
};

/// [`menu_items`] as the items of a native menu.
fn popup_items(w: Ws, t: Target, asks: Place) -> Vec<MenuItem> {
    let mut items = Vec::new();
    for it in menu_items(w, t, asks) {
        if it.sep {
            items.push(MenuItem::separator());
        }
        if let Some(sub) = it.sub {
            items.push(MenuItem::submenu(it.label, sub));
            continue;
        }
        let run = it.run;
        items.push(MenuItem::new(it.label).on_select(move || run()));
    }
    items
}

/// Shows the menu of `t`, a row of the sidebar, at the pointer: the row asks.
/// Under no owner: the rows are made again when a read ends or a Live file changes, and a menu
/// the row owned would close under the pointer.
pub fn popup_actions(w: Ws, t: Target) {
    let items = popup_items(w, t, Place::Row);
    if !items.is_empty() {
        let _ = Owner::detached().run(|| popup_menu(items));
    }
}

/// Shows the menu of `t` at `at` (the window's coordinates); ends once it closes. It asks at the
/// name in the title bar: the row may be out of sight (the left dock closed).
pub async fn popup_actions_at(w: Ws, t: Target, at: Point<Points>) {
    let items = popup_items(w, t, Place::Title);
    if !items.is_empty() {
        popup_menu_at(items, at).await;
    }
}
