//! Life of a Live Log Space: keeping its sources, reopening, stopping, letting go, sleeping and waking.

use crate::live::browser;
use crate::live::call;
use crate::live::new_lines;
use crate::live::picker;
use crate::live::terminal;
use crate::live::watch;
use crate::spaces::entry::SourceSpec;
use crate::spaces::entry::SpaceEntry;
use crate::spaces::entry::SpaceKind;
use crate::spaces::entry::ViewState;
use log_core::device::Follow;
use log_core::device;
use super::anchors::anchor_bookmarks;
use super::anchors::follow_bookmarks;
use super::cache::remove_space_caches;
use super::follow::follow_with;
use super::pump::start;
use super::pump::tick_space;
use super::state::SLEEPING_MARKS;
use super::state::SPACES;
use super::state::STOPS;
use super::state::flags;
use super::state::limits;
use super::state::lock;
use super::state::read_space;
use super::state::shared;
use crate::ws::*;
use nsh_core::prelude::*;

/// A Live Log Space no tab reads now: Follow into it follows again under its id.
pub(super) fn closed_live(w: Ws, id: u64) -> bool {
    w.spaces.with_untracked(|v| v.iter().any(|e| e.id == id && e.kind == SpaceKind::Live && e.loaded.is_none()))
}

/// How a file followed on `device` (from `start`) is followed again.
pub(super) fn source_of(device: &str, f: &Follow, start: Option<String>) -> SourceSpec {
    match f {
        Follow::File(p) => SourceSpec::RemoteFile { device: device.to_string(), path: p.clone(), starting_time: start },
        Follow::Command(c) => SourceSpec::RemoteCommand { device: device.to_string(), command: c.clone() },
        Follow::Tab(url) => SourceSpec::BrowserTab { device: device.to_string(), url: url.clone(), last_url: url.clone() },
        Follow::UrlPattern(p) => SourceSpec::UrlPattern { device: device.to_string(), pattern: p.clone() },
        // Never kept (followed with `keep` off): the Logcat it was made from, were it asked.
        Follow::Logcat(spec) | Follow::LastBoot(spec) => SourceSpec::Logcat { device: device.to_string(), buffers: spec.buffers.clone(), packages: spec.apps(), advanced: spec.advanced.clone() },
        Follow::Terminal => SourceSpec::Terminal { pins: Default::default(), folder: None },
    }
}

/// Whether the source `s` follows `f` on `device` (whatever its Starting Time).
pub(super) fn is_source_of(s: &SourceSpec, device: &str, f: &Follow) -> bool {
    match (s, f) {
        (SourceSpec::RemoteFile { device: d, path, .. }, Follow::File(p)) => d == device && path == p,
        (SourceSpec::RemoteCommand { device: d, command }, Follow::Command(c)) => d == device && command == c,
        (SourceSpec::BrowserTab { device: d, url, .. }, Follow::Tab(u)) => d == device && url == u,
        (SourceSpec::UrlPattern { device: d, pattern }, Follow::UrlPattern(p)) => d == device && pattern == p,
        (SourceSpec::Logcat { device: d, buffers, packages, advanced }, Follow::Logcat(spec)) => d == device && *buffers == spec.buffers && *packages == spec.apps() && *advanced == spec.advanced,
        (SourceSpec::Terminal { .. }, Follow::Terminal) => true,
        _ => false,
    }
}

/// Adds `sources` to the Live Log Space `id` (made, called `name`, if there is none).
pub fn keep_sources(w: Ws, id: u64, name: &str, sources: Vec<SourceSpec>) {
    let fresh = ViewState::for_new(w);
    crate::spaces::update_entries(w, |v| {
        let at = match v.iter().position(|e| e.id == id) {
            Some(i) => i,
            None => {
                // Read later: its Highlights start on the ★ of the format it reads with then.
                crate::spaces::fresh::mark_fresh(id);
                v.push(SpaceEntry::new(id, name.to_string(), SpaceKind::Live, fresh));
                v.len() - 1
            }
        };
        for s in sources {
            // Followed by the user's choice again: its Live Glob may bring it again.
            v[at].taken_out.retain(|(d, p)| match &s {
                SourceSpec::RemoteFile { device, path, .. } => d != device || p != path,
                SourceSpec::LiveGlob { device, dir, pattern, .. } => d != device || !super::edit::matches(dir, pattern, p),
                _ => true,
            });
            if !v[at].sources.iter().any(|k| k.same_as(&s)) {
                v[at].sources.push(s);
            }
        }
    });
}

