//! Diagnostics — Save diagnostics, performance monitor, probes.
//! Belongs here: the diagnostics report, the activity log (breadcrumbs, `activity.rs`) and the report's read of it, the app's own log buffer (`logbuf.rs`, `logfile.rs`: the ring the `app_logs` tool reads and the rolling file), the performance monitor, the test probes.
//! Not here: the MCP tools that read the log → `mcp/`; Program logs of a Device → `devices/`.
//!
//! Save Diagnostics… (openspec-less ticket `perf-diagnostics/03`): a plain
//! text file a user reads, then attaches to a bug report. Nothing leaves the
//! machine on its own.
//!
//! It holds: the app, the OS, the renderer, the display's refresh rate, the
//! window; each open tab (kind, size, rows, Log Format, Live); the settings
//! that differ from their defaults; the latest `nsh::fps` lines of the
//! performance monitor (a line saying it was off, and how to turn it on,
//! when there are none); and the warnings and errors of the app's own log.
//!
//! It never holds a line of any log the user opened, Search text, Highlight
//! Rule patterns, passwords, tokens or the host names of Devices (they are
//! counted). Paths show as file names unless "Include full paths" is ticked
//! (Settings, Appearance; off at every start). The report is built by the
//! pure [`report`] from a [`Facts`] that [`gather`] reads off the window, so
//! what goes in is testable without one. Free text (the app log's lines) is
//! also scrubbed: the words in [`Facts::redact`] (Device hosts and users,
//! the Search, Highlight Rule patterns) become `<redacted>`, and, without
//! full paths, every path becomes its file name.

pub mod activity;
pub mod logbuf;
mod logfile;
pub(crate) mod perf_monitor;
pub mod probe;
mod report;
mod save;

pub(crate) use report::{FPS_LINES, Facts, FileRef, LOG_LINES, LogLine, MONITOR_OFF, SLOW_LOOKBACK_MS, SLOW_MS, SlowFrame, TabInfo, Timed, default_file_name, include_full_paths, refresh_of, renderer_of, report, set_include_full_paths, slow_frames};
use report::file_name_of;
pub(crate) use save::{command, settings_block};
