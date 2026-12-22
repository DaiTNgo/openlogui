//! The Performance Monitor of nsh (the Palette's toggle, or `NSH_FPS` at
//! launch): off, or nsh's whole panel, through its runtime monitor API; while
//! it is on, nsh logs one `nsh::fps` line a second, which the app's own log
//! keeps (`mcp::logbuf`). For this run only: nothing is kept.

use crate::palette::Command;
use crate::ws::*;
use nsh_core::FpsMode;
use nsh_core::prelude::*;

/// Shows the monitor's panel, or turns the monitor off.
fn apply(on: bool) {
    if on {
        nsh_core::prelude::set_fps_mode(FpsMode::Expanded);
    }
    nsh_core::prelude::set_fps_enabled(on);
}

/// `NSH_FPS` asks for the monitor: set to anything but empty, `0` or `false`
/// (as nsh-engine reads it, which this app links in tests only).
fn by_env() -> bool {
    std::env::var_os("NSH_FPS").is_some_and(|v| !matches!(v.to_str(), Some("" | "0" | "false")))
}

/// When the window opens: the platform has turned the monitor on if
/// `NSH_FPS` asks for it, so the toggle starts on.
pub fn apply_at_start(w: Ws) {
    if by_env() {
        w.set.perf_monitor.set(true);
    }
}

fn on(w: Ws) -> bool {
    w.set.perf_monitor.get()
}

fn toggle(w: Ws) {
    let next = !w.set.perf_monitor.get_untracked();
    apply(next);
    w.set.perf_monitor.set(next);
}

/// The Palette command.
pub fn commands() -> Vec<Command> {
    // Whatever the View.
    vec![Command { on: Some(on), ..Command::shared("workspace.toggle_performance_monitor", "Workspace", "Toggle Performance Monitor", toggle) }]
}
