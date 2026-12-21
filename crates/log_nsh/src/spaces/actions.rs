//! What can be done to a Log Space or one of its files: what a menu item of the sidebar's row is ([`Target`], [`Item`], the menu
//! itself is `shell/space_menu.rs`), and the actions that need no other feature: file shown alone, Locate…, Remove from Log
//! Space, the other ways in (a file shown alone, files dropped on the window, Open Folder…).

use log_core::space_text::file_path;
use crate::spaces::{SharedSpace};
use crate::ws::*;
use nsh_core::element::FileDropEvent;
use nsh_core::element::desktop::MenuItem;
use nsh_core::prelude::*;
use std::path::PathBuf;

/// What a menu acts on: a Log Space, or file `.1` of space `.0`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Space(u64),
    File(u64, usize),
}

/// One item of the menu.
pub struct Item {
    pub label: &'static str,
    /// Shown as a submenu of these instead of running `run`.
    pub sub: Option<Vec<MenuItem>>,
    /// A line above it.
    pub sep: bool,
    pub run: Box<dyn Fn()>,
}

impl Ws {
    /// The Log Space `id` as read now (None: no tab reads it).
    fn space_of(self, id: u64) -> Option<SharedSpace> {
        self.loaded_space(id)
    }

    /// Shows file `i` of the space `id` alone (ADR-0029). Read with the Log
    /// Format the Log Space reads with, it is the space's own copy of it, at
    /// once. Read with another (its Source File's Log Format, else its own),
    /// it is read again off the UI thread, the status line saying so (rule
    /// 42): the view stays as it is (readable, scrolling) until the first
    /// rows are there, then it switches to the file and the rows come in as
    /// they are read, scroll kept; the Log Space keeps them for next time.
    pub fn show_file(self, id: u64, i: usize) {
        self.note_tab_shown();
        let Some(sp) = self.space_of(id) else { return };
        if sp.space.files.len() < 2 {
            self.activate(Some(sp));
            return;
        }
        let space = sp.space.clone();
        let reading = space.alone_needs_read(i).then(|| {
            let format = space.alone_reading(i).map_or_else(|| "Auto-detect".to_string(), |f| f.name.clone());
            format!("Reading {} as {format}…", space.files[i].name)
        });
        if let Some(line) = &reading {
            self.status.set(line.clone());
        }
        // The file's space as it is read, step by step, ending with the whole
        // one; the channel closes when the reading ends.
        let (tx, rx) = async_channel::unbounded::<std::sync::Arc<crate::spaces::timeline::Space>>();
        self.root.run(|| {
            spawn(async move {
                let _ = blocking(move || {
                    let made = space.alone_stepwise(i, &mut |s| {
                        let _ = tx.send_blocking(s);
                    });
                    if let Some(whole) = made {
                        let _ = tx.send_blocking(whole);
                    }
                })
                .await;
            });
            spawn(async move {
                let mut up = false;
                while let Ok(alone) = rx.recv().await {
                    // Only if the space is still open as it was.
                    if !self.space_of(id).is_some_and(|now| std::sync::Arc::ptr_eq(&now.space, &sp.space)) {
                        continue;
                    }
                    let shown = SharedSpace { id, space: alone, part: Some(i) };
                    if !up {
                        self.activate(Some(shown));
                        up = true;
                    } else if self.file.get_untracked().is_some_and(|f| f.id == id && f.part == Some(i)) {
                        // The file is up: its rows grow, the view stays where it is.
                        self.stats.set(Some(shown.space.stats.clone()));
                        self.file.set(Some(shown));
                    }
                }
                // The line is ours to take away only while it is still the one up.
                if reading.is_some_and(|line| self.status.get_untracked() == line) {
                    self.status.set(String::new());
                }
            });
        });
    }

    /// Opens files and folders (every file in a folder, not its folders), as
    /// one new Log Space (or the Static Log Space of exactly these files).
    pub fn open_paths(self, paths: Vec<PathBuf>) {
        let mut files = Vec::new();
        for p in paths {
            if p.is_dir() {
                files.extend(folder_files(&p));
            } else if p.is_file() {
                files.push(p);
            }
        }
        if files.is_empty() {
            self.say("Nothing to open: no files there".to_string());
            return;
        }
        self.open_new_space(files, None, Vec::new());
    }

