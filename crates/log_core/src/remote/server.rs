//! Servers: where Remote Files live. Saved once for the whole app and shared
//! by every Project. A Server may go through another Server (a Jump Server),
//! up to four levels deep.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// How many Jump Servers a chain may hold.
pub(crate) const MAX_JUMPS: usize = 4;

/// How a Server is logged in to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuthMethod {
    /// A private key file (OpenSSH format); the passphrase, if any, is in
    /// the Keychain.
    Key { path: String },
    /// A password kept in the Keychain when the user asked to remember it.
    Password,
    /// Keys held by an ssh-agent; the app only asks the agent to sign.
    Agent {
        #[serde(default)]
        socket: AgentSocket,
        /// A `.pub` path or `SHA256:` fingerprint; when set, only that key
        /// is tried.
        #[serde(default)]
        preferred_key: Option<String>,
    },
    /// Only the questions the server asks (Sign-in Prompts).
    KeyboardInteractive,
}

/// Which ssh-agent socket an `Agent` sign-in talks to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentSocket {
    /// `SSH_AUTH_SOCK` of the app's process.
    #[default]
    System,
    OnePassword,
    /// macOS only.
    Secretive,
    /// Windows only: PuTTY's Pageant, reached through its window message.
    Pageant,
    Path(String),
}

/// The platform an agent socket is resolved for (a parameter so both
/// platforms' rules can be tested from either).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Os {
    Unix,
    Windows,
}

impl Os {
    const fn current() -> Os {
        if cfg!(windows) { Os::Windows } else { Os::Unix }
    }
}

/// Where an ssh-agent is reached. A distinct case for Pageant, so a user's
/// socket path can never be mistaken for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AgentTarget {
    Pageant,
    /// A Unix socket path or a Windows named pipe.
    Socket(String),
}

/// What `resolve` returns for Pageant: a name, not a path.
pub(crate) const PAGEANT: &str = "pageant";

impl AgentSocket {
    const ONE_PASSWORD: &'static str = "~/Library/Group Containers/2BUA8C4S2C.com.1password/t/agent.sock";
    const SECRETIVE: &'static str = "~/Library/Containers/com.maxgoedjen.Secretive.SecretAgent/Data/socket.ssh";
    /// The Windows OpenSSH agent's pipe, which 1Password also serves.
    const WINDOWS_PIPE: &'static str = r"\\.\pipe\openssh-ssh-agent";

    /// The socket path, `~` expanded; `None` when `System` and
    /// `SSH_AUTH_SOCK` is not set (on Windows `System` falls back to the
    /// OpenSSH pipe). Pageant gives `PAGEANT`.
    pub(crate) fn resolve(&self) -> Option<String> {
        self.resolve_on(Os::current(), std::env::var("SSH_AUTH_SOCK").ok())
    }

    fn resolve_on(&self, os: Os, ssh_auth_sock: Option<String>) -> Option<String> {
        match self {
            AgentSocket::System => ssh_auth_sock
                .filter(|s| !s.is_empty())
                .or_else(|| (os == Os::Windows).then(|| Self::WINDOWS_PIPE.to_string())),
            AgentSocket::OnePassword => Some(match os {
                Os::Windows => Self::WINDOWS_PIPE.to_string(),
                Os::Unix => expand_home(Self::ONE_PASSWORD),
            }),
            AgentSocket::Secretive => Some(expand_home(Self::SECRETIVE)),
            AgentSocket::Pageant => Some(PAGEANT.to_string()),
            AgentSocket::Path(p) => Some(expand_home(p)),
        }
    }

    /// What to connect to: Pageant, or a socket path / pipe name.
    pub(crate) fn target(&self) -> Option<AgentTarget> {
        self.target_on(Os::current(), std::env::var("SSH_AUTH_SOCK").ok())
    }

    fn target_on(&self, os: Os, ssh_auth_sock: Option<String>) -> Option<AgentTarget> {
        match self {
            AgentSocket::Pageant => Some(AgentTarget::Pageant),
            other => other.resolve_on(os, ssh_auth_sock).map(AgentTarget::Socket),
        }
    }

    /// Text for messages: the path, or `SSH_AUTH_SOCK` when it is unset.
    pub(crate) fn describe(&self) -> String {
        match self {
            AgentSocket::Pageant => "Pageant".into(),
            _ => self.resolve().unwrap_or_else(|| "$SSH_AUTH_SOCK".into()),
        }
    }

