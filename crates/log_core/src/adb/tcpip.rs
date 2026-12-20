//! Switch to Wi-Fi: for a phone without Wireless debugging (Android 10 and older), or one that
//! is plugged in, put its adbd on TCP port 5555 (`adb tcpip 5555`) and connect to its Wi-Fi
//! address, as scrcpy's `--tcpip` does.

use std::time::Duration;

use tokio::io::AsyncReadExt;

use super::shell;
use super::transport;
use super::wire::AdbServer;

/// The port `adb tcpip` opens.
pub const TCPIP_PORT: u16 = 5555;

/// `inet 192.168.1.20/24 …` in the output of `ip -f inet addr show wlan0`.
pub fn parse_addr_show(text: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let rest = l.trim().strip_prefix("inet ")?;
        let ip = rest.split(['/', ' ']).next()?;
        usable(ip)
    })
}

/// `1.1.1.1 via 192.168.1.1 dev wlan0 src 192.168.1.20 uid 0` in the output of `ip route get 1.1.1.1`.
pub fn parse_route_get(text: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let mut words = l.split_whitespace();
        words.find(|w| *w == "src")?;
        usable(words.next()?)
    })
}

fn usable(ip: &str) -> Option<String> {
    let parts: Vec<u8> = ip.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    (parts.len() == 4 && parts[0] != 127 && parts[0] != 0).then(|| ip.to_string())
}

/// The phone's Wi-Fi address: `wlan0`'s, else the source address of the route to the internet
/// (a vendor ROM may name the interface otherwise). `Ok(None)`: it has none.
pub async fn wifi_address(server: &AdbServer, serial: &str, v2: bool) -> Result<Option<String>, String> {
    let out = shell::run(server, serial, "ip -f inet addr show wlan0", v2).await.map_err(|e| e.to_string())?;
    if let Some(ip) = parse_addr_show(&out.stdout_text()) {
        return Ok(Some(ip));
    }
    let out = shell::run(server, serial, "ip route get 1.1.1.1", v2).await.map_err(|e| e.to_string())?;
    Ok(parse_route_get(&out.stdout_text()))
}

/// `tcpip:5555` on the device's transport: its adbd restarts on TCP. `Ok` with what adbd said
/// (`restarting in TCP mode port: 5555`).
pub async fn enable(server: &AdbServer, serial: &str) -> Result<String, String> {
    let mut c = server.transport(serial).await.map_err(|e| e.to_string())?;
    c.send(&format!("tcpip:{TCPIP_PORT}")).await.map_err(|e| e.to_string())?;
    let mut stream = c.into_stream();
    let mut said = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut said)).await;
    let text = String::from_utf8_lossy(&said).trim().to_string();
    let low = text.to_lowercase();
    if low.contains("error") || low.contains("cannot") || low.contains("failed") {
        Err(text)
    } else {
        Ok(text)
    }
}

/// What Switch to Wi-Fi did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Switched {
    pub host: String,
    pub port: u16,
}

/// The result sentence.
pub fn result_words(name: &str, done: &Switched) -> String {
    format!(
        "{name} is now on Wi-Fi at {}:{}. You can unplug it. This channel is not encrypted, and the phone stops listening when it restarts: Switch to Wi-Fi again then.",
        done.host, done.port
    )
}

pub fn no_wifi_words(name: &str) -> String {
    format!("{name} has no Wi-Fi address: connect it to Wi-Fi first")
}

/// Connects to `addr`, retrying while adbd comes back on TCP, for up to `wait`.
pub async fn connect_and_wait(server: &AdbServer, addr: &str, wait: Duration, pause: Duration) -> Result<String, String> {
    let start = std::time::Instant::now();
    loop {
        match transport::connect_wifi(server, addr).await {
            Ok(said) => return Ok(said),
            Err(e) if start.elapsed() >= wait => return Err(e),
            Err(_) => tokio::time::sleep(pause).await,
        }
    }
}

/// Switch to Wi-Fi for the device `serial` that `name` is: each step is said to `step` as it
/// starts. The caller saves the address and port, keeps the serial, and shows the form on Wi-Fi.
pub async fn switch(server: &AdbServer, serial: &str, name: &str, v2: bool, mut step: impl FnMut(&str)) -> Result<Switched, String> {
    step(&format!("Reading the Wi-Fi address of {name}"));
    let Some(ip) = wifi_address(server, serial, v2).await? else {
        return Err(no_wifi_words(name));
    };
    step(&format!("Putting {name} on TCP port {TCPIP_PORT}"));
    enable(server, serial).await?;
    let addr = format!("{ip}:{TCPIP_PORT}");
    step(&format!("Connecting to {addr}"));
    connect_and_wait(server, &addr, Duration::from_secs(10), Duration::from_millis(500)).await?;
    Ok(Switched { host: ip, port: TCPIP_PORT })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_from_wlan0() {
        let t = "24: wlan0: <BROADCAST,MULTICAST,UP,LOWER_UP> mtu 1500 qdisc mq state UP\n    inet 192.168.1.20/24 brd 192.168.1.255 scope global wlan0\n       valid_lft forever preferred_lft forever\n";
        assert_eq!(parse_addr_show(t).as_deref(), Some("192.168.1.20"));
        assert_eq!(parse_addr_show("Device \"wlan0\" does not exist.\n"), None);
        assert_eq!(parse_addr_show("    inet 127.0.0.1/8 scope host lo\n"), None);
    }

    #[test]
    fn address_from_the_route() {
        assert_eq!(parse_route_get("1.1.1.1 via 192.168.1.1 dev wlan1 table 1021 src 192.168.1.33 uid 0\n    cache\n").as_deref(), Some("192.168.1.33"));
        assert_eq!(parse_route_get("RTNETLINK answers: Network is unreachable\n"), None);
    }

    #[test]
    fn the_words() {
        let d = Switched { host: "192.168.1.20".into(), port: 5555 };
        assert_eq!(
            result_words("pixel-7", &d),
            "pixel-7 is now on Wi-Fi at 192.168.1.20:5555. You can unplug it. This channel is not encrypted, and the phone stops listening when it restarts: Switch to Wi-Fi again then."
        );
        assert_eq!(no_wifi_words("pixel-7"), "pixel-7 has no Wi-Fi address: connect it to Wi-Fi first");
    }
}
