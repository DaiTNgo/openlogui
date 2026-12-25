//! An adb server on another machine, reached over an SSH session (design
//! decision 3): one `direct-tcpip` channel per adb connection, to the
//! machine's own `127.0.0.1:<port>`. Nothing listens on this computer.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use super::program;
use super::wire::{AdbServer, ChannelDialer, DialFuture, StartFuture};
use crate::remote::RemoteSession;

/// The live session of an SSH Device, looked up at each use: when the
/// session was lost and made again, the next channel goes through the new one
/// (and while it is lost the dial fails, so a Logcat waits and goes on).
pub trait SessionSource: Send + Sync {
    fn session(&self) -> Pin<Box<dyn Future<Output = Result<Arc<RemoteSession>, String>> + Send>>;
}

/// A session that is already there (tests, and a one-off use).
pub struct FixedSession(pub Arc<RemoteSession>);

impl SessionSource for FixedSession {
    fn session(&self) -> Pin<Box<dyn Future<Output = Result<Arc<RemoteSession>, String>> + Send>> {
        let s = self.0.clone();
        Box::pin(async move { Ok(s) })
    }
}

/// Opens a channel of the SSH Device's session for each adb connection, and
/// starts adb on that machine over the same session when no server answers.
pub struct SshDialer {
    source: Arc<dyn SessionSource>,
    /// The SSH Device's name, for the words.
    device: String,
    /// The SSH Device's Variable `adb`: the program's path there.
    adb_variable: Option<String>,
}

impl SshDialer {
    pub fn new(source: Arc<dyn SessionSource>, device: &str, adb_variable: Option<String>) -> Self {
        SshDialer { source, device: device.to_string(), adb_variable }
    }

    /// The adb server of the machine `session` is connected to, on `port`
    /// (5037 unless the SSH Device's Variable `adb_port` says otherwise).
    pub fn server(source: Arc<dyn SessionSource>, port: u16, device: &str, adb_variable: Option<String>) -> AdbServer {
        AdbServer::through(format!("127.0.0.1:{port}"), Arc::new(SshDialer::new(source, device, adb_variable)))
    }

    /// As [`SshDialer::server`] over a session that is there now.
    pub fn server_on(session: Arc<RemoteSession>, port: u16, device: &str, adb_variable: Option<String>) -> AdbServer {
        Self::server(Arc::new(FixedSession(session)), port, device, adb_variable)
    }
}

impl ChannelDialer for SshDialer {
    fn dial(&self, host: &str, port: u16) -> DialFuture {
        let source = self.source.clone();
        let host = host.to_string();
        Box::pin(async move {
            let session = source.session().await?;
            let stream = session.open_direct_tcpip(&host, port).await?;
            Ok(Box::new(stream) as super::wire::AdbStream)
        })
    }

    fn machine(&self) -> String {
        self.device.clone()
    }

    fn start(&self) -> Option<StartFuture> {
        let (source, device, variable) = (self.source.clone(), self.device.clone(), self.adb_variable.clone());
        Some(Box::pin(async move {
            let session = source.session().await?;
            let (path, version) = find(&session, &device, variable.as_deref()).await?;
            // The server listens where the channels go; a port other than 5037 comes with -P.
            let out = session.exec(&program::remote_start_command(&path, 5037)).await?;
            if out.exit_status.is_some_and(|c| c != 0) {
                return Err(format!("adb start-server failed on {device}: {}", out.stderr_text().trim()));
            }
            Ok(program::remote_started_words(&version, &device, &path))
        }))
    }
}

/// `adb` on the SSH Device: the path and version, or the words of why not.
async fn find(session: &RemoteSession, device: &str, variable: Option<&str>) -> Result<(String, program::ProgramVersion), String> {
    let out = session.exec(&program::remote_find_command(variable)).await?;
    program::parse_remote_found(&String::from_utf8_lossy(&out.stdout)).ok_or_else(|| program::remote_not_found_words(device))
}

