//! Config files that are there and did not read: not UTF-8, no permission, or not what the store
//! expects. The app goes on with the defaults; what the file holds must not be lost to the next
//! save. So the first write over such a file ([`crate::fs_util::write_atomic`] asks
//! [`keep_before_write`]) moves it to `<name>.bad` first, and when it cannot be moved the write
//! fails. Until then the file stays where it is, to be mended or read by a newer version.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// A config file that did not read, to tell the user about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Damaged {
    pub file: PathBuf,
    pub why: String,
}

struct State {
    /// The files whose last read failed.
    unread: Vec<PathBuf>,
    /// Those not told yet ([`take`]).
    untold: Vec<Damaged>,
}

static STATE: Mutex<State> = Mutex::new(State { unread: Vec::new(), untold: Vec::new() });

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The config file `path` is there and did not read. Told once until it reads again.
pub fn found(path: &Path, why: String) {
    let mut s = state();
    if !s.unread.iter().any(|p| p == path) {
        s.unread.push(path.to_path_buf());
        s.untold.push(Damaged { file: path.to_path_buf(), why });
    }
}

/// The config file `path` read, or is not there: it may be written over.
pub fn reads(path: &Path) {
    state().unread.retain(|p| p != path);
}

/// The damaged files found since the last call.
pub fn take() -> Vec<Damaged> {
    std::mem::take(&mut state().untold)
}

/// Before `path` is written: when its last read failed, it is set aside.
pub(crate) fn keep_before_write(path: &Path) -> io::Result<()> {
    // Held while it moves: a second writer waits, and does not move the new file.
    let mut s = state();
    if !s.unread.iter().any(|p| p == path) {
        return Ok(());
    }
    match set_aside(path) {
        Ok(_) => {}
        // Deleted since.
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(io::Error::new(e.kind(), format!("{} could not be read and could not be set aside: {e}", path.display()))),
    }
    s.unread.retain(|p| p != path);
    Ok(())
}

/// Moves `path` to `<name>.bad` beside it (`.bad2`, `.bad3`… when that is taken); where it is now.
pub fn set_aside(path: &Path) -> io::Result<PathBuf> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let to = (1..)
        .map(|n| path.with_file_name(if n == 1 { format!("{name}.bad") } else { format!("{name}.bad{n}") }))
        .find(|p| std::fs::symlink_metadata(p).is_err())
        .expect("a free name");
    crate::rename::rename(path, &to)?;
    log::warn!("set aside a config file that did not read: {} is now {}", path.display(), to.display());
    Ok(to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::config_file::{ConfigFile, Read};
    use crate::fs_util::write_atomic;

    fn numbers(p: &Path) -> Vec<u8> {
        ConfigFile::at(p, "test").read_json().unwrap_or_default()
    }

    fn read(p: &Path) -> String {
        std::fs::read_to_string(p).unwrap()
    }

    #[test]
    fn a_file_that_does_not_parse_is_kept_aside_by_the_next_write() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("x.json");
        for (n, bad) in [(1, "x.json.bad"), (2, "x.json.bad2")] {
            let text = format!("{{not json {n}");
            std::fs::write(&f, &text).unwrap();
            assert!(numbers(&f).is_empty());
            // Reading alone moves nothing.
            assert_eq!(read(&f), text);
            write_atomic(&f, b"[1]").unwrap();
            assert_eq!(read(&dir.path().join(bad)), text);
            // It is a good file now: written over as any other.
            write_atomic(&f, b"[2]").unwrap();
            assert_eq!(read(&f), "[2]");
        }
        assert_eq!(read(&dir.path().join("x.json.bad")), "{not json 1");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 3);
    }

    #[test]
    fn a_file_that_is_not_utf8_is_kept_too() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("x.tsv");
        std::fs::write(&f, b"caf\xe9").unwrap();
        assert!(matches!(ConfigFile::at(&f, "test").read(), Read::Damaged(_)));
        write_atomic(&f, b"new").unwrap();
        assert_eq!(std::fs::read(dir.path().join("x.tsv.bad")).unwrap(), b"caf\xe9");
    }

    #[test]
    fn a_file_mended_and_read_again_is_not_set_aside() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("x.json");
        std::fs::write(&f, "[1").unwrap();
        numbers(&f);
        std::fs::write(&f, "[1]").unwrap();
        assert_eq!(numbers(&f), [1]);
        write_atomic(&f, b"[2]").unwrap();
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn what_cannot_be_set_aside_is_not_written_over() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("x.json");
        std::fs::write(&f, "[1").unwrap();
        numbers(&f);
        let may = |mode| std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(mode)).unwrap();
        may(0o500);
        let failed = write_atomic(&f, b"[]");
        may(0o700);
        assert!(failed.is_err());
        assert_eq!(read(&f), "[1");
        // Still known as damaged: the next write that can keeps it.
        write_atomic(&f, b"[]").unwrap();
        assert_eq!(read(&dir.path().join("x.json.bad")), "[1");
    }

    #[test]
    fn a_damaged_file_is_told_once() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("told-once.json");
        std::fs::write(&f, "[1").unwrap();
        numbers(&f);
        numbers(&f);
        // (Other tests of this process may have found theirs.)
        assert_eq!(take().iter().filter(|d| d.file == f).count(), 1);
        numbers(&f);
        assert_eq!(take().iter().filter(|d| d.file == f).count(), 0);
    }
}
