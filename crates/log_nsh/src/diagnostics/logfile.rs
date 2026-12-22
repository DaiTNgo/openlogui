//! The app's own log on disk: a size-capped rolling file in the config
//! folder, `<config_dir>/logs/app.log`, the way nsh's desktop runners keep
//! theirs (`nsh_engine::logging`: same names and limits, same line format).
//!
//! One line per record, `<UTC time> <LEVEL> <target>: <message>`. Past
//! [`MAX_FILE_BYTES`] `app.log` becomes `app.1.log` (and `app.1.log`
//! `app.2.log`, ...); [`KEPT_FILES`] older files are kept. A file that
//! cannot be made or written is left alone and tried again after
//! [`RETRY_AFTER`]; the app carries on without it.
//!
//! [`open`] makes the file the process's and records its path with
//! `nsh_core::log_file::set`; [`write`] appends one line (used by the
//! logger in `logbuf` and by its panic hook). Nothing here touches the disk
//! until the first line is written.
//!
//! Lines carry names, paths and counts only, as everything logged does
//! (see `logbuf`).

use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError, TryLockError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The size past which the file rolls over to `app.1.log`.
pub const MAX_FILE_BYTES: u64 = 5 * 1024 * 1024;
/// How many rolled-over files are kept beside `app.log`.
pub const KEPT_FILES: usize = 3;
/// How long to wait before trying again a file that failed.
pub const RETRY_AFTER: Duration = Duration::from_secs(30);

const FILE_STEM: &str = "app";

/// The folder of the log files: `logs` in the app's config folder.
pub fn dir() -> PathBuf {
    log_core::files::picker::config_dir().join("logs")
}

static FILE: OnceLock<Mutex<RollingFile>> = OnceLock::new();

/// Makes `directory` the folder of the process's log file and records the
/// path for Help and diagnostics (`nsh_core::log_file`). The first call
/// holds. Does not touch the disk.
pub fn open(directory: PathBuf) {
    let file = RollingFile::new(directory);
    nsh_core::log_file::set(file.path());
    let _ = FILE.set(Mutex::new(file));
}

/// Appends one record's line. Does nothing before [`open`].
pub fn write(level: log::Level, target: &str, message: &str) {
    let Some(file) = FILE.get() else { return };
    let line = format!("{} {:<5} {target}: {message}\n", Timestamp(SystemTime::now()), level);
    file.lock().unwrap_or_else(PoisonError::into_inner).write(line.as_bytes(), Instant::now());
}

/// Appends a panic's line, waiting a little for the file (the panic may
/// come from a thread that is writing a line), never forever.
pub fn write_panic(text: &str) {
    let Some(file) = FILE.get() else { return };
    let line = format!("{} ERROR panic: {text}\n", Timestamp(SystemTime::now()));
    for _ in 0..100 {
        match file.try_lock() {
            Ok(mut f) => return f.write(line.as_bytes(), Instant::now()),
            Err(TryLockError::Poisoned(p)) => return p.into_inner().write(line.as_bytes(), Instant::now()),
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(1)),
        }
    }
}

/// `app.log` in a folder, rolled over past [`MAX_FILE_BYTES`].
struct RollingFile {
    dir: PathBuf,
    /// The open file and its size, opened on the first line.
    open: Option<(File, u64)>,
    /// When to try again after a failure.
    retry_at: Option<Instant>,
}

impl RollingFile {
    fn new(dir: PathBuf) -> Self {
        Self { dir, open: None, retry_at: None }
    }

    fn path(&self) -> PathBuf {
        self.dir.join(format!("{FILE_STEM}.log"))
    }

    fn older(&self, n: usize) -> PathBuf {
        self.dir.join(format!("{FILE_STEM}.{n}.log"))
    }

    fn write(&mut self, line: &[u8], now: Instant) {
        if self.retry_at.is_some_and(|at| now < at) {
            return;
        }
        self.retry_at = None;
        if self.try_write(line).is_err() {
            self.open = None;
            self.retry_at = Some(now + RETRY_AFTER);
        }
    }

