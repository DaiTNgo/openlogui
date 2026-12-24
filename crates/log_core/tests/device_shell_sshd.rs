//! The Device Shell over a real sshd (`.scratch/device-shell-stability/`): what `FakeRemote`,
//! whose shell is written in Rust, cannot show. Needs a local sshd (`scripts/ssh-test-env.sh`):
//! `SSH_TEST_DIR`, `SSH_TEST_PORT`, `SSH_TEST_NO_SFTP_PORT`; skipped without them.
//!
//! A test says on stderr what it skipped, past the capture of `println!`; under nextest add
//! `--success-output immediate` to see it.
#![cfg(unix)]

use log_core::device::{Device, ExecOut, Remote, Shell, ShellIn, SshRemote, Store};
use log_core::device::ConnEvent;
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use log_core::remote::{Gate, MemorySecrets};
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// The login shells a Device may have; those not installed here are skipped by name.
const SHELLS: [&str; 7] = ["sh", "bash", "zsh", "dash", "csh", "tcsh", "fish"];

fn skipped(what: &str) {
    let _ = writeln!(std::io::stderr(), "SKIPPED: {what}");
}

/// The test sshd: its folder (keys, settings), its port, and the port of the one with no SFTP.
struct Sshd {
    dir: PathBuf,
    /// The app's config folder of this process, so the user's Devices are not touched.
    cfg: PathBuf,
    port: u16,
    no_sftp: u16,
}

