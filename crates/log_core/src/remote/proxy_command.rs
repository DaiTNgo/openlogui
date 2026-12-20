//! The first hop of a Server reached through a Proxy command (ADR-0045): a command run on this
//! computer, as OpenSSH's `ProxyCommand`, whose stdin and stdout are the SSH connection. Only the
//! user writes it; nothing but a connection of its Device starts it, and agents never do.

use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::process::{ChildStdin, ChildStdout, Command};
use tokio::sync::watch;

/// How much of the command's stderr is kept: the last 4 KB.
const STDERR_KEEP: usize = 4096;
/// How long a failed connection waits for the command's exit code.
const EXIT_WAIT: Duration = Duration::from_millis(1500);

/// The first `%` that is not `%h %p %r %n %%`, as written (`%x`): `Err` for it.
pub fn check_tokens(command: &str) -> Result<(), String> {
    let mut chars = command.chars();
    while let Some(c) = chars.next() {
        if c == '%' {
            match chars.next() {
                Some('h' | 'p' | 'r' | 'n' | '%') => {}
                Some(other) => return Err(format!("%{other}")),
                None => return Err("%".into()),
            }
        }
    }
    Ok(())
}

/// `command` with `%h` the host, `%p` the port, `%r` the user, `%n` the host as typed and `%%` a `%`.
pub fn expand(command: &str, host: &str, port: u16, user: &str, typed: &str) -> Result<String, String> {
    check_tokens(command)?;
    let mut out = String::new();
    let mut chars = command.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('h') => out.push_str(host),
            Some('p') => out.push_str(&port.to_string()),
            Some('r') => out.push_str(user),
            Some('n') => out.push_str(typed),
            _ => out.push('%'),
        }
    }
    Ok(out)
}

/// How the command ended, for the error a failed connection shows.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Exit {
    Code(i32),
    Signal,
    Unknown,
}

/// What a connection that failed asks about the command: its exit code and its stderr.
#[derive(Clone)]
pub struct CommandInfo {
    stderr: Arc<Mutex<Vec<u8>>>,
    exit: watch::Receiver<Option<Exit>>,
}

impl CommandInfo {
    /// "Proxy command exited 255: ssh: connect to host gw.corp port 22: Connection refused": waits
    /// a moment for the exit. When it has not ended, says so.
    pub async fn explain(&self) -> String {
        let mut exit = self.exit.clone();
        let ended = tokio::time::timeout(EXIT_WAIT, exit.wait_for(|e| e.is_some())).await.ok().and_then(|r| r.ok().and_then(|e| e.clone()));
        // The last of stderr is read by a task of its own; let it finish.
        tokio::time::sleep(Duration::from_millis(50)).await;
        let err = String::from_utf8_lossy(&self.stderr.lock().unwrap()).trim().to_string();
        let head = match ended {
            Some(Exit::Code(c)) => format!("Proxy command exited {c}"),
            Some(Exit::Signal) => "Proxy command was stopped".to_string(),
            Some(Exit::Unknown) => "Proxy command ended".to_string(),
            None => "Proxy command did not answer".to_string(),
        };
        if err.is_empty() { head } else { format!("{head}: {err}") }
    }
}

/// The command's stdout and stdin as one stream. Dropping it stops the command and its children.
pub struct CommandStream {
    io: tokio::io::Join<ChildStdout, ChildStdin>,
    /// Stops the process tree when the stream is dropped.
    _stop: Stop,
}

impl AsyncRead for CommandStream {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.io).poll_read(cx, buf)
    }
}

impl AsyncWrite for CommandStream {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.io).poll_write(cx, buf)
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.io).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.io).poll_shutdown(cx)
    }
}

/// What stops the command's whole process tree when the stream is dropped.
struct Stop {
    #[cfg(unix)]
    group: i32,
    #[cfg(windows)]
    job: Option<job::Job>,
}

impl Drop for Stop {
    fn drop(&mut self) {
        #[cfg(unix)]
        if self.group > 0 {
            // SAFETY: `killpg` with the process group this command made for itself; the worst
            // case is a group that is already gone.
            unsafe { libc::killpg(self.group, libc::SIGKILL) };
        }
        #[cfg(windows)]
        if let Some(job) = &self.job {
            job.terminate();
        }
    }
}

/// Runs `command_line` (tokens already expanded) like OpenSSH does: on Unix `/bin/sh -c "exec
/// <command>"` in its own process group, on Windows through `cmd.exe /d /c`, in the home folder.
/// Must be called inside the hub's runtime.
pub fn spawn(command_line: &str) -> std::io::Result<(CommandStream, CommandInfo)> {
    let mut cmd = build(command_line);
    if let Some(home) = crate::fs_util::home_dir() {
        cmd.current_dir(home);
    }
    cmd.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).kill_on_drop(true);
    let mut child = cmd.spawn()?;
    let missing = || std::io::Error::other("the Proxy command has no stdin or stdout");
    let stdin = child.stdin.take().ok_or_else(missing)?;
    let stdout = child.stdout.take().ok_or_else(missing)?;
    let stderr_pipe = child.stderr.take();
    let stderr = Arc::new(Mutex::new(Vec::new()));
    if let Some(mut pipe) = stderr_pipe {
        let keep = stderr.clone();
        tokio::spawn(async move {
            use tokio::io::AsyncReadExt;
            let mut chunk = [0u8; 1024];
            while let Ok(n) = pipe.read(&mut chunk).await {
                if n == 0 {
                    break;
                }
                let mut kept = keep.lock().unwrap();
                kept.extend_from_slice(&chunk[..n]);
                let over = kept.len().saturating_sub(STDERR_KEEP);
                kept.drain(..over);
            }
        });
    }
    let stop = Stop {
        #[cfg(unix)]
        group: child.id().map_or(0, |p| p as i32),
        #[cfg(windows)]
        job: job::Job::with(child.raw_handle()),
    };
    let (tx, exit) = watch::channel(None);
    tokio::spawn(async move {
        let end = match child.wait().await {
            Ok(status) => match status.code() {
                Some(c) => Exit::Code(c),
                None => Exit::Signal,
            },
            Err(_) => Exit::Unknown,
        };
        let _ = tx.send(Some(end));
    });
    Ok((CommandStream { io: tokio::io::join(stdout, stdin), _stop: stop }, CommandInfo { stderr, exit }))
}

