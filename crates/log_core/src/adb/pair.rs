//! Pairing with a QR code, as Android Studio does it: the app makes a service name and a
//! password, shows `WIFI:T:ADB;S:<name>;P:<password>;;` as a QR code, and waits for the phone to
//! advertise `_adb-tls-pairing._tcp` under that name. Then it pairs with that address, as
//! "Pair with code…" does. The password is never stored or logged.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::transport;
use super::wire::AdbServer;

/// How long the code waits for a scan.
pub const SCAN_WAIT: Duration = Duration::from_secs(120);
/// The pause between looks at `host:mdns:services`.
pub const LOOK_EVERY: Duration = Duration::from_secs(1);

pub const NOT_SCANNED: &str = "No phone scanned the code.";
pub const WAITING: &str = "Waiting for a phone to scan the code";
/// Through an SSH Device, mDNS is that machine's.
pub const THROUGH_SSH: &str = "The phone must be on the network of the machine that runs the adb server.";
pub const HOW_TO_SCAN: &str = "On the phone: Developer options › Wireless debugging › Pair device with QR code";

/// A service name and a password for one pairing.
#[derive(Clone, PartialEq, Eq)]
pub struct QrPairing {
    pub name: String,
    password: String,
}

// The password must not reach a log by `{:?}`.
impl std::fmt::Debug for QrPairing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("QrPairing").field("name", &self.name).field("password", &"••••••").finish()
    }
}

const LETTERS: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
const PASSWORD_CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";

impl QrPairing {
    /// From at least 16 random bytes (the caller's source of randomness): `log_nsh-` and 6
    /// letters, and 10 password characters.
    pub fn from_random(bytes: &[u8]) -> QrPairing {
        let at = |i: usize| bytes.get(i).copied().unwrap_or(0) as usize;
        let name: String = (0..6).map(|i| LETTERS[at(i) % LETTERS.len()] as char).collect();
        let password: String = (6..16).map(|i| PASSWORD_CHARS[at(i) % PASSWORD_CHARS.len()] as char).collect();
        QrPairing { name: format!("log_nsh-{name}"), password }
    }

    /// The text of the QR code.
    pub fn qr_text(&self) -> String {
        format!("WIFI:T:ADB;S:{};P:{};;", self.name, self.password)
    }

    pub fn password(&self) -> &str {
        &self.password
    }
}

/// The address and port of the `_adb-tls-pairing` service called `name`, from the output of
/// `host:mdns:services` (`<name>  _adb-tls-pairing._tcp  192.168.1.23:37099`).
pub fn pairing_endpoint(services: &str, name: &str) -> Option<(String, u16)> {
    services.lines().find_map(|line| {
        let mut cols = line.split_whitespace();
        let (n, kind, at) = (cols.next()?, cols.next()?, cols.next()?);
        if n != name || !kind.contains("_adb-tls-pairing") {
            return None;
        }
        let (h, port) = at.rsplit_once(':')?;
        let port = port.parse::<u16>().ok().filter(|p| *p != 0)?;
        Some((h.trim_matches(['[', ']']).to_string(), port))
    })
}

/// Said when the dialog was closed while it waited.
pub const CANCELLED: &str = "Pairing was cancelled.";

/// Waits for the phone that scanned the code: looks every `every` until `wait` has passed, or
/// `cancel` is set (the dialog closed). `Err` with the words to show when nobody scanned (or the
/// server cannot be asked).
pub async fn wait_for_scan(server: &AdbServer, pairing: &QrPairing, wait: Duration, every: Duration, cancel: &AtomicBool) -> Result<(String, u16), String> {
    let start = std::time::Instant::now();
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err(CANCELLED.to_string());
        }
        let services = transport::mdns_services(server).await?;
        if let Some(found) = pairing_endpoint(&services, &pairing.name) {
            return Ok(found);
        }
        if start.elapsed() >= wait {
            return Err(format!("{NOT_SCANNED} {HOW_TO_SCAN}."));
        }
        tokio::time::sleep(every).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_text() {
        let p = QrPairing::from_random(&[0, 1, 2, 3, 4, 5, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19]);
        assert_eq!(p.name, "log_nsh-abcdef");
        assert_eq!(p.qr_text(), format!("WIFI:T:ADB;S:log_nsh-abcdef;P:{};;", p.password()));
        assert_eq!(p.password().len(), 10);
    }

    #[test]
    fn the_password_is_not_in_debug_output() {
        let p = QrPairing::from_random(&[7; 16]);
        assert!(!format!("{p:?}").contains(p.password()));
    }

    #[test]
    fn the_pairing_service_by_name() {
        let s = "adb-R58N-xYz  _adb-tls-connect._tcp  192.168.1.20:41234\nlog_nsh-abcdef\t_adb-tls-pairing._tcp\t192.168.1.20:37099\nother _adb-tls-pairing._tcp 192.168.1.9:1111\n";
        assert_eq!(pairing_endpoint(s, "log_nsh-abcdef"), Some(("192.168.1.20".into(), 37099)));
        assert_eq!(pairing_endpoint(s, "log_nsh-zzzzzz"), None);
        assert_eq!(pairing_endpoint("", "x"), None);
    }
}
