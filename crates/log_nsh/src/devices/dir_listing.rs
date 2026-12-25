//! A folder of a Device listed once, for a caller that is not the Open
//! picker or the Device's Files (an agent's `devices.list_dir`; Device
//! Files for agents reuse it): the entries as the picker lists them, folders
//! first, each with its name, kind, size and time.

use log_core::device::{self, Device, FileEntry};
use crate::ws::Ws;
use nsh_core::prelude::*;
use serde_json::{Value, json};

/// Lists the folder `dir` of `device` (it ends in `/`; `device::dir_of`
/// makes it so) off the UI thread, and calls `done` with the entries or why
/// not, back on the UI thread. The Device must be connected: the caller
/// checks it (the picker connects first).
pub(crate) fn list_dir(w: Ws, device: &Device, dir: &str, done: impl FnOnce(Result<Vec<FileEntry>, String>) + 'static) {
    let (d, dir) = (device.clone(), device::dir_of(dir));
    w.root.run(|| {
        spawn(async move {
            let r = blocking(move || device::remote().need_files(&d)?.list(&d, &dir)).await.unwrap_or_else(|e| Err(e.to_string()));
            done(r);
        })
    });
}

/// `entries` as an agent reads them: folders first, then by name; `size`
/// in bytes (none for a folder), `time` as the Device gave it (UTC).
pub(crate) fn entries_json(entries: &[FileEntry]) -> Vec<Value> {
    let mut sorted: Vec<&FileEntry> = entries.iter().collect();
    sorted.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    sorted.into_iter().map(entry_json).collect()
}

fn entry_json(e: &FileEntry) -> Value {
    let time = e.modified.and_then(|s| chrono::DateTime::<chrono::Utc>::from_timestamp(s as i64, 0)).map(|t| t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
    json!({
        "name": e.name,
        "kind": if e.is_dir { "folder" } else { "file" },
        "size": (!e.is_dir).then_some(e.size),
        "time": time,
        "link": e.link,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, is_dir: bool, size: u64, modified: Option<u64>) -> FileEntry {
        FileEntry { name: name.into(), is_dir, size, modified, ..Default::default() }
    }

    #[test]
    fn folders_come_first_then_names() {
        let v = entries_json(&[entry("b.log", false, 10, Some(0)), entry("Zed", true, 0, None), entry("a.log", false, 3, None), entry("app", true, 0, None)]);
        let names: Vec<&str> = v.iter().map(|e| e["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["app", "Zed", "a.log", "b.log"]);
        assert_eq!(v[0]["kind"], "folder");
        assert!(v[0]["size"].is_null());
        assert_eq!(v[3]["size"], 10);
        assert_eq!(v[3]["time"], "1970-01-01T00:00:00Z");
        assert!(v[2]["time"].is_null());
    }
}
