//! Port Forward rules of an SSH Device (ADR-0045): Local (a port here to a destination seen from
//! the Server), Remote (a port on the Server to a destination here) and Dynamic (a SOCKS5 server
//! here). A rule that is on keeps its Device connected: the manager reports which rules are on
//! (`on_rules`) and the app does not release a Device while any is. A lost connection leaves a
//! Local or Dynamic listener where it is and shows "reconnecting"; the rules work again when the
//! session is back. Rules are never on at start: nothing here runs until a rule is switched on.

use super::hub::RemoteHub;
use super::server::{Forward, ForwardKind, ServerStore};
use super::session::RemoteSession;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::{JoinHandle, JoinSet};

/// The destination (host, port) a Remote rule sends a forwarded connection to, by the port the
/// Server listens on.
pub type RemoteTargets = Arc<Mutex<HashMap<u32, (String, u16)>>>;

/// What a rule that is on is doing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleState {
    /// Working: connections are carried.
    On,
    /// The connection to the Device was lost; the rule opens again when it is back.
    Reconnecting,
    /// The Device needs a Sign-in Prompt answered (Retry) before anything reconnects it.
    WaitingForSignIn,
    /// Turned itself off, and why (port in use, refused by the server).
    Failed(String),
}

impl RuleState {
    pub fn is_failed(&self) -> bool {
        matches!(self, RuleState::Failed(_))
    }
}

struct Running {
    state: Arc<Mutex<RuleState>>,
    rule: Forward,
    tasks: Vec<JoinHandle<()>>,
}

impl Drop for Running {
    fn drop(&mut self) {
        for t in &self.tasks {
            t.abort();
        }
    }
}

/// The rules that are on, per (Server id, rule id).
pub struct ForwardManager {
    hub: Arc<RemoteHub>,
    running: Mutex<HashMap<(String, String), Running>>,
}

/// How often a rule looks at its session.
const WATCH_EVERY: Duration = Duration::from_millis(500);
/// How long a rule waits before it asks the hub to reconnect, doubling up to the longest.
const RECONNECT_FIRST: Duration = Duration::from_secs(2);
const RECONNECT_LONGEST: Duration = Duration::from_secs(30);

impl ForwardManager {
    pub fn new(hub: Arc<RemoteHub>) -> Arc<Self> {
        Arc::new(Self { hub, running: Mutex::new(HashMap::new()) })
    }

    /// The ids of the rules of `server_id` that are on (whatever they are doing).
    pub fn on_rules(&self, server_id: &str) -> Vec<String> {
        let mut ids: Vec<String> = self.running.lock().unwrap().keys().filter(|(s, _)| s == server_id).map(|(_, r)| r.clone()).collect();
        ids.sort();
        ids
    }

    /// Whether any rule of `server_id` is on: it keeps the Device connected.
    pub fn holds(&self, server_id: &str) -> bool {
        self.running.lock().unwrap().keys().any(|(s, _)| s == server_id)
    }

    pub fn state(&self, server_id: &str, rule_id: &str) -> Option<RuleState> {
        self.running.lock().unwrap().get(&(server_id.to_string(), rule_id.to_string())).map(|r| r.state.lock().unwrap().clone())
    }

    /// Switches `rule` of `server_id` on. A listener here is bound first, so a port in use is
    /// refused at once ("Port 8080 is in use") and the rule stays off. The Device is not connected
    /// here: the app connects it by the normal way first (host key, Sign-in Prompts, Route); the
    /// rule then uses its shared session and follows it through a reconnect.
    pub async fn switch_on(self: &Arc<Self>, store: Arc<ServerStore>, server_id: &str, rule: Forward) -> Result<(), String> {
        if let Some(why) = rule.problem() {
            return Err(why.to_string());
        }
        let key = (server_id.to_string(), rule.id.clone());
        if self.running.lock().unwrap().contains_key(&key) {
            return Ok(());
        }
        let state = Arc::new(Mutex::new(RuleState::Reconnecting));
        let mut tasks = Vec::new();
        match rule.kind {
            ForwardKind::Local | ForwardKind::Dynamic => {
                let addr = format!("{}:{}", bracket(rule.listen_addr()), rule.bind_port);
                let listener = TcpListener::bind(&addr).await.map_err(|e| bind_words(&e, rule.bind_port))?;
                tasks.push(tokio::spawn(accept_loop(self.hub.clone(), server_id.to_string(), rule.clone(), listener)));
            }
            ForwardKind::Remote => {
                self.hub.remote_targets(server_id).lock().unwrap().insert(u32::from(rule.bind_port), (rule.dest_host.trim().to_string(), rule.dest_port));
            }
        }
        tasks.push(tokio::spawn(watch(self.hub.clone(), store, server_id.to_string(), rule.clone(), state.clone())));
        self.running.lock().unwrap().insert(key, Running { state, rule, tasks });
        Ok(())
    }

