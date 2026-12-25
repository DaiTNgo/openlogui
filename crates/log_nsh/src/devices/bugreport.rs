//! Take bug report (openspec adb-bugreport): `bugreportz -p` runs on a
//! connected ADB Device with its percentage in the Device's tab, the zip it
//! makes comes down as a Transfer "Bug report <device>" into the Download
//! folder, and opens as an Archive in a new Static Log Space named after it,
//! with its `bugreport-*.txt` entry ticked. One at a time per Device; Cancel
//! while it runs closes the shell on the phone and downloads nothing.

use crate::devices::Conn;
use crate::devices::Request;
use crate::devices::ask;
use nsh_core::prelude::*;
use crate::ws::Ws;
use log_core::device::Kind;
use log_core::device;
use std::collections::HashMap;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::mpsc;

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

/// What the Device is doing for its bug report.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Bug {
    /// The phone's own progress, 0 to 100.
    pub pct: u32,
    /// The zip is coming down (its Transfer shows it); Cancel is that row's.
    pub pulling: bool,
}

thread_local! {
    /// The Cancel flag of each bug report running, by Device.
    static STOPS: RefCell<HashMap<String, Arc<AtomicBool>>> = RefCell::new(HashMap::new());
}

/// Said while one runs.
pub const BUSY: &str = "A bug report is being taken";

/// The words of the button and the tab: "Take bug report", "Taking bug report… 42%", "Downloading bug report…".
pub fn words(bug: &Option<Bug>) -> String {
    match bug {
        None => "Take bug report".to_string(),
        Some(b) if b.pulling => "Downloading bug report…".to_string(),
        Some(b) => format!("Taking bug report… {}%", b.pct),
    }
}

/// Whether Take bug report is offered for `name`: a connected ADB Device.
pub fn offered(w: Ws, name: &str) -> bool {
    w.dev.get(name).is_some_and(|d| d.kind == Kind::Adb) && w.dev.rt_with(name, |rt| rt.conn == Conn::On)
}

/// Whether a bug report is being taken or downloaded on `name`.
pub fn busy(w: Ws, name: &str) -> bool {
    w.dev.rt_with(name, |rt| rt.bug.is_some())
}

fn set(w: Ws, name: &str, bug: Option<Bug>) {
    w.dev.update(name, |rt| rt.bug = bug);
}

/// Take bug report on the Device `name`.
pub fn take(w: Ws, name: &str) {
    let Some(d) = w.dev.get(name) else { return };
    if d.kind != Kind::Adb {
        w.say(format!("{name} cannot take a bug report"));
        return;
    }
    if busy(w, name) {
        w.say(BUSY.to_string());
        return;
    }
    if !offered(w, name) {
        w.say(format!("{name} is not connected"));
        return;
    }
    let stop = Arc::new(AtomicBool::new(false));
    STOPS.with(|s| s.borrow_mut().insert(name.to_string(), stop.clone()));
    set(w, name, Some(Bug::default()));
    let (ptx, mut prx) = mpsc::unbounded_channel::<u32>();
    let n = name.to_string();
    w.root.run(|| {
        let n2 = n.clone();
        spawn(async move {
            while let Some(pct) = prx.recv().await {
                w.dev.update(&n2, |rt| {
                    if let Some(b) = rt.bug.as_mut().filter(|b| !b.pulling) {
                        b.pct = pct;
                    }
                });
            }
        });
        spawn(async move {
            let r = blocking(move || device::remote().need_android(&d, "cannot take a bug report")?.bug_report(&d, &move |p| {
                let _ = ptx.send(p);
            }, &stop)).await.unwrap_or_else(|e| Err(e.to_string()));
            match r {
                Ok(zip) => pull(w, &n, zip),
                Err(e) => ended(w, &n, Err(e)),
            }
        })
    });
}

/// Cancel while the phone makes the report: the shell closes, nothing is downloaded.
pub fn cancel(w: Ws, name: &str) {
    if w.dev.rt_with(name, |rt| rt.bug.as_ref().is_some_and(|b| !b.pulling)) {
        STOPS.with(|s| s.borrow().get(name).map(|f| f.store(true, Ordering::SeqCst)));
    }
}

