//! Live reading: a `LineSource` per file sends the lines of a file that is
//! still being written to the app, in the same way for local and remote files.

/// The name a Logcat's lines go by: a fake Device's file, and the key of its Log Format.
pub const LOGCAT_KEY: &str = "logcat";

pub mod backward;
pub mod browser_console;
pub mod buffer;
pub mod command;
pub mod health;
pub mod line_time;
pub mod local;
pub mod remote;
pub mod resume;
pub mod source;
pub mod sources;
pub mod splitter;
pub(crate) mod supervisor;

pub(crate) use buffer::BreakMark;
pub use browser_console::{BrowserConsoleSource, BrowserFollow, LatestUrl, TabClaims};
pub use command::RemoteCommandSource;
pub use local::LocalFileSource;
pub use remote::RemoteFileSource;
pub use source::{
    BreakKind, LineSource, LOCAL_POLL_INTERVAL, RestartKind, SourceCommand, SourceEvent, SourceHandle,
    SourceStatus, StatusTone, StreamMask, clock_text,
};

/// How many older lines one Load more adds to a Remote File.
pub const LOAD_MORE_STEP: usize = 10_000;
/// How often, in seconds, a Live Glob checks its folder for new files.
pub const GLOB_SCAN: u64 = 5;

/// `default`, unless the environment variable `var` says another number: the
/// headless tests shorten the fixed values with it.
pub fn tuned(var: &str, default: u64) -> u64 {
    std::env::var(var).ok().and_then(|v| v.parse().ok()).filter(|n| *n > 0).unwrap_or(default)
}

/// [`LOAD_MORE_STEP`] (`$LOG_NSH_LOAD_MORE_STEP` in tests).
pub fn load_more_step() -> usize {
    tuned("LOG_NSH_LOAD_MORE_STEP", LOAD_MORE_STEP as u64) as usize
}

/// [`GLOB_SCAN`] (`$LOG_NSH_GLOB_SCAN` in tests).
pub fn glob_scan() -> u64 {
    tuned("LOG_NSH_GLOB_SCAN", GLOB_SCAN)
}

/// The `format_key` of every Browser Console source.
pub const BROWSER_KEY: &str = "browser-console";

/// The key a Log Terminal's Log Format is kept by (a command's output has no
/// file name of its own).
pub const TERMINAL_KEY: &str = "terminal";

/// The `format_key` of a followed file at `path` on a Device: its name.
pub fn key_of_path(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_string()
}

/// `kubectl logs -f worker` -> `worker`: a Remote Command's name in its space.
pub fn command_name(c: &str) -> String {
    c.split_whitespace().filter(|t| !t.starts_with('-')).last().unwrap_or(c).to_string()
}