    /// The presets that make sense on a platform (whether they exist on this
    /// machine is a separate question).
    #[cfg(test)]
    fn candidate_presets(os: Os) -> Vec<AgentSocket> {
        match os {
            Os::Unix => vec![AgentSocket::System, AgentSocket::OnePassword, AgentSocket::Secretive],
            Os::Windows => vec![AgentSocket::System, AgentSocket::OnePassword, AgentSocket::Pageant],
        }
    }

    /// On Unix a preset is usable when its socket exists. On Windows the
    /// agents are named pipes (which `exists()` can report absent while the
    /// pipe is busy) or Pageant (a window, not probeable cheaply), so every
    /// candidate is offered and a failed connection says so.
    #[cfg(test)]
    fn available_presets_on(os: Os, ssh_auth_sock: Option<String>, exists: impl Fn(&str) -> bool) -> Vec<AgentSocket> {
        Self::candidate_presets(os)
            .into_iter()
            .filter(|preset| {
                os == Os::Windows || preset.resolve_on(os, ssh_auth_sock.clone()).is_some_and(|p| exists(&p))
            })
            .collect()
    }
}

/// `~` or `~/…` as the home directory.
pub(crate) fn expand_home(path: &str) -> String {
    let home = crate::fs_util::home_dir().map(|h| h.display().to_string()).unwrap_or_default();
    crate::local_path::expand_tilde(path, &home)
}

/// Where a Server came from, when not typed in by hand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Origin {
    /// Imported from this `Host` alias of `~/.ssh/config`.
    SshConfig { alias: String },
    /// Made by typing a Quick Connect string.
    QuickConnect,
}

/// How the first hop of a Server is reached (ADR-0045): one choice per Server.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Route {
    #[default]
    Direct,
    /// Through the Server with this id (kept in `jump_server_id` too, for one version).
    Jump(String),
    /// Through a SOCKS or HTTP CONNECT proxy.
    Proxy(ProxySpec),
    /// Through a command run on this computer whose stdin/stdout carry the SSH connection
    /// (OpenSSH's `ProxyCommand`; `%h %p %r %n %%`).
    Command(String),
}

/// What a Port Forward rule does (ADR-0045).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ForwardKind {
    /// A port here to a destination seen from the Server (`ssh -L`).
    Local,
    /// A port on the Server to a destination seen from here (`ssh -R`).
    Remote,
    /// A SOCKS5 server here (`ssh -D`).
    Dynamic,
}

impl ForwardKind {
    pub const ALL: [ForwardKind; 3] = [ForwardKind::Local, ForwardKind::Remote, ForwardKind::Dynamic];

    pub fn label(self) -> &'static str {
        match self {
            ForwardKind::Local => "Local",
            ForwardKind::Remote => "Remote",
            ForwardKind::Dynamic => "Dynamic",
        }
    }

    /// `L`, `R`, `D`: the letter a rule's summary starts with.
    pub fn letter(self) -> char {
        match self {
            ForwardKind::Local => 'L',
            ForwardKind::Remote => 'R',
            ForwardKind::Dynamic => 'D',
        }
    }

    /// The address a new rule of this kind listens on: loopback here; the server's own default
    /// (empty) for Remote.
    pub fn default_bind(self) -> &'static str {
        match self {
            ForwardKind::Local | ForwardKind::Dynamic => "127.0.0.1",
            ForwardKind::Remote => "",
        }
    }

    /// Whether the rule has a destination (Dynamic has none: the SOCKS client names it).
    pub fn has_destination(self) -> bool {
        self != ForwardKind::Dynamic
    }
}

/// One Port Forward rule of a Server. Whether it is on is not saved: all are off at app start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Forward {
    pub id: String,
    pub kind: ForwardKind,
    /// The address listened on; empty: loopback for Local and Dynamic, the server's default for Remote.
    #[serde(default)]
    pub bind_addr: String,
    pub bind_port: u16,
    #[serde(default)]
    pub dest_host: String,
    #[serde(default)]
    pub dest_port: u16,
    #[serde(default)]
    pub label: String,
}

impl Forward {
    pub fn new(kind: ForwardKind) -> Self {
        Forward { id: String::new(), kind, bind_addr: kind.default_bind().to_string(), bind_port: 0, dest_host: String::new(), dest_port: 0, label: String::new() }
    }

