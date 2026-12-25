//! Following: opening the sources of a Live Log Space and putting it in a tab.

use crate::kit::os_words::LOCAL_DEVICE;
use crate::kit::os_words::shown_device_here;
use crate::live::terminal;
use log_core::device::Follow;
use log_core::device;
use std::sync::Arc;
use std::sync::Mutex;
use super::cache::cached;
use super::held::LiveFile;
use super::held::LiveSpace;
use super::lifecycle::closed_live;
use super::lifecycle::command_name;
use super::lifecycle::keep_sources;
use super::lifecycle::own_format;
use super::lifecycle::source_of;
use super::order::kept_file_order;
use super::order::kept_row_order;
use super::pump::start;
use super::pump::tick_space;
use super::state::SPACES;
use super::state::is_live;
use super::state::limits;
use super::state::lock;
use crate::ws::*;

/// Follows `what` on the Device `device` in the Live Log Space `into`, or
/// in a new one called `name` (None: the Device's name, numbered if taken).
pub fn follow(w: Ws, device: &str, what: Vec<Follow>, into: Option<u64>, name: Option<String>) {
    follow_since(w, device, what, into, name, None);
}

/// As [`follow`], reading each file from its Starting Time `start` (a span
/// such as `1h`, or a time; None: its newest lines).
pub fn follow_since(w: Ws, device: &str, what: Vec<Follow>, into: Option<u64>, name: Option<String>, start: Option<String>) {
    let start = start.filter(|t| !t.trim().is_empty());
    follow_with(w, device, what.into_iter().map(|f| (f, start.clone())).collect(), into, name, true);
}

/// [`follow`], each file read from its Starting Time (None: its last
/// lines). `keep`: the Log Space keeps them in its sources, to follow them
/// again when it opens again; files a Live Glob brought are not kept so
/// (the glob keeps them, [`edit::keep_glob_files`]: it finds what matches
/// then, so a Gone file does not come back). The
/// space's id, if it follows something now. Files of [`LOCAL_DEVICE`] (no
/// Device of that name) are followed on this computer.
pub(crate) fn follow_with(w: Ws, device: &str, what: Vec<(Follow, Option<String>)>, into: Option<u64>, name: Option<String>, keep: bool) -> Option<u64> {
    if what.is_empty() {
        return None;
    }
    let window = limits(w).window;
    let Some(d) = w.dev.get(device) else {
        if device == LOCAL_DEVICE {
            return follow_open(w, LOCAL_DEVICE, what, into, name, Vec::new(), keep, move |f, _| local_source(f, window));
        }
        w.say(format!("No Device called {device}"));
        return None;
    };
    let on = d.name.clone();
    follow_open(w, &on, what, into, name, Vec::new(), keep, move |f, start| device::remote().need_follows(&d).and_then(|r| r.follow_from(&d, f, window, start, None)))
}

/// Follows files of this computer as they grow, in the Live Log Space `into`
/// (one that follows this computer) or a new one called `name`; `names` are
/// the files' names, in the order of `paths`.
pub fn follow_local(w: Ws, paths: Vec<std::path::PathBuf>, into: Option<u64>, name: Option<String>, names: Vec<String>) {
    let window = limits(w).window;
    let what = paths.iter().map(|p| (Follow::File(p.display().to_string()), None)).collect();
    follow_open(w, LOCAL_DEVICE, what, into, name, names, true, move |f, _| local_source(f, window));
}

/// A file of this computer followed as it grows, from about its last `window` lines.
pub(super) fn local_source(f: &Follow, window: usize) -> Result<log_core::live::SourceHandle, String> {
    use log_core::live::LineSource;
    match f {
        Follow::File(p) => Ok(log_core::live::LocalFileSource::new(p, tail_offset(std::path::Path::new(p), window)).spawn()),
        Follow::Command(_) | Follow::Logcat(_) | Follow::LastBoot(_) => Err(format!("{} runs no commands as a log", crate::kit::os_words::this_computer_here())),
        // Started by `terminal::make`, with its link.
        Follow::Terminal => Err("A Log Terminal is made with Terminal…".to_string()),
        Follow::Tab(_) | Follow::UrlPattern(_) => Err(format!("{} has no browser to read: tabs are read from a Device Browser", crate::kit::os_words::this_computer_here())),
    }
}

/// Where to start reading a local file so about its last `window` lines come
/// first: a guess by bytes, moved to the start of a line.
pub(super) fn tail_offset(path: &std::path::Path, window: usize) -> u64 {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(path) else { return 0 };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let from = len.saturating_sub(window as u64 * 160);
    if from == 0 {
        return 0;
    }
    let mut buf = vec![0u8; 64 * 1024];
    if f.seek(SeekFrom::Start(from)).is_err() {
        return 0;
    }
    let n = f.read(&mut buf).unwrap_or(0);
    match buf[..n].iter().position(|&b| b == b'\n') {
        Some(i) => from + i as u64 + 1,
        None => from,
    }
}

