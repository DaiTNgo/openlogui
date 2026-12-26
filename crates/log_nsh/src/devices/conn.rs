//! Devices: a Device's connection, sign-in questions, release and retry.

use crate::devices::Ask;
use crate::devices::Conn;
use crate::devices::RELOADS;
use crate::devices::Retry;
use crate::devices::focus_term;
use crate::devices::say;
use crate::devices::say_after_program;
use crate::devices::side;
use crate::devices::start_shell;
use crate::devices::term_api;
use crate::devices::write_term;
use nsh_core::prelude::*;
use crate::files::reading::fmt_clock;
use crate::ws::Page;
use crate::ws::Ws;
use log_core::device::ConnEvent;
use log_core::device::Kind;
use log_core::device::ShellIn;
use log_core::device;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use super::adb_app;
use super::browser;
use super::edit;
use super::forwards;
use super::nav::list;
use super::state::View;
use tokio::sync::mpsc;

use crate::files::paths::now_ms;

/// The wait before a lost connection is first tried again (ms); each wait after it is twice as
/// long, up to eight times. Tests make it short ([`set_retry_wait`]).
static RETRY_MS: AtomicU64 = AtomicU64::new(RETRY_FIRST_MS);
const RETRY_FIRST_MS: u64 = 4000;

/// Tries a lost connection again after `ms` at first (None: the app's 4 seconds). For tests.
pub fn set_retry_wait(ms: Option<u64>) {
    RETRY_MS.store(ms.unwrap_or(RETRY_FIRST_MS), Ordering::SeqCst);
}

/// The Device of the shown tab.
pub fn shown(w: Ws) -> Option<String> {
    w.shown_dev.get()
}

/// Whether the tab of `name` is in a window of its own (ADR-0057). Tracked.
pub(super) fn in_window(w: Ws, name: &str) -> bool {
    w.windows.has(&Page::Device(name.to_string()))
}

/// Whether the right dock of `name` is asked for and the main window has no room for it beside the left one. In a
/// window of its own it is the only dock. Tracked.
pub(super) fn dock_yields(w: Ws, name: &str) -> bool {
    !in_window(w, name) && w.dock_hidden.get().1
}

/// The right dock of `name` was asked for: a main window too narrow for both docks shows it, not the left one.
pub(super) fn dock_asked(w: Ws, name: &str) {
    if !untracked(|| in_window(w, name)) {
        w.dock_front.set(crate::ws::Dock::Right);
    }
}

/// Its tab, on Device Settings, to stay. Nothing connects.
pub fn open_settings(w: Ws, name: &str) {
    if w.dev.get(name).is_none() {
        return;
    }
    w.dev.update(name, |rt| rt.view = View::Settings);
    show_kept(w, name);
}

/// A click on a Device in the dock: its Settings, in the Preview Tab if it has no tab (ADR-0056). Nothing connects.
pub(super) fn look_at(w: Ws, name: &str) {
    if w.dev.get(name).is_none() {
        return;
    }
    w.dev.update(name, |rt| rt.view = View::Settings);
    crate::ws::preview_page(w, Page::Device(name.to_string()));
}

fn show_kept(w: Ws, name: &str) {
    let p = Page::Device(name.to_string());
    crate::ws::show_page(w, p.clone());
    crate::ws::keep_tab(w, &crate::ws::StripTab::Page(p));
}

/// What the tab of `name` holds: (work of the user's, or a connection that closing it would end; a Test that runs). Tracked.
pub(crate) fn tab_work(w: Ws, name: &str) -> (bool, bool) {
    let changed = w.dev.drafts.with(|m| m.contains_key(name));
    let used = w.dev.rt.with(|m| m.get(name).is_some_and(|rt| rt.conn != Conn::Off || !rt.edit_asks.is_empty() || rt.bug.is_some()));
    let tests = w.dev.test.with(|t| t.as_ref().is_some_and(|t| t.key == name && matches!(t.status, browser::Note::Working(_))));
    (changed || used, tests)
}

