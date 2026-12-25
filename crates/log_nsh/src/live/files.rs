//! Files of a Live Log Space: format change, remove, Clear, Load more, retry, download, save output.

use crate::kit::os_words::shown_device_here;
use crate::live::held;
use crate::spaces::entry::SourceSpec;
use log_core::device::Follow;
use log_core::device;
use super::controls::control;
use super::controls::control_shown;
use super::controls::on_shown;
use super::format_clock::keep_source_formats;
use super::held::LiveFile;
use super::lifecycle::is_source_of;
use super::lifecycle::own_format;
use super::pump::tick_space;
use super::state::SPACES;
use super::state::device_states_of;
use super::state::limits;
use super::state::read_space;
use super::state::shown;
use super::state::with_space;
use crate::ws::*;
use nsh_core::prelude::*;

/// The id of the Log Format the Live Log Space `id` reads with now (the
/// outer None: it is not live; the inner: Auto-detect).
pub fn reading_format_id(id: u64) -> Option<Option<String>> {
    read_space(id, |ls| ls.reading_format_id())
}

/// The Log Format of the files whose name (or command's) is `key` was
/// chosen: those followed in any Live Log Space take it as their own, and a
/// space that reads by it (one file) reads again. A file's own is kept by
/// that name, as the files of Live Log Spaces are looked up by it.
pub fn file_format_changed(w: Ws, key: &str) {
    let ids: Vec<u64> = SPACES.with(|s| s.borrow().keys().copied().collect());
    let lib = crate::formats::library();
    for id in ids {
        let hit = with_space(id, |ls| {
            let mut hit = false;
            for f in ls.files.iter_mut().filter(|f| f.format_key() == key) {
                // A Logcat with an Advanced layout has that layout's, unless one was chosen.
                let own = own_format(&lib, &f.what, key);
                f.set_own(own);
                hit = true;
            }
            if hit {
                ls.apply_format_soon();
            }
            hit
        });
        if hit == Some(true) {
            super::format_clock::format_changed(w, id);
        }
    }
}

/// Remove from Log Space on a file of a Live Log Space of several: it stops
/// being followed, and the space is built again without it. `false` when
/// the space is not live.
pub fn remove_file(w: Ws, id: u64, i: usize) -> bool {
    let name = crate::spaces::show::name_of(w, id).unwrap_or_default();
    let what = w.live.info.with_untracked(|m| m.get(&id).and_then(|info| info.files.get(i).map(|f| (f.device.clone(), f.what.clone()))));
    let removed_on = what.as_ref().map(|(d, _)| d.clone());
    let Some((gone, formats)) = with_space(id, |ls| ls.remove(i).map(|g| (g, ls.source_formats.clone()))).flatten() else { return false };
    keep_source_formats(w, id, formats);
    crate::spaces::actions::file_removed(w, id, i);
    // It is not followed again when the Log Space opens again.
    if let Some((device, what)) = what {
        crate::spaces::update_entries(w, |v| {
            if let Some(e) = v.iter_mut().find(|e| e.id == id) {
                e.sources.retain(|s| !is_source_of(s, &device, &what));
                // Nor by a Live Glob that brought it.
                if let Follow::File(p) = &what {
                    for s in e.sources.iter_mut() {
                        if let SourceSpec::LiveGlob { device: d, files: Some(files), .. } = s
                            && *d == device
                        {
                            files.retain(|f| f != p);
                        }
                    }
                    // Nor by one that looks for new files.
                    let out = (device.clone(), p.clone());
                    if e.sources.iter().any(|s| matches!(s, SourceSpec::LiveGlob { device: d, .. } if *d == device)) && !e.taken_out.contains(&out) {
                        e.taken_out.push(out);
                    }
                }
            }
        });
    }
    tick_space(w, id, true);
    // The file was shown alone, or the files after it moved up: the whole space shows.
    if w.file.with_untracked(|f| f.as_ref().is_some_and(|f| f.id == id && f.part.is_some())) {
        let sp = crate::spaces::show::loaded_space_untracked(w, id);
        crate::spaces::show::activate(w, sp);
    }
    // The file's own Device (a space may follow several).
    let removed_on = removed_on.unwrap_or_default();
    let device = shown_device_here(&removed_on);
    w.say(format!("Removed {gone} from {name} — it is no longer followed; the file on {device} is unchanged"));
    // The last file of a Device left: its connection ends unless something else uses it.
    crate::live::release_device(w, &removed_on);
    true
}

