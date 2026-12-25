//! The app's own small files in its config folder (`picker::config_dir`).
//! [`ConfigFile`] is the one way its stores read and write them: a file that
//! is there and does not read is not the same as none ([`Read`]) and is kept
//! by the next write ([`crate::damaged`]); a write is whole
//! ([`crate::fs_util::write_atomic`]), the folder made first, at once or on a
//! thread of its own ([`ConfigFile::save_later`]); a newer version's file is
//! not written over ([`ConfigFile::version`]); a line the store does not
//! understand stays ([`ConfigFile::lines`]). And the escaping of a text kept
//! in a field of a tab-separated line.

use crate::{damaged, fail};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

/// Where the config file `name` is.
pub fn path(name: &str) -> PathBuf {
    crate::files::picker::config_dir().join(name)
}

/// What reading a config file gave.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Read<T> {
    /// There is no such file (yet).
    Absent,
    Held(T),
    /// It is there and did not read, and why. The app goes on without it; the
    /// next write keeps it as `.bad`.
    Damaged(String),
}

impl<T> Read<T> {
    pub fn ok(self) -> Option<T> {
        match self {
            Read::Held(v) => Some(v),
            Read::Absent | Read::Damaged(_) => None,
        }
    }
}

impl<T: Default> Read<T> {
    pub fn unwrap_or_default(self) -> T {
        self.ok().unwrap_or_default()
    }
}

/// Whether a store understands a line of its file.
type Knows = fn(&str) -> bool;

/// One config file, as its store reads and writes it. Cheap to make: a store
/// makes one for each read or write, as the config folder may change (tests).
#[derive(Clone)]
pub struct ConfigFile {
    path: PathBuf,
    what: &'static str,
    version: Option<u32>,
    knows: Option<Knows>,
}

impl ConfigFile {
    /// The file at `path`; `what` names its role in the app's log ("settings").
    pub fn at(path: impl Into<PathBuf>, what: &'static str) -> Self {
        Self { path: path.into(), what, version: None, knows: None }
    }

    /// The file `name` of the config folder.
    pub fn named(name: &str, what: &'static str) -> Self {
        Self::at(path(name), what)
    }

    /// A JSON file whose `version` this app writes as `ours`. One with a
    /// higher version is a newer app's: it is read, never written over (this
    /// app would cut it down to what it knows), also when that app writes it
    /// while this one runs. [`ConfigFile::left_to_newer`] says so.
    pub fn version(mut self, ours: u32) -> Self {
        self.version = Some(ours);
        self
    }

