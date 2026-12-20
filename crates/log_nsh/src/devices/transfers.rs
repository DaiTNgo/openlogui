//! Devices: Upload and Download, with their target names.

use super::*;

/// The files Download, Delete, Follow and Open a copy act on: those ticked, or what a glob matches.
pub fn picked(rt: &Rt) -> Vec<String> {
    if device::is_glob(&rt.path) {
        if let Some(Ok(v)) = &rt.entries {
            return device::glob_picks(&rt.path, v).into_iter().map(|n| format!("{}{n}", rt.dir)).collect();
        }
    }
    rt.ticks.clone()
}

/// The files of [`picked`]: what Follow and Open a copy read (a folder ticked is not read).
pub fn picked_files(rt: &Rt) -> Vec<String> {
    picked(rt).into_iter().filter(|p| !p.ends_with('/')).collect()
}

pub(super) fn base(path: &str) -> String {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or(path).to_string()
}

/// The name of the Device copies folder.
pub const COPIES_FOLDER: &str = "device-copies";

/// Where copies of a Device's files are kept to open as Log Spaces.
pub fn copies_dir(name: &str) -> PathBuf {
    copies_root().join(name)
}

/// The Device copies folder, in the app's cache folder: one folder a Device.
pub fn copies_root() -> PathBuf {
    crate::files::paths::cache_dir().join(COPIES_FOLDER)
}

/// Runs one transfer in the background, its progress in Transfers: one
/// file, queued behind those already copying ([`xfer`]).
pub(super) fn transfer(w: Ws, name: &str, up: bool, local: PathBuf, remote_path: String, then: impl FnOnce(Result<PathBuf, String>) + 'static) {
    xfer::file(w, name, up, local, remote_path, then);
}

/// Uploads files of this computer into the folder Files shows. Transfers does not take over the dock.
pub fn upload(w: Ws, name: &str, paths: Vec<PathBuf>) {
    let dir = w.dev.rt_of(name).dir;
    upload_to(w, name, paths, dir);
}

/// Uploads files of this computer into the folder `dir` of the Device
/// (ending in `/`); Files lists it again when it shows that folder.
pub fn upload_to(w: Ws, name: &str, paths: Vec<PathBuf>, dir: String) {
    xfer::upload(w, name, paths, dir);
}

/// The paths in the downloads folder that a download still running saves to:
/// no other download takes them.
pub(super) static SAVING: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Where Download and Open in full save `files` of the Device `name`, in
/// the downloads folder: under names no file there has, nor a download
/// still running (log_core's rule: the name on the Device, then the
/// Device's name in front, then a number). The names are kept for these
/// downloads until [`download_ended`].
pub fn download_targets(name: &str, files: &[String]) -> Vec<PathBuf> {
    targets_in(&crate::files::paths::downloads_dir(), name, files)
}

/// [`download_targets`] in the folder `to`.
pub(super) fn targets_in(to: &Path, name: &str, files: &[String]) -> Vec<PathBuf> {
    let mut saving = SAVING.lock().unwrap();
    let mut existing: std::collections::HashSet<String> = std::fs::read_dir(to).map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    existing.extend(saving.iter().filter(|p| p.parent() == Some(to)).filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()));
    // A Device's name is put in a file name as it is, but for what a path cannot hold.
    let device = name.replace(['/', '\\', ':'], "_");
    let pairs: Vec<(String, String)> = files.iter().map(|f| (device.clone(), f.trim_end_matches('/').to_string())).collect();
    let targets: Vec<PathBuf> = log_core::remote::download::download_names(&pairs, &existing).into_iter().map(|n| to.join(n)).collect();
    saving.extend(targets.iter().cloned());
    targets
}

/// Where Files' quick Download saves `files` in `to`: each under its own
/// name, else `name (1).ext` and the next number, as a browser does, never a
/// name a file there has nor a download still running. The names are kept
/// for these downloads until [`download_ended`].
pub fn targets_numbered(to: &Path, files: &[String]) -> Vec<PathBuf> {
    let mut saving = SAVING.lock().unwrap();
    let mut taken: std::collections::HashSet<String> = std::fs::read_dir(to).map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    taken.extend(saving.iter().filter(|p| p.parent() == Some(to)).filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()));
    let mut out = Vec::new();
    for f in files {
        let name = base(f);
        let free = if taken.contains(&name) { files_view::keep_both_name(&name, |c| taken.contains(c)) } else { name };
        taken.insert(free.clone());
        out.push(to.join(free));
    }
    saving.extend(out.iter().cloned());
    out
}

/// The download saving to `path` ended (saved or not): its name is kept no more.
pub fn download_ended(path: &Path) {
    SAVING.lock().unwrap().retain(|p| p != path);
}

/// Downloads to `<Download folder>/<Device>/`, never over a file that is
/// there: each file is saved under a name no file has yet, which the note says.
pub fn download(w: Ws, name: &str, files: Vec<String>) {
    xfer::download(w, name, files, None);
}

/// Download to…: the files and folders go to a folder picked on this
/// computer; a name already there is asked about.
pub fn download_to(w: Ws, name: &str, files: Vec<String>) {
    let n = name.to_string();
    w.root.run(|| {
        spawn(async move {
            let dialog = nsh_core::file_dialog::OpenDialog::folders().title("Download to").button_label("Download here");
            if let Ok(Some(mut paths)) = nsh_core::element::pick_paths(dialog).await {
                if let Some(to) = paths.pop() {
                    xfer::download(w, &n, files, Some(to));
                }
            }
        })
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(v: &[PathBuf]) -> Vec<String> {
        v.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn a_download_takes_a_name_no_file_and_no_running_download_has() {
        let to = std::env::temp_dir().join(format!("log_nsh_targets_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&to);
        std::fs::create_dir_all(&to).unwrap();
        std::fs::write(to.join("app.log"), "mine").unwrap();
        let f = |p: &str| vec![p.to_string()];

        // The folder has the name: the Device's name goes in front.
        let a = targets_in(&to, "prod-2", &f("/var/log/app.log"));
        assert_eq!(names(&a), ["prod-2-app.log"]);
        // The same file again while the first still runs: then a number.
        let b = targets_in(&to, "prod-2", &f("/var/log/app.log"));
        assert_eq!(names(&b), ["prod-2-app.log-2"]);
        // Another Device's `app.log`, started together with those: its own file.
        let c = targets_in(&to, "prod-3", &f("/var/log/app.log"));
        assert_eq!(names(&c), ["prod-3-app.log"]);

        // A name the folder does not have is kept; a second Device asking
        // while that download runs gets another.
        let d = targets_in(&to, "prod-2", &f("/var/log/db.log"));
        let e = targets_in(&to, "prod-3", &f("/var/log/db.log"));
        assert_eq!((names(&d), names(&e)), (vec!["db.log".to_string()], vec!["prod-3-db.log".to_string()]));
        // Two files of one download with the same name are two files.
        let g = targets_in(&to, "prod-2", &["/a/x.log".to_string(), "/b/x.log".to_string()]);
        assert_eq!(names(&g), ["prod-2-x.log", "prod-2-x.log-2"]);

        // Ended without a file (it failed): the name is free again.
        for p in a.iter().chain(&b).chain(&c).chain(&d).chain(&e).chain(&g) {
            download_ended(p);
        }
        assert_eq!(names(&targets_in(&to, "prod-3", &f("/var/log/db.log"))), ["db.log"]);
        download_ended(&to.join("db.log"));
        let _ = std::fs::remove_dir_all(&to);
    }
}

