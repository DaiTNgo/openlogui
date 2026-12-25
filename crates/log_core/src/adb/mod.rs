//! Android devices through the adb server running on this computer
//! (ADR-0033): its local protocol for everything, the `adb` program only to
//! start a server and to pair.

pub mod appset;
pub mod bugreport;
pub mod devices;
pub mod forward;
pub mod install;
pub mod live;
pub mod packages;
pub mod pair;
pub mod program;
pub mod shell;
pub mod status;
pub mod sync;
pub mod tcpip;
pub mod transport;
pub mod wire;

/// The old path of [`crate::logcat`]: many places of `log_nsh` name it.
pub use crate::logcat as advanced;
pub use appset::AppSet;
pub use devices::{Any, AnyError, DeviceState, Found, Reach, Tracker};
pub use live::{AdbCommandSource, AdbConnector, AdbFileSource, AdbPlace, AdbSession};
pub use shell::{AdbExec, ExecReader, ExecWriter, Output};
pub use transport::{PickError, Target};
pub use forward::{FixedSession, SessionSource, SshDialer};
pub use wire::{AdbConn, AdbError, AdbServer, AdbStream, ChannelDialer, Dial, DialFuture};
