//! The adb server's local protocol: a 4-hex-digit length and a service name,
//! answered by `OKAY` or by `FAIL` with a length-prefixed message (AOSP
//! `packages/modules/adb/SERVICES.TXT`). See `testdata/index.txt` for the
//! recorded exchanges.

use std::fmt;
use std::time::Duration;

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;

/// How long reaching the server may take before it counts as not running.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

/// Any byte stream the adb protocol runs over: a TCP socket, or a
/// `direct-tcpip` channel of an SSH session.
pub trait AdbIo: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> AdbIo for T {}

/// One connection to an adb server, whatever carries it.
pub type AdbStream = Box<dyn AdbIo>;

/// What a [`Dial::Channel`] gives back.
pub type DialFuture = Pin<Box<dyn Future<Output = Result<AdbStream, String>> + Send>>;

/// Opens the connections of a server that is not reached by plain TCP: one
/// call per adb connection (adb opens one per service). `host` and `port`
/// are the server's address as the other end sees it.
pub trait ChannelDialer: Send + Sync {
    fn dial(&self, host: &str, port: u16) -> DialFuture;

    /// The machine the channels go to, in words ("lab-box"); empty when not said.
    fn machine(&self) -> String {
        String::new()
    }

    /// Starts an adb server on that machine when none answers (design
    /// decision 4): the step to say ("Started adb 1.0.41 on lab-box (…)"), or
    /// the words of why not. `None`: this dialer cannot start one.
    fn start(&self) -> Option<StartFuture> {
        None
    }
}

/// What starting a server on the other machine gives.
pub type StartFuture = Pin<Box<dyn Future<Output = Result<String, String>> + Send>>;

/// How an [`AdbServer`] opens its connections.
#[derive(Clone, Default)]
pub enum Dial {
    /// TCP to the address.
    #[default]
    Tcp,
    /// A channel given by the caller (a `direct-tcpip` channel of an SSH
    /// session), so nothing listens on this computer.
    Channel(Arc<dyn ChannelDialer>),
}

impl fmt::Debug for Dial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Dial::Tcp => f.write_str("Tcp"),
            Dial::Channel(_) => f.write_str("Channel"),
        }
    }
}