    /// Switches a rule off: its listener and every connection it carries close.
    pub async fn switch_off(&self, server_id: &str, rule_id: &str) {
        let running = self.running.lock().unwrap().remove(&(server_id.to_string(), rule_id.to_string()));
        if let Some(r) = running {
            self.close(server_id, &r.rule).await;
        }
    }

    /// Switches every rule of `server_id` off (Disconnect).
    pub async fn switch_off_all(&self, server_id: &str) {
        for id in self.on_rules(server_id) {
            self.switch_off(server_id, &id).await;
        }
    }

    /// Switches every rule of every Device off (the app quits).
    pub async fn shutdown(&self) {
        let all: Vec<(String, String)> = self.running.lock().unwrap().keys().cloned().collect();
        for (server, rule) in all {
            self.switch_off(&server, &rule).await;
        }
    }

    async fn close(&self, server_id: &str, rule: &Forward) {
        if rule.kind != ForwardKind::Remote {
            return;
        }
        self.hub.remote_targets(server_id).lock().unwrap().remove(&u32::from(rule.bind_port));
        if let Some(session) = self.hub.current_session(server_id).await {
            let _ = session.handle.cancel_tcpip_forward(rule.bind_addr.trim(), u32::from(rule.bind_port)).await;
        }
    }
}

fn bracket(addr: &str) -> String {
    if addr.contains(':') && !addr.starts_with('[') { format!("[{addr}]") } else { addr.to_string() }
}

fn bind_words(e: &std::io::Error, port: u16) -> String {
    if e.kind() == std::io::ErrorKind::AddrInUse { format!("Port {port} is in use") } else { format!("Port {port}: {}", crate::fail::describe(e)) }
}

/// Keeps `state` true to the session, reconnects through the hub when it is gone (a Device that
/// waits for a Sign-in Prompt is left for the user's Retry), and for a Remote rule asks the
/// server to listen on each new session.
async fn watch(hub: Arc<RemoteHub>, store: Arc<ServerStore>, server_id: String, rule: Forward, state: Arc<Mutex<RuleState>>) {
    let mut registered: Option<Instant> = None;
    let mut wait = RECONNECT_FIRST;
    let mut down_since: Option<Instant> = None;
    loop {
        match hub.current_session(&server_id).await {
            Some(session) => {
                down_since = None;
                wait = RECONNECT_FIRST;
                if rule.kind == ForwardKind::Remote && registered != Some(session.connected_at) {
                    match session.handle.tcpip_forward(rule.bind_addr.trim(), u32::from(rule.bind_port)).await {
                        Ok(_) => registered = Some(session.connected_at),
                        Err(e) => {
                            let why = match e {
                                russh::Error::RequestDenied => format!("The server refused to listen on {}", if rule.bind_addr.trim().is_empty() { format!("port {}", rule.bind_port) } else { format!("{}:{}", rule.bind_addr.trim(), rule.bind_port) }),
                                other => other.to_string(),
                            };
                            *state.lock().unwrap() = RuleState::Failed(why);
                            return;
                        }
                    }
                }
                *state.lock().unwrap() = RuleState::On;
            }
            None => {
                registered = None;
                let waits = store.get(&server_id).is_some_and(|s| hub.waits_for_sign_in(s));
                *state.lock().unwrap() = if waits { RuleState::WaitingForSignIn } else { RuleState::Reconnecting };
                let since = *down_since.get_or_insert_with(Instant::now);
                if !waits && since.elapsed() >= wait {
                    // Not interactive: a question is never put to the user by itself.
                    let _ = hub.session_with(&store, &server_id, false).await;
                    down_since = Some(Instant::now());
                    wait = (wait * 2).min(RECONNECT_LONGEST);
                }
            }
        }
        tokio::time::sleep(WATCH_EVERY).await;
    }
}