pub fn clear(w: Ws) {
    let name = crate::spaces::show::space_name(w);
    let mut freed = 0;
    // A Log Terminal's lines are not on any disk but its cache, which Clear empties: they are kept to put back.
    let mut kept = Vec::new();
    let id = shown(w).map(|(id, _, _)| id);
    if on_shown(w, |ls| {
        kept = ls.text_to_keep();
        freed = ls.clear();
    }) {
        w.selected.set(None);
        w.marks.select_lines(Vec::new());
        if let (Some(id), false) = (id, kept.is_empty()) {
            w.did(format!("Cleared {name} — {} lines freed; the shell and what runs in it go on", held::grouped(freed)), crate::live::Undo::Cleared { id, kept });
            return;
        }
        // Every Device the space follows files on (it may follow several).
        let device = shown(w).map(|(_, _, i)| device_states_of(&i).into_iter().map(|(d, _)| shown_device_here(&d)).collect::<Vec<_>>().join(", ")).unwrap_or_default();
        w.say(format!("Cleared {name} — {} lines freed; the file{} on {device} unchanged", held::grouped(freed), if shown(w).is_some_and(|(_, _, i)| i.files.len() > 1) { "s are" } else { " is" }));
    }
}

/// ⌘Z after Clear on a Terminal Log Space: its lines and Breaks come back.
pub fn put_cleared_back(w: Ws, id: u64, kept: Vec<held::ClearedText>) {
    let mut put = 0;
    if with_space(id, |ls| put = ls.put_back(&kept)).is_some() && put > 0 {
        tick_space(w, id, true);
    }
}

/// The Remote Files of the Live Log Space `id` that hold the Full Read Limit and can be read whole: Device, path and name.
fn full_files(w: Ws, id: u64) -> Vec<(String, String, String)> {
    w.live.info.with_untracked(|m| {
        let files = m.get(&id).map(|i| i.files.as_slice()).unwrap_or_default();
        files
            .iter()
            .filter(|f| f.top == super::held::Top::Limit && !w.dev.get(&f.device).is_some_and(|d| d.kind.newest_lines_only()))
            .filter_map(|f| match &f.what {
                Follow::File(p) => Some((f.device.clone(), p.clone(), f.label.clone())),
                _ => None,
            })
            .collect()
    })
}

/// "Open in full…" of the note of [`load_more`] on the Log Space `id`: its file, or a menu of them.
fn open_in_full(w: Ws, id: &str) {
    let mut files = id.parse().map(|id| full_files(w, id)).unwrap_or_default();
    if files.len() == 1 {
        let (device, path, _) = files.remove(0);
        return super::download(w, device, path);
    }
    let items = files.into_iter().map(|(device, path, label)| nsh_core::element::desktop::MenuItem::new(label).on_select(move || super::download(w, device.clone(), path.clone()))).collect::<Vec<_>>();
    if !items.is_empty() {
        let _ = crate::kit::overlay::native_menu(w.root, items, None);
    }
}

/// Load more: `n` older lines (None: `LOAD_MORE_STEP`) of each Remote File.
pub fn load_more(w: Ws, n: Option<usize>) {
    let mut r = (0, 0);
    let name = crate::spaces::show::space_name(w);
    if control_shown(w, false, |ls| r = ls.load_more(n)).is_none() {
        return;
    }
    let step = n.unwrap_or(limits(w).step);
    match r {
        (0, 0) => w.say(format!("{name}: nothing older to read")),
        (0, _) => {
            let text = format!("{name} holds the Full Read Limit — Open in full reads the whole file");
            match shown(w) {
                Some((id, _, _)) if !full_files(w, id).is_empty() => w.say_with(text, ToastAction::Call { label: "Open in full…", arg: id.to_string(), run: open_in_full }),
                _ => w.say(text),
            }
        }
        _ => w.say(format!("Loading {} older lines of {name}", held::grouped(step))),
    }
}

