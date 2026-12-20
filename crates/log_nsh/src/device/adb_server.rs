//! The adb server as a thing to look at and, when the user asks, restart
//! (adb-server design decisions 7 and 8): its status line, "Restart adb
//! server…", "Restart with verbose log…" and "Open adb log". Nothing here
//! runs by itself: the callers are the buttons of Settings.

use super::adb::{AdbRemote, port_setting, program_setting};
use super::*;
use log_core::adb::program::{self, Places};
use log_core::adb::status::{self, ServerStatus};
use std::path::PathBuf;
use std::time::Duration;

/// What Restart asks before it runs anything.
pub const RESTART_QUESTION: &str =
    "Restart the adb server? Every program using it (Android Studio, scrcpy, other terminals) loses its devices for a few seconds; Logcats in this app go on by themselves.";

/// The label of the button, with the SSH Device named when the server is its.
pub fn restart_label(on: &AdbHost) -> String {
    match on.ssh_device() {
        Some(ssh) => format!("Restart adb server on {ssh}…"),
        None => "Restart adb server…".to_string(),
    }
}

/// A server at an address is never restarted from here.
pub fn can_restart(on: &AdbHost) -> bool {
    !matches!(on, AdbHost::Address { .. })
}

impl AdbRemote {
    /// What the running server of `on` says, with the words of the Status line when it is This
    /// Computer's. Blocks.
    pub fn status_line(&self, on: &AdbHost) -> String {
        let server = self.server_of(on);
        let port = server.port();
        let found = program::find(&Places::from_env(program_setting()));
        let program = found.as_ref().map(|p| (p.path.display().to_string(), format!("1.0.{}", p.version.protocol)));
        let st = self.rt_block(async { tokio::time::timeout(Duration::from_secs(3), status::read(&server)).await.ok()?.ok() });
        status::words(program.as_ref().map(|(p, v)| (p.as_str(), v.as_str())), port, st.as_ref())
    }

    /// The server's status as it answers now; None: no server.
    pub fn server_status(&self, on: &AdbHost) -> Option<ServerStatus> {
        let server = self.server_of(on);
        self.rt_block(async { tokio::time::timeout(Duration::from_secs(3), status::read(&server)).await.ok()?.ok() })
    }

    /// `kill-server` then `start-server` of `on` (with `ADB_TRACE=all` when `verbose`), after the
    /// user agreed to [`RESTART_QUESTION`]. The devices come back by themselves: every client
    /// finds its server lost and connects again.
    pub fn restart_adb_server(&self, on: &AdbHost, verbose: bool) -> Result<(), String> {
        match on {
            AdbHost::Local => {
                let prog = program::find(&Places::from_env(program_setting())).ok_or_else(|| program::NOT_FOUND.to_string())?;
                let port = port_setting().or_else(|| self.server_of(on).addr.rsplit_once(':').and_then(|(_, p)| p.parse().ok())).filter(|p| *p != 5037);
                program::restart_server(&prog, port, verbose)
            }
            AdbHost::Ssh { device } => {
                let sd = Store::load().devices().into_iter().find(|s| s.kind == Kind::Ssh && s.name == *device);
                let port = sd.as_ref().and_then(|s| s.var("adb_port")).and_then(|p| p.trim().parse().ok()).unwrap_or(5037);
                let adb = sd.as_ref().and_then(|s| s.var("adb")).map(str::to_string);
                let (source, device) = (self.ssh_sessions(device), device.clone());
                self.rt_block(async move {
                    let session = source.session().await?;
                    log_core::adb::forward::restart_over_ssh(&session, &device, adb.as_deref(), port, verbose).await
                })
            }
            AdbHost::Address { host, port } => Err(format!("The adb server at {host}:{port} is restarted on the machine that runs it")),
        }
    }

    /// "Open adb log": a local copy of the server's log, for a Static Log Space. Where the log
    /// is comes from the server (`log_absolute_path`), else adb's own default for the OS; on an
    /// SSH Device the file is read there and kept in a temporary file here.
    pub fn adb_log_copy(&self, on: &AdbHost) -> Result<PathBuf, String> {
        let from_server = self.server_status(on).and_then(|s| s.log_path);
        match on {
            AdbHost::Local => {
                let path = from_server.map(PathBuf::from).unwrap_or_else(default_log_path);
                if path.is_file() { Ok(path) } else { Err(format!("No adb log at {}", path.display())) }
            }
            AdbHost::Ssh { device } => {
                let path = from_server.unwrap_or_else(|| "/tmp/adb.$(id -u).log".to_string());
                let source = self.ssh_sessions(device);
                let (device, on_device) = (device.clone(), device.clone());
                let bytes = self.rt_block(async move {
                    let session = source.session().await?;
                    let quoted = if path.contains('$') { path.clone() } else { log_core::remote::shell_quote(&path) };
                    let out = session.exec(&format!("cat {quoted}")).await?;
                    if out.exit_status.is_some_and(|c| c != 0) {
                        return Err(format!("No adb log on {on_device}: {}", out.stderr_text().trim()));
                    }
                    Ok(out.stdout)
                })?;
                let file = std::env::temp_dir().join(format!("adb-log-{}.txt", device.replace(['/', '\\', ' '], "_")));
                std::fs::write(&file, bytes).map_err(|e| e.to_string())?;
                Ok(file)
            }
            AdbHost::Address { host, port } => Err(format!("The log of the adb server at {host}:{port} is on the machine that runs it")),
        }
    }
}

/// adb's default log: `adb.<uid>.log` in the temp folder (`$TMPDIR` on macOS, `/tmp` elsewhere),
/// `adb.log` in `%TEMP%` on Windows.
fn default_log_path() -> PathBuf {
    #[cfg(windows)]
    {
        std::env::temp_dir().join("adb.log")
    }
    #[cfg(not(windows))]
    {
        let uid = std::process::Command::new("id").arg("-u").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        let dir = if cfg!(target_os = "macos") { std::env::temp_dir() } else { PathBuf::from("/tmp") };
        dir.join(format!("adb.{uid}.log"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_button_names_the_ssh_device_and_an_address_has_none() {
        assert_eq!(restart_label(&AdbHost::Local), "Restart adb server…");
        assert_eq!(restart_label(&AdbHost::Ssh { device: "lab-box".into() }), "Restart adb server on lab-box…");
        assert!(can_restart(&AdbHost::Local) && can_restart(&AdbHost::Ssh { device: "x".into() }));
        assert!(!can_restart(&AdbHost::Address { host: "10.0.0.9".into(), port: 5037 }));
    }

    #[test]
    fn the_question_names_what_is_dropped() {
        assert!(RESTART_QUESTION.starts_with("Restart the adb server? Every program using it (Android Studio, scrcpy, other terminals)"));
        assert!(RESTART_QUESTION.ends_with("Logcats in this app go on by themselves."));
    }
}
