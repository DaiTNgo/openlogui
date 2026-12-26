//! The lists an agent picks from, for `get_state` (`include`: `themes`,
//! `fonts`, `keymap`, `storage`, `performance`) and the MCP Server's own
//! `mcp` block (port, running or failed; never the token). Read only:
//! `theme.select`, `settings.set` and `settings.set_shortcut` take the
//! names listed here.

use crate::settings::font_picker::{self, Family, Group};
use log_core::files::archives::{self, Known};
use log_core::local_path::plain;
use log_core::prefs::{DATA_FONT, MCP_PORT};
use crate::ws::Ws;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;

/// The MCP Server: `state` (`off`, `running` or `failed`), its `port` (the setting; the one it listens on while it runs) and, failed, why. Never the token.
pub fn mcp(w: Ws) -> Value {
    use crate::mcp::status::Status;
    let port = w.set.prefs().with_untracked(|p| p.number(MCP_PORT));
    match crate::mcp::status::status(w) {
        Status::Off => json!({ "state": "off", "port": port }),
        Status::Running { port } => json!({ "state": "running", "port": port }),
        Status::Failed(why) => json!({ "state": "failed", "port": port, "error": why }),
    }
}

/// Every theme `theme.select` takes: its family (or one extra variant), which appearances it has, where it comes from, and the one in use.
pub fn themes(w: Ws) -> Value {
    let c = w.theme.catalog.get_untracked();
    let now = crate::settings::appearance::chosen(w);
    let list: Vec<Value> = crate::settings::appearance::items(&c, "")
        .into_iter()
        .map(|i| {
            let appearances = match i.note {
                "Light only" => "light",
                "Dark only" => "dark",
                _ if i.variant => "variant",
                _ => "both",
            };
            json!({ "name": i.name, "value": i.value, "variant": i.variant, "appearances": appearances, "from": i.from, "current": i.value == now })
        })
        .collect();
    json!({ "current": now, "appearance": w.set.prefs().with_untracked(|p| p.choice(log_core::prefs::APPEARANCE)), "themes": list })
}

/// The font families of this computer, as the Data Font picker lists them.
/// `families` is the list the picker read, or the caller's own read of the
/// system's ([`font_picker::read_system`], slow, so off the UI thread).
pub fn fonts(w: Ws, families: &[Family]) -> Value {
    let now = w.set.prefs().with_untracked(|p| p.choice(DATA_FONT));
    let list: Vec<Value> = font_picker::rows(families, "")
        .into_iter()
        .map(|r| {
            let group = match r.group {
                Group::Default => "built_in",
                Group::Mono => "monospace",
                Group::Other | Group::Typed => "other",
            };
            json!({ "name": r.name, "group": group, "current": r.name.eq_ignore_ascii_case(&now) })
        })
        .collect();
    json!({ "current": now, "fonts": list })
}

/// The families the picker has read, if it has.
pub fn known_fonts(w: Ws) -> Option<Arc<Vec<Family>>> {
    w.set.font_list().get_untracked()
}

/// Every Keymap command with its Shortcuts (as keymap.json writes them), whether the user changed it, and the Command Palette Command that runs it (null: only its Shortcut does, `settings.set_shortcut` takes the Keymap id). `conflicts`: a Shortcut two commands both hold.
pub fn keymap(w: Ws) -> Value {
    use log_core::keymap::Command as Key;
    let km = w.set.keymap().get_untracked();
    let palette: Vec<(Key, String)> = w.palette.commands().with_untracked(|v| v.iter().filter_map(|c| c.keymap.map(|k| (k, c.id.to_string()))).collect());
    let mut held: std::collections::BTreeMap<String, Vec<&'static str>> = std::collections::BTreeMap::new();
    let bindings: Vec<Value> = Key::ALL
        .iter()
        .map(|&k| {
            let keys: Vec<String> = km.shortcuts(k).iter().map(|s| s.text()).collect();
            for s in &keys {
                held.entry(s.clone()).or_default().push(k.id());
            }
            let command = palette.iter().find(|(p, _)| *p == k).map(|(_, id)| id.clone());
            json!({ "id": k.id(), "name": k.name(), "shortcuts": keys, "changed": !km.is_default(k), "command": command })
        })
        .collect();
    let conflicts: Vec<Value> = held.into_iter().filter(|(_, ids)| ids.len() > 1).map(|(s, ids)| json!({ "shortcut": s, "commands": ids })).collect();
    json!({ "bindings": bindings, "conflicts": conflicts })
}

/// The Performance Monitor: its mode (`off`, `panel`) and the latest numbers it logged (one `nsh::fps` line a second while it is on).
pub fn performance(w: Ws) -> Value {
    let mode = if w.set.perf_monitor().get_untracked() { "panel" } else { "off" };
    let latest: Vec<Value> = crate::mcp::logbuf::query(log::Level::Info, Some("nsh::fps"), None, 5).into_iter().map(|e| json!({ "time_ms": e.time_ms, "message": e.message })).collect();
    json!({ "mode": mode, "latest": latest })
}

/// What `storage` needs from the window, read on the UI thread.
pub struct StorageSettings {
    pub index_cache_on: bool,
    pub index_cache_limit_mb: u64,
}