    /// The address actually listened on here (Local, Dynamic): loopback when none is written.
    pub fn listen_addr(&self) -> &str {
        if self.bind_addr.trim().is_empty() { "127.0.0.1" } else { self.bind_addr.trim() }
    }

    /// Whether it listens beyond this computer: anything but loopback, for a rule that listens here.
    pub fn is_exposed(&self) -> bool {
        if self.kind == ForwardKind::Remote {
            return false;
        }
        let a = self.listen_addr();
        !(a == "localhost" || a == "::1" || a.starts_with("127."))
    }

    /// `L 127.0.0.1:8080 → db.internal:5432`, `R :9000 → localhost:3000`, `D 127.0.0.1:1080`.
    pub fn summary(&self) -> String {
        let bind = match self.kind {
            ForwardKind::Remote => format!("{}:{}", self.bind_addr.trim(), self.bind_port),
            _ => format!("{}:{}", self.listen_addr(), self.bind_port),
        };
        match self.kind {
            ForwardKind::Dynamic => format!("{} {bind}", self.kind.letter()),
            _ => format!("{} {bind} → {}:{}", self.kind.letter(), self.dest_host.trim(), self.dest_port),
        }
    }

    /// Why this rule cannot be saved, in words, or `None`.
    pub fn problem(&self) -> Option<&'static str> {
        if self.bind_port == 0 {
            return Some("Listening port must be 1\u{2013}65535");
        }
        if self.kind.has_destination() {
            if self.dest_host.trim().is_empty() {
                return Some("Enter the destination host");
            }
            if self.dest_port == 0 {
                return Some("Destination port must be 1\u{2013}65535");
            }
        }
        None
    }
}

/// The kinds of proxy a Route can name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProxyKind {
    #[default]
    Socks5,
    Socks4,
    Http,
}

impl ProxyKind {
    pub fn label(self) -> &'static str {
        match self {
            ProxyKind::Socks5 => "SOCKS5",
            ProxyKind::Socks4 => "SOCKS4",
            ProxyKind::Http => "HTTP",
        }
    }

    /// The port a new proxy of this kind starts with: 1080 for SOCKS, 8080 for HTTP.
    pub fn default_port(self) -> u16 {
        match self {
            ProxyKind::Socks5 | ProxyKind::Socks4 => 1080,
            ProxyKind::Http => 8080,
        }
    }
}

/// A proxy's address and user; its password is asked, and kept in the Keychain only when the
/// Server remembers its secrets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProxySpec {
    pub kind: ProxyKind,
    pub host: String,
    pub port: u16,
    #[serde(default)]
    pub user: String,
}

