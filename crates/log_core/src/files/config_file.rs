//! The app's own small files in its config folder (`picker::config_dir`):
//! where one is, reading it, and writing it whole (the folder made first; a
//! failure logged, not dropped), at once or on a thread of its own
//! ([`write_later`]). And the escaping of a text kept in a field of a
//! tab-separated line.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

/// Where the config file `name` is.
pub fn path(name: &str) -> PathBuf {
    crate::files::picker::config_dir().join(name)
}

/// What the config file `name` holds (None: there is none, or it cannot be read).
pub fn read(name: &str) -> Option<String> {
    crate::fail::read_config(&path(name), name)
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
    if let Err(e) = made.and_then(|()| crate::fs_util::write_atomic(f, text.as_bytes())) {
        // A save on every change of a setting repeats while the disk is full.
        if crate::fail::limited(&format!("write {}", f.display())) {
            log::warn!("write config file failed: {} ({}): {}", crate::fail::file_name(f), f.display(), crate::fail::describe(&e));
        }
    }
}

/// Whether a file that holds this text is left as it is.
type Leave = fn(&str) -> bool;

struct Write {
    file: PathBuf,
    text: String,
    leave: Option<Leave>,
}

/// What [`write_later`] was given and has not written yet.
struct Later {
    /// The latest text of each file, in the order the files were given.
    waiting: Vec<Write>,
    /// One text is out of `waiting` and being written.
    writing: bool,
    /// The writer thread was started (it never ends).
    running: bool,
}

static LATER: Mutex<Later> = Mutex::new(Later { waiting: Vec::new(), writing: false, running: false });
/// `waiting` got a text.
static GIVEN: Condvar = Condvar::new();
/// A text was tried.
static TRIED: Condvar = Condvar::new();

fn later() -> MutexGuard<'static, Later> {
    LATER.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Like [`write_to`], on the one writer thread: a write waits for the disk
/// (4 to 8 ms), which the UI thread must not. Of the texts given for one file
/// while others are written, only the last is written; a text the file
/// already holds is not. A write that failed is tried again when the file is
/// next given, with the same text too. Until [`flush`], the file may still
/// hold the text before; a file given here is not also written with [`write_to`].
pub fn write_later(f: PathBuf, text: String) {
    give(Write { file: f, text, leave: None });
}

/// [`write_later`], but a file whose text `leave` says yes to is not written
/// over. It is asked right before the write, on the writer thread: another
/// program may have written the file since it was read.
pub fn write_later_unless(f: PathBuf, text: String, leave: Leave) {
    give(Write { file: f, text, leave: Some(leave) });
}

fn give(new: Write) {
    let mut l = later();
    match l.waiting.iter().position(|w| w.file == new.file) {
        Some(i) => l.waiting[i] = new,
        None => l.waiting.push(new),
    }
    if !l.running {
        l.running = std::thread::Builder::new().name("config-writer".into()).spawn(write_waiting).is_ok();
        if !l.running {
            // No thread to be had: written here, not lost.
            for w in std::mem::take(&mut l.waiting) {
                write_changed(&w);
            }
        }
    }
    GIVEN.notify_one();
}

/// Returns once everything given to [`write_later`] before was tried: for the
/// app's end, and before one of those files is read.
pub fn flush() {
    let mut l = later();
    while l.writing || !l.waiting.is_empty() {
        l = TRIED.wait(l).unwrap_or_else(PoisonError::into_inner);
    }
}

/// The writer thread.
fn write_waiting() {
    let mut l = later();
    loop {
        if l.waiting.is_empty() {
            l = GIVEN.wait(l).unwrap_or_else(PoisonError::into_inner);
            continue;
        }
        let next = l.waiting.remove(0);
        l.writing = true;
        drop(l);
        // A panic (a logger's) must not end the thread: `flush` would wait for ever.
        let _ = std::panic::catch_unwind(|| write_changed(&next));
        l = later();
        l.writing = false;
        TRIED.notify_all();
    }
}

/// [`write_to`], unless the file holds the text already, or one to leave. The file itself is asked,
/// not a memory of the last write: it may have been deleted or changed since,
/// or the write may have failed.
fn write_changed(w: &Write) {
    let now = std::fs::read(&w.file).ok();
    if now.as_deref() == Some(w.text.as_bytes()) {
        return;
    }
    let now = now.as_deref().and_then(|b| std::str::from_utf8(b).ok());
    if w.leave.zip(now).is_some_and(|(leave, now)| leave(now)) {
        return;
    }
    write_to(&w.file, &w.text);
}

/// Writes `value` to the file `f` as pretty JSON, atomically (the folder is
/// made when missing). The error is the caller's to log.
pub fn save_json<T: serde::Serialize>(f: &Path, value: &T) -> std::io::Result<()> {
    if let Some(dir) = f.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    crate::fs_util::write_atomic(f, serde_json::to_string_pretty(value).map_err(std::io::Error::other)?.as_bytes())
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

    #[test]
    fn of_two_texts_in_a_row_the_last_stays_and_flush_waits_for_it() {
        let dir = tempfile::tempdir().unwrap();
        // (The folder is made too.)
        let (a, b) = (dir.path().join("cfg/a.tsv"), dir.path().join("cfg/b.tsv"));
        for i in 0..20 {
            write_later(a.clone(), format!("a{i}"));
            write_later(b.clone(), format!("b{i}"));
        }
        flush();
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "a19");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "b19");
    }

    #[test]
    fn a_text_the_file_holds_is_not_written_again() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("x.tsv");
        write_later(f.clone(), "one".into());
        flush();
        // Marked with an old time: a write would give it a new one.
        let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        std::fs::File::options().write(true).open(&f).unwrap().set_modified(old).unwrap();
        let written_at = || std::fs::metadata(&f).unwrap().modified().unwrap();
        write_later(f.clone(), "one".into());
        flush();
        assert_eq!(written_at(), old);
        write_later(f.clone(), "two".into());
        flush();
        assert_ne!(written_at(), old);
        // Changed or deleted by someone else: the same text is written again.
        std::fs::write(&f, "other").unwrap();
        write_later(f.clone(), "two".into());
        flush();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "two");
        std::fs::remove_file(&f).unwrap();
        write_later(f.clone(), "two".into());
        flush();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "two");
    }

    #[test]
    fn a_file_to_leave_is_not_written_over_while_it_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("x.json");
        let leave: Leave = |now| now.starts_with("newer");
        let write = |text: &str| {
            write_later_unless(f.clone(), text.into(), leave);
            flush();
            std::fs::read_to_string(&f).unwrap()
        };
        assert_eq!(write("one"), "one");
        // Another program writes it between two saves.
        std::fs::write(&f, "newer").unwrap();
        assert_eq!(write("two"), "newer");
        std::fs::remove_file(&f).unwrap();
        assert_eq!(write("two"), "two");
    }

    #[test]
    fn a_failed_write_is_tried_again_with_the_same_text() {
        let dir = tempfile::tempdir().unwrap();
        // A file where the folder should be: the write fails.
        let folder = dir.path().join("cfg");
        std::fs::write(&folder, "in the way").unwrap();
        let f = folder.join("x.tsv");
        write_later(f.clone(), "kept".into());
        flush();
        assert!(!f.exists());
        std::fs::remove_file(&folder).unwrap();
        write_later(f.clone(), "kept".into());
        flush();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "kept");
    }
}
