//! Taking a bug report the way `adb bugreport` does: `bugreportz -p` runs on
//! the device (shell v2, so its lines stay apart from stderr) and prints
//! `BEGIN:<path>`, `PROGRESS:<n>/<total>`, then `OK:<path>` of the zip or
//! `FAIL:<reason>`. The zip itself is pulled by the caller (`sync::pull`).

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::shell::{self, AdbExec};
use super::wire::AdbServer;
use crate::remote::ExecEvent;

/// How often a wait looks at `stop`.
const STOP_POLL: Duration = Duration::from_millis(100);

/// One line `bugreportz -p` prints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// `BEGIN:<path>`: the zip it is going to write.
    Begin(String),
    /// `PROGRESS:<n>/<total>`.
    Progress(u64, u64),
    /// `OK:<path>`: the zip is complete.
    Ok(String),
    /// `FAIL:<reason>`.
    Fail(String),
}

/// What a line of `bugreportz -p` says; `None` for any other text.
pub fn parse_line(line: &str) -> Option<Line> {
    let line = line.trim();
    if let Some(p) = line.strip_prefix("BEGIN:") {
        return Some(Line::Begin(p.trim().to_string()));
    }
    if let Some(p) = line.strip_prefix("PROGRESS:") {
        let (n, total) = p.trim().split_once('/')?;
        return Some(Line::Progress(n.trim().parse().ok()?, total.trim().parse().ok()?));
    }
    if let Some(p) = line.strip_prefix("OK:") {
        return Some(Line::Ok(p.trim().to_string()));
    }
    line.strip_prefix("FAIL:").map(|r| Line::Fail(r.trim().to_string()))
}

/// The percent `n` of `total` is, 0 to 100 (0 while the total is not known).
pub fn percent(n: u64, total: u64) -> u32 {
    if total == 0 { 0 } else { (n.min(total) * 100 / total) as u32 }
}

/// Gathers output bytes (a line may come in two pieces) and gives whole lines.
#[derive(Default)]
pub struct Lines {
    buf: Vec<u8>,
}

impl Lines {
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Line> {
        self.buf.extend_from_slice(bytes);
        let mut out = Vec::new();
        while let Some(at) = self.buf.iter().position(|&b| b == b'\n') {
            let text = String::from_utf8_lossy(&self.buf[..at]).into_owned();
            self.buf.drain(..=at);
            out.extend(parse_line(&text));
        }
        out
    }

    /// The last line, when the output ended without a line break.
    pub fn finish(&mut self) -> Option<Line> {
        let text = String::from_utf8_lossy(&std::mem::take(&mut self.buf)).into_owned();
        parse_line(&text)
    }
}

/// Why a bug report was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// Cancel: the shell was closed, so `dumpstate` stops on the device.
    Cancelled,
    /// The device has no `bugreportz` (Android 6 and older).
    Unsupported,
    /// The connection to the device ended before `OK:` or `FAIL:`.
    Lost,
    /// `FAIL:` or another refusal, with the device's words.
    Device(String),
}

/// Whether `bugreportz -v` says the device can make the zip: it answers with
/// its version and exits 0; a device without it prints `not found` or
/// `inaccessible` (status 127) from the shell.
async fn supported(server: &AdbServer, serial: &str, v2: bool) -> Result<bool, Failure> {
    let out = shell::run(server, serial, "bugreportz -v", v2).await.map_err(|_| Failure::Lost)?;
    Ok(match out.status {
        Some(code) => code == 0,
        // The old shell has no status: its words say.
        None => {
            let text = out.stdout_text().to_lowercase();
            !text.trim().is_empty() && !text.contains("not found") && !text.contains("inaccessible")
        }
    })
}