impl ProxySpec {
    pub fn address(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Server {
    pub id: String,
    /// Name shown everywhere (`prod-web1`).
    pub name: String,
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    pub user: String,
    pub auth: AuthMethod,
    /// The Server this one is reached through.
    #[serde(default)]
    pub jump_server_id: Option<String>,
    /// How its first hop is reached; `Jump` and `jump_server_id` always agree (see `sync_route`).
    #[serde(default)]
    pub route: Route,
    /// Its Port Forward rules (all off at app start).
    #[serde(default)]
    pub forwards: Vec<Forward>,
    /// Whether the password or passphrase is kept in the Keychain.
    #[serde(default)]
    pub remember_secret: bool,
    /// Seconds between keepalives (`KEEPALIVE_SECS_RANGE`).
    #[serde(default = "default_keepalive_secs")]
    pub keepalive_interval_secs: u32,
    /// Unanswered keepalives before the connection counts as lost
    /// (`KEEPALIVE_MISSED_RANGE`).
    #[serde(default = "default_keepalive_missed")]
    pub keepalive_max_missed: u32,
    /// The Server Group it is listed under.
    #[serde(default)]
    pub(crate) group: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub origin: Option<Origin>,
    /// Set when the last connection needed Sign-in Prompts: such a Server is
    /// never reconnected by itself.
    #[serde(default)]
    pub needs_sign_in_prompt: bool,
}

/// Allowed keepalive intervals, in seconds.
pub const KEEPALIVE_SECS_RANGE: std::ops::RangeInclusive<u32> = 5..=300;
/// Allowed numbers of missed keepalives.
pub const KEEPALIVE_MISSED_RANGE: std::ops::RangeInclusive<u32> = 1..=10;

fn default_port() -> u16 {
    22
}

/// The keepalive a new Server starts with.
pub const DEFAULT_KEEPALIVE_SECS: u32 = 30;
pub const DEFAULT_KEEPALIVE_MISSED: u32 = 3;

fn default_keepalive_secs() -> u32 {
    DEFAULT_KEEPALIVE_SECS
}

fn default_keepalive_missed() -> u32 {
    DEFAULT_KEEPALIVE_MISSED
}

impl Server {
    pub fn new(name: &str, host: &str, user: &str, auth: AuthMethod) -> Self {
        Self {
            id: String::new(),
            name: name.to_string(),
            host: host.to_string(),
            port: 22,
            user: user.to_string(),
            auth,
            jump_server_id: None,
            route: Route::Direct,
            forwards: Vec::new(),
            remember_secret: false,
            keepalive_interval_secs: default_keepalive_secs(),
            keepalive_max_missed: default_keepalive_missed(),
            group: None,
            tags: Vec::new(),
            origin: None,
            needs_sign_in_prompt: false,
        }
    }

    /// Makes `route` and `jump_server_id` agree: a Jump Server set the old way (only
    /// `jump_server_id`) becomes `Route::Jump`; a Proxy or a Proxy command clears the jump.
    pub fn sync_route(&mut self) {
        match (&self.route, &self.jump_server_id) {
            (Route::Jump(id), _) => self.jump_server_id = Some(id.clone()),
            (Route::Direct, Some(id)) => self.route = Route::Jump(id.clone()),
            (Route::Direct, None) => {}
            (Route::Proxy(_) | Route::Command(_), _) => self.jump_server_id = None,
        }
    }

    /// Whether this Server's own first hop runs a Proxy command on this computer.
    pub fn runs_command(&self) -> bool {
        matches!(self.route, Route::Command(_))
    }

    /// Account name of the proxy's password in the Keychain.
    pub fn proxy_secret_account(&self) -> String {
        format!("{}:proxy", self.id)
    }

    /// Whether this sign-in uses a password or passphrase from the Keychain.
    pub(crate) fn has_secret(&self) -> bool {
        matches!(self.auth, AuthMethod::Password | AuthMethod::Key { .. })
    }

    /// `host:port`, the identity of a host key.
    pub fn address(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    /// Account name of the secret in the Keychain.
    pub fn secret_account(&self) -> String {
        match self.auth {
            AuthMethod::Password => format!("{}:password", self.id),
            AuthMethod::Key { .. } | AuthMethod::Agent { .. } | AuthMethod::KeyboardInteractive => {
                format!("{}:passphrase", self.id)
            }
        }
    }
}

/// Why a Server cannot be saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerError {
    BlankName,
    DuplicateName,
    BlankHost,
    BlankUser,
    KeepaliveInterval,
    KeepaliveMissed,
    BlankProxyHost,
    InvalidProxyPort,
    BlankProxyCommand,
    /// A Port Forward rule that cannot be saved, and why.
    Forward(&'static str),
    /// A `%x` of the Proxy command that is not a token.
    UnknownToken(String),
    UnknownJumpServer,
    JumpLoop,
    TooManyJumps,
    /// The typed port is not a number from 1 to 65535.
    InvalidPort,
    /// The Server is used by something and cannot be deleted; lists what.
    InUse(Vec<String>),
    NotFound,
}

impl ServerError {
    pub fn message(&self) -> String {
        match self {
            ServerError::BlankName => "Enter a name".into(),
            ServerError::DuplicateName => "A Server with this name already exists".into(),
            ServerError::BlankHost => "Enter an address".into(),
            ServerError::BlankUser => "Enter a user".into(),
            ServerError::KeepaliveInterval => {
                format!("Keepalive interval must be {} to {} seconds", KEEPALIVE_SECS_RANGE.start(), KEEPALIVE_SECS_RANGE.end())
            }
            ServerError::KeepaliveMissed => {
                format!("Missed keepalives must be {} to {}", KEEPALIVE_MISSED_RANGE.start(), KEEPALIVE_MISSED_RANGE.end())
            }
            ServerError::BlankProxyHost => "Enter the proxy's address".into(),
            ServerError::InvalidProxyPort => "Proxy port must be 1\u{2013}65535".into(),
            ServerError::BlankProxyCommand => "Enter a Proxy command".into(),
            ServerError::Forward(why) => (*why).to_string(),
            ServerError::UnknownToken(t) => format!("Unknown token {t}"),
            ServerError::UnknownJumpServer => "The Jump Server does not exist".into(),
            ServerError::JumpLoop => "The Jump Server chain loops back on itself".into(),
            ServerError::TooManyJumps => format!("A chain may have at most {MAX_JUMPS} Jump Servers"),
            ServerError::InUse(users) => format!("Used by: {}", users.join(", ")),
            ServerError::NotFound => "Server not found".into(),
            ServerError::InvalidPort => "Port must be 1\u{2013}65535".into(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerStore {
    pub servers: Vec<Server>,
    #[serde(default)]
    next_id: u64,
}

impl ServerStore {
    pub fn get(&self, id: &str) -> Option<&Server> {
        self.servers.iter().find(|s| s.id == id)
    }

    pub fn by_name(&self, name: &str) -> Option<&Server> {
        self.servers.iter().find(|s| s.name == name)
    }

    /// The Jump Servers of `id`, outermost first, then `id` itself last.
    /// `Err(JumpLoop)` when the chain loops.
    pub(crate) fn chain(&self, id: &str) -> Result<Vec<&Server>, ServerError> {
        let mut chain = Vec::new();
        let mut current = self.get(id).ok_or(ServerError::NotFound)?;
        loop {
            if chain.iter().any(|s: &&Server| s.id == current.id) {
                return Err(ServerError::JumpLoop);
            }
            chain.push(current);
            match &current.jump_server_id {
                Some(next) => current = self.get(next).ok_or(ServerError::UnknownJumpServer)?,
                None => break,
            }
        }
        chain.reverse();
        Ok(chain)
    }

    /// Check `server` as it would be saved, replacing `server.id` if it exists.
    fn validate(&self, server: &Server) -> Result<(), ServerError> {
        match self.validate_all(server).into_iter().next() {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    /// Every reason `server` cannot be saved, at most one per field, in
    /// form order.
    fn validate_all(&self, server: &Server) -> Vec<ServerError> {
        let mut errors = Vec::new();
        if server.name.trim().is_empty() {
            errors.push(ServerError::BlankName);
        } else if self.servers.iter().any(|s| s.name == server.name && s.id != server.id) {
            errors.push(ServerError::DuplicateName);
        }
        if server.host.trim().is_empty() {
            errors.push(ServerError::BlankHost);
        }
        if server.user.trim().is_empty() {
            errors.push(ServerError::BlankUser);
        }
        if !KEEPALIVE_SECS_RANGE.contains(&server.keepalive_interval_secs) {
            errors.push(ServerError::KeepaliveInterval);
        }
        if !KEEPALIVE_MISSED_RANGE.contains(&server.keepalive_max_missed) {
            errors.push(ServerError::KeepaliveMissed);
        }
        match &server.route {
            Route::Proxy(p) if p.host.trim().is_empty() => errors.push(ServerError::BlankProxyHost),
            Route::Proxy(p) if p.port == 0 => errors.push(ServerError::InvalidProxyPort),
            Route::Command(c) if c.trim().is_empty() => errors.push(ServerError::BlankProxyCommand),
            Route::Command(c) => {
                if let Err(token) = super::proxy_command::check_tokens(c) {
                    errors.push(ServerError::UnknownToken(token));
                }
            }
            _ => {}
        }
        if let Some(why) = server.forwards.iter().find_map(Forward::problem) {
            errors.push(ServerError::Forward(why));
        }
        if let Err(e) = self.validate_chain(server) {
            errors.push(e);
        }
        errors
    }

    /// The Jump Server chain of `server` as it would be after saving, and
    /// of the Servers that go through it.
    fn validate_chain(&self, server: &Server) -> Result<(), ServerError> {
        // Walk the chain as it would be after saving.
        let mut seen = vec![server.id.as_str()];
        let mut depth = 0;
        let mut next = server.jump_server_id.as_deref();
        while let Some(id) = next {
            if seen.contains(&id) {
                return Err(ServerError::JumpLoop);
            }
            seen.push(id);
            depth += 1;
            if depth > MAX_JUMPS {
                return Err(ServerError::TooManyJumps);
            }
            let jump = self.get(id).ok_or(ServerError::UnknownJumpServer)?;
            next = jump.jump_server_id.as_deref();
        }
        // Servers that go through this one also grow longer by its chain.
        let own_depth = depth;
        for other in &self.servers {
            if other.id == server.id {
                continue;
            }
            // Depth of `other` through the modified `server`.
            let mut hops = 0;
            let mut cur = other.jump_server_id.as_deref();
            let mut guard = 0;
            while let Some(id) = cur {
                hops += 1;
                if id == server.id {
                    hops += own_depth;
                    if hops > MAX_JUMPS {
                        return Err(ServerError::TooManyJumps);
                    }
                    break;
                }
                cur = self.get(id).and_then(|s| s.jump_server_id.as_deref());
                guard += 1;
                if guard > 64 {
                    break;
                }
            }
        }
        Ok(())
    }

    /// Add or replace (same `id`) a Server. A new one gets an id.
    pub fn save(&mut self, mut server: Server) -> Result<String, ServerError> {
        server.sync_route();
        if server.id.is_empty() {
            self.next_id += 1;
            server.id = format!("srv-{}", self.next_id);
        } else if self.get(&server.id).is_none() {
            return Err(ServerError::NotFound);
        }
        self.validate(&server)?;
        let id = server.id.clone();
        match self.servers.iter_mut().find(|s| s.id == id) {
            Some(slot) => *slot = server,
            None => self.servers.push(server),
        }
        Ok(id)
    }

    /// Delete a Server unless another Server goes through it or `used_by`
    /// (what else uses it, supplied by the caller) is not empty.
    pub fn delete(&mut self, id: &str, used_by: Vec<String>) -> Result<Server, ServerError> {
        let mut users = used_by;
        for s in &self.servers {
            if s.jump_server_id.as_deref() == Some(id) {
                users.push(format!("Jump Server of {}", s.name));
            }
        }
        if !users.is_empty() {
            return Err(ServerError::InUse(users));
        }
        let pos = self.servers.iter().position(|s| s.id == id).ok_or(ServerError::NotFound)?;
        Ok(self.servers.remove(pos))
    }

    pub fn load(path: &Path) -> Self {
        let mut store: Self = crate::fail::read_json(path, "servers");
        for s in &mut store.servers {
            s.sync_route();
        }
        store
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        self.back_up_before_new_sign_in(path);
        self.back_up_before_new_route(path);
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        crate::fs_util::write_atomic(path, json.as_bytes())
    }

    /// The first time a Server with a Proxy or a Proxy command is about to be written, keep the
    /// file as the previous version could read it (`servers.v2.json`). Never overwrites a backup.
    fn back_up_before_new_route(&self, path: &Path) {
        if !self.servers.iter().any(|s| matches!(s.route, Route::Proxy(_) | Route::Command(_)) || !s.forwards.is_empty()) {
            return;
        }
        let backup = path.with_file_name("servers.v2.json");
        if backup.exists() {
            return;
        }
        let Ok(old) = std::fs::read_to_string(path) else { return };
        // Already written by this version (a Proxy, a Proxy command or a non-empty list of rules).
        if old.contains("\"Proxy\"") || old.contains("\"Command\"") || old.contains("\"forwards\": [\n") {
            return;
        }
        let _ = std::fs::write(backup, old);
    }

    /// The first time a Server using Agent or keyboard-interactive is about
    /// to be written, keep the file as the previous version could read it
    /// (`servers.v1.json`, next to it) so removing this feature can restore
    /// it. Never overwrites an existing backup.
    fn back_up_before_new_sign_in(&self, path: &Path) {
        let uses_new = self
            .servers
            .iter()
            .any(|s| matches!(s.auth, AuthMethod::Agent { .. } | AuthMethod::KeyboardInteractive));
        if !uses_new {
            return;
        }
        let backup = path.with_file_name("servers.v1.json");
        if backup.exists() {
            return;
        }
        let Ok(old) = std::fs::read_to_string(path) else { return };
        if old.contains("\"Agent\"") || old.contains("KeyboardInteractive") {
            return;
        }
        let _ = std::fs::write(backup, old);
    }
}

#[cfg(test)]
mod route_tests {
    use super::*;

    fn agent() -> AuthMethod {
        AuthMethod::Agent { socket: Default::default(), preferred_key: None }
    }

    #[test]
    fn a_jump_server_set_the_old_way_becomes_the_route_and_back() {
        let mut store = ServerStore::default();
        let bastion = store.save(Server::new("bastion", "b", "ops", agent())).unwrap();
        let mut db = Server::new("db", "d", "ops", agent());
        db.jump_server_id = Some(bastion.clone());
        let id = store.save(db).unwrap();
        assert_eq!(store.get(&id).unwrap().route, Route::Jump(bastion.clone()));
        // A Proxy chosen instead clears the jump.
        let mut db = store.get(&id).unwrap().clone();
        db.route = Route::Proxy(ProxySpec { kind: ProxyKind::Socks5, host: "p".into(), port: 1080, user: String::new() });
        store.save(db).unwrap();
        assert_eq!(store.get(&id).unwrap().jump_server_id, None);
        // A Route::Jump alone writes jump_server_id too, for one version.
        let mut db = store.get(&id).unwrap().clone();
        db.route = Route::Jump(bastion.clone());
        store.save(db).unwrap();
        assert_eq!(store.get(&id).unwrap().jump_server_id, Some(bastion));
    }

    #[test]
    fn a_route_is_checked_when_saved() {
        let mut store = ServerStore::default();
        let mut s = Server::new("db", "d", "ops", agent());
        s.route = Route::Command("nc %h %x".into());
        assert_eq!(store.save(s.clone()), Err(ServerError::UnknownToken("%x".into())));
        assert_eq!(ServerError::UnknownToken("%x".into()).message(), "Unknown token %x");
        s.route = Route::Command("  ".into());
        assert_eq!(store.save(s.clone()), Err(ServerError::BlankProxyCommand));
        s.route = Route::Proxy(ProxySpec { kind: ProxyKind::Http, host: " ".into(), port: 8080, user: String::new() });
        assert_eq!(store.save(s.clone()), Err(ServerError::BlankProxyHost));
        s.route = Route::Proxy(ProxySpec { kind: ProxyKind::Http, host: "p".into(), port: 0, user: String::new() });
        assert_eq!(store.save(s.clone()), Err(ServerError::InvalidProxyPort));
        s.route = Route::Command("ssh -W %h:%p gw".into());
        assert!(store.save(s).is_ok());
    }

    #[test]
    fn the_file_is_kept_as_v2_before_the_first_new_route_is_written() {
        let dir = std::env::temp_dir().join(format!("log_core_servers_v2_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("servers.json");
        let mut store = ServerStore::default();
        store.save(Server::new("a", "a", "u", agent())).unwrap();
        store.save_to(&path).unwrap();
        assert!(!dir.join("servers.v2.json").exists(), "nothing new yet");
        let before = std::fs::read_to_string(&path).unwrap();
        let mut b = Server::new("b", "b", "u", agent());
        b.route = Route::Command("nc %h %p".into());
        store.save(b).unwrap();
        store.save_to(&path).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("servers.v2.json")).unwrap(), before);
        let loaded = ServerStore::load(&path);
        assert_eq!(loaded.by_name("b").unwrap().route, Route::Command("nc %h %p".into()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn forward_rules_are_checked_and_summarised() {
        let mut store = ServerStore::default();
        let mut s = Server::new("db", "d", "ops", agent());
        let mut local = Forward::new(ForwardKind::Local);
        local.bind_port = 8080;
        s.forwards = vec![local.clone()];
        assert_eq!(store.save(s.clone()), Err(ServerError::Forward("Enter the destination host")));
        local.dest_host = "db.internal".into();
        local.dest_port = 5432;
        assert_eq!(local.summary(), "L 127.0.0.1:8080 \u{2192} db.internal:5432");
        assert!(!local.is_exposed());
        local.bind_addr = "0.0.0.0".into();
        assert!(local.is_exposed());
        let mut remote = Forward::new(ForwardKind::Remote);
        remote.bind_port = 9000;
        remote.dest_host = "localhost".into();
        remote.dest_port = 3000;
        assert_eq!(remote.summary(), "R :9000 \u{2192} localhost:3000");
        let mut dynamic = Forward::new(ForwardKind::Dynamic);
        assert_eq!(dynamic.problem(), Some("Listening port must be 1\u{2013}65535"));
        dynamic.bind_port = 1080;
        assert_eq!(dynamic.summary(), "D 127.0.0.1:1080");
        assert_eq!(dynamic.problem(), None, "Dynamic has no destination");
        s.forwards = vec![local, remote, dynamic];
        assert!(store.save(s).is_ok());
    }

    #[test]
    fn a_server_saved_before_routes_reads_as_direct() {
        let json = r#"{"servers":[{"id":"srv-1","name":"a","host":"h","port":22,"user":"u","auth":"Password"}],"next_id":1}"#;
        let store: ServerStore = serde_json::from_str(json).unwrap();
        assert_eq!(store.servers[0].route, Route::Direct);
    }
}

#[cfg(test)]
mod agent_socket_tests {
    use super::*;

    const PIPE: &str = r"\\.\pipe\openssh-ssh-agent";

    #[test]
    fn windows_system_agent_is_the_openssh_pipe_without_ssh_auth_sock() {
        assert_eq!(AgentSocket::System.resolve_on(Os::Windows, None).as_deref(), Some(PIPE));
        assert_eq!(AgentSocket::System.resolve_on(Os::Windows, Some(String::new())).as_deref(), Some(PIPE));
    }

    #[test]
    fn ssh_auth_sock_still_wins_on_windows() {
        assert_eq!(AgentSocket::System.resolve_on(Os::Windows, Some(r"\\.\pipe\other".into())).as_deref(), Some(r"\\.\pipe\other"));
    }

    #[test]
    fn unix_system_agent_without_ssh_auth_sock_is_unresolved() {
        assert_eq!(AgentSocket::System.resolve_on(Os::Unix, None), None);
    }

    #[test]
    fn windows_one_password_is_the_openssh_pipe() {
        assert_eq!(AgentSocket::OnePassword.resolve_on(Os::Windows, None).as_deref(), Some(PIPE));
    }

    #[test]
    fn pageant_resolves_to_a_name_not_a_path() {
        assert_eq!(AgentSocket::Pageant.resolve_on(Os::Windows, None).as_deref(), Some("pageant"));
        assert_eq!(AgentSocket::Pageant.describe(), "Pageant");
    }

    #[test]
    fn windows_offers_pageant_and_not_secretive() {
        let presets = AgentSocket::candidate_presets(Os::Windows);
        assert!(presets.contains(&AgentSocket::Pageant));
        assert!(!presets.contains(&AgentSocket::Secretive));
    }

    #[test]
    fn unix_offers_secretive_and_not_pageant() {
        let presets = AgentSocket::candidate_presets(Os::Unix);
        assert!(presets.contains(&AgentSocket::Secretive));
        assert!(!presets.contains(&AgentSocket::Pageant));
    }

    #[test]
    fn windows_offers_every_preset_without_probing_the_filesystem() {
        let presets = AgentSocket::available_presets_on(Os::Windows, None, |_| false);
        assert_eq!(presets, AgentSocket::candidate_presets(Os::Windows));
        assert!(presets.contains(&AgentSocket::OnePassword));
    }

    #[test]
    fn unix_keeps_only_presets_whose_socket_exists() {
        let presets = AgentSocket::available_presets_on(Os::Unix, Some("/run/agent".into()), |p| p == "/run/agent");
        assert_eq!(presets, vec![AgentSocket::System]);
    }

    #[test]
    fn pageant_is_a_target_of_its_own_and_a_path_named_pageant_is_not_it() {
        assert_eq!(AgentSocket::Pageant.target_on(Os::Windows, None), Some(AgentTarget::Pageant));
        assert_eq!(
            AgentSocket::Path("pageant".into()).target_on(Os::Windows, None),
            Some(AgentTarget::Socket("pageant".into()))
        );
    }

    #[test]
    fn home_joins_with_one_separator_style() {
        use crate::local_path::join_like;
        assert_eq!(join_like(r"C:\Users\me", ".ssh/id"), r"C:\Users\me\.ssh\id");
        assert_eq!(join_like("/home/me", ".ssh/id"), "/home/me/.ssh/id");
    }

    #[test]
    fn an_explicit_pipe_path_is_kept() {
        let socket = AgentSocket::Path(r"\\.\pipe\my-agent".into());
        assert_eq!(socket.resolve_on(Os::Windows, None).as_deref(), Some(r"\\.\pipe\my-agent"));
    }
}
