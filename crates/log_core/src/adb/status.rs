//! What the running server says about itself (design decision 7): its
//! version, and from `host:server-status` (newer platform-tools) whether
//! mDNS is on, with which backend, and where its log is; else
//! `host:mdns:check`. Nothing is run: only the server is asked.

use super::wire::{AdbError, AdbServer};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerStatus {
    /// The server's protocol version (41 for adb 1.0.41).
    pub protocol: u32,
    pub mdns_enabled: Option<bool>,
    /// `openscreen` or `bonjour`.
    pub mdns_backend: Option<String>,
    pub log_path: Option<String>,
    /// The server was started by this app with `ADB_TRACE=all`.
    pub verbose: bool,
}

/// `host:server-status` answers a protobuf (`AdbServerStatus` of AOSP's
/// `adb/proto/adb_host.proto`, recorded in `testdata/host_server_status.bin`
/// from platform-tools 37): field 3 is the mDNS backend, 5 the version, 8 the
/// log's path, 10 the trace level (`all` for a verbose server), 12
/// `mdns_enabled`. Fields it does not say stay `None`; unknown fields are
/// skipped.
pub fn parse_server_status(bytes: &[u8]) -> ServerStatus {
    let mut s = ServerStatus::default();
    let mut i = 0;
    while i < bytes.len() {
        let Some((tag, n)) = varint(&bytes[i..]) else { break };
        i += n;
        let (field, wire) = (tag >> 3, tag & 7);
        match wire {
            0 => {
                let Some((v, n)) = varint(&bytes[i..]) else { break };
                i += n;
                match field {
                    3 => s.mdns_backend = backend_name(v).map(str::to_string),
                    12 => s.mdns_enabled = Some(v != 0),
                    _ => {}
                }
            }
            2 => {
                let Some((len, n)) = varint(&bytes[i..]) else { break };
                i += n;
                let Some(chunk) = bytes.get(i..i + len as usize) else { break };
                i += len as usize;
                let text = String::from_utf8_lossy(chunk).into_owned();
                match field {
                    8 => s.log_path = Some(text).filter(|t| !t.is_empty()),
                    10 => s.verbose = !text.is_empty(),
                    _ => {}
                }
            }
            1 => i += 8,
            5 => i += 4,
            _ => break,
        }
    }
    s
}

fn varint(bytes: &[u8]) -> Option<(u64, usize)> {
    let mut v = 0u64;
    for (n, b) in bytes.iter().enumerate().take(10) {
        v |= u64::from(b & 0x7f) << (7 * n);
        if b & 0x80 == 0 {
            return Some((v, n + 1));
        }
    }
    None
}

/// The values of `MdnsBackend` that are known by name.
fn backend_name(v: u64) -> Option<&'static str> {
    match v {
        1 => Some("bonjour"),
        2 => Some("openscreen"),
        _ => None,
    }
}

/// `host:mdns:check` says "mdns daemon version [Openscreen discovery 0.0.0]"
/// when mDNS is on, and "ERROR: mdns discovery disabled" when off.
pub fn parse_mdns_check(text: &str) -> (Option<bool>, Option<String>) {
    let t = text.trim();
    if t.to_lowercase().contains("disabled") {
        return (Some(false), None);
    }
    if let Some(rest) = t.strip_prefix("mdns daemon version") {
        let backend = rest
            .trim()
            .trim_matches(['[', ']'])
            .split_whitespace()
            .next()
            .map(str::to_lowercase)
            .filter(|b| !b.is_empty());
        return (Some(true), backend);
    }
    (None, None)
}

/// Whether the server's mDNS works, from `host:mdns:check`. `None`: the server did not say.
pub async fn mdns_check(server: &AdbServer) -> Option<bool> {
    let text = server.query("host:mdns:check").await.ok()?;
    parse_mdns_check(&text).0
}

/// What the result says when pairing worked and the connect port was not found, and the server's
/// mDNS is off.
pub const MDNS_OFF_WORDS: &str = "adb's mDNS is off, so it cannot find the phone's connect port. Set ADB_MDNS=1 and restart the adb server, or type the Address and Port that Wireless debugging shows.";

