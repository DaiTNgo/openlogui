//! A command's shell step on a Device, run on a terminal of its own: its output streamed into a [`Sink`].
//! The Terminal's own shell (`shell`) falls back to it; `commands/` runs its steps through it.

use super::Kind;
use super::lines::{Colors, FLOOD_PAUSE, Lines};
use log_core::device::{self, Device, ExecOut};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Where the steps of a command say what they do and print: the Terminal's
/// console, or the result view of a Commands tab.
pub(crate) trait Sink {
    fn say(&self, kind: Kind, text: String);
    /// The lines of one piece of output, together: a flood has thousands in each.
    fn say_all(&self, kind: Kind, lines: Vec<String>) {
        for l in lines {
            self.say(kind, l);
        }
    }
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
    /// That shell started again on `device`, in the login folder: the one it was in is gone.
    fn folder_gone(&self, device: &str) {
        let _ = device;
    }
    /// The shell command ended with the exit status `code`, not 0.
    fn failed(&self, code: i32) {
        let _ = code;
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
    // Bounded: a flood waits on the Device, with the thread below, while it is not shown.
    let (tx, mut rx) = device::output();
    let (told, end) = tokio::sync::oneshot::channel();
    let device = d.name.clone();
    // An Android device older than shell protocol v2 gives no exit status: a step ends as done.
    let no_status = d.kind == log_core::device::Kind::Adb && device::remote().android(&d).and_then(|a| a.adb_info(&d)).is_some_and(|i| !i.v2);
    let t = std::time::Instant::now();
    let stop = Arc::new(AtomicBool::new(false));
    // Dropped before `rx`: a thread that waits for room finds `stop` on once it is let go.
    let _stop = StopOnDrop(stop.clone());
    std::thread::spawn(move || {
        let r = device::remote().need_commands(&d).and_then(|r| r.exec(&d, &cmd, &stop, &mut |o| {
            tx.send_blocking(&o);
        }));
        let _ = told.send(r);
        // The end is there before the output ends.
        drop(tx);
    });
    // Output comes in pieces: a line shows once it ends (or the command does).
    // A color a line leaves on goes on to the next lines of the same stream.
    let mut streams = [(Kind::Out, Lines::default(), Colors::default()), (Kind::Err, Lines::default(), Colors::default())];
    loop {
        // A Stop is seen while the command prints nothing too.
        let got = tokio::select! {
            biased;
            got = rx.recv_apart() => got,
            _ = nsh_core::prelude::timer(TICK) => Some(Vec::new()),
        };
        if !sink.live() {
            // `_stop` drops here: the command is ended on the Device.
            log::info!("shell step on {device}: stopped after {:.2?}", t.elapsed());
            return false;
        }
        let Some(pieces) = got else { break };
        for piece in pieces {
            let (i, b) = match piece {
                ExecOut::Stdout(b) => (0, b),
                ExecOut::Stderr(b) => (1, b),
            };
            let (kind, lines, colors) = &mut streams[i];
            sink.say_all(*kind, colors.carry(lines.feed(&b)));
        }
        // More came while this was shown: a flood. The app draws and hears a Stop before the next piece.
        if rx.is_waiting() {
            nsh_core::prelude::timer(FLOOD_PAUSE).await;
        }
    }
    for (kind, lines, colors) in &mut streams {
        sink.say_all(*kind, colors.carry(lines.rest().into_iter().collect()));
    }
    let Ok(end) = end.await else { return false };
    // The command's text is not logged: it may hold a secret.
    match &end {
        Ok(Some(code)) => log::info!("shell step on {device}: exit {code} in {:.2?}", t.elapsed()),
        Ok(None) => log::warn!("run shell step failed: ended without an exit status (Device {device}) after {:.2?}", t.elapsed()),
        Err(e) => log::warn!("run shell step failed: could not run (Device {device}): {e}"),
    }
    match end {
        Ok(Some(0)) => true,
        Ok(Some(code)) => {
            sink.failed(code as i32);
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
    }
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
