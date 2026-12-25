//! Downloading Remote Files to a folder over SFTP.

use crate::unpack::{Platform, local_file_name, name_key};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// The names the downloaded files get, one per `(server name, remote path)`.
/// A file keeps the name it has on the Server, but for what `platform` cannot
/// write; when two share a name, or the folder already has one, the Server's
/// name goes in front: `web1-app.log`.
pub fn download_names(files: &[(String, String)], existing: &HashSet<String>, platform: Platform) -> Vec<String> {
    let key = |name: &str| name_key(name, platform);
    let bases: Vec<String> = files.iter().map(|(_, p)| local_file_name(p.rsplit('/').next().unwrap_or(p), platform)).collect();
    let existing: HashSet<String> = existing.iter().map(|n| key(n)).collect();
    let mut used = existing.clone();
    files
        .iter()
        .zip(&bases)
        .map(|((server, _), name)| {
            let clashes = bases.iter().filter(|b| key(b) == key(name)).count() > 1 || existing.contains(&key(name));
            let mut candidate = if clashes { local_file_name(&format!("{server}-{name}"), platform) } else { name.clone() };
            let mut n = 2;
            while used.contains(&key(&candidate)) {
                candidate = local_file_name(&format!("{server}-{name}-{n}"), platform);
                n += 1;
            }
            used.insert(key(&candidate));
            candidate
        })
        .collect()
}

/// Where each of `rels` (paths below one folder of a Server, split by `/`, a
/// folder ending in it) goes below the folder it is downloaded to. On macOS
/// and Linux the same path. On Windows each part gets a name that can be
/// written there, and two names of one folder that would be one file
/// (`a:b` and `a_b`, `App.log` and `app.log`) get different ones.
pub fn local_paths(rels: &[String], platform: Platform) -> Vec<PathBuf> {
    // The path here of each remote path met, and the names taken in each folder here.
    let mut at: HashMap<String, PathBuf> = HashMap::new();
    let mut used: HashSet<(PathBuf, String)> = HashSet::new();
    rels.iter()
        .map(|rel| {
            let (mut remote, mut local) = (String::new(), PathBuf::new());
            for part in rel.split('/').filter(|p| !p.is_empty()) {
                remote.push('/');
                remote.push_str(part);
                if let Some(p) = at.get(&remote) {
                    local = p.clone();
                    continue;
                }
                let name = local_file_name(part, platform);
                let mut free = name.clone();
                let mut n = 2;
                while platform == Platform::Windows && !used.insert((local.clone(), name_key(&free, platform))) {
                    free = numbered(&name, n);
                    n += 1;
                }
                local.push(free);
                at.insert(remote.clone(), local.clone());
            }
            local
        })
        .collect()
}

/// `app.log` as `app (2).log`.
fn numbered(name: &str, n: usize) -> String {
    match name.rfind('.') {
        Some(i) if i > 0 => format!("{} ({n}){}", &name[..i], &name[i..]),
        _ => format!("{name} ({n})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Platform::{Unix, Windows};

    fn names(paths: &[&str], existing: &[&str], platform: Platform) -> Vec<String> {
        let files: Vec<_> = paths.iter().map(|p| ("web1".to_string(), p.to_string())).collect();
        download_names(&files, &existing.iter().map(|n| n.to_string()).collect(), platform)
    }

    fn paths(rels: &[&str], platform: Platform) -> Vec<String> {
        let rels: Vec<String> = rels.iter().map(|r| r.to_string()).collect();
        local_paths(&rels, platform).iter().map(|p| p.iter().map(|c| c.to_string_lossy()).collect::<Vec<_>>().join("/")).collect()
    }

    #[test]
    fn a_name_windows_cannot_write_is_changed_there_only() {
        let odd = ["/v/app-10:00:00.log", "/v/NUL.txt", "/v/a\\b?.log", "/v/end. "];
        assert_eq!(names(&odd, &[], Windows), ["app-10_00_00.log", "NUL_.txt", "a_b_.log", "end"]);
        assert_eq!(names(&odd, &[], Unix), ["app-10:00:00.log", "NUL.txt", "a\\b?.log", "end. "]);
    }

    #[test]
    fn names_that_become_one_file_are_kept_apart() {
        assert_eq!(names(&["/v/a:b.log", "/v/a_b.log"], &[], Windows), ["web1-a_b.log", "web1-a_b.log-2"]);
        assert_eq!(names(&["/v/app.log"], &["App.log"], Windows), ["web1-app.log"]);
        assert_eq!(names(&["/v/app.log"], &["App.log"], Unix), ["app.log"]);
    }

    #[test]
    fn a_folder_keeps_its_shape_with_names_windows_can_write() {
        let tree = ["d:1/", "d:1/x.log", "d_1/", "d_1/x.log", "App.log", "app.log", "d:1/c?/y"];
        assert_eq!(paths(&tree, Windows), ["d_1", "d_1/x.log", "d_1 (2)", "d_1 (2)/x.log", "App.log", "app (2).log", "d_1/c_/y"]);
        assert_eq!(paths(&tree, Unix), ["d:1", "d:1/x.log", "d_1", "d_1/x.log", "App.log", "app.log", "d:1/c?/y"]);
        assert_eq!(paths(&["..\\..\\x", "C:"], Windows), [".._.._x", "C_"], "no way out of the folder");
    }
}