    fn try_write(&mut self, line: &[u8]) -> std::io::Result<()> {
        if self.open.is_none() {
            self.open = Some(self.open_file()?);
        }
        let size = self.open.as_ref().map_or(0, |(_, s)| *s);
        if size > 0 && size + line.len() as u64 > MAX_FILE_BYTES {
            self.open = None;
            self.roll_over()?;
            self.open = Some(self.open_file()?);
        }
        let (file, size) = self.open.as_mut().expect("opened above");
        file.write_all(line)?;
        *size += line.len() as u64;
        Ok(())
    }

    fn open_file(&self) -> std::io::Result<(File, u64)> {
        std::fs::create_dir_all(&self.dir)?;
        let file = OpenOptions::new().create(true).append(true).open(self.path())?;
        let size = file.metadata()?.len();
        Ok((file, size))
    }

    /// `app.log` becomes `app.1.log`, `app.1.log` `app.2.log`, ...; the
    /// oldest is dropped.
    fn roll_over(&self) -> std::io::Result<()> {
        // Windows' rename does not replace a file.
        remove_if_present(&self.older(KEPT_FILES))?;
        for n in (1..KEPT_FILES).rev() {
            rename_if_present(&self.older(n), &self.older(n + 1))?;
        }
        rename_if_present(&self.path(), &self.older(1))
    }
}

fn remove_if_present(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn rename_if_present(from: &Path, to: &Path) -> std::io::Result<()> {
    match std::fs::rename(from, to) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// A time as RFC 3339 in UTC to the millisecond: `2026-11-12T08:30:05.123Z`.
struct Timestamp(SystemTime);

impl std::fmt::Display for Timestamp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let since = self.0.duration_since(UNIX_EPOCH).unwrap_or_default();
        let secs = since.as_secs();
        let (year, month, day) = civil_from_days((secs / 86_400) as i64);
        let of_day = secs % 86_400;
        write!(
            f,
            "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
            of_day / 3600,
            of_day / 60 % 60,
            of_day % 60,
            since.subsec_millis()
        )
    }
}

/// The proleptic Gregorian date of `days` since 1970-01-01 (Howard
/// Hinnant's `civil_from_days`).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("log-nsh-logfile-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn the_file_rolls_over_and_keeps_the_newest() {
        let dir = temp_dir("roll");
        let mut file = RollingFile::new(dir.clone());
        let line = vec![b'x'; (MAX_FILE_BYTES / 2) as usize];
        let now = Instant::now();
        // Two lines fill a file; each third starts the next one.
        for n in 0..(2 * (KEPT_FILES + 2)) {
            let mut line = line.clone();
            line[0] = b'0' + n as u8;
            file.write(&line, now);
        }
        for n in 1..=KEPT_FILES {
            let older = std::fs::metadata(dir.join(format!("app.{n}.log"))).unwrap();
            assert_eq!(older.len(), line.len() as u64 * 2);
        }
        assert!(!dir.join(format!("app.{}.log", KEPT_FILES + 1)).exists());
        let newest = std::fs::read(dir.join("app.log")).unwrap();
        assert_eq!(newest.len(), line.len() * 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_cannot_be_written_is_tried_again_later() {
        let dir = temp_dir("blocked");
        // A file where the folder should be.
        std::fs::write(&dir, b"").unwrap();
        let mut file = RollingFile::new(dir.join("logs"));
        let now = Instant::now();
        file.write(b"lost\n", now);
        assert_eq!(file.retry_at, Some(now + RETRY_AFTER));
        std::fs::remove_file(&dir).unwrap();
        file.write(b"waiting\n", now + RETRY_AFTER / 2);
        assert!(!dir.join("logs/app.log").exists());
        file.write(b"back\n", now + RETRY_AFTER);
        assert_eq!(std::fs::read_to_string(dir.join("logs/app.log")).unwrap(), "back\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn timestamps_are_utc() {
        let time = UNIX_EPOCH + Duration::from_millis(1_794_472_205_123);
        assert_eq!(Timestamp(time).to_string(), "2026-11-12T08:30:05.123Z");
        assert_eq!(Timestamp(UNIX_EPOCH).to_string(), "1970-01-01T00:00:00.000Z");
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    }
}
