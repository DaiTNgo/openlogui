//! Saving a file whole or not at all. The bytes go to a temporary file in
//! the same folder, are flushed to disk, and the temporary file is then
//! renamed over the real one: a crash, a failed write or a second process
//! writing at the same time never leaves a half-written file behind, only
//! the old one or the new one.
//!
//! Also where the OS keeps the user's things: the home folder, the user's
//! name and the app's data folder. And what the OS says of a file and a disk:
//! which file it is ([`FileId`]), whether it still has a name, the free bytes.

use std::collections::HashSet;
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// What a temporary file's name ends with, so a folder's owner can tell one
/// left behind by a crash (`<name>.<random>.part`) from its own files.
pub(crate) const TEMP_SUFFIX: &str = ".part";

/// Whether `name` is a temporary file [`write_atomic`] left behind.
pub fn is_temp_name(name: &str) -> bool {
    name.ends_with(TEMP_SUFFIX)
}

/// Replace the file at `path` with `bytes`, whole. The folder must exist. A
/// config file whose last read failed is kept beside it first ([`crate::damaged`]).
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    crate::damaged::keep_before_write(path)?;
    write_atomic_with(path, |out| out.write_all(bytes))
}

/// Replace the file at `path` with what `write` writes, whole. When `write`
/// or the save fails, the old file is left as it was and the temporary file
/// is removed. The folder must exist.
pub(crate) fn write_atomic_with<E: From<io::Error>>(
    path: &Path,
    write: impl FnOnce(&mut dyn Write) -> Result<(), E>,
) -> Result<(), E> {
    write_whole(path, true, write)
}

/// Like [`write_atomic_with`], without flushing the bytes to disk before
/// the rename: for a copy that can be read again (a file read from a
/// Device). `path` still holds the old file or the whole new one, never a
/// part, and a failed write leaves nothing behind; only a power cut right
/// after the rename can leave the new file short.
pub fn write_whole_with<E: From<io::Error>>(
    path: &Path,
    write: impl FnOnce(&mut dyn Write) -> Result<(), E>,
) -> Result<(), E> {
    write_whole(path, false, write)
}

fn write_whole<E: From<io::Error>>(
    path: &Path,
    sync: bool,
    write: impl FnOnce(&mut dyn Write) -> Result<(), E>,
) -> Result<(), E> {
    let dir = match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // A random part in the name, so two writers never share a temporary file.
    let mut temp = tempfile::Builder::new()
        .prefix(&format!("{name}."))
        .suffix(TEMP_SUFFIX)
        .tempfile_in(dir)?;
    {
        let mut out = io::BufWriter::new(temp.as_file_mut());
        write(&mut out)?;
        out.flush()?;
    }
    if sync {
        temp.as_file().sync_all()?;
    }
    let mut held = Some(temp);
    crate::rename::while_held(|| match held.take().expect("put back by a refusal").persist(path) {
        Ok(_) => Ok(()),
        Err(e) => {
            held = Some(e.file);
            Err(e.error)
        }
    })?;
    Ok(())
}

/// Clear a folder the app owns of what it no longer uses: every file below
/// `root` that is not in `keep` and was last written before `before` goes,
/// then the folders left empty (never `root`). A file written since
/// `before` stays, so what is being written while this runs is not taken.
/// Only what is found below `root` is removed: a path in `keep` is compared,
/// never followed, and a link is removed, not what it points to. How many
/// files went.
pub fn remove_unkept(root: &Path, keep: &HashSet<PathBuf>, before: SystemTime) -> usize {
    let Ok(entries) = std::fs::read_dir(root) else { return 0 };
    let mut removed = 0;
    for path in entries.flatten().map(|e| e.path()) {
        // Not followed: a link to a folder is a file here.
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        let old = meta.modified().is_ok_and(|at| at < before);
        if meta.is_dir() {
            removed += remove_unkept(&path, keep, before);
            if old {
                // Only an empty folder goes.
                let _ = std::fs::remove_dir(&path);
            }
        } else if old && !keep.contains(&path) && (std::fs::remove_file(&path).is_ok() || std::fs::remove_dir(&path).is_ok()) {
            removed += 1;
        }
    }
    removed
}

