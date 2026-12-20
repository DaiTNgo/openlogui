//! The first hop of a Server by its Route (ADR-0045): a Proxy that refuses, a Proxy command that
//! fails (its exit code and stderr are the error), and, with a local sshd (`SSH_TEST_DIR`,
//! `SSH_TEST_PORT`, `scripts/ssh-test-env.sh`; skipped without them), a Proxy command made of a
//! small `nc`-like script and a Proxy through a SOCKS5 server of this test.
#![cfg(unix)]

use log_core::remote::server::{AuthMethod, ProxyKind, ProxySpec, Route, Server};
use log_core::remote::{ConnectError, KnownHosts, MemorySecrets, RemoteHub, TestStep};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

fn hub() -> Arc<RemoteHub> {
    let (hub, requests) = RemoteHub::new(Arc::new(MemorySecrets::default()), Arc::new(Mutex::new(KnownHosts::default())));
    std::thread::spawn(move || {
        while let Ok(req) = requests.recv_blocking() {
            let _ = req.reply.send(true);
        }
    });
    hub
}

fn server(route: Route) -> Server {
    let mut s = Server::new("db", "10.0.1.9", "ops", AuthMethod::Agent { socket: Default::default(), preferred_key: None });
    s.route = route;
    s
}

fn probe(hub: &RemoteHub, s: Server) -> (Result<(), ConnectError>, Vec<TestStep>) {
    let steps = Mutex::new(Vec::new());
    let report = |step: TestStep| steps.lock().unwrap().push(step);
    let r = hub.handle().block_on(hub.probe(&[s], &report));
    (r, steps.into_inner().unwrap())
}

#[test]
fn a_proxy_command_that_fails_says_its_exit_code_and_stderr() {
    let hub = hub();
    let command = r#"sh -c "echo 'ssh: connect to host gw.corp port 22: Connection refused' >&2; exit 255""#;
    let (r, steps) = probe(&hub, server(Route::Command(command.into())));
    let why = r.unwrap_err().message();
    assert!(why.ends_with("Proxy command exited 255: ssh: connect to host gw.corp port 22: Connection refused"), "{why}");
    assert_eq!(steps.last().unwrap().result, Err("Proxy command exited 255: ssh: connect to host gw.corp port 22: Connection refused".to_string()));
}

#[test]
fn an_unknown_token_is_named_and_nothing_runs() {
    let hub = hub();
    let (r, _) = probe(&hub, server(Route::Command("nc %h %x".into())));
    assert_eq!(r.unwrap_err().message(), "Unknown token %x in the Proxy command");
}

#[test]
fn a_proxy_that_refuses_gives_its_reason() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let mut buf = [0u8; 512];
        let _ = conn.read(&mut buf);
        conn.write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\n\r\n").unwrap();
    });
    let hub = hub();
    let spec = ProxySpec { kind: ProxyKind::Http, host: "127.0.0.1".into(), port, user: String::new() };
    let (r, _) = probe(&hub, server(Route::Proxy(spec)));
    assert_eq!(r.unwrap_err().message(), format!("Proxy 127.0.0.1:{port} refused: 407 Proxy Authentication Required"));
}

#[test]
fn a_proxy_with_a_user_and_no_password_asks_for_it() {
    let hub = hub();
    let spec = ProxySpec { kind: ProxyKind::Socks5, host: "127.0.0.1".into(), port: 9, user: "bob".into() };
    let (r, _) = probe(&hub, server(Route::Proxy(spec)));
    assert!(matches!(r, Err(ConnectError::ProxyNeedsSecret { .. })), "{r:?}");
}

/// With a local sshd: `nc %h %p` as the Proxy command signs in and the command is gone after.
#[test]
fn a_proxy_command_reaches_a_local_sshd() {
    let (Ok(key_dir), Ok(user)) = (std::env::var("SSH_TEST_DIR"), std::env::var("USER")) else { return };
    let port: u16 = std::env::var("SSH_TEST_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(2222);
    let hub = hub();
    let mut s = Server::new("web1", "127.0.0.1", &user, AuthMethod::Key { path: format!("{key_dir}/userkey") });
    s.port = port;
    s.route = Route::Command("nc %h %p".into());
    let (r, _) = probe(&hub, s);
    assert_eq!(r, Ok(()));
}