    /// A file of lines. A line `knows` says no to (a newer app's, or one
    /// written by hand) is not the store's to drop: a write keeps it, after
    /// the store's own lines and in the order it had. A line of an older app
    /// that the store reads as something else now is one it knows.
    pub fn lines(mut self, knows: Knows) -> Self {
        self.knows = Some(knows);
        self
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The text of the file. A failure is logged.
    pub fn read(&self) -> Read<String> {
        let read = self.read_text();
        if matches!(read, Read::Held(_)) {
            damaged::reads(&self.path);
        }
        read
    }

    /// The text of the file; empty when there is none or it did not read.
    pub fn text(&self) -> String {
        self.read().unwrap_or_default()
    }

    /// The JSON file as a `T`. One that does not parse is damaged; a failure is logged.
    pub fn read_json<T: serde::de::DeserializeOwned>(&self) -> Read<T> {
        let text = match self.read_text() {
            Read::Held(text) => text,
            Read::Absent => return Read::Absent,
            Read::Damaged(why) => return Read::Damaged(why),
        };
        match serde_json::from_str(&text) {
            Ok(v) => {
                damaged::reads(&self.path);
                Read::Held(v)
            }
            Err(e) => {
                let why = fail::json(&e);
                log::warn!("read {} failed: {} ({}): {why}; using the defaults", self.what, fail::file_name(&self.path), self.path.display());
                damaged::found(&self.path, why.clone());
                Read::Damaged(why)
            }
        }
    }

    /// [`ConfigFile::read`], but a text read is not yet said to be good.
    fn read_text(&self) -> Read<String> {
        if self.version.is_some() {
            newer_files().retain(|p| *p != self.path);
        }
        match std::fs::read_to_string(&self.path) {
            Ok(text) => {
                self.is_newer(&text);
                Read::Held(text)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                damaged::reads(&self.path);
                Read::Absent
            }
            Err(e) => {
                if fail::limited(&format!("read {} {}", self.what, self.path.display())) {
                    log::warn!("read {} failed: {} ({}): {}", self.what, fail::file_name(&self.path), self.path.display(), fail::describe(&e));
                }
                damaged::found(&self.path, e.to_string());
                Read::Damaged(e.to_string())
            }
        }
    }

    /// Whether `text` (of this file) is a newer version's. Remembered, for [`ConfigFile::left_to_newer`].
    fn is_newer(&self, text: &str) -> bool {
        // The version alone: the rest may not read here.
        #[derive(serde::Deserialize)]
        struct Version {
            version: u64,
        }
        let Some(ours) = self.version else { return false };
        let newer = serde_json::from_str::<Version>(text).is_ok_and(|v| v.version > u64::from(ours));
        if newer {
            let mut files = newer_files();
            if !files.contains(&self.path) {
                log::warn!("{} are from a newer version of the app: {} is not written", self.what, fail::file_name(&self.path));
                files.push(self.path.clone());
            }
        }
        newer
    }

    /// Whether nothing is saved because the file is a newer version's, since
    /// it was read or since that version wrote it.
    pub fn left_to_newer(&self) -> bool {
        newer_files().contains(&self.path)
    }

    /// Whether the file holds something its store does not see: a line it
    /// does not understand, or anything when the file does not read.
    pub fn holds_unknown(&self) -> bool {
        match std::fs::read_to_string(&self.path) {
            Ok(text) => self.knows.is_some_and(|knows| unknown(&text, knows).next().is_some()),
            Err(e) => e.kind() != io::ErrorKind::NotFound,
        }
    }

    /// Replaces the file with `text`, whole. The error is the caller's to tell;
    /// a newer version's file left as it is is none.
    pub fn write(&self, text: &str) -> io::Result<()> {
        if self.version.is_none() && self.knows.is_none() {
            return self.put(text);
        }
        self.write_over(text)
    }

    /// [`ConfigFile::write`], a failure logged.
    pub fn save(&self, text: &str) {
        let _ = self.logged(self.write(text));
    }

    /// Replaces the file with `value` as pretty JSON. The error is the caller's to tell.
    pub fn write_json<T: serde::Serialize>(&self, value: &T) -> io::Result<()> {
        self.write(&serde_json::to_string_pretty(value).map_err(io::Error::other)?)
    }

    /// [`ConfigFile::write_json`], a failure logged too.
    pub fn save_json<T: serde::Serialize>(&self, value: &T) -> io::Result<()> {
        self.logged(self.write_json(value))
    }

    /// Like [`ConfigFile::save`], on the one writer thread: a write waits for
    /// the disk (4 to 8 ms), which the UI thread must not. Of the texts given
    /// for one file while others are written, only the last is written; a text
    /// the file already holds is not. A write that failed is tried again when
    /// the file is next given, with the same text too. Until [`flush`], the
    /// file may still hold the text before; a file given here is not also
    /// written with `save`.
    pub fn save_later(self, text: String) {
        give(Write { file: self, text });
    }

    /// Writes `text` as what the file holds now asks for: nothing when it is
    /// the same, or a newer version's; with the lines to keep. The file itself
    /// is asked, not a memory of the last write: it may have been deleted or
    /// changed since, by another program too, or the write may have failed.
    fn write_over(&self, text: &str) -> io::Result<()> {
        let now = std::fs::read(&self.path).ok();
        let now = now.as_deref().and_then(|b| std::str::from_utf8(b).ok());
        if now.is_some_and(|now| self.is_newer(now)) {
            return Ok(());
        }
        let text = match now.zip(self.knows) {
            Some((now, knows)) => with_unknown(text, now, knows),
            None => Cow::Borrowed(text),
        };
        if now == Some(&*text) {
            return Ok(());
        }
        self.put(&text)
    }

    fn put(&self, text: &str) -> io::Result<()> {
        if let Some(dir) = self.path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)?;
        }
        crate::fs_util::write_atomic(&self.path, text.as_bytes())
    }

    fn logged(&self, done: io::Result<()>) -> io::Result<()> {
        done.inspect_err(|e| {
            // A save on every change of a setting repeats while the disk is full.
            if fail::limited(&format!("save {}", self.path.display())) {
                log::warn!("save {} failed: {} ({}): {}", self.what, fail::file_name(&self.path), self.path.display(), fail::describe(e));
            }
        })
    }
}

/// [`ConfigFile::read`] of the file `name` (until its store makes its own [`ConfigFile`]).
pub fn read(name: &str) -> Option<String> {
    ConfigFile::named(name, "config file").read().ok()
}

/// [`ConfigFile::save`] of the file `name` (until its store makes its own [`ConfigFile`]).
pub fn write(name: &str, text: &str) {
    write_to(&path(name), text);
}