/// `adb pair <addr> <code>` run on the SSH Device (design decision 4): the
/// program found there as for starting. `Ok` with "Paired with <host>", else
/// adb's words, the code hidden.
pub async fn pair_over_ssh(session: &RemoteSession, device: &str, variable: Option<&str>, addr: &str, code: &str) -> Result<String, String> {
    let (path, _) = find(session, device, variable).await?;
    let quote = crate::remote_command::shell_quote;
    let out = session.exec(&format!("{} pair {} {}", quote(&path), quote(addr), quote(code))).await?;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout).trim(), out.stderr_text().trim());
    if out.exit_status == Some(0) && text.contains("Successfully paired") {
        let host = addr.rsplit_once(':').map_or(addr, |(h, _)| h);
        Ok(format!("Paired with {host}"))
    } else {
        Err(if text.is_empty() { "Pairing failed".into() } else { text.replace(code, "••••••") })
    }
}

/// `adb kill-server` then `start-server` on the SSH Device, with
/// `ADB_TRACE=all` for the verbose one: only after the user agreed
/// (design decision 8).
pub async fn restart_over_ssh(session: &RemoteSession, device: &str, variable: Option<&str>, port: u16, verbose: bool) -> Result<(), String> {
    let (path, _) = find(session, device, variable).await?;
    let quote = crate::remote_command::shell_quote;
    let p = if port == 5037 { String::new() } else { format!(" -P {port}") };
    let kill = session.exec(&format!("{}{p} kill-server", quote(&path))).await?;
    if kill.exit_status.is_some_and(|c| c != 0) {
        return Err(format!("adb kill-server failed on {device}: {}", kill.stderr_text().trim()));
    }
    let trace = if verbose { "ADB_TRACE=all " } else { "" };
    let start = session.exec(&format!("{trace}{}{p} start-server", quote(&path))).await?;
    if start.exit_status.is_some_and(|c| c != 0) {
        return Err(format!("adb start-server failed on {device}: {}", start.stderr_text().trim()));
    }
    Ok(())
}

/// The sentence when the SSH server refuses forwarding (design decision 3).
pub fn forwarding_refused_words(ssh_device: &str) -> String {
    format!(
        "{ssh_device} does not allow port forwarding (AllowTcpForwarding in its sshd_config), so its adb server cannot be reached"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adb::wire::AdbStream;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// A dialer whose "channel" is one end of an in-memory pipe, the other
    /// end answering like an adb server.
    struct Pipe;
    impl ChannelDialer for Pipe {
        fn dial(&self, host: &str, port: u16) -> DialFuture {
            assert_eq!((host, port), ("127.0.0.1", 5037));
            Box::pin(async {
                let (client, mut server) = tokio::io::duplex(1024);
                tokio::spawn(async move {
                    let mut req = [0u8; 16];
                    server.read_exact(&mut req).await.unwrap();
                    assert_eq!(&req, b"000chost:version");
                    server.write_all(b"OKAY00040029").await.unwrap();
                });
                Ok(Box::new(client) as AdbStream)
            })
        }
    }

    struct Refused;
    impl ChannelDialer for Refused {
        fn dial(&self, _: &str, _: u16) -> DialFuture {
            Box::pin(async { Err(crate::remote::FORWARD_PROHIBITED.to_string()) })
        }
    }

    #[tokio::test]
    async fn ensure_server_says_why_a_refused_forward_stops() {
        let server = AdbServer::through("127.0.0.1:5037", Arc::new(Refused));
        let err = crate::adb::live::ensure_server(&server, None).await.unwrap_err();
        assert_eq!(err.message(), forwarding_refused_words(""));
    }

    #[tokio::test]
    async fn a_server_at_an_address_is_never_started() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let server = AdbServer::at("127.0.0.1", port);
        let err = crate::adb::live::ensure_server(&server, None).await.unwrap_err();
        assert_eq!(err.message(), format!("No adb server answers at 127.0.0.1:{port}"));
    }

    #[tokio::test]
    async fn a_server_through_a_channel_answers() {
        let server = AdbServer::through("127.0.0.1:5037", Arc::new(Pipe));
        assert_eq!(server.version().await.unwrap(), 0x29);
    }

    #[tokio::test]
    async fn a_refused_forward_carries_the_servers_words() {
        let server = AdbServer::through("127.0.0.1:5037", Arc::new(Refused));
        let err = server.version().await.unwrap_err().to_string();
        assert!(err.contains(crate::remote::FORWARD_PROHIBITED), "{err}");
    }

    #[test]
    fn the_words_name_the_ssh_device() {
        assert_eq!(
            forwarding_refused_words("lab-box"),
            "lab-box does not allow port forwarding (AllowTcpForwarding in its sshd_config), so its adb server cannot be reached"
        );
    }
}
