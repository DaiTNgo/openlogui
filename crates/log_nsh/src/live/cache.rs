//! Remote Caches on disk: where they live, sweeping old runs, quitting.

use crate::kit::os_words::LOCAL_DEVICE;
use crate::live::terminal;
use log_core::device::Follow;
use super::held::LiveFile;
use super::state::SPACES;
use super::state::lock;

/// Where the Remote Caches of this run of the app are (decision 3):
/// `remote-cache/run-<pid>` in the cache folder. A second window of the same
/// process (each headless test app) has its own, `run-<pid>.<n>`, so two
/// never hold one cache.
pub fn cache_root() -> std::path::PathBuf {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    thread_local! {
        static RUN: u32 = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    let run = match RUN.with(|r| *r) {
        0 => format!("run-{}", std::process::id()),
        n => format!("run-{}.{n}", std::process::id()),
    };
    log_core::remote::cache::root_in(&crate::files::paths::cache_dir()).join(run)
}

/// The folder of the Remote Caches of the Live Log Space `id`.
pub fn space_cache_dir(id: u64) -> std::path::PathBuf {
    cache_root().join(id.to_string())
}

/// Removes every Remote Cache of the Live Log Space `id`, then its folder.
/// One that is still open (held by its lock) stays.
pub(super) fn remove_space_caches(id: u64) {
    remove_caches_in(&space_cache_dir(id));
}

/// Removes every Remote Cache folder in `dir` (a Live Log Space's), then
/// `dir` when it is left empty.
pub(super) fn remove_caches_in(dir: &std::path::Path) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = entry.path();
        if p.is_dir()
            && let Err(e) = log_core::remote::cache::remove(&p)
        {
            log::warn!("Remote Cache not removed: {} ({e})", p.display());
        }
    }
    let _ = std::fs::remove_dir(dir);
}

/// At start, before a tab is read: the Remote Caches of earlier runs of the
/// app (one that crashed leaves them) go; a cache another running app holds
/// stays (decision 3). Returns how many runs' folders went.
pub fn sweep_old_runs() -> usize {
    let root = log_core::remote::cache::root_in(&crate::files::paths::cache_dir());
    let pid = std::process::id();
    let (ours, ours_more) = (format!("run-{pid}"), format!("run-{pid}."));
    let mut gone = 0;
    for run in std::fs::read_dir(&root).into_iter().flatten().flatten() {
        let name = run.file_name().to_string_lossy().to_string();
        if !name.starts_with("run-") || name == ours || name.starts_with(&ours_more) || !run.path().is_dir() {
            continue;
        }
        for space in std::fs::read_dir(run.path()).into_iter().flatten().flatten() {
            remove_caches_in(&space.path());
        }
        if std::fs::remove_dir(run.path()).is_ok() {
            gone += 1;
        }
    }
    if gone > 0 {
        log::info!("removed the Remote Caches of {gone} earlier runs");
    }
    gone
}

/// The links of every Log Terminal read now (quitting stops them all).
pub(crate) fn all_terminal_links() -> Vec<log_core::terminal::TerminalLink> {
    SPACES.with(|s| s.borrow().values().flat_map(|ls| lock(ls).files.iter().filter_map(|f| f.terminal.clone()).collect::<Vec<_>>()).collect())
}

/// The app quits: every Remote Cache of this run closes and goes.
pub fn quit_caches() {
    // The shells and what they run end first, at once and without a question.
    terminal::quit();
    SPACES.with(|s| {
        for ls in s.borrow().values() {
            lock(ls).files.clear();
        }
    });
    let root = cache_root();
    for space in std::fs::read_dir(&root).into_iter().flatten().flatten() {
        remove_caches_in(&space.path());
    }
    let _ = std::fs::remove_dir(&root);
}

/// `f` keeps its lines on disk in a Remote Cache of the Live Log Space `id`
/// when it is a Remote File or a Remote Command (decision 3): a segment every
/// tenth of the Live Window. Any other file keeps them in memory.
pub(crate) fn cached(f: LiveFile, id: u64, window: usize) -> LiveFile {
    use log_core::remote::cache::{CacheTarget, dir_for};
    if f.device == LOCAL_DEVICE && f.what != Follow::Terminal {
        return f;
    }
    let target = match &f.what {
        Follow::File(p) => CacheTarget::File { path: format!("{}\0{p}", f.device) },
        Follow::Command(c) => CacheTarget::Command { command: format!("{}\0${c}", f.device) },
        // The lines of a Log Terminal stay on disk for this run of the app only, as every Remote Cache does.
        Follow::Terminal => CacheTarget::Command { command: format!("{}\0$terminal", f.device) },
        _ => return f,
    };
    let server = id.to_string();
    let dir = dir_for(&cache_root(), &server, &target);
    f.with_cache(&dir, target, &server, window / 10)
}
