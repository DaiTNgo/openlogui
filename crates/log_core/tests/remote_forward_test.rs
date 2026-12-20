//! Port Forward rules through a real sshd (ADR-0045): Local, Dynamic and Remote tunnels carry
//! bytes to a small echo server of this test, and the last rule off lets the Device go. Needs a
//! local sshd (`scripts/ssh-test-env.sh`): `SSH_TEST_DIR`, `SSH_TEST_PORT`; skipped without them.
#![cfg(unix)]

use log_core::remote::server::{AuthMethod, Forward, ForwardKind, Server, ServerStore};
use log_core::remote::{ForwardManager, KnownHosts, MemorySecrets, RemoteHub, RuleState};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Env {
    hub: Arc<RemoteHub>,
    store: Arc<ServerStore>,
    id: String,
}

fn env() -> Option<Env> {
    let key_dir = std::env::var("SSH_TEST_DIR").ok()?;
    let port: u16 = std::env::var("SSH_TEST_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(2222);
    let user = std::env::var("USER").ok()?;
    let mut server = Server::new("web1", "127.0.0.1", &user, AuthMethod::Key { path: format!("{key_dir}/userkey") });
    server.port = port;
    let mut store = ServerStore::default();
    let id = store.save(server).unwrap();
    let (hub, requests) = RemoteHub::new(Arc::new(MemorySecrets::default()), Arc::new(Mutex::new(KnownHosts::default())));
    std::thread::spawn(move || {
        while let Ok(req) = requests.recv_blocking() {
            let _ = req.reply.send(true);
        }
    });
    Some(Env { hub, store: Arc::new(store), id })
}

/// An echo server on a free port of this computer (what the tunnels reach).
fn echo() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            std::thread::spawn(move || {
                let mut conn = conn;
                let mut buf = [0u8; 256];
                while let Ok(n) = conn.read(&mut buf) {
                    if n == 0 || conn.write_all(&buf[..n]).is_err() {
                        break;
                    }
                }
            });
        }
    });
    port
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

fn rule(id: &str, kind: ForwardKind, bind_port: u16, dest_port: u16) -> Forward {
    let mut f = Forward::new(kind);
    f.id = id.into();
    f.bind_port = bind_port;
    if kind.has_destination() {
        f.dest_host = "127.0.0.1".into();
        f.dest_port = dest_port;
    }
    f
}

fn wait_on(m: &ForwardManager, id: &str, rule: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while m.state(id, rule) != Some(RuleState::On) {
        assert!(Instant::now() < deadline, "rule {rule} never turned On: {:?}", m.state(id, rule));
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn talk(port: u16, text: &[u8]) -> Vec<u8> {
    let mut c = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    c.write_all(text).unwrap();
    let mut got = vec![0u8; text.len()];
    c.read_exact(&mut got).unwrap();
    got
}

#[test]
fn local_dynamic_and_remote_tunnels_carry_bytes() {
    let Some(e) = env() else { return };
    let manager = ForwardManager::new(e.hub.clone());
    let echo_port = echo();
    // The Device is connected the normal way first; the rules use its session.
    e.hub.handle().block_on(e.hub.session_with(&e.store, &e.id, true)).unwrap();

    let (local, dynamic, remote) = (free_port(), free_port(), free_port());
    e.hub.handle().block_on(async {
        manager.switch_on(e.store.clone(), &e.id, rule("l", ForwardKind::Local, local, echo_port)).await.unwrap();
        manager.switch_on(e.store.clone(), &e.id, rule("d", ForwardKind::Dynamic, dynamic, 0)).await.unwrap();
        manager.switch_on(e.store.clone(), &e.id, rule("r", ForwardKind::Remote, remote, echo_port)).await.unwrap();
    });
    for r in ["l", "d", "r"] {
        wait_on(&manager, &e.id, r);
    }
    assert_eq!(talk(local, b"through a local tunnel"), b"through a local tunnel");
    assert_eq!(talk(remote, b"through a remote tunnel"), b"through a remote tunnel");

    // Dynamic: a SOCKS5 CONNECT to the echo server.
    let mut c = std::net::TcpStream::connect(("127.0.0.1", dynamic)).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    c.write_all(&[5, 1, 0]).unwrap();
    let mut reply = [0u8; 2];
    c.read_exact(&mut reply).unwrap();
    assert_eq!(reply, [5, 0]);
    let mut req = vec![5, 1, 0, 1, 127, 0, 0, 1];
    req.extend_from_slice(&echo_port.to_be_bytes());
    c.write_all(&req).unwrap();
    let mut ok = [0u8; 10];
    c.read_exact(&mut ok).unwrap();
    assert_eq!(ok[1], 0, "the SOCKS server says connected");
    c.write_all(b"socks").unwrap();
    let mut got = [0u8; 5];
    c.read_exact(&mut got).unwrap();
    assert_eq!(&got, b"socks");

    // The session is kept by the rules alone, until the last is off.
    assert!(manager.holds(&e.id));
    e.hub.handle().block_on(manager.switch_off_all(&e.id));
    assert!(!manager.holds(&e.id));
    assert!(std::net::TcpStream::connect(("127.0.0.1", local)).is_err(), "the Local listener is closed");
}

#[test]
fn a_remote_rule_the_server_cannot_open_turns_itself_off_with_the_reason() {
    let Some(e) = env() else { return };
    let manager = ForwardManager::new(e.hub.clone());
    e.hub.handle().block_on(e.hub.session_with(&e.store, &e.id, true)).unwrap();
    // A port below 1024 is not ours to listen on for an ordinary user.
    let mut r = rule("r", ForwardKind::Remote, 80, 9);
    r.bind_addr = "127.0.0.1".into();
    e.hub.handle().block_on(manager.switch_on(e.store.clone(), &e.id, r)).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(RuleState::Failed(why)) = manager.state(&e.id, "r") {
            assert!(why.contains("refused") || !why.is_empty(), "{why}");
            break;
        }
        assert!(Instant::now() < deadline, "never failed: {:?}", manager.state(&e.id, "r"));
        std::thread::sleep(Duration::from_millis(50));
    }
}