/// Opens again a Live Log Space no tab reads (closed, or not read yet since
/// the app started), from its sources alone: each Remote File is followed
/// again on its Device (connecting it) from its Starting Time, each Remote
/// Command runs again, and each Live Glob reads the files that match now
/// (watching for new ones unless it is stopped; a stopped one reads only
/// the files it had that are still there). A Device that cannot be reached
/// shows as any lost connection does, with Retry.
///
/// Run by an agent, each of its Devices must let agents use it, whatever
/// Command leads here; else nothing opens, and the status bar (and so the
/// Command's answer) says why. Whether it opened.
pub fn reopen(w: Ws, id: u64) -> bool {
    if let Err(why) = agent_may_reopen(w, id) {
        let name = crate::spaces::show::name_of(w, id).unwrap_or_default();
        log::info!("Live Log Space {id} not opened again for an agent: {why}");
        w.say(format!("{name} is not opened: {why}"));
        return false;
    }
    // A Dormant one that kept its lines shows them at once and reads on.
    wake_space(w, id);
    let Some((name, sources)) = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| (e.name.clone(), e.sources.clone()))) else { return false };
    let mut by_device: Vec<(String, Vec<(Follow, Option<String>)>)> = Vec::new();
    let mut globs = Vec::new();
    let mut browsers: Vec<SourceSpec> = Vec::new();
    let mut terminals: Vec<Option<String>> = Vec::new();
    for s in sources {
        let (device, what) = match s {
            SourceSpec::RemoteFile { device, path, starting_time } => (device, (Follow::File(path), starting_time)),
            SourceSpec::RemoteCommand { device, command } => (device, (Follow::Command(command), None)),
            SourceSpec::Logcat { device, buffers, packages, advanced } => (device, (Follow::Logcat(log_core::device::LogcatSpec { buffers, packages, advanced }), None)),
            SourceSpec::LiveGlob { device, dir, pattern, stopped, files } => {
                globs.push((device, dir, pattern, stopped, files));
                continue;
            }
            // Browser Console sources: a tab or a URL Pattern of a Browser Device.
            b @ (SourceSpec::BrowserTab { .. } | SourceSpec::UrlPattern { .. }) => {
                browsers.push(b);
                continue;
            }
            // A Log Terminal: its shell does not start by itself (D11).
            SourceSpec::Terminal { folder, .. } => {
                terminals.push(folder);
                continue;
            }
            _ => continue,
        };
        match by_device.iter_mut().find(|(d, _)| *d == device) {
            Some((_, v)) => v.push(what),
            None => by_device.push((device, vec![what])),
        }
    }
    if by_device.is_empty() && globs.is_empty() && browsers.is_empty() && terminals.is_empty() {
        w.say(format!("Could not open {name}: it follows nothing"));
        return false;
    }
    for folder in terminals {
        terminal::reopen(w, id, folder);
    }
    for (device, what) in by_device {
        follow_with(w, &device, what, Some(id), None, false);
    }
    for (device, dir, pattern, stopped, files) in globs {
        picker::reopen_glob(w, id, device, dir, pattern, stopped, files);
    }
    if !browsers.is_empty()
        && let Err(e) = browser::start_sources(w, id, &browsers)
    {
        log::warn!("Browser Console sources not started in Live Log Space {id}: {e}");
        w.say(e);
    }
    true
}

/// Whether what runs now may open the Live Log Space `id` again: an agent
/// needs Allow devices and the box of each Device it connects to; the user
/// needs nothing.
pub(crate) fn agent_may_reopen(w: Ws, id: u64) -> Result<(), String> {
    if crate::ws::agent_acts() {
        for d in reopen_devices(w, id) {
            crate::devices::cmds::agent_gate(w, Some(d.as_str()))?;
        }
    }
    Ok(())
}

