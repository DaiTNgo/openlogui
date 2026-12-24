//! `RemoteSession`: one live connection and the channels it opens: SFTP,
//! commands (`exec`, `ExecStream`) and interactive shells.

use super::auth::ClientHandler;
use super::server::Server;
use russh::client::{self, Handle};
use russh_sftp::client::SftpSession;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// What `open_direct_tcpip` says when the Server's sshd has
/// `AllowTcpForwarding no` (or a `PermitOpen` that leaves the port out).
pub const FORWARD_PROHIBITED: &str = "port forwarding is not allowed";

/// A live connection to one Server (and the hops in front of it).
pub struct RemoteSession {
    pub(crate) server: Server,
    /// When this session was made.
    pub(super) connected_at: Instant,
    /// Commands running through the hub's sessions, counted until their
    /// channel is closed.
    pub(super) runs: Arc<AtomicUsize>,
    /// Bytes received on the SFTP channels of the hub.
    pub(super) sftp_bytes: Arc<AtomicU64>,
    /// Processes started through this session.
    pub(super) execs: AtomicUsize,
    pub(super) handle: Handle<ClientHandler>,
    /// The sessions the channel to this one runs through.
    pub(super) _hops: Vec<Handle<ClientHandler>>,
}

/// Largest read of a random-access SFTP session.
const RANDOM_READ_LEN: u32 = 64 * 1024;

/// A stream that counts what it receives.
struct CountingStream<S> {
    inner: S,
    count: Arc<AtomicU64>,
}

