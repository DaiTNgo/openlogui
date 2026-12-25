//! Breaks: where the lines of a file stop being continuous, why, and the mark
//! drawn there between two rows. A live source says them, the Line Index keeps
//! them.

/// Why a Remote Command runs again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestartKind {
    /// The user pressed Restart.
    Manual,
    /// The command exited and Restart on exit is on.
    OnExit,
    /// The connection came back and the command is run again as typed.
    AfterDisconnect,
    /// Resuming by time failed: the command runs as it was written.
    ResumeFailed,
    /// The tab was chosen again or the app opened: the command runs again
    /// below the output its Remote Cache kept, resumed from the time of its
    /// last line (seconds into the day) or as written.
    Reopened(Option<u32>),
}

/// Why the lines of a file stop being continuous.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakKind {
    /// Another file is at the path; the old one is still on disk, renamed.
    Rotated,
    /// Another file is at the path; the old one was deleted (`mv other.log
    /// app.log`).
    Replaced,
    Truncated,
    /// The same file, written over in place: the lines read are gone.
    Rewritten,
    Deleted,
    Disconnected,
    Reconnected,
    /// Older lines left the Live Window.
    LeftWindow,
    /// A Remote Command exited with this code (`None`: killed by a signal).
    Exited(Option<u32>),
    /// A Remote Command runs again from its start: a new Generation.
    Restarted(RestartKind),
    /// The connection came back and the Remote Command went on from the time
    /// of its last line (seconds into the day of the Server's own clock).
    Resumed(u32),
    /// The Server's clock went back while resuming: lines may repeat.
    ClockWentBack,
    /// This many lines that came while Paused (or while no tab read a Remote
    /// Command) did not fit the Live Window and were dropped.
    Skipped(u32),
    /// The user cleared the file.
    Cleared,
    /// An earlier Generation, a Rotated File, is on the Server above the
    /// oldest line held: Open in full reads it. Drawn at the top of the
    /// lines of the file, with a button.
    EarlierAvailable,
    /// The lines since the Starting Time do not fit the Live Window.
    StartTimeOverflow,
    /// The read of a Remote Copy was cancelled; the lines end here.
    ReadCancelled,
    /// The read of a Remote Copy stopped at the Full Read Limit.
    ReadLimit,
    /// The file was rotated while a Remote Copy read it.
    ReadRotated,
    /// Older lines of a Remote Copy were left out to fit the Full Read Limit.
    OlderNotRead,
    /// The Remote Command was edited: the lines after the Break are the new
    /// command's, a new Generation. The Break names both commands.
    CommandChanged,
    /// Above the output of an earlier Run of a Remote Command, kept in its
    /// Remote Cache.
    PreviousRun,
    /// A tab read by a Browser Console was reloaded. The lines go on with the
    /// same Generation. (A move to another page is `SourceEvent::Navigated`,
    /// which has the URL.)
    Reloaded,
}

impl BreakKind {
    pub fn label(self) -> &'static str {
        match self {
            BreakKind::Rotated => "rotated",
            BreakKind::Replaced => "replaced",
            BreakKind::Truncated => "truncated",
            BreakKind::Rewritten => "rewritten",
            BreakKind::Deleted => "deleted",
            BreakKind::Disconnected => "disconnected",
            BreakKind::Reconnected => "reconnected",
            BreakKind::LeftWindow => "older lines left the window",
            BreakKind::Exited(_) => "exited",
            BreakKind::Restarted(_) => "restarted",
            BreakKind::Resumed(_) => "reconnected",
            BreakKind::ClockWentBack => "server clock went back, lines may be repeated",
            BreakKind::Skipped(_) => "older lines left the window",
            BreakKind::Cleared => "cleared",
            BreakKind::EarlierAvailable => "earlier generation",
            BreakKind::StartTimeOverflow => "lines since the Starting Time do not fit the Live Window",
            BreakKind::ReadCancelled => "read cancelled",
            BreakKind::ReadLimit => "stopped at Full Read Limit",
            BreakKind::ReadRotated => "file rotated while reading",
            BreakKind::OlderNotRead => "older lines were not read",
            BreakKind::CommandChanged => "command changed",
            BreakKind::PreviousRun => "previous run",
            BreakKind::Reloaded => "reloaded",
        }
    }

    /// Whether the lines after the Break are a new Generation of the file.
    pub fn starts_generation(self) -> bool {
        matches!(
            self,
            BreakKind::Rotated
                | BreakKind::Replaced
                | BreakKind::Truncated
                | BreakKind::Rewritten
                | BreakKind::Deleted
                | BreakKind::Restarted(_)
                | BreakKind::CommandChanged
        )
    }
}

/// A mark drawn between two rows where the lines of a file are not
/// continuous. Not a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BreakMark {
    kind: BreakKind,
    /// Reason, file name and time, e.g. `app.log rotated 10:02:11`.
    label: String,
}
