//! A command's shell step on a Device, run on a terminal of its own: its output streamed into a [`Sink`].
//! The Terminal's own shell (`shell`) falls back to it; `commands/` runs its steps through it.

use super::Kind;
use log_core::device::{self, Device, ExecOut};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Where the steps of a command say what they do and print: the Terminal's
/// console, or the result view of a Commands tab.
pub(crate) trait Sink {
    fn say(&self, kind: Kind, text: String);
    /// A built-in step (`/bookmark`, `/clear`, `/help`).
    fn built(&self, name: &str, args: &str);
    /// Still wanted: after a Stop, what comes is dropped and no step follows.
    fn live(&self) -> bool {
        true
    }
    /// The Log Space whose Terminal's own shell runs a `!` line
    /// ([`Step::Typed`]); `None`: it runs on its own.
    fn shell_space(&self) -> Option<u64> {
        None
    }
    /// That shell on `device` ended a command in `dir`, its home `home`.
    fn cwd(&self, device: &str, dir: &str, home: &str) {
        let _ = (device, dir, home);
    }
    /// A command runs in that shell now, the program it starts named
    /// `what`, and a line typed goes to it as its input; `None`: no more.
    fn feeding(&self, what: Option<&str>) {
        let _ = what;
    }
}

/// How often a running shell step looks whether it is still wanted
/// ([`Sink::live`]) while the command prints nothing.
const TICK: Duration = Duration::from_millis(200);

/// Turns `stop` on when dropped: however [`shell`] ends (the command ended,
/// a Stop, its task dropped), the command does not run on without it.
struct StopOnDrop(Arc<AtomicBool>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// Runs `cmd` on `d`, its output streamed into `sink`. `true` when it ended
/// well. Once `sink` is no longer [`Sink::live`] (a Stop, its tab closed, an
/// MCP call over) the command is ended on the Device and its thread ends.
pub(crate) async fn shell(sink: Rc<dyn Sink>, d: Device, cmd: String) -> bool {
    enum Ev {
        Out(ExecOut),
        End(Result<Option<u32>, String>),
        /// Nothing came for a [`TICK`]: a chance to see a Stop.
        Tick,
    }
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Ev>();
    let device = d.name.clone();
    // An Android device older than shell protocol v2 gives no exit status: a step ends as done.
    let no_status = d.kind == log_core::device::Kind::Adb && device::remote().adb_info(&d).is_some_and(|i| !i.v2);
    let t = std::time::Instant::now();
    let stop = Arc::new(AtomicBool::new(false));
    let _stop = StopOnDrop(stop.clone());
    std::thread::spawn(move || {
        let r = device::remote();
        let tx2 = tx.clone();
        let end = r.exec(&d, &cmd, &stop, &mut |o| {
            let _ = tx2.send(Ev::Out(o));
        });
        let _ = tx.send(Ev::End(end));
    });
    // Output comes in pieces: a line shows once it ends (or the command does).
    let mut part = [String::new(), String::new()];
    // A color a line leaves on goes on to the next lines of the same stream.
    let mut carry = [crate::kit::ansi::Carry::default(), crate::kit::ansi::Carry::default()];
    let flush = |part: &mut String, carry: &mut crate::kit::ansi::Carry, kind: Kind, all: bool| {
        while let Some(i) = part.find('\n') {
            let l: String = part.drain(..=i).collect();
            sink.say(kind, carry.carry(l.trim_end_matches(['\n', '\r'])));
        }
        if all && !part.is_empty() {
            sink.say(kind, carry.carry(&std::mem::take(part)));
        }
    };
    loop {
        // A Stop is seen while the command prints nothing too.
        let ev = tokio::select! {
            biased;
            ev = rx.recv() => ev,
            _ = nsh_core::prelude::timer(TICK) => Some(Ev::Tick),
        };
        let Some(ev) = ev else { break };
        if !sink.live() {
            // `_stop` drops here: the command is ended on the Device.
            log::info!("shell step on {device}: stopped after {:.2?}", t.elapsed());
            return false;
        }
        match ev {
            Ev::Tick => {}
            Ev::Out(ExecOut::Stdout(b)) => {
                part[0].push_str(&String::from_utf8_lossy(&b));
                flush(&mut part[0], &mut carry[0], Kind::Out, false);
            }
            Ev::Out(ExecOut::Stderr(b)) => {
                part[1].push_str(&String::from_utf8_lossy(&b));
                flush(&mut part[1], &mut carry[1], Kind::Err, false);
            }
            Ev::End(end) => {
                flush(&mut part[0], &mut carry[0], Kind::Out, true);
                flush(&mut part[1], &mut carry[1], Kind::Err, true);
                // The command's text is not logged: it may hold a secret.
                match &end {
                    Ok(Some(code)) => log::info!("shell step on {device}: exit {code} in {:.2?}", t.elapsed()),
                    Ok(None) => log::warn!("run shell step failed: ended without an exit status (Device {device}) after {:.2?}", t.elapsed()),
                    Err(e) => log::warn!("run shell step failed: could not run (Device {device}): {e}"),
                }
                return match end {
                    Ok(Some(0)) => true,
                    Ok(Some(code)) => {
                        sink.say(Kind::Err, format!("exit {code}"));
                        false
                    }
                    Ok(None) if no_status => {
                        if said_no_status(&device) {
                            sink.say(Kind::Out, format!("{device} gives no exit status: each step is taken as done"));
                        }
                        true
                    }
                    Ok(None) => {
                        sink.say(Kind::Err, "ended without an exit status".into());
                        false
                    }
                    Err(e) => {
                        sink.say(Kind::Err, e);
                        false
                    }
                };
            }
        }
    }
    false
}

/// True the first time `device` is named here: its "gives no exit status" is said once.
fn said_no_status(device: &str) -> bool {
    static SAID: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    let mut said = SAID.lock().unwrap();
    if said.iter().any(|d| d == device) {
        return false;
    }
    said.push(device.to_string());
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_exit_status_is_said_once_per_device() {
        assert!(said_no_status("old-phone-a"));
        assert!(!said_no_status("old-phone-a"));
        assert!(said_no_status("old-phone-b"));
    }
}