/// `fut`'s output, or `None` once `stop` is on (looked at every `STOP_POLL`).
async fn unless_stopped<T>(stop: &AtomicBool, fut: impl std::future::Future<Output = T>) -> Option<T> {
    if stop.load(Ordering::Relaxed) {
        return None;
    }
    tokio::pin!(fut);
    loop {
        tokio::select! {
            out = &mut fut => return Some(out),
            _ = tokio::time::sleep(STOP_POLL) => {
                if stop.load(Ordering::Relaxed) {
                    return None;
                }
            }
        }
    }
}

/// Runs `bugreportz -p` on the device `serial` and gives the path of the zip
/// on the device. `progress(percent)` is called as the device reports it
/// (0 first). `stop` turned on closes the shell and gives
/// `Failure::Cancelled`; nothing is pulled here.
pub async fn take(server: &AdbServer, serial: &str, features: &[String], progress: &(dyn Fn(u32) + Sync), stop: &AtomicBool) -> Result<String, Failure> {
    let v2 = features.iter().any(|f| f == "shell_v2");
    if !unless_stopped(stop, supported(server, serial, v2)).await.ok_or(Failure::Cancelled)?? {
        return Err(Failure::Unsupported);
    }
    let mut exec = unless_stopped(stop, AdbExec::start(server, serial, "bugreportz -p", v2)).await.ok_or(Failure::Cancelled)?.map_err(|_| Failure::Lost)?;
    progress(0);
    let mut lines = Lines::default();
    let mut zip: Option<String> = None;
    let mut status: Option<u32> = None;
    loop {
        let Some(event) = unless_stopped(stop, exec.next()).await.ok_or(Failure::Cancelled)? else { break };
        let found = match event {
            ExecEvent::Stdout(b) => lines.push(&b),
            ExecEvent::Stderr(_) => Vec::new(),
            ExecEvent::Exited(s) => {
                status = s;
                lines.finish().into_iter().collect()
            }
        };
        for line in found {
            match line {
                Line::Begin(_) => {}
                Line::Progress(n, total) => progress(percent(n, total)),
                Line::Ok(path) => zip = Some(path),
                Line::Fail(reason) => return Err(Failure::Device(reason)),
            }
        }
        if zip.is_some() {
            break;
        }
    }
    match zip {
        Some(path) => {
            progress(100);
            Ok(path)
        }
        None => match status {
            Some(code) if code != 0 => Err(Failure::Device(format!("bugreportz failed (exit {code})"))),
            _ => Err(Failure::Lost),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_read() {
        assert_eq!(parse_line("BEGIN:/data/user_de/0/com.android.shell/files/bugreports/bugreport-x.zip\n"), Some(Line::Begin("/data/user_de/0/com.android.shell/files/bugreports/bugreport-x.zip".into())));
        assert_eq!(parse_line("PROGRESS:42/100"), Some(Line::Progress(42, 100)));
        assert_eq!(parse_line("OK:/bugreports/a.zip"), Some(Line::Ok("/bugreports/a.zip".into())));
        assert_eq!(parse_line("FAIL:no space"), Some(Line::Fail("no space".into())));
        assert_eq!(parse_line("dumpstate: something else"), None);
        assert_eq!(parse_line("PROGRESS:x/y"), None);
        assert_eq!(parse_line(""), None);
    }

    #[test]
    fn lines_come_in_pieces() {
        let mut l = Lines::default();
        assert!(l.push(b"BEGIN:/a.zip\nPROG").len() == 1);
        assert_eq!(l.push(b"RESS:1/4\nPROGRESS:2"), vec![Line::Progress(1, 4)]);
        assert_eq!(l.push(b"/4\nOK:/a.zip"), vec![Line::Progress(2, 4)]);
        assert_eq!(l.finish(), Some(Line::Ok("/a.zip".into())));
    }

    #[test]
    fn percent_is_whole_and_bounded() {
        assert_eq!(percent(42, 100), 42);
        assert_eq!(percent(1, 3), 33);
        assert_eq!(percent(5, 0), 0);
        assert_eq!(percent(9, 4), 100);
    }
}