/// A double click on a Device in the dock (and Quick Connect): its tab, on
/// the Shell, connecting it when it is not connected (or lost: now, not later).
pub fn open(w: Ws, name: &str) {
    let Some(d) = w.dev.get(name) else { return };
    w.dev.update(name, |rt| rt.view = View::Shell);
    show_kept(w, name);
    match w.dev.rt_of(name).conn {
        Conn::Off | Conn::Lost if d.supported() => connect(w, name),
        // Connected for a Terminal Command (no Shell then): its Files and Shell now.
        Conn::On if d.kind.has_shell() && !side(name, |s| s.shell.is_some()) => {
            let path = w.dev.rt_of(name).path;
            list(w, name, &path);
            start_shell(w, name);
        }
        _ => {}
    }
}

/// Connects, then lists Files and starts a Shell. The user asks for it: on a lost connection it is
/// tried now, and if that fails the automatic tries start over.
pub fn connect(w: Ws, name: &str) {
    side(name, |s| s.waits = 0);
    connect_with(w, name, true);
}

/// Connects without a Shell or Files: to run a Terminal Command from its
/// Commands tab. The Device's tab does not open; its questions are asked
/// where the command runs (they are in the Device's [`Rt`]).
pub fn connect_quiet(w: Ws, name: &str) {
    connect_with(w, name, false);
}

pub(super) fn connect_with(w: Ws, name: &str, shell: bool) {
    let Some(d) = w.dev.get(name) else { return };
    if !d.supported() {
        return;
    }
    let (was_lost, trying) = w.dev.rt_with(name, |rt| (rt.conn == Conn::Lost, rt.retry == Retry::Trying));
    // One try at a time.
    if was_lost && trying {
        return;
    }
    crate::diagnostics::activity::record("live-connect", format!("a device (shell: {shell}, after a lost connection: {was_lost})"));
    let generation = begin_connecting(w, name, shell, was_lost);
    // A browser has no sign-in, Shell or Files: its hub is the connection.
    if d.kind.has_tabs() {
        browser::connect(w, &d, generation, was_lost);
        return;
    }
    if was_lost {
        w.dev.update(name, |rt| rt.retry = Retry::Trying);
    }
    let (tx, mut rx) = mpsc::unbounded_channel();
    if let Err(why) = device::remote().need_connection(&d).map(|c| c.connect(&d, tx.clone())) {
        let _ = tx.send(ConnEvent::Failed(why));
    }
    let name = name.to_string();
    w.root.run(|| {
        spawn(async move {
            while let Some(ev) = rx.recv().await {
                // The tab was closed or Cancel pressed meanwhile: questions
                // are answered Cancel, and a connection made all the same ends.
                let done = if side(&name, |s| s.leaving || s.conn_gen != generation) { stale_event(w, &name, ev) } else { conn_event(w, &name, ev, shell, was_lost) };
                if done {
                    return;
                }
            }
        })
    });
}

/// The Device's state as a connection starts (a Lost one keeps showing
/// Lost while it reconnects); the connection's generation.
pub(super) fn begin_connecting(w: Ws, name: &str, shell: bool, was_lost: bool) -> u64 {
    // A connection still held (a Live Log Space, a forward) is used again, with its own settings.
    let with = w.dev.get(name).map(|d| std::sync::Arc::new(device::remote().connection(&d).and_then(|c| c.live_settings(&d)).unwrap_or(d)));
    w.dev.update(name, |rt| {
        rt.connected_with = with;
        if !was_lost {
            rt.conn = Conn::Connecting;
            if shell {
                rt.log = true;
            }
        }
        rt.steps.clear();
        rt.ask = None;
        rt.host_key = None;
        rt.error.clear();
    });
    let generation = side(name, |s| {
        s.leaving = false;
        s.conn_gen += 1;
        s.conn_gen
    });
    if !was_lost {
        // A new connection: its Shell starts over with what connecting prints.
        side(name, |s| s.transcript.clear());
        if let Some(api) = term_api(name) {
            api.reset();
        }
        say(name, &format!("Connecting to {name}…"));
    }
    generation
}

/// An event of a connection no longer wanted: questions are answered
/// Cancel, and one made all the same ends. True: nothing more comes.
pub(super) fn stale_event(w: Ws, name: &str, ev: ConnEvent) -> bool {
    match ev {
        ConnEvent::Ask { reply, .. } => {
            let _ = reply.send(None);
        }
        ConnEvent::HostKey { reply, .. } | ConnEvent::HostKeyChanged { reply, .. } => {
            let _ = reply.send(false);
        }
        ConnEvent::Ready(_) => {
            release(w, name);
            return true;
        }
        ConnEvent::Failed(_) => return true,
        ConnEvent::Step(_) => {}
    }
    false
}