pub fn storage_settings(w: Ws) -> StorageSettings {
    w.set.prefs().with_untracked(|p| StorageSettings { index_cache_on: p.number(crate::files::index_cache::LIMIT_KEY) > 0, index_cache_limit_mb: p.number(crate::files::index_cache::LIMIT_KEY) })
}

/// The most Archives `storage` lists.
const ARCHIVES: usize = 50;

/// What the app wrote on disk: the folders it keeps (Index Cache, the Archive Cache of an older version, Remote Copies and the remote live-log cache), each with its size and how many files it holds, and the Unpacked Files, which are the user's. Walks the folders (blocking).
pub fn storage(s: &StorageSettings) -> Value {
    let cache = crate::files::paths::cache_dir();
    let part = |name: &str, root: std::path::PathBuf| {
        let (bytes, files) = walk(&root);
        json!({ "name": name, "path": root.display().to_string(), "bytes": bytes, "files": files })
    };
    json!({
        "index_cache": { "on": s.index_cache_on, "limit_mb": s.index_cache_limit_mb, "folder": part("Index Cache", crate::files::index_cache::root()) },
        "archive_cache": part("Archive Cache", log_core::archive_cache::root_in(&cache)),
        "remote_copies": part("Remote Copies", crate::files::paths::copies_root()),
        "remote_live_cache": part("Remote live-log cache", log_core::remote::cache::root_in(&cache)),
        "unpacked_files": unpacked(&archives::known()),
    })
}

/// The Archives opened and where their Unpacked Files are, the last unpacked first: how many files
/// are still there and their bytes (blocking). The app never deletes them (ADR-0028).
fn unpacked(known: &[Known]) -> Value {
    let list: Vec<Value> = known
        .iter()
        .take(ARCHIVES)
        .map(|k| {
            let there: Vec<u64> = k.files.iter().filter_map(|f| std::fs::metadata(f).ok()).filter(|m| m.is_file()).map(|m| m.len()).collect();
            json!({ "archive": plain(&k.archive.to_string_lossy()), "folder": plain(&k.folder.to_string_lossy()), "files": there.len(), "gone": k.files.len() - there.len(), "bytes": there.iter().sum::<u64>() })
        })
        .collect();
    json!({ "archives": known.len(), "list": list })
}

/// The bytes and the number of files under `root` (0, 0 when it is not there).
fn walk(root: &Path) -> (u64, u64) {
    let (mut bytes, mut files) = (0, 0);
    let mut todo = vec![root.to_path_buf()];
    while let Some(dir) = todo.pop() {
        let Ok(read) = std::fs::read_dir(&dir) else { continue };
        for e in read.flatten() {
            match e.metadata() {
                Ok(m) if m.is_dir() => todo.push(e.path()),
                Ok(m) => {
                    bytes += m.len();
                    files += 1;
                }
                Err(_) => {}
            }
        }
    }
    (bytes, files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walk_counts_bytes_and_files_below_a_folder_and_zero_for_none() {
        let dir = std::env::temp_dir().join(format!("nsh-walk-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("a/b")).unwrap();
        std::fs::write(dir.join("x"), b"123").unwrap();
        std::fs::write(dir.join("a/b/y"), b"45").unwrap();
        assert_eq!(walk(&dir), (5, 2));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(walk(&dir), (0, 0));
    }

    #[test]
    fn unpacked_files_count_what_is_still_there_and_the_list_is_cut() {
        let dir = std::env::temp_dir().join(format!("nsh-unpacked-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.log"), b"123").unwrap();
        let k = Known { archive: "/x/bundle.zip".into(), folder: dir.clone(), files: vec![dir.join("a.log"), dir.join("deleted.log")] };
        let v = unpacked(&vec![k; ARCHIVES + 1]);
        assert_eq!(v["archives"], json!(ARCHIVES + 1));
        assert_eq!(v["list"].as_array().unwrap().len(), ARCHIVES);
        let on_windows = Known { archive: r"\\?\C:\logs\bundle.zip".into(), folder: r"C:\logs\bundle".into(), files: vec![] };
        assert_eq!(unpacked(&[on_windows])["list"][0]["archive"], json!(r"C:\logs\bundle.zip"));
        assert_eq!(v["list"][0], json!({ "archive": "/x/bundle.zip", "folder": dir.display().to_string(), "files": 1, "gone": 1, "bytes": 3 }));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// `get_state` `include: ["file_formats"]`: for each open Log Space the Log Format it reads with
/// (null: Auto-detect) and, per file, the format it reads with alone and the one its name picks.
pub(crate) fn file_formats(w: Ws) -> Value {
    let lib = crate::formats::library();
    let name_of = |f: &log_core::log_format::LogFormat| json!({ "id": f.id, "name": f.name });
    Value::Array(
        crate::spaces::show::loaded(w)
            .iter()
            .map(|s| {
                let files: Vec<Value> = s
                    .space
                    .files
                    .iter()
                    .enumerate()
                    .map(|(i, f)| {
                        json!({
                            "file": i,
                            "name": f.name,
                            "path": f.path.display().to_string(),
                            "reads_alone_with": s.space.alone_reading(i).map(name_of),
                            "by_name": crate::formats::format_for(&lib, &f.path).as_ref().map(name_of),
                        })
                    })
                    .collect();
                json!({ "space": s.id, "name": s.space.name, "several_files": s.space.is_merged(), "reads_with": s.space.reading.format.as_ref().map(name_of), "files": files })
            })
            .collect(),
    )
}