/// [`ConfigFile::save`] of the file `f` (until its store makes its own [`ConfigFile`]).
pub fn write_to(f: &Path, text: &str) {
    ConfigFile::at(f, "config file").save(text);
}

/// [`ConfigFile::save_later`] of the file `f` (until its store makes its own [`ConfigFile`]).
pub fn write_later(f: PathBuf, text: String) {
    ConfigFile::at(f, "config file").save_later(text);
}

/// The files left as they are because a newer version wrote them.
fn newer_files() -> MutexGuard<'static, Vec<PathBuf>> {
    static NEWER: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
    NEWER.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The lines of `text` that `knows` says no to.
fn unknown(text: &str, knows: Knows) -> impl Iterator<Item = &str> {
    text.lines().filter(move |l| !l.trim().is_empty() && !knows(l))
}

/// `text` with the lines of `now` (what the file holds) its store does not
/// know, after its own. One that `text` has itself is not kept twice.
fn with_unknown<'a>(text: &'a str, now: &str, knows: Knows) -> Cow<'a, str> {
    let kept: Vec<&str> = unknown(now, knows).collect();
    if kept.is_empty() {
        return Cow::Borrowed(text);
    }
    let own: HashSet<&str> = text.lines().collect();
    let mut out = text.to_string();
    for line in kept.into_iter().filter(|l| !own.contains(l)) {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(line);
        out.push('\n');
    }
    Cow::Owned(out)
}

struct Write {
    file: ConfigFile,
    text: String,
}

impl Write {
    fn run(&self) {
        let _ = self.file.logged(self.file.write_over(&self.text));
    }
}

/// What [`ConfigFile::save_later`] was given and has not written yet.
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

fn give(new: Write) {
    let mut l = later();
    match l.waiting.iter().position(|w| w.file.path == new.file.path) {
        Some(i) => l.waiting[i] = new,
        None => l.waiting.push(new),
    }
    if !l.running {
        l.running = std::thread::Builder::new().name("config-writer".into()).spawn(write_waiting).is_ok();
        if !l.running {
            // No thread to be had: written here, not lost.
            for w in std::mem::take(&mut l.waiting) {
                w.run();
            }
        }
    }
    GIVEN.notify_one();
}

