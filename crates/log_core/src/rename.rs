//! Renaming a file or a folder that another program may hold for a moment,
//! which Windows refuses and the other systems do not.

use std::io;
use std::path::Path;
use std::time::Duration;

/// The waits between the tries of [`while_held`]: half a second in all, as a save may be on the UI thread.
const HELD_WAITS_MS: [u64; 5] = [20, 40, 80, 160, 200];

/// `std::fs::rename`, tried again on Windows while another program holds the
/// file, or one in the folder ([`while_held`]).
pub(crate) fn rename(from: &Path, to: &Path) -> io::Result<()> {
    while_held(|| std::fs::rename(from, to))
}

/// Runs `rename` as [`tries`] says for this system.
pub(crate) fn while_held(rename: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    tries(cfg!(windows), std::thread::sleep, rename)
}

/// Runs `rename`, and on Windows again after each of [`HELD_WAITS_MS`] while it
/// is refused as it is when an antivirus, the search indexer or a backup has
/// the file open for a moment. Any other error, and any on another OS, is
/// given at once.
fn tries(windows: bool, mut wait: impl FnMut(Duration), mut rename: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    for ms in HELD_WAITS_MS {
        match rename() {
            Err(e) if windows && is_held(&e) => wait(Duration::from_millis(ms)),
            done => return done,
        }
    }
    rename()
}

/// Windows' "access denied", "sharing violation" and "lock violation".
fn is_held(e: &io::Error) -> bool {
    matches!(e.raw_os_error(), Some(5 | 32 | 33))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Renames refused with `errors` in turn, then done: what came of it, the tries and the waits.
    fn refused(windows: bool, errors: &[i32]) -> (io::Result<()>, usize, usize) {
        let (mut runs, mut waits) = (0, 0);
        let done = tries(windows, |_| waits += 1, || {
            runs += 1;
            errors.get(runs - 1).map_or(Ok(()), |c| Err(io::Error::from_raw_os_error(*c)))
        });
        (done, runs, waits)
    }

    #[test]
    fn a_file_held_for_a_moment_is_renamed_on_windows() {
        let (done, runs, waits) = refused(true, &[5, 32]);
        assert!(done.is_ok());
        assert_eq!((runs, waits), (3, 2));
    }

    #[test]
    fn a_file_held_for_long_and_any_other_error_are_given() {
        let (done, runs, waits) = refused(true, &[32; 20]);
        assert_eq!(done.unwrap_err().raw_os_error(), Some(32));
        assert_eq!((runs, waits), (6, 5));
        let (done, runs, waits) = refused(true, &[2]);
        assert_eq!(done.unwrap_err().raw_os_error(), Some(2));
        assert_eq!((runs, waits), (1, 0));
    }

    #[test]
    fn other_systems_try_once() {
        let (done, runs, waits) = refused(false, &[5]);
        assert!(done.is_err());
        assert_eq!((runs, waits), (1, 0));
    }
}