impl<S: AsyncRead + Unpin> AsyncRead for CountingStream<S> {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        let before = buf.filled().len();
        let poll = std::pin::Pin::new(&mut self.inner).poll_read(cx, buf);
        if poll.is_ready() {
            self.count.fetch_add((buf.filled().len() - before) as u64, Ordering::Relaxed);
        }
        poll
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for CountingStream<S> {
    fn poll_write(mut self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>, buf: &[u8]) -> std::task::Poll<std::io::Result<usize>> {
        std::pin::Pin::new(&mut self.inner).poll_write(cx, buf)
    }
    fn poll_flush(mut self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.inner).poll_flush(cx)
    }
    fn poll_shutdown(mut self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

/// What `exec` returned.
#[derive(Debug, Clone, Default)]
pub struct ExecOutput {
    pub stdout: Vec<u8>,
    stderr: Vec<u8>,
    pub exit_status: Option<u32>,
}

impl ExecOutput {
    /// What the command wrote on stderr.
    pub fn stderr_text(&self) -> String {
        String::from_utf8_lossy(&self.stderr).into_owned()
    }
}

impl RemoteSession {
    pub(crate) fn is_closed(&self) -> bool {
        self.handle.is_closed()
    }

    /// An SFTP session for reading a file from front to back: reads are
    /// pipelined, so it must not be moved around (every seek throws away the
    /// requests in flight, which the Server still sends).
    pub async fn open_sftp(&self) -> Result<SftpSession, String> {
        self.open_sftp_with(russh_sftp::client::Config::default()).await
    }

    /// An SFTP session for reading blocks here and there (backward blocks,
    /// timestamp probes): one request at a time and of one block at most,
    /// so a read transfers about what it asks for.
    pub(crate) async fn open_sftp_random(&self) -> Result<SftpSession, String> {
        self.open_sftp_with(russh_sftp::client::Config {
            max_packet_len: RANDOM_READ_LEN + 13,
            max_concurrent_reads: 1,
            ..Default::default()
        })
        .await
    }

    async fn open_sftp_with(&self, cfg: russh_sftp::client::Config) -> Result<SftpSession, String> {
        let stream = CountingStream { inner: self.open_sftp_stream().await?, count: self.sftp_bytes.clone() };
        SftpSession::new_with_config(stream, cfg).await.map_err(|e| e.to_string())
    }

    /// The byte stream of a new `sftp` subsystem channel (for a raw SFTP
    /// session that wants to choose its own read sizes).
    async fn open_sftp_stream(&self) -> Result<russh::ChannelStream<client::Msg>, String> {
        let channel = self.handle.channel_open_session().await.map_err(|e| e.to_string())?;
        channel.request_subsystem(true, "sftp").await.map_err(|e| e.to_string())?;
        Ok(channel.into_stream())
    }

    /// A `direct-tcpip` channel to `host:port` as the Server sees it: a byte
    /// stream to a service on that machine (its adb server), with nothing
    /// listening on this computer. A Server that does not allow forwarding
    /// answers `FORWARD_PROHIBITED`.
    pub async fn open_direct_tcpip(&self, host: &str, port: u16) -> Result<russh::ChannelStream<client::Msg>, String> {
        match self.handle.channel_open_direct_tcpip(host, u32::from(port), "127.0.0.1", 0).await {
            Ok(channel) => Ok(channel.into_stream()),
            Err(russh::Error::ChannelOpenFailure(russh::ChannelOpenFailure::AdministrativelyProhibited)) => {
                Err(FORWARD_PROHIBITED.to_string())
            }
            Err(russh::Error::ChannelOpenFailure(russh::ChannelOpenFailure::ConnectFailed)) => {
                Err(format!("nothing answers at {host}:{port} on that machine"))
            }
            Err(e) => Err(e.to_string()),
        }
    }

    /// Run a command and collect its output.
    pub async fn exec(&self, command: &str) -> Result<ExecOutput, String> {
        self.execs.fetch_add(1, Ordering::SeqCst);
        let mut channel = self.handle.channel_open_session().await.map_err(|e| e.to_string())?;
        channel.exec(true, command).await.map_err(|e| e.to_string())?;
        let mut out = ExecOutput::default();
        while let Some(msg) = channel.wait().await {
            match msg {
                russh::ChannelMsg::Data { data } => out.stdout.extend_from_slice(&data),
                russh::ChannelMsg::ExtendedData { data, ext: 1 } => out.stderr.extend_from_slice(&data),
                russh::ChannelMsg::ExitStatus { exit_status } => out.exit_status = Some(exit_status),
                _ => {}
            }
        }
        Ok(out)
    }

    /// Start a command and read its output as it comes: no terminal, and its
    /// input is closed at once so a command that reads it sees the end.
    pub async fn exec_stream(&self, command: &str) -> Result<ExecStream, String> {
        self.execs.fetch_add(1, Ordering::SeqCst);
        let channel = self.handle.channel_open_session().await.map_err(|e| e.to_string())?;
        channel.exec(true, command).await.map_err(|e| e.to_string())?;
        channel.eof().await.map_err(|e| e.to_string())?;
        self.runs.fetch_add(1, Ordering::SeqCst);
        Ok(ExecStream { channel, exit_status: None, ended: false, runs: self.runs.clone() })
    }

    /// An interactive shell: a pseudo-terminal (`xterm-256color`, `cols` ×
    /// `rows`) running `command`, or the user's login shell when `None`.
    /// Its output and input are two halves, so one task can read while
    /// another writes.
    pub async fn open_shell(&self, cols: u32, rows: u32, command: Option<&str>) -> Result<(ShellOutput, ShellInput), String> {
        let channel = self.handle.channel_open_session().await.map_err(|e| e.to_string())?;
        channel.request_pty(true, "xterm-256color", cols.max(1), rows.max(1), 0, 0, &[]).await.map_err(|e| e.to_string())?;
        match command {
            Some(c) => channel.exec(true, c).await.map_err(|e| e.to_string())?,
            None => channel.request_shell(true).await.map_err(|e| e.to_string())?,
        }
        let (read, write) = channel.split();
        Ok((ShellOutput { read, status: None, signal: None, eof: false, over: false, cut: false }, ShellInput { write }))
    }
}

/// Why an interactive shell ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellEnd {
    /// It ended by itself (`exit`, a signal), with its exit status or the signal's name (`KILL`)
    /// when the Server said it.
    Exited { status: Option<u32>, signal: Option<String> },
    /// The connection under it was lost.
    Lost,
}

/// How long the end of a shell is waited for after its last output: the exit status may come
/// after the end of the output, and a Server may never close the channel.
const END_WITHIN: Duration = Duration::from_secs(2);

/// What a shell prints (its pseudo-terminal merges stdout and stderr).
pub struct ShellOutput {
    read: russh::ChannelReadHalf,
    status: Option<u32>,
    signal: Option<String>,
    /// The output ended; the exit status may still come.
    eof: bool,
    /// Nothing more comes.
    over: bool,
    /// The channel ended and the Server did not close it: the session under it is gone.
    cut: bool,
}

impl ShellOutput {
    /// The next bytes the shell printed; `None` once it ended or the
    /// connection dropped ([`Self::end`] says which).
    pub async fn next(&mut self) -> Option<Vec<u8>> {
        while !self.over {
            let msg = if self.eof {
                match tokio::time::timeout(END_WITHIN, self.read.wait()).await {
                    Ok(msg) => msg,
                    // A Server that does not close the channel: the shell is over all the same.
                    Err(_) => break,
                }
            } else {
                self.read.wait().await
            };
            match msg {
                Some(russh::ChannelMsg::Data { data }) => return Some(data.to_vec()),
                Some(russh::ChannelMsg::ExtendedData { data, .. }) => return Some(data.to_vec()),
                Some(russh::ChannelMsg::ExitStatus { exit_status }) => self.status = Some(exit_status),
                Some(russh::ChannelMsg::ExitSignal { signal_name, .. }) => self.signal = Some(signal_word(&signal_name)),
                Some(russh::ChannelMsg::Eof) => self.eof = true,
                Some(russh::ChannelMsg::Close) => self.over = true,
                None => (self.over, self.cut) = (true, true),
                Some(_) => {}
            }
        }
        None
    }

