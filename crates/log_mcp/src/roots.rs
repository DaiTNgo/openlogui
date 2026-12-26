//! The path guard: every file read and folder listed is resolved (symbolic
//! links and `..`) and must be under a `--root`. A refusal names the path asked
//! for, never where a link leads.

use crate::devices::{clean, table};
use log_core::device::FileEntry;
use log_core::glob::{Glob, is_glob};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::UNIX_EPOCH;

/// The most files one glob may give.
const MAX_MATCHES: usize = 100;

pub struct Roots(Vec<PathBuf>);

fn outside(asked: &str) -> String {
    format!("{asked}: outside the folders this server may read (--root)")
}

fn or_dot(p: &Path) -> &Path {
    if p.as_os_str().is_empty() { Path::new(".") } else { p }
}

impl Roots {
    pub fn new(folders: Vec<PathBuf>) -> Result<Roots, String> {
        let mut out = Vec::new();
        for folder in folders {
            let real = folder.canonicalize().map_err(|e| format!("--root {}: {e}", folder.display()))?;
            if !real.is_dir() {
                return Err(format!("--root {}: not a folder", folder.display()));
            }
            out.push(real);
        }
        Ok(Roots(out))
    }

    fn holds(&self, real: &Path) -> bool {
        self.0.iter().any(|r| real.starts_with(r))
    }

    /// `asked` resolved, and under a root. `what` it should be, for the error.
    fn resolve(&self, asked: &Path, what: &str) -> Result<PathBuf, String> {
        let name = asked.display().to_string();
        match asked.canonicalize() {
            Ok(real) if !self.holds(&real) => Err(outside(&name)),
            Ok(real) => Ok(real),
            Err(e) => {
                // Only say what is wrong with a path inside the roots.
                let parent = or_dot(asked.parent().unwrap_or(Path::new(""))).canonicalize();
                match parent {
                    Ok(p) if self.holds(&p) && e.kind() == io::ErrorKind::NotFound => Err(format!("{name}: no such {what}")),
                    Ok(p) if self.holds(&p) => Err(format!("{name}: {}", e.kind())),
                    _ => Err(outside(&name)),
                }
            }
        }
    }

    /// The path to open for `asked`: resolved, under a root, a file.
    pub fn file(&self, asked: &Path) -> Result<PathBuf, String> {
        let real = self.resolve(asked, "file")?;
        if real.is_file() { Ok(real) } else { Err(format!("{}: not a file", asked.display())) }
    }

    /// The folders that may be read, one a line. `None`: there are none.
    pub fn folders(&self) -> Option<String> {
        let lines: Vec<String> = self.0.iter().map(|r| clean(&log_core::local_path::plain(&r.to_string_lossy()))).collect();
        (!lines.is_empty()).then(|| format!("folders (--root), each a dir for list\n{}", lines.join("\n")))
    }

    /// What the entry at `path` is, links followed. `None` when it leads
    /// outside the roots or nowhere: which of the two is not told.
    fn entry(&self, path: &Path, name: String) -> Option<FileEntry> {
        let real = path.canonicalize().ok().filter(|r| self.holds(r))?;
        // Resolved already: a link here was put there since, and is not followed.
        let m = std::fs::symlink_metadata(&real).ok().filter(|m| !m.is_symlink())?;
        let modified = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs());
        Some(FileEntry { name, is_dir: m.is_dir(), size: m.len(), modified, ..FileEntry::default() })
    }

    /// The files and folders in `asked`, newest first (blocking).
    pub fn list(&self, asked: &str, limit: Option<usize>, stop: &AtomicBool) -> Result<String, String> {
        let real = self.resolve(Path::new(asked), "folder")?;
        if !real.is_dir() {
            return Err(format!("{asked}: not a folder"));
        }
        let mut entries = Vec::new();
        let mut hidden = 0;
        for entry in std::fs::read_dir(&real).map_err(|e| format!("{asked}: {}", e.kind()))?.flatten() {
            if stop.load(Ordering::Relaxed) {
                return Err("stopped".into());
            }
            match self.entry(&entry.path(), entry.file_name().to_string_lossy().into_owned()) {
                Some(e) => entries.push(e),
                None => hidden += 1,
            }
        }
        let mut out = table(entries, &clean(asked), limit);
        if hidden > 0 {
            out.push_str(&format!("\n{hidden} not described: links that lead outside the folders this server may read (--root), or cannot be followed"));
        }
        Ok(out)
    }

    /// The files `asked` names: itself, or what its glob matches (`*` never
    /// crosses a folder). Each still goes through [`Roots::file`]; a folder is
    /// listed only when it is under a root.
    pub fn expand(&self, asked: &str) -> Result<Vec<PathBuf>, String> {
        if !is_glob(asked) || Path::new(asked).exists() {
            return Ok(vec![PathBuf::from(asked)]);
        }
        let mut found = vec![PathBuf::new()];
        for part in Path::new(asked).components() {
            let pattern = match part {
                Component::Normal(s) => s.to_str().filter(|s| is_glob(s)),
                _ => None,
            };
            let Some(pattern) = pattern else {
                for p in &mut found {
                    p.push(part.as_os_str());
                }
                continue;
            };
            let glob = Glob::new(pattern);
            let mut next = Vec::new();
            for base in &found {
                let Ok(real) = or_dot(base).canonicalize() else { continue };
                if !real.is_dir() {
                    continue;
                }
                if !self.holds(&real) {
                    return Err(outside(asked));
                }
                let Ok(entries) = std::fs::read_dir(&real) else { continue };
                for entry in entries.flatten() {
                    let name = entry.file_name();
                    let Some(name) = name.to_str() else { continue };
                    if (name.starts_with('.') && !pattern.starts_with('.')) || !glob.is_match(name) {
                        continue;
                    }
                    next.push(base.join(name));
                }
                if next.len() > MAX_MATCHES {
                    return Err(format!("{asked}: matches more than {MAX_MATCHES} files; narrow the pattern"));
                }
            }
            found = next;
        }
        found.retain(|p| !p.is_dir());
        found.sort();
        if found.is_empty() {
            return Err(format!("{asked}: no file matches"));
        }
        Ok(found)
    }
}