/// The end of one: the Device is free again; a failure is said, a Cancel is not.
fn ended(w: Ws, name: &str, r: Result<PathBuf, String>) {
    STOPS.with(|s| s.borrow_mut().remove(name));
    set(w, name, None);
    match r {
        Ok(zip) => open(w, name, zip),
        Err(e) if e == device::CANCELLED => w.say("Bug report cancelled".to_string()),
        Err(e) => w.say(e),
    }
}

/// The zip the phone made comes down as a Transfer "Bug report <device>".
fn pull(w: Ws, name: &str, zip: String) {
    let Some(local) = super::targets_numbered(&crate::files::paths::downloads_dir(), std::slice::from_ref(&zip)).pop() else {
        ended(w, name, Err("No place to save the bug report".into()));
        return;
    };
    w.dev.update(name, |rt| rt.bug = Some(Bug { pct: 100, pulling: true }));
    let (n, l2) = (name.to_string(), local.clone());
    super::xfer::file_as(w, name, false, format!("Bug report {name}"), local, zip, move |r| {
        super::download_ended(&l2);
        ended(w, &n, r);
    });
}

/// The entry to tick: `bugreport-*.txt`, else the first `.txt`, else the first.
pub fn main_entry(entries: &[(String, u64)]) -> Option<String> {
    let base = |n: &str| n.rsplit('/').next().unwrap_or(n).to_lowercase();
    let pick = entries
        .iter()
        .find(|(n, _)| {
            let b = base(n);
            b.starts_with("bugreport") && b.ends_with(".txt")
        })
        .or_else(|| entries.iter().find(|(n, _)| base(n).ends_with(".txt")))
        .or_else(|| entries.first());
    pick.map(|(n, _)| n.clone())
}

/// The zip opens as an Archive in a new Static Log Space named after it,
/// with the report's text entry ticked.
fn open(w: Ws, name: &str, zip: PathBuf) {
    let n = name.to_string();
    w.root.run(|| {
        spawn(async move {
            let z = zip.clone();
            let r = blocking(move || unpack_main(&z)).await.unwrap_or_else(|e| Err(e.to_string()));
            match r {
                Ok(opened) => {
                    ask(w, Request::OpenFiles { opened, name: Some(log_core::files::archives::space_name(&zip)), check: false });
                    w.say(format!("Bug report of {n} saved as {}", crate::files::paths::tilde(&zip)));
                }
                Err(e) => w.say(format!("Saved {} but could not open it: {e}", crate::files::paths::tilde(&zip))),
            }
        })
    });
}

fn unpack_main(zip: &Path) -> Result<log_core::files::archives::Opened, String> {
    let entries = log_core::files::archives::entries(zip)?;
    let main = main_entry(&entries).ok_or("the zip holds no files")?;
    log_core::files::archives::unpack_entries(zip, &[main], &[], &log_core::files::archives::Progress::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(names: &[&str]) -> Vec<(String, u64)> {
        names.iter().map(|n| (n.to_string(), 1)).collect()
    }

    #[test]
    fn the_report_text_is_ticked() {
        let all = e(&["version.txt", "bugreport-pixel-7-2026-12-19-10-42-07.txt", "dumpstate_log.txt", "main_entry.txt"]);
        assert_eq!(main_entry(&all).as_deref(), Some("bugreport-pixel-7-2026-12-19-10-42-07.txt"));
        assert_eq!(main_entry(&e(&["a/dumpstate_log.txt", "b.bin"])).as_deref(), Some("a/dumpstate_log.txt"));
        assert_eq!(main_entry(&e(&["b.bin"])).as_deref(), Some("b.bin"));
        assert_eq!(main_entry(&[]), None);
    }

    #[test]
    fn the_words_follow_the_phone() {
        assert_eq!(words(&None), "Take bug report");
        assert_eq!(words(&Some(Bug { pct: 42, pulling: false })), "Taking bug report… 42%");
        assert_eq!(words(&Some(Bug { pct: 100, pulling: true })), "Downloading bug report…");
    }
}
