//! A source that stops when its permission is taken away: what it sends is
//! passed on while the gate still lets the Device be connected. The clients ask
//! the gate before each connection themselves; this ends a log that is followed
//! on a connection made before.

use super::Conn;
use log_core::live::{SourceCommand, SourceEvent, SourceHandle, SourceStatus};
use log_core::remote::Gate;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How often the Settings and Devices are read again while a log is followed.
const RECHECK: Duration = Duration::from_millis(if cfg!(test) { 100 } else { 3000 });
/// Events not yet taken, before the source is made to wait.
const AHEAD: usize = 32;

/// `inner` behind the gate. `conn` stays connected as long as this is read.
pub(super) fn guarded(inner: SourceHandle, conn: Arc<Conn>, gate: Gate) -> SourceHandle {
    let (events, event_rx) = async_channel::unbounded::<SourceEvent>();
    let (commands, command_rx) = async_channel::unbounded::<SourceCommand>();
    std::thread::spawn(move || {
        let _conn = conn;
        let mut checked = Instant::now();
        loop {
            loop {
                match command_rx.try_recv() {
                    Ok(SourceCommand::Close) | Err(async_channel::TryRecvError::Closed) => return inner.send(SourceCommand::Close),
                    Ok(c) => inner.send(c),
                    Err(async_channel::TryRecvError::Empty) => break,
                }
            }
            if events.is_closed() {
                return inner.send(SourceCommand::Close);
            }
            let (mut busy, mut lost) = (false, false);
            while events.len() < AHEAD {
                let Ok(event) = inner.events.try_recv() else { break };
                busy = true;
                lost |= matches!(event, SourceEvent::Status(SourceStatus::Reconnecting));
                let _ = events.try_send(event);
            }
            // A lost connection is asked about at once, before it is tried again.
            if lost || checked.elapsed() >= RECHECK {
                if let Err(why) = gate.check() {
                    inner.send(SourceCommand::Close);
                    let _ = events.try_send(SourceEvent::Status(SourceStatus::Error(format!("stopped following: {why}"))));
                    return;
                }
                checked = Instant::now();
            }
            if !busy {
                std::thread::sleep(super::STEP);
            }
        }
    });
    SourceHandle { events: event_rx, commands }
}