fn sshd() -> Option<Sshd> {
    let Ok(dir) = std::env::var("SSH_TEST_DIR") else {
        skipped("the test sshd is not running (SSH_TEST_DIR is not set)");
        return None;
    };
    let port = |name: &str, default: u16| std::env::var(name).ok().and_then(|p| p.parse().ok()).unwrap_or(default);
    let main = port("SSH_TEST_PORT", 2222);
    let dir = PathBuf::from(dir);
    let cfg = dir.join(format!("cfg-{}", std::process::id()));
    static CONFIG: std::sync::Once = std::sync::Once::new();
    // SAFETY: every test comes here first, before any Remote is made.
    CONFIG.call_once(|| unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", &cfg) });
    Some(Sshd { dir, cfg, port: main, no_sftp: port("SSH_TEST_NO_SFTP_PORT", main + 1) })
}

impl Sshd {
    /// Whether `shell` can be a login shell here; says so when not.
    fn has(&self, shell: &str) -> bool {
        let there = self.dir.join(format!("key_{shell}")).exists();
        if !there {
            skipped(&format!("{shell} is not installed"));
        }
        there
    }

    /// A saved Device named `name` that reaches `port` and signs in with the key of `shell`.
    fn device(&self, name: &str, shell: &str, port: u16) -> Device {
        self.device_with(name, shell, port, |_| {})
    }

    fn device_with(&self, name: &str, shell: &str, port: u16, change: impl FnOnce(&mut Server)) -> Device {
        static SAVED: Mutex<Option<ServerStore>> = Mutex::new(None);
        let mut saved = SAVED.lock().unwrap_or_else(|e| e.into_inner());
        let store = saved.get_or_insert_with(ServerStore::default);
        let key = self.dir.join(format!("key_{shell}")).to_string_lossy().into_owned();
        let mut server = Server::new(name, "127.0.0.1", &std::env::var("USER").unwrap(), AuthMethod::Key { path: key });
        server.port = port;
        change(&mut server);
        store.save(server).unwrap();
        store.save_to(&self.cfg.join("servers.json")).unwrap();
        Store::load().devices().into_iter().find(|d| d.name == name).unwrap()
    }
}

fn remote() -> SshRemote {
    SshRemote::guarded(Arc::new(MemorySecrets::default()), Gate::default())
}

fn connect(remote: &SshRemote, d: &Device) -> Result<(), String> {
    let (tx, mut rx) = mpsc::unbounded_channel();
    remote.connect(d, tx);
    while let Some(ev) = rx.blocking_recv() {
        match ev {
            ConnEvent::HostKey { reply, .. } => {
                let _ = reply.send(true);
            }
            ConnEvent::Ready(_) => return Ok(()),
            ConnEvent::Failed(e) => return Err(e),
            _ => {}
        }
    }
    Err("no answer".into())
}

/// What `command` prints on `d`.
fn exec(remote: &SshRemote, d: &Device, command: &str) -> Result<String, String> {
    let mut text = Vec::new();
    remote.exec(d, command, &AtomicBool::new(false), &mut |o| {
        if let ExecOut::Stdout(b) = o {
            text.extend(b);
        }
    })?;
    Ok(String::from_utf8_lossy(&text).into_owned())
}

/// Waits up to `within` for `f`; how long it took.
fn wait_for(what: &str, within: Duration, mut f: impl FnMut() -> bool) -> Duration {
    let started = Instant::now();
    while !f() {
        assert!(started.elapsed() < within, "never: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
    started.elapsed()
}

/// A Device Shell and what it has printed so far.
struct Term {
    shell: Shell,
    seen: String,
    rt: tokio::runtime::Runtime,
}

impl Term {
    fn open(remote: &SshRemote, d: &Device) -> Term {
        let shell = remote.shell(d, 80, 24).unwrap();
        Term { shell, seen: String::new(), rt: tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap() }
    }

    fn send(&self, text: &str) {
        self.shell.input.send(ShellIn::Data(text.as_bytes().to_vec())).unwrap();
    }

    /// Reads until `want` was printed since the last call; what came with it.
    fn until(&mut self, want: &str) -> String {
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(at) = self.seen.find(want) {
                return self.seen.drain(..at + want.len()).collect();
            }
            let left = deadline.saturating_duration_since(Instant::now());
            let output = &mut self.shell.output;
            // The timer is made inside the runtime.
            match self.rt.block_on(async { tokio::time::timeout(left, output.recv()).await }) {
                Ok(Some(b)) => self.seen.push_str(&String::from_utf8_lossy(&b)),
                Ok(None) => panic!("the Shell ended before {want:?}: {:?}", self.seen),
                Err(_) => panic!("never printed {want:?}: {:?}", self.seen),
            }
        }
    }
}

const THROUGH: u8 = 0;
const CUT: u8 = 1;
const HUNG: u8 = 2;

/// A TCP proxy in front of the sshd whose connections can break, as a network does.
struct Net {
    port: u16,
    state: Arc<AtomicU8>,
    open: Arc<Mutex<Vec<TcpStream>>>,
}

impl Net {
    fn to(target: u16) -> Net {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let net = Net { port, state: Arc::default(), open: Arc::default() };
        let (state, open) = (net.state.clone(), net.open.clone());
        std::thread::spawn(move || {
            for near in listener.incoming().flatten() {
                if state.load(Ordering::SeqCst) == CUT {
                    continue;
                }
                let Ok(far) = TcpStream::connect(("127.0.0.1", target)) else { continue };
                open.lock().unwrap().extend([near.try_clone().unwrap(), far.try_clone().unwrap()]);
                pump(near.try_clone().unwrap(), far.try_clone().unwrap(), state.clone());
                pump(far, near, state.clone());
            }
        });
        net
    }

    /// Every connection is closed, and new ones are refused until [`Net::back`].
    fn cut(&self) {
        self.state.store(CUT, Ordering::SeqCst);
        for s in self.open.lock().unwrap().drain(..) {
            let _ = s.shutdown(Shutdown::Both);
        }
    }

    /// No byte passes and nothing is closed.
    fn hang(&self) {
        self.state.store(HUNG, Ordering::SeqCst);
    }

    fn back(&self) {
        self.state.store(THROUGH, Ordering::SeqCst);
    }
}

/// Carries bytes one way; what was read while hung waits.
fn pump(mut from: TcpStream, mut to: TcpStream, state: Arc<AtomicU8>) {
    std::thread::spawn(move || {
        let mut buf = vec![0u8; 64 * 1024];
        while let Ok(n) = from.read(&mut buf) {
            while state.load(Ordering::SeqCst) == HUNG {
                std::thread::sleep(Duration::from_millis(10));
            }
            if n == 0 || to.write_all(&buf[..n]).is_err() {
                break;
            }
        }
        let _ = to.shutdown(Shutdown::Both);
    });
}

// ----- 01: the parts themselves -----------------------------------------------

#[test]
fn bash_starts_runs_a_command_and_hears_a_resize() {
    let Some(sshd) = sshd() else { return };
    if !sshd.has("bash") {
        return;
    }
    let (remote, d) = (remote(), sshd.device("bash-1", "bash", sshd.port));
    connect(&remote, &d).unwrap();
    let mut t = Term::open(&remote, &d);
    // The command's echo has the quotes, its output not.
    t.send("echo one''two\r");
    t.until("onetwo");
    t.shell.input.send(ShellIn::Resize(100, 40)).unwrap();
    t.send("stty size\r");
    t.until("40 100");
    t.shell.input.send(ShellIn::Close).unwrap();
}

#[test]
fn each_key_signs_in_with_its_login_shell() {
    let Some(sshd) = sshd() else { return };
    let remote = remote();
    for shell in SHELLS {
        if !sshd.has(shell) {
            continue;
        }
        let d = sshd.device(&format!("login-{shell}"), shell, sshd.port);
        connect(&remote, &d).unwrap();
        let said = exec(&remote, &d, "echo login=$SHELL").unwrap();
        assert!(said.trim().ends_with(&format!("/{shell}")), "{shell}: {said:?}");
    }
}

#[test]
fn a_server_without_sftp_lists_nothing_and_runs_commands() {
    let Some(sshd) = sshd() else { return };
    let (remote, d) = (remote(), sshd.device("no-sftp-1", "sh", sshd.no_sftp));
    connect(&remote, &d).unwrap();
    assert!(remote.list(&d, "/").is_err());
    assert_eq!(exec(&remote, &d, "echo here").unwrap(), "here\n");
}

#[test]
fn a_connection_can_be_cut_hung_and_brought_back() {
    let Some(sshd) = sshd() else { return };
    let net = Net::to(sshd.port);
    let (remote, d) = (remote(), sshd.device("net-1", "sh", net.port));
    connect(&remote, &d).unwrap();
    net.cut();
    wait_for("the connection seen as cut", Duration::from_secs(10), || connect(&remote, &d).is_err());
    net.back();
    connect(&remote, &d).unwrap();

    net.hang();
    let mut raw = TcpStream::connect(("127.0.0.1", net.port)).unwrap();
    raw.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
    let mut banner = [0u8; 4];
    let e = raw.read(&mut banner).unwrap_err();
    assert!(matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut), "no byte and no close: {e}");
    net.back();
    raw.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    raw.read_exact(&mut banner).unwrap();
    assert_eq!(&banner, b"SSH-");
}

// ----- 02: any login shell ----------------------------------------------------

#[test]
fn the_shell_starts_with_any_login_shell() {
    let Some(sshd) = sshd() else { return };
    let remote = remote();
    for shell in SHELLS {
        if !sshd.has(shell) {
            continue;
        }
        let d = sshd.device(&format!("starts-{shell}"), shell, sshd.port);
        connect(&remote, &d).unwrap();
        let mut t = Term::open(&remote, &d);
        t.send("echo one''two\r");
        let said = t.until("onetwo");
        assert!(!said.contains("LOG_NSH_PID"), "{shell}: the pid line is not shown: {said:?}");
        // The pid is the shell's own, so its folder is found (Files follows it).
        let pid = t.shell.pid.load(Ordering::SeqCst);
        assert_ne!(pid, 0, "{shell}");
        t.send("cd /usr/lib && echo mo''ved\r");
        t.until("moved");
        assert_eq!(remote.shell_cwd(&d, pid).as_deref(), Some("/usr/lib/"), "{shell}");
        t.shell.input.send(ShellIn::Close).unwrap();
    }
}

#[test]
fn a_refused_account_says_why() {
    let Some(sshd) = sshd() else { return };
    let (remote, d) = (remote(), sshd.device("nologin-1", "nologin", sshd.port));
    connect(&remote, &d).unwrap();
    Term::open(&remote, &d).until("This account is currently not available.");
}