/// The user's home directory: `$HOME`, or `%USERPROFILE%` on Windows.
pub fn home_dir() -> Option<std::path::PathBuf> {
    home_dir_from(&|key| std::env::var_os(key), cfg!(windows))
}

/// The local user name: `$USER`, or `%USERNAME%` on Windows.
pub fn user_name() -> Option<String> {
    user_name_from(&|key| std::env::var_os(key), cfg!(windows))
}

fn home_dir_from(get: &dyn Fn(&str) -> Option<std::ffi::OsString>, windows: bool) -> Option<std::path::PathBuf> {
    get("HOME")
        .or_else(|| if windows { get("USERPROFILE") } else { None })
        .map(std::path::PathBuf::from)
}

fn user_name_from(get: &dyn Fn(&str) -> Option<std::ffi::OsString>, windows: bool) -> Option<String> {
    get("USER")
        .or_else(|| if windows { get("USERNAME") } else { None })
        .map(|name| name.to_string_lossy().into_owned())
}

/// Identity of a file: its inode on Unix; on Windows its volume serial number
/// and file index (the creation time is no identity there: a file created
/// within ~15 s of another's rename inherits its creation time).
pub(crate) type FileId = u128;

#[cfg(unix)]
pub(crate) fn id_of_open(_file: &File, meta: &std::fs::Metadata) -> Option<FileId> {
    Some(std::os::unix::fs::MetadataExt::ino(meta) as FileId)
}

/// The identity of whatever `path` names now; `None` when that cannot be told.
#[cfg(unix)]
pub(crate) fn id_of_path(_path: &Path, meta: &std::fs::Metadata) -> Option<FileId> {
    Some(std::os::unix::fs::MetadataExt::ino(meta) as FileId)
}

#[cfg(windows)]
pub(crate) fn id_of_open(file: &File, _meta: &std::fs::Metadata) -> Option<FileId> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    };
    // SAFETY: the handle is valid for the life of `file`; the struct is plain data.
    unsafe {
        let mut info: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed();
        if GetFileInformationByHandle(file.as_raw_handle() as _, &mut info) == 0 {
            return None;
        }
        Some(
            (FileId::from(info.dwVolumeSerialNumber) << 64)
                | (FileId::from(info.nFileIndexHigh) << 32)
                | FileId::from(info.nFileIndexLow),
        )
    }
}

/// std opens files with full sharing on Windows, so this does not block a rename.
#[cfg(windows)]
pub(crate) fn id_of_path(path: &Path, meta: &std::fs::Metadata) -> Option<FileId> {
    let file = File::open(path).ok()?;
    id_of_open(&file, meta)
}

/// Whether the file at the path is another file than the one open. Only two
/// known, different identities say so: an unreadable identity is unknown,
/// and unknown never equals (or differs from) anything, so no false rotation
/// is reported. The size checks still catch a truncation or a swap that
/// shrinks the file.
pub(crate) fn is_rotated(open: Option<FileId>, at_path: Option<FileId>) -> bool {
    matches!((open, at_path), (Some(a), Some(b)) if a != b)
}

/// Whether the open file has no name left on disk (`fstat` says no link):
/// it was deleted or written over by a rename, not renamed itself.
#[cfg(unix)]
pub(crate) fn is_unlinked(file: &File) -> bool {
    file.metadata().is_ok_and(|m| std::os::unix::fs::MetadataExt::nlink(&m) == 0)
}

/// Windows tells no link count through std: the handle's standard info does.
/// A file deleted while open is delete-pending (it keeps its name until the
/// last handle closes) unless POSIX delete semantics removed the name at
/// once (no link left): either way it has no name to come back to.
#[cfg(windows)]
pub(crate) fn is_unlinked(file: &File) -> bool {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        FileStandardInfo, GetFileInformationByHandleEx, FILE_STANDARD_INFO,
    };
    // SAFETY: the handle is valid for the life of `file`; the struct is plain
    // data, and the size given is its own.
    unsafe {
        let mut info: FILE_STANDARD_INFO = std::mem::zeroed();
        let ok = GetFileInformationByHandleEx(
            file.as_raw_handle() as _,
            FileStandardInfo,
            (&mut info as *mut FILE_STANDARD_INFO).cast(),
            std::mem::size_of::<FILE_STANDARD_INFO>() as u32,
        );
        ok != 0 && (info.DeletePending != 0 || info.NumberOfLinks == 0)
    }
}

