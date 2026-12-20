//! The adb server reached over an SSH session (`direct-tcpip`, design
//! decision 3): the fake adb server answers `host:version` and
//! `host:devices-l` through channels of one session, several at once. Needs
//! a local sshd (`scripts/ssh-test-env.sh`): `SSH_TEST_DIR`, `SSH_TEST_PORT`;
//! skipped without them. A server that refuses forwarding is tested by
//! `forwarding_off` when `SSH_TEST_NOFORWARD_PORT` names a second sshd with
//! `AllowTcpForwarding no`.
#![cfg(unix)]

mod adb_support;

use adb_support::{Expect, fake};
use log_core::adb::{AdbError, SshDialer, devices};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use log_core::remote::{FORWARD_PROHIBITED, KnownHosts, MemorySecrets, RemoteHub};
use std::sync::{Arc, Mutex};

async fn session(port: u16) -> Option<Arc<log_core::remote::RemoteSession>> {
    let key_dir = std::env::var("SSH_TEST_DIR").ok()?;
    let user = std::env::var("USER").ok()?;
    let mut server = Server::new("lab-box", "127.0.0.1", &user, AuthMethod::Key { path: format!("{key_dir}/userkey") });
    server.port = port;
    let mut store = ServerStore::default();
    let id = store.save(server).unwrap();
    let (hub, requests) = RemoteHub::new(Arc::new(MemorySecrets::default()), Arc::new(Mutex::new(KnownHosts::default())));
    std::thread::spawn(move || {
        while let Ok(req) = requests.recv_blocking() {
            let _ = req.reply.send(true);
        }
    });
    let s = hub.session_with(&store, &id, false).await.ok()?;
    // The hub is kept alive by the session's tasks; leak it for the test's length.
    std::mem::forget(hub);
    Some(s)
}

fn port(var: &str, default: Option<u16>) -> Option<u16> {
    std::env::var(var).ok().and_then(|p| p.parse().ok()).or(default)
}

#[tokio::test(flavor = "multi_thread")]
async fn adb_connections_are_channels_of_one_session() {
    let Some(session) = session(port("SSH_TEST_PORT", Some(2222)).unwrap()).await else { return };
    if std::env::var("SSH_TEST_DIR").is_err() {
        return;
    }
    let local = fake(vec![
        vec![(Expect::Service("host:devices-l"), b"OKAY0000".to_vec())],
        vec![(Expect::Service("host:version"), b"OKAY00040029".to_vec())],
    ])
    .await;
    let server = SshDialer::server_on(session, local.port(), "lab-box", None);
    let (v, list) = tokio::join!(server.version(), devices::list(&server));
    assert_eq!(v.unwrap(), 0x29);
    assert!(list.unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_behind_the_channel_is_no_server() {
    let Some(session) = session(port("SSH_TEST_PORT", Some(2222)).unwrap()).await else { return };
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let free = listener.local_addr().unwrap().port();
    drop(listener);
    let err = SshDialer::server_on(session, free, "lab-box", None).version().await.unwrap_err();
    assert!(matches!(err, AdbError::NoServer(_)), "{err:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn forwarding_off() {
    let Some(p) = port("SSH_TEST_NOFORWARD_PORT", None) else { return };
    let Some(session) = session(p).await else { return };
    let err = SshDialer::server_on(session, 5037, "lab-box", None).version().await.unwrap_err().to_string();
    assert!(err.contains(FORWARD_PROHIBITED), "{err}");
}