#[cfg(unix)]
fn build(command_line: &str) -> Command {
    use std::os::unix::process::CommandExt;
    let mut std_cmd = std::process::Command::new("/bin/sh");
    std_cmd.arg("-c").arg(format!("exec {command_line}")).process_group(0);
    Command::from(std_cmd)
}

#[cfg(windows)]
fn build(command_line: &str) -> Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut std_cmd = std::process::Command::new("cmd.exe");
    std_cmd.args(["/d", "/c"]).raw_arg(command_line).creation_flags(CREATE_NO_WINDOW);
    Command::from(std_cmd)
}

/// A Job Object: the command and what it starts are in it, and closing it kills them all.
#[cfg(windows)]
mod job {
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectExtendedLimitInformation, SetInformationJobObject, TerminateJobObject,
    };

    pub(super) struct Job(HANDLE);

    // SAFETY: a Job Object handle may be used from any thread.
    unsafe impl Send for Job {}

    impl Job {
        pub(super) fn with(process: Option<std::os::windows::io::RawHandle>) -> Option<Job> {
            let process = process?;
            // SAFETY: the calls are made with the arguments their documentation names; the
            // structure is plain data, zeroed before use.
            unsafe {
                let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if job.is_null() {
                    return None;
                }
                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let set = SetInformationJobObject(
                    job,
                    JobObjectExtendedLimitInformation,
                    &info as *const _ as *const c_void,
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                );
                if set == 0 || AssignProcessToJobObject(job, process as HANDLE) == 0 {
                    CloseHandle(job);
                    return None;
                }
                Some(Job(job))
            }
        }

        pub(super) fn terminate(&self) {
            // SAFETY: the handle is ours and open until `drop`.
            unsafe { TerminateJobObject(self.0, 1) };
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: the handle is ours; closing it kills what is left (KILL_ON_JOB_CLOSE).
            unsafe { CloseHandle(self.0) };
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[test]
    fn tokens_expand_and_an_unknown_one_is_named() {
        assert_eq!(expand("ssh -W %h:%p %r@gw %n 100%%", "10.0.1.9", 22, "ops", "db").unwrap(), "ssh -W 10.0.1.9:22 ops@gw db 100%");
        assert_eq!(expand("nc %h %x", "h", 1, "u", "n").unwrap_err(), "%x");
        assert_eq!(check_tokens("echo 50%").unwrap_err(), "%");
        assert_eq!(check_tokens("plain command"), Ok(()));
    }

    #[tokio::test]
    async fn stdin_and_stdout_are_one_stream() {
        let (mut stream, _info) = spawn("cat").unwrap();
        stream.write_all(b"SSH-2.0-hello\n").await.unwrap();
        let mut got = [0u8; 14];
        stream.read_exact(&mut got).await.unwrap();
        assert_eq!(&got, b"SSH-2.0-hello\n");
    }

    #[tokio::test]
    async fn a_failing_command_says_its_exit_code_and_stderr() {
        let (mut stream, info) = spawn("sh -c \"echo 'ssh: connect to host gw.corp port 22: Connection refused' >&2; exit 255\"").unwrap();
        let mut rest = Vec::new();
        let _ = stream.read_to_end(&mut rest).await;
        assert_eq!(info.explain().await, "Proxy command exited 255: ssh: connect to host gw.corp port 22: Connection refused");
    }

    #[tokio::test]
    async fn dropping_the_stream_stops_the_command_and_its_children() {
        let dir = std::env::temp_dir().join(format!("log_core_proxy_command_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pid_file = dir.join("child.pid");
        // The shell starts a child of its own (`sleep`), as `ssh -W` or a wrapper script would.
        let line = format!("sh -c 'sleep 60 & echo $! > {}; wait'", pid_file.display());
        let (stream, info) = spawn(&line).unwrap();
        let mut child_pid = None;
        for _ in 0..100 {
            if let Ok(text) = std::fs::read_to_string(&pid_file) {
                if let Ok(pid) = text.trim().parse::<i32>() {
                    child_pid = Some(pid);
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
        let child_pid = child_pid.expect("the child wrote its pid");
        let alive = |pid: i32| unsafe { libc::kill(pid, 0) == 0 };
        assert!(alive(child_pid));
        drop(stream);
        for _ in 0..100 {
            if !alive(child_pid) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
        assert!(!alive(child_pid), "the child of the Proxy command is gone");
        assert_eq!(info.explain().await, "Proxy command was stopped");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