/// The Live Log Space `id` stops reading (its last tab closed, or it was
/// removed): its sources close, the lines it held (its Remote Cache) go, its
/// Live Globs stop watching, and the connection to each of its Devices ends
/// unless something else still uses it. Opened again, it follows again
/// from its sources ([`reopen`]).
pub fn stop(w: Ws, id: u64) {
    crate::diagnostics::activity::record("live-stop", "a Live Log Space stopped reading".to_string());
    terminal::end(w, id);
    terminal::forget(id);
    end_shells(w, id);
    let mut left = let_go_lines(w, id);
    // A Dormant one held nothing: its Devices are those it follows on.
    left.extend(sources_devices(w, id));
    watch::forget(w, id);
    new_lines::seen(w, id);
    // The connection to a Device nothing reads any more ends.
    left.sort();
    left.dedup();
    for d in left {
        crate::live::release_device(w, &d);
    }
}

/// The Live Log Space `id` becomes a Dormant Tab (past the Warm Tab Budget,
/// `crate::live::warm`): its sources close, the lines it held go (its Bookmarks
/// keep them as no longer held) and its Live Globs stop watching, but the
/// connection to its Device stays while a tab of the user's of it is open.
/// Its Agent Tabs alone do not keep it (live-tab-watch decision 6): their
/// next call connects again ([`uses_device`]). Chosen again, it follows
/// again from its sources ([`reopen`]).
pub fn let_go(w: Ws, id: u64) {
    crate::diagnostics::activity::record("live-dormant", "a Live Log Space went Dormant".to_string());
    // A Log Terminal's shell ends; its lines stay in its Remote Cache and its folder in the Log Space.
    terminal::end(w, id);
    end_shells(w, id);
    let mut left = match sleep_space(w, id) {
        Some(devices) => devices,
        None => let_go_lines(w, id),
    };
    left.extend(sources_devices(w, id));
    watch::forget(w, id);
    left.sort();
    left.dedup();
    for d in left {
        crate::live::release_device(w, &d);
    }
}

/// The Live Log Space `id` goes Dormant keeping its lines in its Remote
/// Caches (decisions 4 and 7): its sources close, its Line Indexes and build
/// go, its Bookmarks are kept anchored to their lines, and its Live Globs
/// stop watching. None when it cannot (a file keeps its text in memory, see
/// [`LiveSpace::can_sleep`]): its lines go instead. The Devices it read from.
pub(super) fn sleep_space(w: Ws, id: u64) -> Option<Vec<String>> {
    let ls = shared(id)?;
    {
        let mut g = lock(&ls);
        if g.dormant {
            return Some(Vec::new());
        }
        if !g.can_sleep() {
            return None;
        }
        // Anchored while its last build is there: its rows are theirs.
        let anchored = anchor_bookmarks(w, id, &g);
        SLEEPING_MARKS.with(|m| m.borrow_mut().insert(id, anchored));
        g.sleep();
    }
    // A Live Glob watch started before this ends.
    STOPS.with(|s| *s.borrow_mut().entry(id).or_insert(0) += 1);
    call::forget(id);
    let mut left: Vec<String> = lock(&ls).files.iter().map(|f| f.device.clone()).collect();
    if w.live.info.with_untracked(|m| m.contains_key(&id)) {
        w.live.info.update(|m| {
            if let Some(i) = m.remove(&id) {
                left.extend(i.files.into_iter().map(|f| f.device));
            }
        });
    }
    log::info!("Live Log Space {id} went Dormant: its lines stay in its Remote Caches");
    Some(left)
}

/// Whether the Live Log Space `id` is Dormant, its lines kept ([`sleep_space`]).
pub fn is_asleep(id: u64) -> bool {
    flags(id).is_some_and(|f| f.dormant())
}