/// An event of the connection: a step, a question, a host key to trust,
/// connected or failed. True: the connection is made or failed.
pub(super) fn conn_event(w: Ws, name: &str, ev: ConnEvent, shell: bool, was_lost: bool) -> bool {
    let devs = w.dev;
    match ev {
        ConnEvent::Step(t) => {
            if !was_lost {
                say(name, &format!("\x1b[90m{t}\x1b[0m"));
            }
            devs.update(name, |rt| rt.steps.push(t));
            false
        }
        ConnEvent::Ask { title, prompts, reply } => {
            side(name, |s| s.ask_reply = Some(reply));
            let p0 = prompts.first().map(|p| p.0.clone()).unwrap_or_else(|| "Answer".into());
            if !title.is_empty() {
                say(name, &title);
            }
            write_term(name, format!("\x1b[1m{p0}:\x1b[0m ").as_bytes());
            focus_term(name);
            devs.update(name, |rt| {
                rt.conn = Conn::Connecting;
                rt.ask = Some(Ask { title, prompts });
                rt.answer.clear();
            });
            false
        }
        ConnEvent::HostKey { fingerprint, reply, .. } => {
            side(name, |s| s.key_reply = Some(reply));
            say(name, &format!("The key of {name} has not been seen before:"));
            say(name, &format!("  {fingerprint}"));
            write_term(name, b"\x1b[1mTrust it and connect? (yes/no):\x1b[0m ");
            focus_term(name);
            devs.update(name, |rt| {
                rt.conn = Conn::Connecting;
                rt.host_key = Some(fingerprint);
            });
            false
        }
        // Only a Test offers to replace a key; a connection refuses it.
        ConnEvent::HostKeyChanged { reply, .. } => {
            let _ = reply.send(false);
            false
        }
        ConnEvent::Ready(ms) => {
            connected(w, name, ms, shell, was_lost);
            true
        }
        ConnEvent::Failed(e) => {
            log::warn!("connect failed: Device {name}: {e}");
            forwards::connect_failed(w, name, &e);
            if was_lost {
                // It asked something meanwhile (`Connecting`): it needs the user, so it waits for them.
                let asked = devs.rt_with(name, |rt| rt.conn == Conn::Connecting);
                devs.update(name, |rt| {
                    rt.conn = Conn::Lost;
                    rt.ask = None;
                    rt.host_key = None;
                    rt.retries += 1;
                    rt.error = e.clone();
                });
                let asks = asked || devs.get(name).is_some_and(|d| d.asks);
                if asked {
                    devs.update(name, |rt| rt.retry = Retry::Stopped);
                } else {
                    retry_later(w, name);
                }
                // Once per loss; where every try is the user's own, each says how it went.
                let stopped = devs.rt_with(name, |rt| rt.retry == Retry::Stopped);
                if stopped && (asks || !side(name, |s| std::mem::replace(&mut s.said_stopped, true))) {
                    say(name, &format!("Could not reconnect: {}. Press Enter to try again.", reason(&e)));
                }
            } else {
                say(name, &format!("\x1b[31mCould not connect: {e}\x1b[0m"));
                say(name, "Press Enter to try again.");
                devs.update(name, |rt| {
                    rt.conn = Conn::Off;
                    rt.ask = None;
                    rt.host_key = None;
                    rt.error = e;
                });
            }
            true
        }
    }
}

/// Why something failed, to go inside a sentence: with no full stop of its own.
pub(super) fn reason(e: &str) -> &str {
    e.trim().trim_end_matches('.')
}