pub fn cancel_load(w: Ws) {
    control_shown(w, false, |ls| ls.cancel_load());
}

pub fn back_to_window(w: Ws) {
    if let Some((id, _, _)) = shown(w) {
        back_to_window_space(w, id);
    }
}

/// Back to Live Window on the Live Log Space `id`, shown or not. `false`
/// when it is not a Live Log Space.
pub fn back_to_window_space(w: Ws, id: u64) -> bool {
    let window = limits(w).window;
    let devs = w.dev;
    let follow = move |f: &LiveFile| devs.get(&f.device).and_then(|d| {
        device::remote().need_follows(&d).and_then(|r| r.follow(&d, &f.what, window)).inspect_err(|e| log::warn!("follow live file failed: {} (Device {}): {e}", f.name, f.device)).ok()
    });
    if with_space(id, |ls| ls.back_to_window(follow)).is_none() {
        return false;
    }
    tick_space(w, id, true);
    w.say(format!("Back to the Live Window: the newest {} lines are kept", held::grouped(window)));
    true
}

/// Retry now on the Break: the Live Log Space shown reconnects at once.
pub fn retry(w: Ws) {
    if let Some((id, _, _)) = shown(w) {
        retry_space(w, id);
    }
}

/// Reconnect (the menu of a Live Log Space's row): every file of the Live
/// Log Space `id` waiting to reconnect tries at once, shown or not.
pub fn retry_space(w: Ws, id: u64) {
    control(w, id, false, |ls| ls.retry());
}

/// Retry now on a Device in Sources: only its files try at once.
pub fn retry_device(w: Ws, id: u64, device: &str) {
    control(w, id, false, |ls| ls.retry_device(device));
}

/// Download (a Remote File's Open in full): the whole file is read into a
/// copy on this computer, which opens as a new Static Log Space.
pub fn download(w: Ws, device: String, path: String) {
    let Some(d) = w.dev.get(&device) else { return };
    let base = path.rsplit('/').next().unwrap_or(&path).to_string();
    // Under a name no file of the downloads folder has: the file opened is the one just saved.
    let Some(local) = crate::devices::download_targets(&device, std::slice::from_ref(&path)).pop() else { return };
    w.say(format!("Reading all of {device}:{path} into a copy…"));
    w.root.run(|| {
        spawn(async move {
            let l2 = local.clone();
            let r = blocking(move || device::remote().need_files(&d)?.download(&d, &path, &l2, &|_, _| {})).await.unwrap_or_else(|e| Err(e.to_string()));
            crate::devices::download_ended(&local);
            match r {
                Ok(()) => crate::spaces::open::open_space(w, vec![local], None),
                Err(e) => w.say(format!("Could not read {base}: {e}")),
            }
        })
    });
}

/// Save output as .log…: what file `file` (a Remote Command) of the Live
/// Log Space `id` printed, held now, to a file.
/// Read and written off the UI thread (`log_core::files::disk::write_off_ui`).
pub fn save_output(w: Ws, id: u64, file: usize) {
    save_output_to(w, id, file, None);
}

/// [`save_output`] to `to` (None: the downloads folder, as the menu does).
pub fn save_output_to(w: Ws, id: u64, file: usize, to: Option<std::path::PathBuf>) {
    let Some((name, write)) = read_space(id, |ls| ls.files.get(file).map(|f| (f.name.clone(), f.write_later()))).flatten() else { return };
    let to = to.unwrap_or_else(|| crate::files::paths::downloads_dir().join(format!("{name}.log")));
    let dir = to.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
    w.root.run(|| {
        spawn(async move {
            let path = to.clone();
            // Copied from its Remote Cache on disk, never read whole into memory.
            let r = log_core::files::disk::write_off_ui(move || std::fs::create_dir_all(&dir).and_then(|_| write(&path))).await;
            match r {
                Ok(()) => w.say(format!("Saved the output of {name} to {}", crate::files::paths::tilde(&to))),
                Err(e) => {
                    log::warn!("save live output failed: {name} ({}): {}", to.display(), log_core::fail::describe(&e));
                    w.say(format!("Could not save {name}: {e}"));
                }
            }
        })
    });
}