/// Asks the server. `Err` only when no server answers `host:version`.
pub async fn read(server: &AdbServer) -> Result<ServerStatus, AdbError> {
    let protocol = server.version().await?;
    let mut status = ServerStatus { protocol, ..ServerStatus::default() };
    // An older server answers FAIL to `host:server-status`.
    let mut c = server.connect().await?;
    if c.send("host:server-status").await.is_ok() {
        if let Ok(block) = c.read_block().await {
            status = ServerStatus { protocol, ..parse_server_status(&block) };
        }
    }
    if status.mdns_enabled.is_none() || status.mdns_backend.is_none() {
        if let Ok(text) = server.query("host:mdns:check").await {
            let (on, backend) = parse_mdns_check(&text);
            status.mdns_enabled = status.mdns_enabled.or(on);
            status.mdns_backend = status.mdns_backend.or(backend);
        }
    }
    Ok(status)
}

/// The words of the Status line (Settings › Live & remote › ADB), from what
/// the app found and what the server said.
pub fn words(program: Option<(&str, &str)>, port: u16, status: Option<&ServerStatus>) -> String {
    let mut parts = Vec::new();
    match program {
        Some((path, version)) => parts.push(format!("Found {path} · {version}")),
        None => parts.push("adb was not found".to_string()),
    }
    match status {
        Some(s) => {
            parts.push(format!("server 1.0.{} running on port {port}", s.protocol));
            match (s.mdns_enabled, &s.mdns_backend) {
                (Some(true), Some(b)) => parts.push(format!("mDNS on ({b})")),
                (Some(true), None) => parts.push("mDNS on".to_string()),
                (Some(false), _) => parts.push("mDNS off".to_string()),
                (None, _) => {}
            }
            if s.verbose {
                parts.push("verbose log on".to_string());
            }
        }
        None => parts.push(format!("no server running on port {port}")),
    }
    let mut out = parts.join(" · ");
    if status.is_some_and(|s| s.mdns_enabled == Some(false)) {
        out.push_str(". Wireless debugging needs it: set ADB_MDNS=1 and restart the adb server.");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What platform-tools 37 answered on macOS (after OKAY and the length).
    const RECORDED: &[u8] = include_bytes!("testdata/host_server_status.bin");

    #[test]
    fn server_status_recorded_from_platform_tools_37() {
        // OKAY + 4 hex digits of length, then the protobuf.
        assert_eq!(&RECORDED[..4], b"OKAY");
        let s = parse_server_status(&RECORDED[8..]);
        assert_eq!(s.mdns_enabled, Some(true));
        assert!(s.log_path.as_deref().is_some_and(|p| p.ends_with("adb.501.log")), "{:?}", s.log_path);
        assert!(!s.verbose);
    }

    #[test]
    fn a_verbose_server_and_a_cut_message() {
        // trace_level (10) = "all", mdns_backend (3) = 2, mdns_enabled (12) = 0.
        let s = parse_server_status(&[0x18, 2, 0x52, 3, b'a', b'l', b'l', 0x60, 0]);
        assert_eq!((s.verbose, s.mdns_backend.as_deref(), s.mdns_enabled), (true, Some("openscreen"), Some(false)));
        assert_eq!(parse_server_status(&[0x42, 9, b'x']), ServerStatus::default());
    }

    #[test]
    fn mdns_check_answers() {
        assert_eq!(parse_mdns_check("mdns daemon version [Openscreen discovery 0.0.0]\n"), (Some(true), Some("openscreen".into())));
        assert_eq!(parse_mdns_check("ERROR: mdns discovery disabled"), (Some(false), None));
        assert_eq!(parse_mdns_check("???"), (None, None));
    }

    #[test]
    fn the_line() {
        let s = ServerStatus { protocol: 41, mdns_enabled: Some(true), mdns_backend: Some("openscreen".into()), ..Default::default() };
        assert_eq!(
            words(Some(("/sdk/platform-tools/adb", "1.0.41")), 5037, Some(&s)),
            "Found /sdk/platform-tools/adb · 1.0.41 · server 1.0.41 running on port 5037 · mDNS on (openscreen)"
        );
        let off = ServerStatus { protocol: 41, mdns_enabled: Some(false), verbose: true, ..Default::default() };
        let line = words(None, 5038, Some(&off));
        assert!(line.starts_with("adb was not found · server 1.0.41 running on port 5038 · mDNS off · verbose log on"), "{line}");
        assert!(line.ends_with("Wireless debugging needs it: set ADB_MDNS=1 and restart the adb server."), "{line}");
        assert_eq!(words(None, 5037, None), "adb was not found · no server running on port 5037");
    }
}
