//! The app's own small files in its config folder (`picker::config_dir`):
//! where one is, reading it, and writing it whole (the folder made first; a
//! failure logged, not dropped). And the escaping of a text kept in a field
//! of a tab-separated line.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Where the config file `name` is.
pub fn path(name: &str) -> PathBuf {
    crate::picker::config_dir().join(name)
}

/// What the config file `name` holds (None: there is none, or it cannot be read).
pub fn read(name: &str) -> Option<String> {
    log_core::fail::read_text(&path(name), name)
}

/// Replaces the config file `name` with `text`, whole.
pub fn write(name: &str, text: &str) {
    write_to(&path(name), text);
}

/// Replaces the file `f` with `text`, whole, making its folder first. A
/// failure is logged.
pub fn write_to(f: &Path, text: &str) {
    let made = match f.parent() {
        Some(d) if !d.as_os_str().is_empty() => std::fs::create_dir_all(d),
        _ => Ok(()),
    };
    if let Err(e) = made.and_then(|()| log_core::fs_util::write_atomic(f, text.as_bytes())) {
        // A save on every change of a setting repeats while the disk is full.
        if log_core::fail::limited(&format!("write {}", f.display())) {
            log::warn!("write config file failed: {} ({}): {}", log_core::fail::file_name(f), f.display(), log_core::fail::describe(&e));
        }
    }
}

/// Writes `value` to the file `f` as pretty JSON, atomically (the folder is
/// made when missing). The error is the caller's to log.
pub fn save_json<T: serde::Serialize>(f: &Path, value: &T) -> std::io::Result<()> {
    if let Some(dir) = f.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    log_core::fs_util::write_atomic(f, serde_json::to_string_pretty(value).map_err(std::io::Error::other)?.as_bytes())
}

/// A value of the process read from a file of the config folder at first use,
/// and read again when the config folder changes (`path` differs).
pub struct Cached<T>(Mutex<Option<(PathBuf, T)>>);

impl<T> Cached<T> {
    pub const fn new() -> Self {
        Self(Mutex::new(None))
    }

    /// Calls `f` with the file's path and the value for `path`, which `load` reads first when
    /// the slot is empty or was filled for another path.
    pub fn with<R>(&self, path: PathBuf, load: impl FnOnce(&Path) -> T, f: impl FnOnce(&Path, &mut T) -> R) -> R {
        let mut g = self.0.lock().unwrap();
        if g.as_ref().is_none_or(|(p, _)| *p != path) {
            let v = load(&path);
            *g = Some((path, v));
        }
        let (p, v) = g.as_mut().expect("just filled");
        f(p, v)
    }

    /// Keeps `value` as what `path` holds now.
    pub fn put(&self, path: PathBuf, value: T) {
        *self.0.lock().unwrap() = Some((path, value));
    }
}

/// A thing with an id and a name, kept in a library per Log Format.
pub trait Named {
    fn id(&self) -> u64;
    fn name(&self) -> &str;
}

/// The items of one Log Format and which of them is ★ (the library maps
/// `FormatKey::as_str` to one of these).
pub trait PerFormat {
    type Item: Named;
    fn items(&self) -> &[Self::Item];
    fn default_slot(&mut self) -> &mut Option<u64>;
    fn default_of(&self) -> Option<u64>;
}

/// Whether two names are the same one (case and edge spaces aside).
pub fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// The items of `key` in `lib`.
pub fn items_of<'a, F: PerFormat>(lib: &'a BTreeMap<String, F>, key: &str) -> &'a [F::Item] {
    lib.get(key).map_or(&[], |f| f.items())
}

/// The ★ of `key`.
pub fn default_id<F: PerFormat>(lib: &BTreeMap<String, F>, key: &str) -> Option<u64> {
    lib.get(key).and_then(|f| f.default_of())
}

/// The key under which item `id` is.
pub fn key_of<F: PerFormat>(lib: &BTreeMap<String, F>, id: u64) -> Option<&str> {
    lib.iter().find(|(_, f)| f.items().iter().any(|i| i.id() == id)).map(|(k, _)| k.as_str())
}

/// Whether `name` is free under `key` (`except`: an item that may keep its own name).
pub fn name_is_free<F: PerFormat>(lib: &BTreeMap<String, F>, key: &str, name: &str, except: Option<u64>) -> bool {
    !items_of(lib, key).iter().any(|i| Some(i.id()) != except && same_name(i.name(), name))
}

/// Drops every ★ that points at nothing.
pub fn fix_defaults<F: PerFormat>(lib: &mut BTreeMap<String, F>) {
    for f in lib.values_mut() {
        let gone = f.default_of().is_some_and(|d| !f.items().iter().any(|i| i.id() == d));
        if gone {
            *f.default_slot() = None;
        }
    }
}

/// A text with no tab or line break in it (`\\`, `\t`, `\n`, `\r`), for a
/// field of a tab-separated line.
pub fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "\\r")
}

/// The text `esc` gave `s` for.
pub fn unesc(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(o) => out.push(o),
            None => out.push('\\'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn esc_round_trips_and_keeps_old_text() {
        for s in ["", "plain", "a\tb\nc\rd\\e", "trailing\\", "\\t literal"] {
            assert_eq!(unesc(&esc(s)), s);
            assert!(!esc(s).contains(['\t', '\n', '\r']));
        }
        // Lines written before `\r` was escaped read as they did.
        assert_eq!(unesc("a\\\\b\\tc\\nd"), "a\\b\tc\nd");
        assert_eq!(unesc("end\\"), "end\\");
    }
}
