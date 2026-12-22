//! The path guard: every file read is resolved (symbolic links and `..`) and
//! must be under a `--root`. A refusal names the path asked for, never where
//! a link leads.

use log_core::glob::{Glob, is_glob};
use std::io;
use std::path::{Component, Path, PathBuf};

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

    /// The path to open for `asked`: resolved, under a root, a file.
    pub fn file(&self, asked: &Path) -> Result<PathBuf, String> {
        let name = asked.display().to_string();
        match asked.canonicalize() {
            Ok(real) if !self.holds(&real) => Err(outside(&name)),
            Ok(real) if !real.is_file() => Err(format!("{name}: not a file")),
            Ok(real) => Ok(real),
            Err(e) => {
                // Only say what is wrong with a path inside the roots.
                let parent = or_dot(asked.parent().unwrap_or(Path::new(""))).canonicalize();
                match parent {
                    Ok(p) if self.holds(&p) && e.kind() == io::ErrorKind::NotFound => Err(format!("{name}: no such file")),
                    Ok(p) if self.holds(&p) => Err(format!("{name}: {}", e.kind())),
                    _ => Err(outside(&name)),
                }
            }
        }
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