/// Returns once everything given to [`ConfigFile::save_later`] before was tried: for the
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
        let _ = std::panic::catch_unwind(|| next.run());
        l = later();
        l.writing = false;
        TRIED.notify_all();
    }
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

    fn later(f: &Path, text: impl Into<String>) {
        ConfigFile::at(f, "test").save_later(text.into());
    }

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
            later(&a, format!("a{i}"));
            later(&b, format!("b{i}"));
        }
        flush();
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "a19");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "b19");
    }

    #[test]
    fn a_text_the_file_holds_is_not_written_again() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("x.tsv");
        later(&f, "one");
        flush();
        // Marked with an old time: a write would give it a new one.
        let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        std::fs::File::options().write(true).open(&f).unwrap().set_modified(old).unwrap();
        let written_at = || std::fs::metadata(&f).unwrap().modified().unwrap();
        later(&f, "one");
        flush();
        assert_eq!(written_at(), old);
        later(&f, "two");
        flush();
        assert_ne!(written_at(), old);
        // Changed or deleted by someone else: the same text is written again.
        std::fs::write(&f, "other").unwrap();
        later(&f, "two");
        flush();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "two");
        std::fs::remove_file(&f).unwrap();
        later(&f, "two");
        flush();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "two");
    }

    #[test]
    fn a_newer_versions_file_is_read_and_not_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("x.json");
        let file = || ConfigFile::at(&f, "test").version(2);
        let held = || std::fs::read_to_string(&f).unwrap();
        assert_eq!(file().read(), Read::Absent);
        file().save_later(r#"{"version":2}"#.into());
        flush();
        assert_eq!((held().as_str(), file().left_to_newer()), (r#"{"version":2}"#, false));
        // A newer version writes it between two saves; the rest of it need not read here.
        let theirs = r#"{"version": 3, "wall": {"by": "id"}}"#;
        std::fs::write(&f, theirs).unwrap();
        file().save_later(r#"{"version":2,"a":1}"#.into());
        flush();
        assert_eq!((held().as_str(), file().left_to_newer()), (theirs, true));
        file().write(r#"{"version":2,"a":1}"#).unwrap();
        assert_eq!(held(), theirs, "nor by a write at once");
        assert_eq!(file().read(), Read::Held(theirs.to_string()));
        assert!(file().left_to_newer());
        // Gone, and read again: this version's to write.
        std::fs::remove_file(&f).unwrap();
        assert_eq!(file().read(), Read::Absent);
        assert!(!file().left_to_newer());
        file().write(r#"{"version":2}"#).unwrap();
        assert_eq!(held(), r#"{"version":2}"#);
    }

    #[test]
    fn a_file_is_absent_held_or_damaged_and_a_damaged_one_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        // (The folder is made by the first write.)
        let f = dir.path().join("cfg/x.json");
        let file = ConfigFile::at(&f, "test");
        assert_eq!(file.read_json::<Vec<u8>>(), Read::Absent);
        file.write_json(&vec![1u8, 2]).unwrap();
        assert_eq!(file.read_json::<Vec<u8>>(), Read::Held(vec![1, 2]));
        std::fs::write(&f, "[1").unwrap();
        assert!(matches!(file.read_json::<Vec<u8>>(), Read::Damaged(_)));
        assert!(file.read_json::<Vec<u8>>().unwrap_or_default().is_empty());
        file.save_json(&vec![3u8]).unwrap();
        assert_eq!(file.read_json::<Vec<u8>>(), Read::Held(vec![3]));
        assert_eq!(std::fs::read_to_string(dir.path().join("cfg/x.json.bad")).unwrap(), "[1");
    }

    /// `a` and `b` are the keys of this version.
    fn knows_a_b(line: &str) -> bool {
        matches!(line.split_once('\t'), Some(("a" | "b", _)))
    }

    #[test]
    fn a_line_not_understood_stays_after_the_stores_own_at_every_save() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("x.tsv");
        let held = || std::fs::read_to_string(&f).unwrap();
        let file = || ConfigFile::at(&f, "test").lines(knows_a_b);
        std::fs::write(&f, "# mine\nz\t1\na\t1\r\n\nnew\tx\nnew\ty").unwrap();
        file().save("a\t2\nb\t3\n");
        // In their order; two of one key are both kept; a blank line is no line.
        let kept = "# mine\nz\t1\nnew\tx\nnew\ty\n";
        assert_eq!(held(), format!("a\t2\nb\t3\n{kept}"));
        for i in 0..3 {
            // At once and on the writer thread the same; they do not come twice.
            file().save(&format!("a\t{i}\n"));
            assert_eq!(held(), format!("a\t{i}\n{kept}"));
            file().save_later(format!("b\t{i}\n"));
            flush();
            assert_eq!(held(), format!("b\t{i}\n{kept}"));
        }
        // Nothing of the store's own left: theirs stay.
        assert!(file().holds_unknown());
        file().save("");
        assert_eq!(held(), kept);
        // A line the store writes itself, though it does not know it, is there once.
        file().save("z\t1");
        assert_eq!(held(), "z\t1\n# mine\nnew\tx\nnew\ty\n");
    }

    #[test]
    fn a_kept_line_is_the_stores_once_a_version_knows_its_key() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("x.tsv");
        std::fs::write(&f, "a\t1\nc\told\n").unwrap();
        ConfigFile::at(&f, "test").lines(knows_a_b).save("a\t2\n");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "a\t2\nc\told\n");
        // The next version has `c`: written over, not beside.
        let newer = ConfigFile::at(&f, "test").lines(|l| knows_a_b(l) || l.starts_with("c\t"));
        assert!(!newer.holds_unknown());
        newer.save("a\t2\nc\tnew\n");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "a\t2\nc\tnew\n");
    }

    #[test]
    fn a_file_of_lines_that_does_not_read_is_kept_whole() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("x.tsv");
        std::fs::write(&f, b"a\t1\nnew\tcaf\xe9\n").unwrap();
        let file = ConfigFile::at(&f, "test").lines(knows_a_b);
        assert!(matches!(file.read(), Read::Damaged(_)));
        assert!(file.holds_unknown());
        file.save("a\t2\n");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "a\t2\n");
        assert_eq!(std::fs::read(dir.path().join("x.tsv.bad")).unwrap(), b"a\t1\nnew\tcaf\xe9\n");
        assert!(!file.holds_unknown());
    }

    #[test]
    fn a_failed_write_is_tried_again_with_the_same_text() {
        let dir = tempfile::tempdir().unwrap();
        // A file where the folder should be: the write fails.
        let folder = dir.path().join("cfg");
        std::fs::write(&folder, "in the way").unwrap();
        let f = folder.join("x.tsv");
        later(&f, "kept");
        flush();
        assert!(!f.exists());
        std::fs::remove_file(&folder).unwrap();
        later(&f, "kept");
        flush();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "kept");
    }
}