/// Local and Dynamic: accepts connections here and carries each through the Device's session; a
/// connection that arrives while there is none (reconnecting) is closed.
async fn accept_loop(hub: Arc<RemoteHub>, server_id: String, rule: Forward, listener: TcpListener) {
    let mut carried = JoinSet::new();
    loop {
        tokio::select! {
            accepted = listener.accept() => {
                let Ok((tcp, peer)) = accepted else { continue };
                let (hub, server_id, rule) = (hub.clone(), server_id.clone(), rule.clone());
                carried.spawn(async move {
                    let Some(session) = hub.current_session(&server_id).await else { return };
                    match rule.kind {
                        ForwardKind::Local => carry(tcp, peer, &session, rule.dest_host.trim(), rule.dest_port).await,
                        _ => socks5_carry(tcp, peer, &session).await,
                    }
                });
            }
            // Finished connections are collected as they end.
            Some(_) = carried.join_next(), if !carried.is_empty() => {}
        }
    }
}

/// Opens `host:port` from the Server and carries `tcp` to it until either side closes.
async fn carry(mut tcp: TcpStream, peer: SocketAddr, session: &RemoteSession, host: &str, port: u16) {
    let Ok(channel) = session.handle.channel_open_direct_tcpip(host.to_string(), u32::from(port), peer.ip().to_string(), u32::from(peer.port())).await else { return };
    let mut stream = channel.into_stream();
    let _ = tokio::io::copy_bidirectional(&mut tcp, &mut stream).await;
}

/// A SOCKS5 client of a Dynamic rule: no authentication, CONNECT only.
async fn socks5_carry(mut tcp: TcpStream, peer: SocketAddr, session: &RemoteSession) {
    let Ok((host, port)) = socks5_accept(&mut tcp).await else { return };
    let Ok(channel) = session.handle.channel_open_direct_tcpip(host, u32::from(port), peer.ip().to_string(), u32::from(peer.port())).await else {
        let _ = tcp.write_all(&[5, 5, 0, 1, 0, 0, 0, 0, 0, 0]).await;
        return;
    };
    if tcp.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await.is_err() {
        return;
    }
    let mut stream = channel.into_stream();
    let _ = tokio::io::copy_bidirectional(&mut tcp, &mut stream).await;
}