impl PartialEq for Dial {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Dial::Tcp, Dial::Tcp) => true,
            (Dial::Channel(a), Dial::Channel(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Eq for Dial {}

/// Where the adb server listens. A value handed to every call, so a server
/// on another machine is only another address, and one behind an SSH session
/// only another [`Dial`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdbServer {
    /// `host:port`.
    pub addr: String,
    pub dial: Dial,
    /// The app may start a server here with the `adb` program of this
    /// computer: only the server of This Computer. A server at an address is
    /// never started (design decision 5).
    pub starts_here: bool,
    /// Asked before a device is reached through it; not set by the app.
    pub gate: crate::remote::Gate,
}

impl Default for AdbServer {
    fn default() -> Self {
        AdbServer::new("127.0.0.1:5037")
    }
}

impl AdbServer {
    pub fn new(addr: impl Into<String>) -> Self {
        let addr = addr.into();
        let starts_here = addr.starts_with("127.0.0.1:") || addr.starts_with("localhost:");
        AdbServer { addr, dial: Dial::Tcp, starts_here, gate: Default::default() }
    }

    /// A server at an address, over plain TCP; nothing is ever started there.
    pub fn at(host: &str, port: u16) -> Self {
        let host = host.trim();
        let addr = if host.contains(':') && !host.starts_with('[') { format!("[{host}]:{port}") } else { format!("{host}:{port}") };
        AdbServer { addr, dial: Dial::Tcp, starts_here: false, gate: Default::default() }
    }

    /// A server whose connections the caller opens (design decision 3).
    pub fn through(addr: impl Into<String>, dialer: Arc<dyn ChannelDialer>) -> Self {
        AdbServer { addr: addr.into(), dial: Dial::Channel(dialer), starts_here: false, gate: Default::default() }
    }

    /// The server's port (5037 when the address has none).
    pub fn port(&self) -> u16 {
        self.addr.rsplit_once(':').and_then(|(_, p)| p.parse().ok()).unwrap_or(5037)
    }

    /// Where the server is, in words, when it is not This Computer: "on
    /// lab-box" (through an SSH Device), "at 10.0.0.9:5037" (an address).
    pub fn where_words(&self) -> Option<String> {
        match &self.dial {
            Dial::Channel(d) => Some(format!("on {}", d.machine())),
            Dial::Tcp if !self.starts_here && !self.addr.starts_with("127.0.0.1:") => Some(format!("at {}", self.addr)),
            Dial::Tcp => None,
        }
    }

    /// The server's host.
    pub fn host(&self) -> &str {
        self.addr.rsplit_once(':').map_or(self.addr.as_str(), |(h, _)| h)
    }

    /// The server of This Computer by the port order of design decision 6:
    /// `ADB_SERVER_SOCKET`, then `setting_port` (Settings › ADB › adb server
    /// port), then `ANDROID_ADB_SERVER_PORT`, then 5037.
    pub fn local(setting_port: Option<u16>) -> Self {
        let socket = std::env::var("ADB_SERVER_SOCKET").ok();
        let port = std::env::var("ANDROID_ADB_SERVER_PORT").ok();
        Self::local_from_vars(setting_port, socket.as_deref(), port.as_deref())
    }

    pub(crate) fn local_from_vars(setting_port: Option<u16>, socket: Option<&str>, port: Option<&str>) -> Self {
        if let Some(rest) = socket.and_then(|s| s.trim().strip_prefix("tcp:")).map(str::trim).filter(|r| !r.is_empty()) {
            return Self::from_vars(Some(&format!("tcp:{rest}")), None);
        }
        match setting_port {
            Some(p) => AdbServer::new(format!("127.0.0.1:{p}")),
            None => Self::from_vars(None, port),
        }
    }

    /// Which variable decides the port of This Computer's server, if one does
    /// (the setting is then greyed with "Set by <variable>").
    /// `setting_set`: the app's own port setting holds a value, which comes before
    /// `ANDROID_ADB_SERVER_PORT`.
    pub fn deciding_variable(setting_set: bool) -> Option<&'static str> {
        let var = |k: &str| std::env::var(k).ok();
        Self::deciding_from(var("ADB_SERVER_SOCKET").as_deref(), var("ANDROID_ADB_SERVER_PORT").as_deref(), setting_set)
    }

    /// `setting` is whether the app's own port setting is set: it comes before
    /// `ANDROID_ADB_SERVER_PORT` but after `ADB_SERVER_SOCKET`.
    pub(crate) fn deciding_from(socket: Option<&str>, port: Option<&str>, setting: bool) -> Option<&'static str> {
        if socket.is_some_and(|s| s.trim().strip_prefix("tcp:").is_some_and(|r| !r.trim().is_empty())) {
            Some("ADB_SERVER_SOCKET")
        } else if !setting && port.is_some_and(|p| p.trim().parse::<u16>().is_ok()) {
            Some("ANDROID_ADB_SERVER_PORT")
        } else {
            None
        }
    }

    /// As the `adb` program finds it: `ADB_SERVER_SOCKET=tcp:host:port`, then
    /// `ANDROID_ADB_SERVER_PORT`, else `127.0.0.1:5037`.
    pub fn from_env() -> Self {
        let socket = std::env::var("ADB_SERVER_SOCKET").ok();
        let port = std::env::var("ANDROID_ADB_SERVER_PORT").ok();
        Self::from_vars(socket.as_deref(), port.as_deref())
    }

    pub(crate) fn from_vars(socket: Option<&str>, port: Option<&str>) -> Self {
        if let Some(rest) = socket.and_then(|s| s.trim().strip_prefix("tcp:")) {
            let rest = rest.trim();
            if rest.contains(':') {
                return AdbServer::new(rest);
            }
            if !rest.is_empty() {
                return AdbServer::new(format!("127.0.0.1:{rest}"));
            }
        }
        if let Some(p) = port.map(str::trim).filter(|p| p.parse::<u16>().is_ok()) {
            return AdbServer::new(format!("127.0.0.1:{p}"));
        }
        AdbServer::default()
    }

    /// A new connection to the server.
    pub async fn connect(&self) -> Result<AdbConn, AdbError> {
        match &self.dial {
            Dial::Tcp => match tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect(&self.addr)).await {
                Ok(Ok(stream)) => {
                    let _ = stream.set_nodelay(true);
                    Ok(AdbConn { stream: Box::new(stream) })
                }
                Ok(Err(e)) => Err(AdbError::NoServer(format!("{}: {e}", self.addr))),
                Err(_) => Err(AdbError::NoServer(format!("{}: no answer", self.addr))),
            },
            Dial::Channel(dialer) => {
                match tokio::time::timeout(CONNECT_TIMEOUT, dialer.dial(self.host(), self.port())).await {
                    Ok(Ok(stream)) => Ok(AdbConn { stream }),
                    Ok(Err(e)) => Err(AdbError::NoServer(format!("{}: {e}", self.addr))),
                    Err(_) => Err(AdbError::NoServer(format!("{}: no answer", self.addr))),
                }
            }
        }
    }

    /// A host service that answers one length-prefixed text (`host:version`,
    /// `host:devices-l`, `host-serial:<serial>:features`, `host:connect:…`).
    pub async fn query(&self, service: &str) -> Result<String, AdbError> {
        let mut c = self.connect().await?;
        c.send(service).await?;
        let block = c.read_block().await?;
        Ok(String::from_utf8_lossy(&block).into_owned())
    }

    /// The server's protocol version (`host:version`), 41 for adb 1.0.41.
    pub async fn version(&self) -> Result<u32, AdbError> {
        let text = self.query("host:version").await?;
        u32::from_str_radix(text.trim(), 16).map_err(|_| AdbError::Protocol(format!("version {text:?}")))
    }

    /// A connection switched to the device `serial`, ready for a device
    /// service (`shell,v2,raw:…`).
    pub async fn transport(&self, serial: &str) -> Result<AdbConn, AdbError> {
        let mut c = self.connect().await?;
        c.send(&format!("host:transport:{serial}")).await?;
        Ok(c)
    }
}