/// Connected: Files and the Shell, unless quiet (and the Device's tab not open).
pub(super) fn connected(w: Ws, name: &str, ms: Option<u64>, shell: bool, was_lost: bool) {
    let devs = w.dev;
    let latency = ms.map_or(String::new(), |ms| format!(" ({ms} ms)"));
    log::info!("device {name}: {}{latency}", if was_lost { "reconnected" } else { "connected" });
    if !was_lost {
        say(name, "\x1b[32mConnected.\x1b[0m");
    }
    devs.update(name, |rt| {
        rt.conn = Conn::On;
        rt.latency = ms;
        rt.ask = None;
        rt.host_key = None;
        rt.retries = 0;
        rt.retry = Retry::default();
        rt.lost_at.clear();
    });
    // Port forwards switched on while it connected open now.
    forwards::open_pending(w, name);
    // A Device whose connection is lost on its own (ADB: the device left
    // adb's list) says so; an SSH one is lost when its Shell ends.
    if let Some(d) = devs.get(name) {
        if let Some(gone) = device::remote().connection(&d).and_then(|c| c.lost_signal(&d)) {
            let n = name.to_string();
            w.root.run(|| {
                spawn(async move {
                    gone.await;
                    lost(w, &n);
                })
            });
        }
        // No Shell and no Files (Serial, Telnet): nothing more to start.
        if !d.kind.has_shell() {
            return;
        }
        // ADB: the apps of the device, for the App field of the Logcat row in its Files.
        if d.kind.is_android() {
            adb_app::seed(w, &d);
        }
    }
    // Quiet, unless the Device's tab opened meanwhile.
    if !shell && !w.pages.with_untracked(|v| v.contains(&Page::Device(name.to_string()))) {
        return;
    }
    let path = devs.rt_of(name).path;
    list(w, name, &path);
    let has_shell = side(name, |s| s.shell.is_some());
    if !has_shell || was_lost {
        start_shell(w, name);
    }
}

/// Answers the Device's question (`None`: Cancel).
pub fn answer(w: Ws, name: &str, values: Option<Vec<String>>) {
    let cancel = values.is_none();
    if let Some(r) = side(name, |s| s.ask_reply.take()) {
        let _ = r.send(values);
    }
    w.dev.update(name, |rt| {
        rt.ask = None;
        rt.answer.clear();
        if !cancel {
            rt.steps.push("Answered".to_string());
        }
    });
}

pub fn trust(w: Ws, name: &str, ok: bool) {
    if let Some(r) = side(name, |s| s.key_reply.take()) {
        let _ = r.send(ok);
    }
    w.dev.update(name, |rt| {
        rt.host_key = None;
        if ok {
            rt.steps.push("Trusted the host key".to_string());
        }
    });
}

/// Cancels connecting (or ends the connection): the Shell ends, Files
/// empties, a question asked is answered Cancel. What else reads the Device
/// keeps the connection (see [`release`]).
pub fn disconnect(w: Ws, name: &str) {
    if w.dev.rt.with_untracked(|m| m.get(name).is_some_and(|r| r.conn != Conn::Off)) {
        log::info!("device {name}: disconnected");
    }
    // Disconnect turns every Port Forward rule of the Device off.
    forwards::all_off(w, name);
    disconnect_connection(w, name);
}

/// [`disconnect`] without the Port Forward rules: the tab was closed, and a rule that is on keeps
/// the Device connected ([`release`] sees it).
pub(super) fn disconnect_connection(w: Ws, name: &str) {
    end_connection(w, name);
    release(w, name);
}

/// What the tab uses of the connection ends (its Shell, its questions); the connection itself is
/// let go by the caller.
fn end_connection(w: Ws, name: &str) {
    // Files being edited stop being watched; what was not uploaded is kept.
    edit::end_device(w, name);
    let (shell, ask, key) = side(name, |s| {
        s.leaving = true;
        s.pid = None;
        s.shell_gen += 1;
        s.starting = false;
        s.conn_gen += 1;
        (s.shell.take(), s.ask_reply.take(), s.key_reply.take())
    });
    if let Some(sh) = shell {
        let _ = sh.send(ShellIn::Close);
    }
    if let Some(a) = ask {
        let _ = a.send(None);
    }
    if let Some(k) = key {
        let _ = k.send(false);
    }
    if w.dev.get(name).is_some() {
        w.dev.update(name, |rt| {
            rt.conn = Conn::Off;
            rt.ask = None;
            rt.host_key = None;
            rt.log = false;
            rt.steps.clear();
            rt.retries = 0;
            rt.retry = Retry::default();
            rt.entries = None;
            rt.menu = None;
            rt.shell_ended = false;
            rt.shell_menu = false;
            rt.ending = None;
            rt.browser.state = None;
            rt.browser.ticks.clear();
        });
    }
}

