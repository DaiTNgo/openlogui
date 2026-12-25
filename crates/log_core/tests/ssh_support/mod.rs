//! The test sshd (`scripts/ssh-test-env.sh`) for the Device Shell tests of `log_core` and
//! `log_nsh`: Devices that sign in with a login shell of the test's choice, and a network
//! between the app and the sshd that can break.
#![allow(dead_code)]

use log_core::device::{ConnEvent, Connection, Device, Router, SshRemote, Store};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use log_core::remote::{Gate, MemorySecrets};
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;

/// Says on stderr what a test did not do, past the capture of `println!`.
pub fn skipped(what: &str) {
    let _ = writeln!(std::io::stderr(), "SKIPPED: {what}");
}

/// The test sshd: its folder (keys, settings), its port, and the port of the one with no SFTP.
pub struct Sshd {
    pub dir: PathBuf,
    /// The app's config folder of this process, so the user's Devices are not touched.
    pub cfg: PathBuf,
    pub port: u16,
    pub no_sftp: u16,
}

pub fn sshd() -> Option<Sshd> {
    let Ok(dir) = std::env::var("SSH_TEST_DIR") else {
        skipped("the test sshd is not running (SSH_TEST_DIR is not set)");
        return None;
    };
    let port = |name: &str, default: u16| std::env::var(name).ok().and_then(|p| p.parse().ok()).unwrap_or(default);
    let main = port("SSH_TEST_PORT", 2222);
    let dir = PathBuf::from(dir);
    let cfg = dir.join(format!("cfg-{}", std::process::id()));
    static CONFIG: Mutex<()> = Mutex::new(());
    {
        let _one = CONFIG.lock().unwrap_or_else(|e| e.into_inner());
        if std::env::var_os("LOG_NSH_CONFIG_DIR").as_deref() != Some(cfg.as_os_str()) {
            // SAFETY: every test comes here first, before any Remote or app is made.
            unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", &cfg) };
        }
    }
    Some(Sshd { dir, cfg, port: main, no_sftp: port("SSH_TEST_NO_SFTP_PORT", main + 1) })
}

impl Sshd {
    /// Whether `shell` can be a login shell here; says so when not.
    pub fn has(&self, shell: &str) -> bool {
        let there = self.dir.join(format!("key_{shell}")).exists();
        if !there {
            skipped(&format!("{shell} is not installed"));
        }
        there
    }

    /// A saved Device named `name` that reaches `port` and signs in with the key of `shell`.
    pub fn device(&self, name: &str, shell: &str, port: u16) -> Device {
        self.device_with(name, shell, port, |_| {})
    }

    pub fn device_with(&self, name: &str, shell: &str, port: u16, change: impl FnOnce(&mut Server)) -> Device {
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

pub fn remote() -> SshRemote {
    SshRemote::guarded(Arc::new(MemorySecrets::default()), Gate::default())
}

/// What the app connects with, as `remote`.
pub fn router() -> Router {
    Router::guarded(Arc::new(MemorySecrets::default()), Gate::default())
}

pub fn connect(remote: &SshRemote, d: &Device) -> Result<(), String> {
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

const THROUGH: u8 = 0;
const CUT: u8 = 1;
const HUNG: u8 = 2;

/// A TCP proxy in front of the sshd whose connections can break, as a network does.
pub struct Net {
    pub port: u16,
    state: Arc<AtomicU8>,
    open: Arc<Mutex<Vec<TcpStream>>>,
}

impl Net {
    pub fn to(target: u16) -> Net {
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
    pub fn cut(&self) {
        self.state.store(CUT, Ordering::SeqCst);
        for s in self.open.lock().unwrap().drain(..) {
            let _ = s.shutdown(Shutdown::Both);
        }
    }

    /// No byte passes and nothing is closed.
    pub fn hang(&self) {
        self.state.store(HUNG, Ordering::SeqCst);
    }

    pub fn back(&self) {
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