/// Free bytes on the disk that holds `dir`, when the system can tell: the
/// bytes available to this user. `None` when the call fails, so the caller
/// never refuses on a guess.
pub fn free_bytes(dir: &Path) -> Option<u64> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let c = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
        // SAFETY: an all-zero `statvfs` is a valid value of the plain C struct.
        let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
        // SAFETY: `c` is NUL-terminated and `st` is valid for writes; both
        // outlive the call.
        if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 {
            return None;
        }
        #[allow(clippy::unnecessary_cast)] // the field widths differ by platform
        Some((st.f_bavail as u64).saturating_mul(st.f_frsize as u64))
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let mut free_to_caller = 0u64;
        // SAFETY: `wide` is NUL-terminated and outlives the call; the
        // out-pointers are valid (or null, which the API allows) for its duration.
        let ok = unsafe {
            GetDiskFreeSpaceExW(wide.as_ptr(), &mut free_to_caller, std::ptr::null_mut(), std::ptr::null_mut())
        };
        (ok != 0).then_some(free_to_caller)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = dir;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<std::ffi::OsString> + 'a {
        move |key| pairs.iter().find(|(k, _)| *k == key).map(|(_, v)| std::ffi::OsString::from(v))
    }

    #[test]
    fn windows_home_and_user_come_from_userprofile_and_username() {
        let env = lookup(&[("USERPROFILE", r"C:\Users\me"), ("USERNAME", "me")]);
        assert_eq!(home_dir_from(&env, true), Some(std::path::PathBuf::from(r"C:\Users\me")));
        assert_eq!(user_name_from(&env, true), Some("me".to_string()));
    }

    #[test]
    fn unix_home_and_user_ignore_windows_variables_and_prefer_home_user() {
        let windows_only = lookup(&[("USERPROFILE", r"C:\Users\me"), ("USERNAME", "me")]);
        assert_eq!(home_dir_from(&windows_only, false), None);
        assert_eq!(user_name_from(&windows_only, false), None);
        let both = lookup(&[("HOME", "/home/me"), ("USER", "me"), ("USERPROFILE", "x"), ("USERNAME", "y")]);
        assert_eq!(home_dir_from(&both, true), Some(std::path::PathBuf::from("/home/me")));
        assert_eq!(user_name_from(&both, true), Some("me".to_string()));
    }

    fn later() -> SystemTime {
        SystemTime::now() + std::time::Duration::from_secs(60)
    }

    #[test]
    fn what_is_not_kept_goes_with_the_folders_it_leaves_empty() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("own");
        let kept = root.join("a/b/kept.log");
        let gone = root.join("a/c/gone.log");
        let part = root.join("a/b/kept.log.x1.part");
        for f in [&kept, &gone, &part] {
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, "x").unwrap();
        }
        let keep = HashSet::from([kept.clone()]);
        assert_eq!(remove_unkept(&root, &keep, later()), 2);
        assert!(kept.exists() && !gone.exists() && !part.exists());
        assert!(!root.join("a/c").exists(), "an empty folder goes");
        assert_eq!(remove_unkept(&root, &HashSet::new(), later()), 1);
        assert!(root.exists() && !root.join("a").exists(), "the folder itself stays");
    }

    #[test]
    fn a_file_written_since_stays() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("own");
        let new = root.join("a/new.log.x1.part");
        std::fs::create_dir_all(new.parent().unwrap()).unwrap();
        std::fs::write(&new, "x").unwrap();
        let earlier = SystemTime::now() - std::time::Duration::from_secs(60);
        assert_eq!(remove_unkept(&root, &HashSet::new(), earlier), 0);
        assert!(new.exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_out_of_the_folder_is_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("own");
        let outside = dir.path().join("mine");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("mine.log"), "x").unwrap();
        std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();
        assert_eq!(remove_unkept(&root, &HashSet::new(), later()), 1);
        assert!(outside.join("mine.log").exists() && !root.join("link").exists());
    }

    fn temps(dir: &Path) -> Vec<String> {
        std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| is_temp_name(n))
            .collect()
    }

    #[test]
    fn replaces_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        write_atomic(&path, b"old").unwrap();
        write_atomic(&path, b"new").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"new");
        assert!(temps(dir.path()).is_empty());
    }

    #[test]
    fn old_file_survives_a_write_that_fails_midway() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        std::fs::write(&path, b"old and whole").unwrap();
        let failed = write_atomic_with(&path, |out| {
            out.write_all(b"half of the new")?;
            Err(io::Error::other("cut off"))
        });
        assert!(failed.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"old and whole");
        assert!(temps(dir.path()).is_empty(), "the temporary file is removed");
    }

    #[test]
    fn without_a_sync_the_path_never_holds_a_part_either() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        // No file yet: none while it is written, none when the write fails.
        let failed = write_whole_with(&path, |out| {
            out.write_all(b"half")?;
            out.flush()?;
            assert!(!path.exists(), "nothing at the path while it is written");
            Err(io::Error::other("connection lost"))
        });
        assert!(failed.is_err() && !path.exists());
        assert!(temps(dir.path()).is_empty(), "the temporary file is removed");
        // Whole: there. Over it, a write that fails leaves it as it was.
        write_whole_with(&path, |out| out.write_all(b"old and whole")).unwrap();
        let failed = write_whole_with(&path, |out| {
            out.write_all(b"half of the new")?;
            out.flush()?;
            assert_eq!(std::fs::read(&path).unwrap(), b"old and whole");
            Err(io::Error::other("connection lost"))
        });
        assert!(failed.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"old and whole");
        write_whole_with(&path, |out| out.write_all(b"new")).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"new");
        assert!(temps(dir.path()).is_empty());
    }

    #[test]
    fn concurrent_writers_do_not_share_a_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        let barrier = std::sync::Barrier::new(8);
        let names = std::sync::Mutex::new(std::collections::HashSet::new());
        std::thread::scope(|s| {
            for i in 0..8u8 {
                let (path, barrier, names, dir) = (&path, &barrier, &names, dir.path());
                s.spawn(move || {
                    write_atomic_with(path, |out| {
                        // Every writer's temporary file exists at once here.
                        barrier.wait();
                        names.lock().unwrap().extend(temps(dir));
                        barrier.wait();
                        out.write_all(&[b'a' + i; 1000])
                    })
                    .unwrap();
                });
            }
        });
        assert_eq!(names.lock().unwrap().len(), 8, "eight writers, eight temporary files");
        let saved = std::fs::read(&path).unwrap();
        assert_eq!(saved.len(), 1000);
        assert!(saved.iter().all(|&b| b == saved[0]), "one writer's bytes, whole");
        assert!(temps(dir.path()).is_empty());
    }

    #[test]
    fn the_disk_of_a_folder_has_some_free_space() {
        let dir = tempfile::tempdir().unwrap();
        let free = free_bytes(dir.path());
        if cfg!(any(unix, windows)) {
            assert!(free.expect("free space is readable here") > 0);
        }
    }

    #[test]
    fn a_folder_that_is_not_there_has_no_known_free_space() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(free_bytes(&dir.path().join("missing").join("deeper")), None);
    }

    #[test]
    fn two_different_known_identities_are_a_rotation() {
        assert!(is_rotated(Some(1), Some(2)));
        assert!(!is_rotated(Some(7), Some(7)));
    }

    #[test]
    fn an_unknown_identity_is_never_a_rotation_nor_equal_to_another_unknown() {
        assert!(!is_rotated(None, None));
        assert!(!is_rotated(None, Some(3)));
        assert!(!is_rotated(Some(3), None));
    }

    /// Renamed away: the open file keeps a name. Deleted: it has none. The
    /// same answer on every platform (Windows: delete-pending or no link).
    #[test]
    fn unlinked_only_when_the_open_file_lost_its_name() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        std::fs::write(&path, "a\n").unwrap();
        let file = File::open(&path).unwrap();
        assert!(!is_unlinked(&file));
        let moved = dir.path().join("app.log.1");
        std::fs::rename(&path, &moved).unwrap();
        assert!(!is_unlinked(&file), "renamed away is not unlinked");
        std::fs::remove_file(&moved).unwrap();
        assert!(is_unlinked(&file), "deleted while open is unlinked");
    }
}