/// The SOCKS5 server side up to the request: the greeting (no authentication) and a CONNECT; the
/// destination asked for. Anything else is answered with the matching refusal and an error.
async fn socks5_accept<S>(s: &mut S) -> Result<(String, u16), String>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let io = |e: std::io::Error| e.to_string();
    let mut head = [0u8; 2];
    s.read_exact(&mut head).await.map_err(io)?;
    if head[0] != 5 {
        return Err("not SOCKS5".into());
    }
    let mut methods = vec![0u8; head[1] as usize];
    s.read_exact(&mut methods).await.map_err(io)?;
    if !methods.contains(&0) {
        let _ = s.write_all(&[5, 0xFF]).await;
        return Err("no method without authentication".into());
    }
    s.write_all(&[5, 0]).await.map_err(io)?;
    let mut req = [0u8; 4];
    s.read_exact(&mut req).await.map_err(io)?;
    if req[1] != 1 {
        let _ = s.write_all(&[5, 7, 0, 1, 0, 0, 0, 0, 0, 0]).await;
        return Err("only CONNECT".into());
    }
    let host = match req[3] {
        1 => {
            let mut a = [0u8; 4];
            s.read_exact(&mut a).await.map_err(io)?;
            std::net::Ipv4Addr::from(a).to_string()
        }
        4 => {
            let mut a = [0u8; 16];
            s.read_exact(&mut a).await.map_err(io)?;
            std::net::Ipv6Addr::from(a).to_string()
        }
        3 => {
            let mut len = [0u8; 1];
            s.read_exact(&mut len).await.map_err(io)?;
            let mut name = vec![0u8; len[0] as usize];
            s.read_exact(&mut name).await.map_err(io)?;
            String::from_utf8_lossy(&name).into_owned()
        }
        _ => {
            let _ = s.write_all(&[5, 8, 0, 1, 0, 0, 0, 0, 0, 0]).await;
            return Err("address type".into());
        }
    };
    let mut port = [0u8; 2];
    s.read_exact(&mut port).await.map_err(io)?;
    Ok((host, u16::from_be_bytes(port)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote::server::{AuthMethod, Route, Server};
    use crate::remote::{KnownHosts, MemorySecrets};

    fn hub() -> Arc<RemoteHub> {
        let (hub, _requests) = RemoteHub::new(Arc::new(MemorySecrets::default()), Arc::new(Mutex::new(KnownHosts::default())));
        hub
    }

    fn local(port: u16) -> Forward {
        let mut f = Forward::new(ForwardKind::Local);
        f.id = "f1".into();
        f.bind_port = port;
        f.dest_host = "db.internal".into();
        f.dest_port = 5432;
        f
    }

    fn store_with(route: Route) -> (Arc<ServerStore>, String) {
        let mut store = ServerStore::default();
        let mut s = Server::new("web1", "10.0.0.9", "ops", AuthMethod::Agent { socket: Default::default(), preferred_key: None });
        s.route = route;
        let id = store.save(s).unwrap();
        (Arc::new(store), id)
    }

    #[test]
    fn a_port_in_use_keeps_the_rule_off_and_says_so() {
        let hub = hub();
        let manager = ForwardManager::new(hub.clone());
        let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = taken.local_addr().unwrap().port();
        let (store, id) = store_with(Route::Direct);
        let r = hub.handle().block_on(manager.switch_on(store, &id, local(port)));
        assert_eq!(r, Err(format!("Port {port} is in use")));
        assert!(!manager.holds(&id), "a rule that did not start holds nothing");
    }

    #[test]
    fn a_rule_holds_its_device_until_the_last_is_off_and_shows_reconnecting() {
        let hub = hub();
        let manager = ForwardManager::new(hub.clone());
        // A Proxy command that fails at once: the Device never connects, the rule waits for it.
        let (store, id) = store_with(Route::Command("false".into()));
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let mut second = local(free);
        second.id = "f2".into();
        second.bind_addr = "127.0.0.1".into();
        let other = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let mut first = local(other);
        first.id = "f1".into();
        hub.handle().block_on(async {
            manager.switch_on(store.clone(), &id, first).await.unwrap();
            manager.switch_on(store.clone(), &id, second).await.unwrap();
        });
        assert!(manager.holds(&id));
        assert_eq!(manager.on_rules(&id), ["f1", "f2"]);
        std::thread::sleep(Duration::from_millis(700));
        assert_eq!(manager.state(&id, "f1"), Some(RuleState::Reconnecting));
        hub.handle().block_on(manager.switch_off(&id, "f1"));
        assert!(manager.holds(&id), "one rule is still on");
        hub.handle().block_on(manager.switch_off(&id, "f2"));
        assert!(!manager.holds(&id), "the last rule off lets the Device go");
        assert_eq!(manager.state(&id, "f1"), None);
    }

    #[test]
    fn a_listener_is_closed_when_its_rule_is_switched_off() {
        let hub = hub();
        let manager = ForwardManager::new(hub.clone());
        let (store, id) = store_with(Route::Command("false".into()));
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        hub.handle().block_on(manager.switch_on(store.clone(), &id, local(port))).unwrap();
        assert!(std::net::TcpListener::bind(("127.0.0.1", port)).is_err(), "the rule listens");
        hub.handle().block_on(manager.switch_off(&id, "f1"));
        std::thread::sleep(Duration::from_millis(100));
        assert!(std::net::TcpListener::bind(("127.0.0.1", port)).is_ok(), "the port is free again");
    }

    #[tokio::test]
    async fn the_socks5_side_takes_a_connect_and_refuses_other_commands() {
        let (mut client, mut server) = tokio::io::duplex(1024);
        let accept = tokio::spawn(async move { socks5_accept(&mut server).await });
        client.write_all(&[5, 1, 0]).await.unwrap();
        let mut reply = [0u8; 2];
        client.read_exact(&mut reply).await.unwrap();
        assert_eq!(reply, [5, 0]);
        client.write_all(&[5, 1, 0, 3, 8]).await.unwrap();
        client.write_all(b"web1.lan").await.unwrap();
        client.write_all(&80u16.to_be_bytes()).await.unwrap();
        assert_eq!(accept.await.unwrap(), Ok(("web1.lan".to_string(), 80)));

        let (mut client, mut server) = tokio::io::duplex(1024);
        let accept = tokio::spawn(async move { socks5_accept(&mut server).await });
        client.write_all(&[5, 1, 0, 5, 3, 0, 1, 1, 1, 1, 1, 0, 80]).await.unwrap();
        let mut reply = [0u8; 12];
        client.read_exact(&mut reply[..2]).await.unwrap();
        client.read_exact(&mut reply[2..]).await.unwrap();
        assert_eq!(&reply[2..4], &[5, 7], "BIND is not supported");
        assert!(accept.await.unwrap().is_err());
    }
}