/// What went wrong talking to the adb server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdbError {
    /// Nothing answered at the server's address.
    NoServer(String),
    /// The server answered `FAIL` with this message (`device 'x' not found`).
    Fail(String),
    /// The connection broke.
    Io(String),
    /// The server answered something this client does not understand.
    Protocol(String),
}

impl fmt::Display for AdbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AdbError::NoServer(m) => write!(f, "No adb server at {m}"),
            AdbError::Fail(m) => f.write_str(m),
            AdbError::Io(m) => write!(f, "adb connection: {m}"),
            AdbError::Protocol(m) => write!(f, "adb answered something unexpected: {m}"),
        }
    }
}

impl std::error::Error for AdbError {}

fn io(e: std::io::Error) -> AdbError {
    AdbError::Io(e.to_string())
}

/// The service request bytes: 4 hex digits of length, then the name.
pub(crate) fn request(service: &str) -> Vec<u8> {
    let mut out = format!("{:04x}", service.len()).into_bytes();
    out.extend_from_slice(service.as_bytes());
    out
}

/// One connection to the adb server.
pub struct AdbConn {
    stream: AdbStream,
}

impl AdbConn {
    /// Sends a service and reads its status: `Ok` on `OKAY`, `Fail` with the
    /// server's message on `FAIL`.
    pub async fn send(&mut self, service: &str) -> Result<(), AdbError> {
        self.stream.write_all(&request(service)).await.map_err(io)?;
        let mut status = [0u8; 4];
        self.stream.read_exact(&mut status).await.map_err(io)?;
        match &status {
            b"OKAY" => Ok(()),
            b"FAIL" => {
                let msg = self.read_block().await.unwrap_or_default();
                Err(AdbError::Fail(String::from_utf8_lossy(&msg).into_owned()))
            }
            other => Err(AdbError::Protocol(format!("status {:?}", String::from_utf8_lossy(other)))),
        }
    }

    /// A 4-hex-digit length and that many bytes; `Io` when the connection
    /// ends first.
    pub async fn read_block(&mut self) -> Result<Vec<u8>, AdbError> {
        let mut len = [0u8; 4];
        self.stream.read_exact(&mut len).await.map_err(io)?;
        let n = std::str::from_utf8(&len)
            .ok()
            .and_then(|s| usize::from_str_radix(s, 16).ok())
            .ok_or_else(|| AdbError::Protocol(format!("length {:?}", String::from_utf8_lossy(&len))))?;
        let mut buf = vec![0u8; n];
        self.stream.read_exact(&mut buf).await.map_err(io)?;
        Ok(buf)
    }

    pub fn into_stream(self) -> AdbStream {
        self.stream
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_address_from_the_environment() {
        assert_eq!(AdbServer::from_vars(None, None).addr, "127.0.0.1:5037");
        assert_eq!(AdbServer::from_vars(None, Some("5038")).addr, "127.0.0.1:5038");
        assert_eq!(AdbServer::from_vars(None, Some("nope")).addr, "127.0.0.1:5037");
        assert_eq!(AdbServer::from_vars(Some("tcp:10.0.0.5:5037"), Some("5038")).addr, "10.0.0.5:5037");
        assert_eq!(AdbServer::from_vars(Some("tcp:5039"), None).addr, "127.0.0.1:5039");
        // A Unix socket is not supported: the next rule applies.
        assert_eq!(AdbServer::from_vars(Some("localfilesystem:/tmp/adb"), Some("5040")).addr, "127.0.0.1:5040");
    }

    #[test]
    fn port_order_of_this_computer() {
        let l = AdbServer::local_from_vars;
        assert_eq!(l(None, None, None).addr, "127.0.0.1:5037");
        assert_eq!(l(None, None, Some("5038")).addr, "127.0.0.1:5038");
        assert_eq!(l(Some(5040), None, Some("5038")).addr, "127.0.0.1:5040");
        assert_eq!(l(Some(5040), Some("tcp:5039"), Some("5038")).addr, "127.0.0.1:5039");
        assert_eq!(l(Some(5040), Some("tcp:10.0.0.5:5037"), None).addr, "10.0.0.5:5037");
        assert_eq!(l(Some(5040), Some("localfilesystem:/x"), None).addr, "127.0.0.1:5040");
    }

    #[test]
    fn the_variable_that_decides() {
        let d = AdbServer::deciding_from;
        assert_eq!(d(None, None, false), None);
        assert_eq!(d(Some("tcp:5039"), Some("5038"), true), Some("ADB_SERVER_SOCKET"));
        assert_eq!(d(None, Some("5038"), false), Some("ANDROID_ADB_SERVER_PORT"));
        assert_eq!(d(None, Some("5038"), true), None);
    }

    #[test]
    fn host_and_port_of_the_address() {
        let s = AdbServer::new("10.0.0.9:5038");
        assert_eq!((s.host(), s.port()), ("10.0.0.9", 5038));
    }

    #[test]
    fn request_is_length_then_name() {
        assert_eq!(request("host:version"), b"000chost:version".to_vec());
    }
}