/// The Live Log Space that `what` joins: `into`, or a new one called `name`;
/// `names` are the files' names (in the order of `what`). `open` starts
/// reading one of them from its Starting Time. The space's id, if it
/// follows something now.
#[allow(clippy::too_many_arguments)]
pub(super) fn follow_open(
    w: Ws,
    device: &str,
    what: Vec<(Follow, Option<String>)>,
    into: Option<u64>,
    name: Option<String>,
    names: Vec<String>,
    keep: bool,
    open: impl Fn(&Follow, Option<&str>) -> Result<log_core::live::SourceHandle, String>,
) -> Option<u64> {
    if what.is_empty() {
        return None;
    }
    let lim = limits(w);
    let followed_terminal = what.iter().any(|(f, _)| *f == Follow::Terminal);
    let into = into.filter(|id| is_live(w, *id) || closed_live(w, *id));
    // A Live Log Space follows files on any Device, this computer's included
    // (multi-device-live-space): nothing says another Device's files cannot join it.
    let id = into.unwrap_or_else(|| {
        let id = w.next_id.get_untracked();
        crate::spaces::set_next_id(w, id + 1);
        id
    });
    let space_name = match into {
        Some(id) => crate::spaces::show::name_of(w, id).unwrap_or_default(),
        None => name.unwrap_or_else(|| crate::spaces::timeline::numbered(&shown_device_here(device), &crate::spaces::show::names_taken(w))),
    };
    let lib = crate::formats::library();
    let mut added = Vec::new();
    let mut followed = Vec::new();
    let mut failed = Vec::new();
    let mut names = names.into_iter();
    SPACES.with(|s| {
        let mut s = s.borrow_mut();
        // Its own Log Format as kept, when it opens again (ADR-0022).
        let (kept, kept_files) = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| (e.format.clone(), e.live_file_formats.clone())).unwrap_or_default());
        // Its Clock Offsets and "Giờ như trong file", as kept.
        let (kept_offsets, kept_raw) = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| (e.clock_offsets.clone(), e.raw_time)).unwrap_or_default());
        // Its Row Order, as kept.
        let kept_order = kept_row_order(w, id);
        let shared = s.entry(id).or_insert_with(|| {
            let mut ls = LiveSpace::new(space_name.clone(), lim);
            ls.format = kept;
            ls.source_formats = kept_files;
            ls.load_clock(kept_offsets, kept_raw);
            ls.load_order(kept_order);
            ls.set_listed(kept_file_order(w, id));
            Arc::new(Mutex::new(ls))
        });
        let mut guard = lock(shared);
        let ls = &mut *guard;
        // The names in use, each with the Device (as shown) its file is on: a
        // name taken by another Device's file gets this one's `file@Device`.
        let on = shown_device_here(device);
        let mut taken: Vec<(String, String)> = ls.files.iter().map(|x| (x.name.clone(), shown_device_here(&x.device))).collect();
        let mut joining = Vec::new();
        for (f, start) in what {
            let given = names.next().filter(|n| !n.trim().is_empty());
            let base = match &f {
                Follow::File(p) => p.rsplit(['/', '\\']).next().unwrap_or(p).to_string(),
                Follow::Command(c) => command_name(c),
                Follow::Tab(url) => log_core::device::browser_url::host_path(url),
                Follow::UrlPattern(p) => log_core::device::browser_url::pattern_text(p),
                Follow::Logcat(spec) => spec.name("").trim_start_matches(':').to_string(),
                Follow::LastBoot(spec) => spec.last_boot_name("").trim_start_matches(':').to_string(),
                Follow::Terminal => "Terminal".to_string(),
            };
            // A file already followed here is not followed twice.
            if ls.follows(device, &f) || joining.iter().any(|x: &LiveFile| x.what == f) {
                continue;
            }
            match open(&f, start.as_deref()) {
                Ok(handle) => {
                    let name = given.unwrap_or_else(|| log_core::live::sources::suggest_name(&base, &on, &taken));
                    let own = own_format(&lib, &f, &base);
                    let options = crate::formats::options_of(own.as_ref());
                    if keep {
                        followed.push(source_of(device, &f, start));
                    }
                    taken.push((name.clone(), on.clone()));
                    let mut file = LiveFile::new(name.clone(), device.to_string(), f.clone(), handle, options, lim.window).with_own(own);
                    if f == Follow::Terminal
                        && let Some(link) = terminal::take_link()
                    {
                        file = file.with_terminal(link);
                    }
                    joining.push(cached(file, id, lim.window));
                    added.push(name);
                }
                Err(e) => failed.push(format!("{base}: {e}")),
            }
        }
        ls.join(joining, keep);
        let empty = ls.files.is_empty();
        drop(guard);
        if empty {
            s.remove(&id);
        }
    });
    if !failed.is_empty() {
        log::warn!("follow live files failed: {} (Device {device}): {}", failed.len(), failed.join(", "));
        w.say(format!("Could not follow {}", failed.join(", ")));
    }
    if added.is_empty() {
        return is_live(w, id).then_some(id);
    }
    log::info!("opened Live Log Space {id} \"{space_name}\": following {} sources on {device}", added.len());
    // The Log Space keeps how to follow its files again.
    keep_sources(w, id, &space_name, followed);
    start(w);
    // The tab shows at once (its lines come with the next pump); not for
    // an agent's Agent Tab (`state::quietly`).
    tick_space(w, id, true);
    if let Some(sp) = crate::spaces::show::loaded_space_untracked(w, id).filter(|_| !crate::spaces::is_quiet()) {
        crate::spaces::show::activate(w, Some(sp));
        w.list.scroll_to_end(false);
        w.live.at_end.set(true);
        w.live.unseen.set(0);
    }
    // A Log Terminal says nothing: its panel opens, and that is the answer.
    if !followed_terminal {
        let into_text = if into.is_some() { space_name.clone() } else { format!("a new Live Log Space “{space_name}”") };
        w.say(format!("Following {} of {} in {into_text}", added.join(", "), shown_device_here(device)));
    }
    Some(id)
}