/// Reconnect: ends the connection and makes it again. The Port Forward rules stay on. The old one is
/// gone before the new one starts, unless a Live Log Space or a rule uses it: then it is used again.
pub fn reconnect(w: Ws, name: &str) {
    let Some(d) = w.dev.get(name) else { return };
    end_connection(w, name);
    if d.kind.has_tabs() {
        release(w, name);
        super::open(w, name);
        return;
    }
    let shared = followed(w, name) || forwards::holds(w, name);
    let (n, generation) = (name.to_string(), side(name, |s| s.conn_gen));
    w.dev.update(name, |rt| rt.conn = Conn::Connecting);
    w.root.run(|| {
        spawn(async move {
            if !shared {
                let _ = blocking(move || device::remote().connection(&d).map(|c| c.disconnect(&d))).await;
            }
            // Disconnected, closed or connected again meanwhile: that stands.
            if side(&n, |s| s.conn_gen) != generation {
                return;
            }
            w.dev.update(&n, |rt| rt.conn = Conn::Off);
            open(w, &n);
        })
    });
}

/// A Device's tab closes (its x, a removal, a rename): that is its disconnect (`tab_closed`).
/// Called once at the window's start.
pub fn watch_tabs(w: Ws) {
    let open = std::cell::RefCell::new(w.pages.get_untracked());
    effect(move || {
        let now = w.pages.get();
        let gone: Vec<String> = open.borrow().iter().filter(|p| !now.contains(p)).filter_map(|p| if let Page::Device(n) = p { Some(n.clone()) } else { None }).collect();
        *open.borrow_mut() = now;
        untracked(|| gone.iter().for_each(|n| tab_closed(w, n)));
    });
}

/// Closes the Device's tab from inside `devices` (a removal) and lets go of it at once: `watch_tabs` diffs the open Pages between runs, so a close
/// and a `show_page` of the same Device in one batch would not show up there.
pub(super) fn close_tab(w: Ws, name: &str) {
    crate::ws::close_page(w, &Page::Device(name.to_string()));
    tab_closed(w, name);
}

/// The Device's tab was closed: that is its disconnect. The Shell, Files,
/// questions waiting and the Shell's output all go; opened again, the tab
/// starts afresh (on its Settings, or connecting on a double click).
pub fn tab_closed(w: Ws, name: &str) {
    if w.dev.rt_with(name, |rt| rt.conn != Conn::Off) {
        log::info!("device {name}: tab closed");
    }
    disconnect_connection(w, name);
    // `leaving` and the generations stay: a connect or Shell still under way is dropped.
    side(name, |s| {
        s.transcript.clear();
        s.term = None;
        s.path_focus = false;
    });
    w.dev.rt.update(|m| {
        m.remove(name);
    });
    w.dev.drafts.update(|m| {
        m.remove(name);
    });
}

/// Whether a Live Log Space uses the Device: one reading it, or an open
/// tab of one that reads nothing now (a Warm or Dormant Tab, rule 44).
pub(super) fn followed(w: Ws, name: &str) -> bool {
    w.dev.live_use.with_untracked(|(devices, _)| devices.iter().any(|d| d == name))
}

/// What the Live Log Spaces use now, told by `live` whenever it changes: the Devices they read
/// or keep a tab of (`devices`), those of them read through a Browser Console (`browsers`), and
/// the Live Log Spaces themselves (`spaces`, by id and name).
pub fn set_live_use(w: Ws, devices: Vec<String>, browsers: Vec<String>, spaces: Vec<(u64, String)>) {
    w.dev.live_use.set((devices, browsers));
    w.dev.live_spaces.set(spaces);
}

/// The Live Log Spaces, by id and name, as `live` last told ([`set_live_use`]).
pub fn live_spaces(w: Ws) -> Vec<(u64, String)> {
    w.dev.live_spaces.get()
}

/// Ends the connection to the Device unless something still uses it: its
/// tab while connected, or a Live Log Space reading it (which then keeps the
/// connection until it is closed; it shares it with the tab). Called when
/// the tab disconnects or closes, and when a Live Log Space closes.
pub fn release(w: Ws, name: &str) {
    let tab_on = w.pages.with_untracked(|v| v.contains(&Page::Device(name.to_string()))) && w.dev.rt.with_untracked(|m| m.get(name).is_some_and(|r| r.conn != Conn::Off));
    if tab_on || followed(w, name) || forwards::holds(w, name) {
        return;
    }
    crate::diagnostics::activity::record("live-disconnect", "a device".to_string());
    let Some(d) = w.dev.get(name) else { return };
    // A browser's connection is its hub: it ends with the Device's.
    if d.kind.has_tabs() {
        browser::drop_hub(name);
        return;
    }
    let _ = blocking(move || device::remote().connection(&d).map(|c| c.disconnect(&d)));
}