    /// Files dropped anywhere on the window open as one new Log Space.
    pub fn drop_files(self, e: &FileDropEvent) {
        let paths = e.uris.iter().filter_map(|u| file_path(u)).collect::<Vec<_>>();
        self.open_paths(paths);
    }

    /// Open Folder…: the system's dialog for a folder; every file in it opens.
    pub fn open_folder(self) {
        self.close_picker();
        self.root.run(|| spawn(async move {
            let dialog = nsh_core::file_dialog::OpenDialog::folders().title("Open a folder of logs").button_label("Open");
            if let Ok(Some(paths)) = nsh_core::element::pick_paths(dialog).await {
                self.open_paths(paths);
            }
        }));
    }

    /// Locate…: the system's open dialog for file `i` (called `name`) of the
    /// Log Space `id`, which was not found; the file picked takes its place.
    pub fn locate_file(self, id: u64, i: usize, name: String) {
        self.root.run(|| spawn(async move {
            let dialog = nsh_core::file_dialog::OpenDialog::files().title(format!("Locate {name}")).button_label("Locate");
            if let Ok(Some(paths)) = nsh_core::element::pick_paths(dialog).await {
                if let Some(path) = paths.into_iter().next() {
                    self.locate(id, i, path);
                }
            }
        }));
    }

    /// File `i` of the Log Space `id` is read from `path` from now on: the
    /// space is read again, the file keeping its place and name.
    pub fn locate(self, id: u64, i: usize, path: PathBuf) {
        let mut entry = None;
        self.spaces.update(|v| {
            if let Some(e) = v.iter_mut().find(|e| e.id == id) {
                if e.locate(i, &path) {
                    entry = Some(e.clone());
                }
            }
        });
        let Some(e) = entry else { return };
        let name = e.names.get(i).cloned().unwrap_or_default();
        let recent = e.sources.iter().filter_map(|s| s.local_path()).collect();
        let format = e.format.clone();
        let file_formats = e.file_formats.clone();
        self.load_with_formats(Some(id), e.name.clone(), recent, None, None, format, file_formats, move || e.open_files());
        self.say(format!("Located {name} at {}", path.display()));
    }

    /// Takes file `i` out of the space `id` (the file stays where it is); the space reads the rest again.
    pub fn remove_file(self, id: u64, i: usize) {
        let Some(sp) = self.space_of(id) else { return };
        let (mut paths, mut names): (Vec<PathBuf>, Vec<String>) = sp.space.files.iter().map(|f| (f.path.clone(), f.name.clone())).unzip();
        if i >= paths.len() || paths.len() < 2 {
            return;
        }
        let path = paths.remove(i);
        let gone = names.remove(i);
        crate::shell::close::file_removed(self, id, i);
        // From the space as it is when the read starts, by name (another open may have added files).
        let gone_name = gone.clone();
        self.load_planned(
            id,
            false,
            std::rc::Rc::new(move |e: &crate::spaces::entry::SpaceEntry| {
                let mut e = e.clone();
                let j = e.names.iter().position(|n| *n == gone_name).or_else(|| e.sources.iter().position(|s| s.local_path().as_ref() == Some(&path)))?;
                e.drop_file(j);
                (!e.sources.is_empty()).then_some(e)
            }),
        );
        self.say(format!("Removed {gone} from {} — the file is unchanged", sp.space.name));
    }
}

/// The regular files of `dir` (not its folders, not hidden ones, not a
/// temporary `.part` file a killed app left while saving one), by name.
pub fn folder_files(dir: &std::path::Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.is_file() && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.') || log_core::fs_util::is_temp_name(&n.to_string_lossy())))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// Marks the Log Space `id` made by the agent `agent` (None: the user; kept
/// in `spaces.json`). For the MCP Server's `open_tab` (agent-group-mcp).
pub(crate) fn set_made_by(w: Ws, id: u64, agent: Option<String>) {
    w.spaces.update(|v| {
        if let Some(e) = v.iter_mut().find(|e| e.id == id) {
            e.made_by = agent;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_opens_without_the_part_files_a_killed_app_left() {
        let dir = std::env::temp_dir().join(format!("log_nsh_folder_files_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["app.log", "app.log.x7Gq2k.part", ".hidden", "worker.log"] {
            std::fs::write(dir.join(n), "x\n").unwrap();
        }
        assert_eq!(folder_files(&dir), vec![dir.join("app.log"), dir.join("worker.log")]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