/// The Live Log Space `id`, Dormant with its lines kept, is chosen again
/// (decision 4): each file is indexed again from its Remote Cache and its
/// rows show at once, and a new source reads on from its last Checkpoint
/// (only what was written since; a file rotated or cut meanwhile gives its
/// Break). A file with no Checkpoint is read again from its Starting Time.
/// Returns whether it woke.
pub(super) fn wake_space(w: Ws, id: u64) -> bool {
    let Some(ls) = shared(id) else { return false };
    if !lock(&ls).dormant {
        return false;
    }
    let window = limits(w).window;
    let sources = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| e.sources.clone()).unwrap_or_default());
    lock(&ls).wake(|f, resume| {
        // A Log Terminal wakes without its shell: the first line typed starts it again.
        if f.what == Follow::Terminal {
            return Ok(terminal::wake_source(f));
        }
        let Some(d) = w.dev.get(&f.device) else { return Err(format!("No Device called {}", f.device)) };
        // Read from scratch: from its Starting Time, as it was followed.
        let start = sources.iter().find_map(|s| match s {
            SourceSpec::RemoteFile { starting_time, .. } if is_source_of(s, &f.device, &f.what) => starting_time.clone(),
            _ => None,
        });
        let start = if resume.is_some() { None } else { start };
        device::remote().need_follows(&d).and_then(|r| r.follow_from(&d, &f.what, window, start.as_deref(), resume))
    }, terminal::take_link);
    log::info!("Live Log Space {id} woke: its lines shown from its Remote Caches, reading on");
    start(w);
    tick_space(w, id, true);
    if let Some(sp) = crate::spaces::show::loaded_space_untracked(w, id).filter(|_| !crate::spaces::is_quiet()) {
        crate::spaces::show::activate(w, Some(sp));
    }
    true
}

/// The Terminal's own shells of the Log Space `id` end, and the folders the
/// prompt shows for them are forgotten (`term_shell`).
pub(super) fn end_shells(w: Ws, id: u64) {
    crate::terminal::shell::close_space(id);
    w.term.forget_shells(id);
}

/// What [`stop`] and [`let_go`] share: the sources close, the lines go.
/// The Devices it read from.
pub(super) fn let_go_lines(w: Ws, id: u64) -> Vec<String> {
    // The tabs it read are found again by their latest URL: keep it before the sources close.
    browser::sync_space(w, id);
    STOPS.with(|s| *s.borrow_mut().entry(id).or_insert(0) += 1);
    call::forget(id);
    let mut left: Vec<String> = Vec::new();
    if let Some(shared) = SPACES.with(|s| s.borrow_mut().remove(&id)) {
        let mut ls = lock(&shared);
        ls.close();
        left.extend(ls.files.iter().map(|f| f.device.clone()));
        // The lines it held go: its Bookmarks keep them as no longer held
        // (a Dormant one's as they were anchored when it went Dormant).
        let anchored = SLEEPING_MARKS.with(|m| m.borrow_mut().remove(&id)).unwrap_or_else(|| anchor_bookmarks(w, id, &ls));
        if let Some(kept) = follow_bookmarks(w, id, &ls, anchored, false) {
            w.marks.replace_kept(kept);
        }
        // Its Remote Caches close (a worker may still hold the space a moment)
        // and go with their folder.
        ls.files.clear();
    }
    remove_space_caches(id);
    if w.live.info.with_untracked(|m| m.contains_key(&id)) {
        w.live.info.update(|m| {
            if let Some(i) = m.remove(&id) {
                left.extend(i.files.into_iter().map(|f| f.device));
            }
        });
    }
    left
}