/// A Commands tab holds (`on`) or lets go of the connection to `name` it made to run a command
/// (`commands` says; a Reload that ends does not let a Device go while one holds it).
pub fn hold_for_commands(w: Ws, name: &str, on: bool) {
    w.dev.commands_hold.update(|v| {
        v.retain(|d| d != name);
        if on {
            v.push(name.to_string());
        }
    });
}

/// A Commands tab that connected `name` to run a command closed: the
/// connection ends unless the Device's tab or a Live Log Space uses it.
/// While a Reload reads from it, the last Reload lets it go instead.
pub fn release_quiet(w: Ws, name: &str) {
    if w.pages.with_untracked(|v| v.contains(&Page::Device(name.to_string()))) || followed(w, name) {
        return;
    }
    let reloading = RELOADS.with(|r| match r.borrow_mut().get_mut(name) {
        Some(h) if h.reloads > 0 => {
            h.let_go = true;
            true
        }
        _ => false,
    });
    if reloading {
        return;
    }
    let (ask, key) = side(name, |s| {
        s.conn_gen += 1;
        (s.ask_reply.take(), s.key_reply.take())
    });
    if let Some(a) = ask {
        let _ = a.send(None);
    }
    if let Some(k) = key {
        let _ = k.send(false);
    }
    w.dev.rt.update(|m| {
        m.remove(name);
    });
    release(w, name);
}

/// The connection dropped: say when, keep what Files listed, and retry by
/// itself (a Device that asks questions waits for Enter or Retry now).
pub(super) fn lost(w: Ws, name: &str) {
    if side(name, |s| s.leaving) || w.dev.rt_of(name).conn != Conn::On {
        return;
    }
    crate::diagnostics::activity::record("live-lost", "a device lost its connection".to_string());
    log::warn!("device connection lost: the Device does not answer (Device {name})");
    side(name, |s| {
        s.shell = None;
        s.pid = None;
        // What the old Shell still prints, or one still opening, is not shown any more.
        s.shell_gen += 1;
        s.starting = false;
        s.waits = 0;
        s.said_stopped = false;
    });
    w.dev.update(name, |rt| {
        rt.conn = Conn::Lost;
        rt.lost_at = format!("{} UTC", fmt_clock(now_ms() % 86_400_000));
        rt.retries = 0;
        rt.shell_ended = false;
    });
    retry_later(w, name);
    if let Some(d) = w.dev.get(name).filter(|d| d.kind.has_shell()) {
        say_after_program(name, if d.asks { "Connection lost. Press Enter to connect again." } else { "Connection lost. Reconnecting… Press Enter to try now." });
    }
}

/// The next automatic try of a lost connection, or none any more ([`Retry::Stopped`]).
fn retry_later(w: Ws, name: &str) {
    let Some(d) = w.dev.get(name) else { return };
    // An ADB device over USB waits as long as it is in use (plugged back
    // any time); over Wi-Fi, the SSH backoff for about five minutes.
    // Through an SSH Device it is that Device's reconnect that is waited for, as over Wi-Fi.
    let usb = d.kind == Kind::Adb && d.host.trim().is_empty() && d.adb_server.is_local();
    let limit = match d.kind { Kind::Adb if !usb => 12, Kind::Adb | Kind::Ssh | Kind::Serial | Kind::Telnet | Kind::Browser => 5 };
    let (waits, generation) = side(name, |s| (s.waits, s.conn_gen));
    if d.asks || (!usb && waits >= limit) {
        w.dev.update(name, |rt| rt.retry = Retry::Stopped);
        return;
    }
    w.dev.update(name, |rt| rt.retry = Retry::Waiting);
    side(name, |s| s.waits += 1);
    let name = name.to_string();
    let first = RETRY_MS.load(Ordering::SeqCst);
    let delay = Duration::from_millis(if usb { first / 2 } else { first << waits.min(3) });
    w.root.run(|| {
        set_timeout(delay, move || {
            // A try begun meanwhile (Enter, Retry now) took this one's place.
            if side(&name, |s| s.conn_gen) == generation && w.dev.rt_with(&name, |rt| rt.conn == Conn::Lost) {
                connect_with(w, &name, true);
            }
        })
    });
}
