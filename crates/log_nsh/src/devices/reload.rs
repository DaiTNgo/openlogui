//! Devices: Reload of a Remote Copy.

use super::*;

thread_local! {
    /// The Remote Copies an Open a copy is reading now.
    pub(super) static COPYING: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
}

/// The file a Static Log Space reads the source `s` from, when the app may
/// have it under the Device copies folder: a Remote Copy's, or a plain path.
pub(super) fn copy_path(s: &crate::spaces::entry::SourceSpec) -> Option<&PathBuf> {
    match s {
        crate::spaces::entry::SourceSpec::RemoteCopy { data_path, .. } => Some(data_path),
        crate::spaces::entry::SourceSpec::Local(p) => Some(p),
        _ => None,
    }
}

/// The Static Log Spaces of the sidebar, and which of the Remote Copies
/// `locals` a Log Space reads: one of those, or one removed whose Undo is
/// still there (Undo shows it again, read from that copy). Such a copy is
/// not written: the Log Space reads it through its Line Index.
pub(super) fn copies_held(w: Ws, locals: &[PathBuf]) -> (Vec<crate::spaces::entry::SpaceEntry>, Vec<bool>) {
    let spaces: Vec<crate::spaces::entry::SpaceEntry> = w.spaces.with_untracked(|v| v.iter().filter(|e| e.kind == crate::spaces::entry::SpaceKind::Static).cloned().collect());
    let undoable = crate::spaces::cleanup::undoable();
    let held = locals.iter().map(|p| p.is_file() && spaces.iter().chain(&undoable).any(|e| e.sources.iter().any(|s| copy_path(s) == Some(p)))).collect();
    (spaces, held)
}

// ----- Reload of a Remote Copy --------------------------------------------------

/// What file `i` of the Static Log Space `id` is a Remote Copy of: its
/// Device, its path there, and the copy it is read from. None: it is not a
/// Remote Copy.
pub fn remote_copy_of(w: Ws, id: u64, i: usize) -> Option<(String, String, PathBuf)> {
    w.spaces.with_untracked(|v| match v.iter().find(|e| e.id == id && e.kind == crate::spaces::entry::SpaceKind::Static)?.sources.get(i)? {
        crate::spaces::entry::SourceSpec::RemoteCopy { device, path, data_path } => Some((device.clone(), path.clone(), data_path.clone())),
        _ => None,
    })
}

/// A Device Reloads read from: how many read from it now, and whether the
/// last one lets it go (a Reload connected it, or what else connected it
/// let it go meanwhile).
#[derive(Default)]
pub(super) struct ReloadHold {
    pub(super) reloads: usize,
    pub(super) let_go: bool,
}

thread_local! {
    /// The Devices Reloads read from now.
    pub(super) static RELOADS: RefCell<HashMap<String, ReloadHold>> = RefCell::new(HashMap::new());
}

/// How often a Reload looks whether its Device is connected yet.
pub(super) const RELOAD_POLL: Duration = Duration::from_millis(60);

/// Reload: the Remote Copies among the files `files` of the Static Log
/// Space `id` are read again from their Device, each whole or not at all
/// (as Download: a read that fails leaves the copy it had), each a download
/// in its Device's Transfers. Then the Log Space reads them again, every
/// file keeping its place and name. A Device not connected is connected
/// quietly (its questions in the sign-in dialog), and let go afterwards
/// when nothing else uses it.
pub fn reload_copies(w: Ws, id: u64, files: Vec<usize>) {
    let copies: Vec<(String, String, PathBuf)> = files.into_iter().filter_map(|i| remote_copy_of(w, id, i)).collect();
    if copies.is_empty() {
        return;
    }
    // Read by an Open a copy or a Reload still running: not read twice at once.
    let (busy, copies): (Vec<_>, Vec<_>) = copies.into_iter().partition(|(_, _, local)| COPYING.with(|c| c.borrow().contains(local)));
    if copies.is_empty() {
        let what = busy.iter().map(|(_, p, _)| base(p)).collect::<Vec<_>>().join(", ");
        w.say(format!("Still copying {what}"));
        return;
    }
    crate::diagnostics::activity::record("reload-copy", format!("{} file(s)", copies.len()));
    let what = copies.iter().map(|(_, p, _)| base(p)).collect::<Vec<_>>().join(", ");
    let mut devices: Vec<String> = copies.iter().map(|(d, _, _)| d.clone()).collect();
    devices.sort();
    devices.dedup();
    let note = format!("Reloading {what} from {}…", devices.join(", "));
    w.status.set(note.clone());
    for (_, _, local) in &copies {
        COPYING.with(|c| c.borrow_mut().push(local.clone()));
    }
    // Each file read (or not): once all are, the Log Space reads them again.
    let count = copies.len();
    let left = std::rc::Rc::new(std::cell::Cell::new(count));
    let failed: std::rc::Rc<RefCell<Vec<(String, String)>>> = std::rc::Rc::default();
    let one: Done = std::rc::Rc::new(move |local: &Path, file: &str, r: Result<(), String>| {
        COPYING.with(|c| c.borrow_mut().retain(|p| p != local));
        if let Err(e) = r {
            failed.borrow_mut().push((file.to_string(), e));
        }
        left.set(left.get() - 1);
        if left.get() == 0 {
            reloaded(w, id, &what, &devices, &note, count, failed.take());
        }
    });
    // By Device: connected first, then its files read.
    let mut by_device: BTreeMap<String, Vec<(String, PathBuf)>> = BTreeMap::new();
    for (name, path, local) in copies {
        by_device.entry(name).or_default().push((path, local));
    }
    for (name, files) in by_device {
        if !w.dev.get(&name).is_some_and(|d| d.supported() && d.kind.has_files()) {
            let why = if w.dev.get(&name).is_some() { format!("{name} cannot read files") } else { format!("there is no Device {name} any more") };
            for (path, local) in files {
                one(&local, &base(&path), Err(why.clone()));
            }
            continue;
        }
        let retries = w.dev.rt_of(&name).retries;
        reload_began(w, &name);
        let one = one.clone();
        let n = name.clone();
        when_connected(
            w,
            name,
            retries,
            Box::new(move |r: Result<(), String>| match r {
                Ok(()) => read_copies(w, &n, files, one),
                Err(e) => {
                    reload_ended(w, &n);
                    let why = format!("could not connect to {n}: {e}");
                    for (path, local) in files {
                        one(&local, &base(&path), Err(why.clone()));
                    }
                }
            }),
        );
    }
}

