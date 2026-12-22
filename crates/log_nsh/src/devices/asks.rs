//! What a Device screen asks of the Log Spaces and of following.
//!
//! A Device's Files, its Browser tab, its Settings and its Reloads end in something that is not
//! the Device's to do: follow files in a Live Log Space, open a copy or a file in a Static one.
//! The Device screen writes what it wants here (state the Devices own, [`Devs::asks`]); the
//! feature above it reads it, as every Effect reads a signal below it (`shell::device_asks`
//! installs the one Effect, and calls `live` and `spaces`). Nothing here is called back: a request
//! is plain data, and the one that must answer (a Browser Follow) is answered by
//! [`browser_followed`](super::browser::followed) writing the Device's own state, which its tab reads.

use nsh_core::prelude::*;
use crate::ws::Ws;
use log_core::device;

use log_core::cdp::TabInfo;
use log_core::files::archives::Opened;

/// Where a Follow of Device Files reads into, asked at each Follow (the choice is not remembered).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FollowIn {
    /// A new Live Log Space.
    New,
    /// The open Live Log Space of this Device.
    Open,
}

/// One thing a Device screen asks for. Never equal to another: each is a new request.
#[derive(Clone)]
pub enum Request {
    /// Follow `what` on the Device in the Live Log Space `into` says (the open one, or a new one).
    Follow { device: String, what: Vec<device::Follow>, into: FollowIn },
    /// Follow the Live Glob `pat`, whose files now are `now`.
    FollowGlob { device: String, now: Vec<device::Follow>, pat: String, into: FollowIn },
    /// Read the last boot's Logcat once.
    LastBoot { device: String, spec: device::LogcatSpec },
    /// Open copies of `files` of the Device as a Static Log Space ([`copy_missing`]).
    OpenCopy { device: String, files: Vec<String> },
    /// Open files of this computer (the report of the Device) in a new Static Log Space named
    /// `name`; `opened.reports` are the Archives unpacked. `check`: the Static Log Space of exactly
    /// these files opens instead when there is one.
    OpenFiles { opened: Opened, name: Option<String>, check: bool },
    /// Follow tabs of a Device Browser: `ticks` of `tabs` and the URL Pattern, into the Live Log
    /// Space `into` (None: a new one). How it went is told with
    /// [`followed`](super::browser::followed).
    FollowBrowser { device: String, tabs: Vec<TabInfo>, ticks: Vec<String>, pattern: String, into: Option<u64> },
}

impl PartialEq for Request {
    fn eq(&self, _: &Self) -> bool {
        false
    }
}

/// Asks for `a`.
pub fn ask(w: Ws, a: Request) {
    w.dev.asks.update(|v| v.push(a));
}

/// The requests made since this was last called (read in an Effect: it runs again when one is made).
pub fn take_asks(w: Ws) -> Vec<Request> {
    let v = w.dev.asks.get();
    if v.is_empty() {
        return v;
    }
    untracked(|| w.dev.asks.set(Vec::new()));
    v
}