    /// Once `next` gave `None`: why the shell ended, when that is known. `None`: the Server closed
    /// the channel and gave no status; the session being closed then means that it was lost.
    pub fn end(&self) -> Option<ShellEnd> {
        if self.status.is_some() || self.signal.is_some() {
            return Some(ShellEnd::Exited { status: self.status, signal: self.signal.clone() });
        }
        self.cut.then_some(ShellEnd::Lost)
    }
}

/// A signal's name without `SIG`, as SSH writes it.
fn signal_word(signal: &russh::Sig) -> String {
    match signal {
        russh::Sig::Custom(name) => name.clone(),
        known => format!("{known:?}"),
    }
}

/// What is typed into a shell, and its size.
pub struct ShellInput {
    write: russh::ChannelWriteHalf<client::Msg>,
}

impl ShellInput {
    pub async fn write(&self, bytes: &[u8]) -> Result<(), String> {
        self.write.data_bytes(bytes.to_vec()).await.map_err(|e| e.to_string())
    }

    /// The terminal's size in cells changed.
    pub async fn resize(&self, cols: u32, rows: u32) -> Result<(), String> {
        self.write.window_change(cols.max(1), rows.max(1), 0, 0).await.map_err(|e| e.to_string())
    }

    /// Ends the shell (closes its channel).
    pub async fn close(&self) {
        let _ = self.write.close().await;
    }
}

/// How long a command gets to end after `signal TERM` before its channel is
/// closed anyway.
pub(crate) const TERMINATE_GRACE: Duration = Duration::from_secs(2);

/// What a running command produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecEvent {
    Stdout(Vec<u8>),
    Stderr(Vec<u8>),
    /// The command ended (or the channel closed): its exit status, `None`
    /// when it was killed by a signal or the connection dropped. Last event.
    Exited(Option<u32>),
}

/// A command running on a Server, read through an exec channel.
pub struct ExecStream {
    channel: russh::Channel<russh::client::Msg>,
    exit_status: Option<u32>,
    ended: bool,
    runs: Arc<AtomicUsize>,
}

impl Drop for ExecStream {
    fn drop(&mut self) {
        self.runs.fetch_sub(1, Ordering::SeqCst);
    }
}

impl ExecStream {
    /// The next piece of output, then `Exited`, then `None`.
    pub async fn next(&mut self) -> Option<ExecEvent> {
        if self.ended {
            return None;
        }
        loop {
            match self.channel.wait().await {
                Some(russh::ChannelMsg::Data { data }) => return Some(ExecEvent::Stdout(data.to_vec())),
                // Extended data type 1 is stderr.
                Some(russh::ChannelMsg::ExtendedData { data, ext: 1 }) => {
                    return Some(ExecEvent::Stderr(data.to_vec()));
                }
                Some(russh::ChannelMsg::ExitStatus { exit_status }) => self.exit_status = Some(exit_status),
                Some(russh::ChannelMsg::Close) | None => {
                    self.ended = true;
                    return Some(ExecEvent::Exited(self.exit_status));
                }
                Some(_) => {}
            }
        }
    }

    /// Ask the command to stop (`signal TERM`), give it `TERMINATE_GRACE` to
    /// end, then close the channel. `true` when the command was seen to end;
    /// `false` when it may still be running on the Server.
    pub async fn terminate(mut self) -> bool {
        if self.ended {
            return true;
        }
        let _ = self.channel.signal(russh::Sig::TERM).await;
        let ended = tokio::time::timeout(TERMINATE_GRACE, async {
            while let Some(event) = self.next().await {
                if matches!(event, ExecEvent::Exited(_)) {
                    return true;
                }
            }
            true
        })
        .await
        .unwrap_or(false);
        let _ = self.channel.close().await;
        ended
    }
}