/// What a Reload calls when a file was read again (or could not be): the
/// copy, the file's name, how it went.
pub(super) type Done = std::rc::Rc<dyn Fn(&Path, &str, Result<(), String>)>;

/// A Reload reads from the Device `name`: connected quietly first when it
/// is not connected (nor connecting).
pub(super) fn reload_began(w: Ws, name: &str) {
    let quiet = !matches!(w.dev.rt_of(name).conn, Conn::On | Conn::Connecting);
    RELOADS.with(|r| {
        let mut m = r.borrow_mut();
        let h = m.entry(name.to_string()).or_default();
        h.reloads += 1;
        h.let_go |= quiet;
    });
    if quiet {
        // A question while signing in is asked in the sign-in dialog, over whatever shows.
        if w.live.signin().with_untracked(Option::is_none) {
            w.live.sign_in(Some(super::sign_in_ask::SignIn { device: name.to_string(), owner: super::sign_in_ask::SignInOwner::Reload }));
        }
        connect_quiet(w, name);
    }
}

/// A Reload no longer reads from the Device `name`: the last one lets it
/// go when it was connected for a Reload, unless something else uses it
/// (its tab, a Live Log Space, a Commands tab).
pub(super) fn reload_ended(w: Ws, name: &str) {
    let let_go = RELOADS.with(|r| {
        let mut m = r.borrow_mut();
        let Some(h) = m.get_mut(name) else { return false };
        h.reloads = h.reloads.saturating_sub(1);
        if h.reloads > 0 {
            return false;
        }
        m.remove(name).is_some_and(|h| h.let_go)
    });
    if let_go && !w.dev.commands_hold.with_untracked(|v| v.iter().any(|d| d == name)) {
        release_quiet(w, name);
    }
}

/// Calls `then` once the Device `name` is connected, or with why not (the
/// connection failed or was cancelled; a lost one tried again in vain).
pub(super) fn when_connected(w: Ws, name: String, retries: u32, then: Box<dyn FnOnce(Result<(), String>)>) {
    let rt = w.dev.rt_of(&name);
    let r = match rt.conn {
        Conn::On => Ok(()),
        Conn::Off => Err(if rt.error.is_empty() { "cancelled".to_string() } else { rt.error }),
        Conn::Lost if rt.retries > retries => Err(rt.error),
        Conn::Connecting | Conn::Lost => {
            w.root.run(|| set_timeout(RELOAD_POLL, move || when_connected(w, name, retries, then)));
            return;
        }
    };
    if w.live.signin().get_untracked().is_some_and(|s| s.device == name) {
        w.live.sign_in(None);
    }
    then(r);
}

/// Reads the Remote Copies `files` (path on the Device, copy) of the
/// connected Device `name` again, each a download in its Transfers.
pub(super) fn read_copies(w: Ws, name: &str, files: Vec<(String, PathBuf)>, one: Done) {
    // Deleted meanwhile: nothing to read from.
    if w.dev.get(name).is_none() {
        reload_ended(w, name);
        for (path, local) in files {
            one(&local, &base(&path), Err(format!("there is no Device {name} any more")));
        }
        return;
    }
    let left = std::rc::Rc::new(std::cell::Cell::new(files.len()));
    for (path, local) in files {
        let (one, left, n, file, target) = (one.clone(), left.clone(), name.to_string(), base(&path), local.clone());
        transfer(w, name, false, local, path, move |r| {
            left.set(left.get() - 1);
            if left.get() == 0 {
                reload_ended(w, &n);
            }
            one(&target, &file, r.map(|_| ()));
        });
    }
}

/// Every file of a Reload was read again (but `failed`, with why): the Log
/// Space `id` reads its files again, if a tab reads it (else it reads the
/// new copies when it opens), and the note says how it went.
pub(super) fn reloaded(w: Ws, id: u64, what: &str, devices: &[String], note: &str, count: usize, failed: Vec<(String, String)>) {
    if failed.len() < count && crate::spaces::show::loaded_space_untracked(w, id).is_some() {
        crate::spaces::open::load_planned(w, id, false, std::rc::Rc::new(|e: &crate::spaces::entry::SpaceEntry| Some(e.clone())));
    } else if w.status.with_untracked(|s| s == note) {
        w.status.set(String::new());
    }
    if failed.is_empty() {
        w.say(format!("Reloaded {what} from {}", devices.join(", ")));
        return;
    }
    let names = failed.iter().map(|f| f.0.as_str()).collect::<Vec<_>>().join(", ");
    let stays = if failed.len() == 1 { "the copy it had stays" } else { "the copies they had stay" };
    w.say(format!("Could not reload {names}: {}; {stays}", failed[0].1));
}