/// The Devices the Live Log Space `id` follows on, as kept.
pub(super) fn sources_devices(w: Ws, id: u64) -> Vec<String> {
    w.spaces.with_untracked(|v| {
        v.iter()
            .find(|e| e.id == id && e.kind == SpaceKind::Live)
            .map(|e| {
                e.sources
                    .iter()
                    .filter_map(|s| match s {
                        SourceSpec::RemoteFile { device, .. }
                        | SourceSpec::RemoteCommand { device, .. }
                        | SourceSpec::LiveGlob { device, .. }
                        | SourceSpec::BrowserTab { device, .. }
                        | SourceSpec::UrlPattern { device, .. }
                        | SourceSpec::Logcat { device, .. } => Some(device.clone()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// The Devices [`reopen`] connects to for the Live Log Space `id` (not this
/// computer): an agent needs each one's box before it opens again.
pub(crate) fn reopen_devices(w: Ws, id: u64) -> Vec<String> {
    let of = w.spaces.with_untracked(|v| {
        v.iter()
            .find(|e| e.id == id && e.kind == SpaceKind::Live)
            .map(|e| e.sources.iter().filter_map(|s| s.device().map(str::to_string)).filter(|d| d != crate::kit::os_words::LOCAL_DEVICE).collect::<Vec<_>>())
            .unwrap_or_default()
    });
    log_core::live::sources::distinct(&of)
}

/// Whether a Live Log Space uses the Device `name`: one reading now (or
/// Warm: its sources Paused), or a tab of the user's of one that reads
/// nothing now (a Dormant Tab keeps the connection; closing its last tab
/// ends it). An Agent Tab alone does not keep it (live-tab-watch decision
/// 6): one on Watch or being called reads, and counts as such.
pub fn uses_device(w: Ws, name: &str) -> bool {
    if w.live.info.with_untracked(|m| m.values().any(|i| i.files.iter().any(|f| f.device == name))) {
        return true;
    }
    let tabbed: Vec<u64> = w.tabs.with_untracked(|v| v.iter().filter(|t| t.is_user()).map(|t| t.space).collect());
    tabbed.into_iter().any(|id| sources_devices(w, id).iter().any(|d| d == name))
}

/// Tells `devices` what the Live Log Spaces use now: the Devices read or kept by a tab of the
/// user's ([`uses_device`]), those read through a Browser Console ([`uses_browser`]), and the Live
/// Log Spaces. Read in an Effect (see [`install_use`]), and told again before `live` ends a
/// connection.
fn tell_devices(w: Ws) {
    let mut devices: Vec<String> = w.live.info.with(|m| m.values().flat_map(|i| i.files.iter().map(|f| f.device.clone())).collect());
    let mut browsers: Vec<String> = w.live.info.with(|m| m.values().flat_map(|i| i.files.iter().filter(|f| f.what.is_browser()).map(|f| f.device.clone())).collect());
    let tabbed: Vec<u64> = w.tabs.with(|v| v.iter().filter(|t| t.is_user()).map(|t| t.space).collect());
    for id in tabbed {
        devices.extend(sources_devices(w, id));
    }
    devices.sort();
    devices.dedup();
    browsers.sort();
    browsers.dedup();
    crate::devices::set_live_use(w, devices, browsers, super::spaces(w));
}

/// Keeps what `devices` knows of the Live Log Spaces' use current ([`tell_devices`]).
pub(super) fn install_use(w: Ws) {
    effect(move || {
        let _t = crate::diagnostics::probe::timed("spaces.tell_devices");
        // The sources of a Log Space are read untracked: a change of them runs this again.
        w.spaces.with(|_| ());
        tell_devices(w);
    });
}

/// [`crate::devices::release`] after telling it what the Live Log Spaces use now (the Effect may
/// not have run since they changed).
pub fn release_device(w: Ws, name: &str) {
    tell_devices(w);
    crate::devices::release(w, name);
}

/// [`crate::devices::release_quiet`], told likewise.
pub fn release_device_quiet(w: Ws, name: &str) {
    tell_devices(w);
    crate::devices::release_quiet(w, name);
}

/// Whether a Live Log Space reads a Browser Console of the Device `name` now:
/// its hub is theirs, and keeps trying while the browser is not there.
pub fn uses_browser(w: Ws, name: &str) -> bool {
    w.live.info.with_untracked(|m| m.values().any(|i| i.files.iter().any(|f| f.device == name && f.what.is_browser())))
}

/// The bytes of the lines the Live Log Space `id` holds in memory (0: not read now).
pub fn held_bytes(id: u64) -> u64 {
    read_space(id, |ls| ls.held_bytes()).unwrap_or(0)
}

pub use log_core::live::command_name;

pub(super) use log_core::live_space::own_format;

/// How a Live file is read: by the Log Format its name picks, else Auto-detect.
pub(super) fn options_for(lib: &[log_core::log_format::LogFormat], name: &str) -> log_core::index::indexing::IndexOptions {
    crate::formats::options_of(crate::formats::format_for(lib, std::path::Path::new(name)).as_ref())
}
