//! Every saved Device: `servers.json` and `devices.json`.

use super::*;
use crate::files::picker::config_dir;
use crate::remote::server::{AuthMethod, Origin, Server, ServerStore};
use crate::remote::ssh_config::{self, Env, RealFs};
use std::path::PathBuf;


/// What the form says when a Device cannot be saved: the line, and the id of the form field it is
/// about (outlined in the error color), when there is one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invalid {
    pub field: Option<&'static str>,
    pub message: String,
}

/// Writes into `d` how the Server `s` is reached and signed in to.
pub(crate) fn reach_from(d: &mut Device, s: &Server, servers: &ServerStore) {
    d.host = s.host.clone();
    d.user = s.user.clone();
    d.port = s.port;
    (d.sign_in, d.key_path, d.asks) = match &s.auth {
        AuthMethod::Key { path } => (SignIn::Key, path.clone(), s.needs_sign_in_prompt),
        AuthMethod::Password => (SignIn::Password, String::new(), s.needs_sign_in_prompt),
        AuthMethod::Agent { .. } => (SignIn::Agent, String::new(), s.needs_sign_in_prompt),
        AuthMethod::KeyboardInteractive => (SignIn::Password, String::new(), true),
    };
    if let AuthMethod::Agent { socket, preferred_key } = &s.auth {
        d.agent = socket.clone();
        d.preferred_key = preferred_key.clone().unwrap_or_default();
    }
    d.keepalive_secs = s.keepalive_interval_secs;
    d.keepalive_missed = s.keepalive_max_missed;
    d.jump = s.jump_server_id.as_ref().and_then(|id| servers.get(id)).map(|j| j.name.clone());
    (d.proxy, d.command) = match &s.route {
        crate::remote::server::Route::Proxy(p) => (Some(p.clone()), None),
        crate::remote::server::Route::Command(c) => (None, Some(c.clone())),
        _ => (None, None),
    };
}

impl Invalid {
    fn at(field: &'static str, message: impl Into<String>) -> Self {
        Invalid { field: Some(field), message: message.into() }
    }
}

/// Said for a Port that is not digits only, or not from 1 to 65535.
pub const PORT_MESSAGE: &str = "Port is a number from 1 to 65535";

/// Said for an SSH Device with no host.
pub const HOST_MESSAGE: &str = "Enter a host";

/// The most paths a Device's Path History keeps.
pub const PATH_HISTORY_MAX: usize = 20;

/// Every saved Device: the Servers of `servers.json` and the rest of `devices.json`.
pub struct Store {
    pub servers: ServerStore,
    pub extras: Vec<Extra>,
}

/// `base`, or `base 2`, `base 3`… the first that is not `taken`.
pub fn free_name_by(base: &str, taken: impl Fn(&str) -> bool) -> String {
    free_name_sep(base, " ", taken)
}

/// `base`, or `base{sep}2`, `base{sep}3`… the first that is not `taken`.
pub fn free_name_sep(base: &str, sep: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(base) {
        return base.to_string();
    }
    (2..).map(|i| format!("{base}{sep}{i}")).find(|n| !taken(n.as_str())).unwrap()
}

fn servers_file() -> PathBuf {
    config_dir().join("servers.json")
}

fn extras_file() -> PathBuf {
    config_dir().join("devices.json")
}

/// The user an SSH Device signs in as: `user`, or when it is empty the login name of this
/// computer, as OpenSSH does.
pub(super) fn user_or_login(user: &str) -> String {
    let user = user.trim();
    if !user.is_empty() {
        return user.to_string();
    }
    crate::fs_util::user_name().unwrap_or_default().trim().to_string()
}

impl Store {
    pub fn load() -> Self {
        let extras = crate::fail::read_json(&extras_file(), "devices");
        Store { servers: ServerStore::load(&servers_file()), extras }
    }

    pub fn save(&self) -> Result<(), String> {
        if let Err(e) = std::fs::create_dir_all(config_dir()) {
            log::warn!("save devices failed: config folder could not be made ({}): {}", config_dir().display(), crate::fail::describe(&e));
        }
        self.servers.save_to(&servers_file()).map_err(|e| {
            log::warn!("save devices failed: servers.json ({}): {}", servers_file().display(), crate::fail::describe(&e));
            e.to_string()
        })?;
        self.save_extras()
    }

    /// `devices.json` alone.
    fn save_extras(&self) -> Result<(), String> {
        if let Err(e) = std::fs::create_dir_all(config_dir()) {
            log::warn!("save devices failed: config folder could not be made ({}): {}", config_dir().display(), crate::fail::describe(&e));
        }
        let text = serde_json::to_string_pretty(&self.extras).map_err(|e| e.to_string())?;
        crate::fs_util::write_atomic(&extras_file(), text.as_bytes()).map_err(|e| {
            log::warn!("save devices failed: devices.json ({}): {}", extras_file().display(), crate::fail::describe(&e));
            e.to_string()
        })
    }

    /// Every Device, sorted by name.
    pub fn devices(&self) -> Vec<Device> {
        let mut out = Vec::new();
        for s in &self.servers.servers {
            let mut d = Device::new(&s.name, Kind::Ssh);
            d.server_id = Some(s.id.clone());
            reach_from(&mut d, s, &self.servers);
            d.forwards = s.forwards.clone();
            d.tags = s.tags.clone();
            d.imported = match &s.origin {
                Some(Origin::SshConfig { alias }) => Some(alias.clone()),
                _ => None,
            };
            d.jump_for = self.servers.servers.iter().filter(|o| o.jump_server_id.as_deref() == Some(s.id.as_str())).count();
            if let Some(e) = self.extras.iter().find(|e| e.name == s.name && e.kind == Kind::Ssh) {
                d.default_logs = e.default_logs.clone();
                d.agents = e.agents;
                d.variables = e.variables.clone();
            }
            out.push(d);
        }
        for e in self.extras.iter().filter(|e| e.kind != Kind::Ssh) {
            let mut d = Device::new(&e.name, e.kind);
            d.host = e.host.clone();
            d.user = e.user.clone();
            if e.port != 0 {
                d.port = e.port;
            }
            d.tags = e.tags.clone();
            d.default_logs = e.default_logs.clone();
            d.adb_serial = e.adb_serial.clone();
            d.serial_port = e.serial_port.clone();
            if e.baud != 0 {
                d.baud = e.baud;
            }
            d.log_command = e.log_command.clone();
            d.browser_path = e.browser_path.clone();
            d.agents = e.agents;
            d.variables = e.variables.clone();
            d.logcat_buffers = e.logcat_buffers.clone();
            d.logcat_advanced = e.logcat_advanced.clone();
            d.adb_server = e.adb_server.clone();
            d.adb_any = e.adb_any;
            out.push(d);
        }
        out.sort_by_key(|d| d.name.to_lowercase());
        out
    }

    fn taken(&self, name: &str) -> bool {
        self.servers.by_name(name).is_some() || self.extras.iter().any(|e| e.name == name && e.kind != Kind::Ssh)
    }

    /// `base`, or `base 2`, `base 3`… when a Device has that name.
    pub fn free_name(&self, base: &str) -> String {
        free_name_by(base, |n| self.taken(n))
    }

    /// The name an Add takes for `d` when its Name is empty: what [`Device::default_name`] says,
    /// made free (`10.0.0.5 2`…); empty when `d` has nothing to name it by yet.
    pub fn default_name(&self, d: &Device) -> String {
        let base = d.default_name();
        if base.is_empty() { base } else { self.free_name(&base) }
    }

    /// Whether `d` (found by `old_name`) can be saved: a name not taken and not blank, and what
    /// [`Store::validate_reach`] asks. The form asks this before it saves, to outline the field;
    /// `put_from` asks it again, so no other way in saves what the form would not.
    pub fn validate(&self, old_name: &str, d: &Device) -> Result<(), Invalid> {
        self.problems(old_name, d).into_iter().next().map_or(Ok(()), Err)
    }

    /// Everything [`Store::validate`] refuses, one entry per field; the first is what it says.
    pub fn problems(&self, old_name: &str, d: &Device) -> Vec<Invalid> {
        let mut out = Vec::new();
        if d.name != old_name && self.taken(&d.name) {
            out.push(Invalid::at("set-name", format!("A Device is already called {}", d.name)));
        }
        out.extend(Self::reach_problems(d));
        if d.name.trim().is_empty() {
            out.push(Invalid::at("set-name", "A Device needs a name"));
        }
        out
    }

    /// Whether `d` says where to reach it, by its Connection Type: SSH, a host and a user; ADB, a
    /// serial or an address; and a Port from 1 to 65535 for every type that has one (ADB: only over
    /// Wi-Fi, with an address). A Test asks this alone: a Device with no name can be tested. An ADB
    /// Device with neither is reported at the serial field; the form shows the Address instead when
    /// it is entered over Wi-Fi.
    pub fn validate_reach(d: &Device) -> Result<(), Invalid> {
        Self::reach_problems(d).into_iter().next().map_or(Ok(()), Err)
    }

    /// The key file the SSH Device `d` signs in with is not there. Only the form asks it: a
    /// Device from elsewhere (the MCP commands, an import) is saved as it is. A path with a
    /// `%` token of `~/.ssh/config` is not looked for.
    pub fn missing_key(d: &Device) -> Option<Invalid> {
        let path = d.key_path.trim();
        if d.kind != Kind::Ssh || d.sign_in != SignIn::Key || path.is_empty() || path.contains('%') {
            return None;
        }
        (!std::path::Path::new(&crate::remote::server::expand_home(path)).exists()).then(|| Invalid::at("set-key", format!("No key at {path}")))
    }

    /// Everything [`Store::validate_reach`] refuses; the first is what it says.
    pub fn reach_problems(d: &Device) -> Vec<Invalid> {
        let mut out = Vec::new();
        if d.kind == Kind::Ssh {
            if d.host.trim().is_empty() {
                out.push(Invalid::at("set-host", HOST_MESSAGE));
            }
            // An empty User stands for the login name ([`user_or_login`]).
            if user_or_login(&d.user).is_empty() {
                out.push(Invalid::at("set-user", "Enter a user"));
            }
        }
        if d.kind == Kind::Ssh {
            if d.sign_in == SignIn::Agent && matches!(&d.agent, crate::remote::server::AgentSocket::Path(p) if p.trim().is_empty()) {
                out.push(Invalid::at("set-agent-socket", "Enter the path of the agent's socket"));
            }
            if d.jump.as_deref() == Some("") {
                out.push(Invalid::at("set-route-menu", "Choose a Jump Server"));
            }
            if let Some(p) = &d.proxy {
                if p.host.trim().is_empty() {
                    out.push(Invalid::at("set-proxy-host", "Enter the proxy's address"));
                }
                if p.port == 0 {
                    out.push(Invalid::at("set-proxy-port", PORT_MESSAGE));
                }
            }
            if let Some(c) = &d.command {
                if c.trim().is_empty() {
                    out.push(Invalid::at("set-proxy-command", "Enter a Proxy command"));
                }
                if let Err(token) = crate::remote::proxy_command::check_tokens(c) {
                    out.push(Invalid::at("set-proxy-command", format!("Unknown token {token}")));
                }
            }
            if let Some(f) = d.forwards.iter().find(|f| f.problem().is_some()) {
                out.push(Invalid::at("set-forwards", format!("{}: {}", f.summary(), f.problem().unwrap_or_default())));
            }
            if !crate::remote::server::KEEPALIVE_SECS_RANGE.contains(&d.keepalive_secs) {
                out.push(Invalid::at("set-keepalive", KEEPALIVE_SECS_MESSAGE));
            }
            if !crate::remote::server::KEEPALIVE_MISSED_RANGE.contains(&d.keepalive_missed) {
                out.push(Invalid::at("set-keepalive-missed", KEEPALIVE_MISSED_MESSAGE));
            }
        }
        if d.kind == Kind::Adb && d.adb_any.is_none() && d.adb_serial.trim().is_empty() && d.host.trim().is_empty() {
            out.push(Invalid::at("set-adb-serial", "Enter a serial (USB) or an address (Wi-Fi)"));
        }
        if d.kind == Kind::Adb {
            match &d.adb_server {
                AdbHost::Local => {}
                AdbHost::Ssh { device } if device.trim().is_empty() => out.push(Invalid::at("set-adb-server-ssh", "Pick the SSH Device the adb server is on")),
                AdbHost::Ssh { .. } => {}
                AdbHost::Address { host, .. } if host.trim().is_empty() => out.push(Invalid::at("set-adb-host", "Enter the address of the adb server")),
                AdbHost::Address { port: 0, .. } => out.push(Invalid::at("set-adb-port", PORT_MESSAGE)),
                AdbHost::Address { .. } => {}
            }
        }
        // An ADB Device over USB (a serial, no address) has no port to ask for.
        let has_port = match d.kind {
            Kind::Ssh | Kind::Telnet | Kind::Browser => true,
            Kind::Adb => !d.host.trim().is_empty(),
            Kind::Serial => false,
        };
        if has_port && d.port == 0 {
            out.push(Invalid::at("set-port", PORT_MESSAGE));
        }
        out
    }

    /// Writes `d` (found by `old_name`), as Device Settings saves it.
    pub fn put(&mut self, old_name: &str, d: &Device) -> Result<(), String> {
        self.put_from(old_name, d, None)
    }

    /// [`Store::put`] for a Device not saved yet that is a copy of `from` (the Add Device dialog
    /// opened by Duplicate): as a new Device, with the Server settings the form does not show
    /// (keepalive…) taken from `from`'s. Its Server is its own: a new id, not imported, and no
    /// password or passphrase remembered (the Keychain keeps those by the original's id).
    pub fn put_from(&mut self, old_name: &str, d: &Device, from: Option<&str>) -> Result<(), String> {
        self.validate(old_name, d).map_err(|e| e.message)?;
        let mut d = d.clone();
        if d.kind == Kind::Ssh {
            d.user = user_or_login(&d.user);
        }
        let d = &d;
        // A Device whose kind changed moves between the two files.
        let old_server = self.servers.by_name(old_name).cloned();
        // Saving or renaming keeps the Path History; a new Device has none.
        let path_history = self.extras.iter().find(|e| e.name == old_name).map(|e| e.path_history.clone()).unwrap_or_default();
        self.extras.retain(|e| e.name != old_name);
        if d.kind == Kind::Ssh {
            let copied = from.and_then(|f| self.servers.by_name(f)).cloned().map(|mut c| {
                c.id = String::new();
                c.origin = None;
                c.remember_secret = false;
                c
            });
            let mut s = old_server.clone().or(copied).unwrap_or_else(|| Server::new(&d.name, &d.host, &d.user, d.auth()));
            d.apply_to(&mut s);
            if let Some(alias) = &d.imported {
                s.origin = Some(Origin::SshConfig { alias: alias.clone() });
            }
            // One Route: the Jump Server's id is kept in both places for one version (`sync_route`).
            s.route = d.own_route();
            s.jump_server_id = match s.route {
                crate::remote::server::Route::Direct => d.jump.as_ref().and_then(|j| self.servers.by_name(j)).map(|j| j.id.clone()),
                _ => None,
            };
            if let Some(id) = &s.jump_server_id {
                s.route = crate::remote::server::Route::Jump(id.clone());
            }
            self.servers.save(s).map_err(|e| e.message())?;
            self.extras.push(Extra { name: d.name.clone(), kind: Kind::Ssh, default_logs: d.default_logs.clone(), agents: d.agents, variables: d.variables.clone(), path_history, ..Extra::default() });
        } else {
            if let Some(s) = old_server {
                self.servers.delete(&s.id, Vec::new()).map_err(|e| e.message())?;
            }
            self.extras.push(Extra {
                name: d.name.clone(),
                kind: d.kind,
                host: d.host.clone(),
                user: d.user.clone(),
                port: d.port,
                tags: d.tags.clone(),
                default_logs: d.default_logs.clone(),
                adb_serial: d.adb_serial.clone(),
                serial_port: d.serial_port.clone(),
                baud: d.baud,
                log_command: d.log_command.clone(),
                browser_path: d.browser_path.clone(),
                agents: d.agents,
                variables: d.variables.clone(),
                logcat_buffers: d.logcat_buffers.clone(),
                logcat_advanced: d.logcat_advanced.clone(),
                adb_server: if d.kind == Kind::Adb { d.adb_server.clone() } else { AdbHost::Local },
                adb_any: if d.kind == Kind::Adb { d.adb_any } else { None },
                path_history,
            });
        }
        if old_name != d.name && !old_name.is_empty() {
            // Renaming an SSH Device: the ADB Devices that go through it follow it.
            for e in &mut self.extras {
                if matches!(&e.adb_server, AdbHost::Ssh { device } if device == old_name) {
                    e.adb_server = AdbHost::Ssh { device: d.name.clone() };
                }
            }
        }
        self.save()
    }

    /// Duplicate: a new Device with everything `name` has (Connection Type,
    /// address, user, sign-in, Jump Server, Default Logs, Device Variables,
    /// tags…) under the name `<name> copy` (`<name> copy 2`… when taken); the
    /// name made. Not
    /// copied: where it was imported from (the copy is the user's own), and
    /// a password or passphrase kept in the Keychain (kept by the Server's
    /// id, which the copy does not share), and "Agents may use this Device"
    /// (the user marks each Device for agents on its own).
    pub fn duplicate(&mut self, name: &str) -> Result<String, String> {
        let new = self.free_name(&format!("{name} copy"));
        if let Some(s) = self.servers.by_name(name).cloned() {
            let mut c = s;
            c.id = String::new();
            c.name = new.clone();
            c.origin = None;
            c.remember_secret = false;
            self.servers.save(c).map_err(|e| e.message())?;
            let old = self.extras.iter().find(|e| e.name == name && e.kind == Kind::Ssh).cloned().unwrap_or_default();
            self.extras.push(Extra { name: new.clone(), kind: Kind::Ssh, default_logs: old.default_logs, variables: old.variables, ..Extra::default() });
        } else {
            let mut e = self.extras.iter().find(|e| e.name == name && e.kind != Kind::Ssh).cloned().ok_or_else(|| format!("No Device called {name}"))?;
            e.name = new.clone();
            e.agents = false;
            e.path_history.clear();
            self.extras.push(e);
        }
        self.save()?;
        Ok(new)
    }

    /// The Device Duplicate offers in the Add Device dialog: everything `name` has under the name
    /// `<name> copy` (`<name> copy 2`… when taken), saved nowhere. It is not an imported one, is
    /// not marked for agents, is not another Device's Jump Server and has no Server of its own yet
    /// (so a password or passphrase kept in the Keychain by the original's id is not shared).
    pub fn copy_of(&self, name: &str) -> Result<Device, String> {
        let mut d = self.devices().into_iter().find(|d| d.name == name).ok_or_else(|| format!("No Device called {name}"))?;
        d.name = self.free_name(&format!("{name} copy"));
        d.server_id = None;
        d.imported = None;
        d.jump_for = 0;
        d.agents = false;
        Ok(d)
    }

    /// The Path History of the Device `name`, newest first.
    pub fn path_history(&self, name: &str) -> Vec<String> {
        self.extras.iter().find(|e| e.name == name).map(|e| e.path_history.clone()).unwrap_or_default()
    }

    /// Puts `path` on top of the Path History of the Device `name`: once, and past
    /// [`PATH_HISTORY_MAX`] the oldest goes. A blank path or no such Device writes nothing.
    pub fn record_path(&mut self, name: &str, path: &str) -> Result<(), String> {
        if path.trim().is_empty() {
            return Ok(());
        }
        let i = match self.extras.iter().position(|e| e.name == name) {
            Some(i) => i,
            // An SSH Device may have no `devices.json` entry yet (imported, Quick Connect).
            None if self.servers.by_name(name).is_some() => {
                self.extras.push(Extra { name: name.to_string(), kind: Kind::Ssh, ..Extra::default() });
                self.extras.len() - 1
            }
            None => return Ok(()),
        };
        let history = &mut self.extras[i].path_history;
        history.retain(|p| p != path);
        history.insert(0, path.to_string());
        history.truncate(PATH_HISTORY_MAX);
        self.save_extras()
    }

    /// Takes `path` out of the Path History of the Device `name`.
    pub fn forget_path(&mut self, name: &str, path: &str) -> Result<(), String> {
        let Some(e) = self.extras.iter_mut().find(|e| e.name == name) else { return Ok(()) };
        e.path_history.retain(|p| p != path);
        self.save_extras()
    }

    /// The ADB Devices that reach their adb server through the SSH Device `name`.
    pub fn adb_through(&self, name: &str) -> Vec<String> {
        let mut v: Vec<String> = self.extras.iter().filter(|e| e.kind == Kind::Adb && e.adb_server.ssh_device() == Some(name)).map(|e| e.name.clone()).collect();
        v.sort();
        v
    }

    /// Deletes a Device (a Jump Server other Devices go through stays). An SSH
    /// Device an ADB Device reaches its adb server through is refused, naming
    /// those Devices.
    pub fn remove(&mut self, name: &str) -> Result<(), String> {
        let through = self.adb_through(name);
        if !through.is_empty() {
            return Err(match through.as_slice() {
                [one] => format!("{one} reaches its adb server through {name}: change it first"),
                many => format!("{} reach their adb server through {name}: change them first", many.join(", ")),
            });
        }
        if let Some(s) = self.servers.by_name(name).cloned() {
            self.servers.delete(&s.id, Vec::new()).map_err(|e| e.message())?;
        }
        self.extras.retain(|e| e.name != name);
        self.save()
    }

    /// Imports every host of `~/.ssh/config` that has no Device yet and is ticked by default (a
    /// `ProxyCommand` row is not: it runs a command on this computer, so the user ticks it); the names
    /// made. They have no `devices.json` entry, so "Agents may use this
    /// Device" is off on each.
    pub fn import_ssh_config(&mut self) -> Result<Vec<String>, String> {
        let env = Env::current();
        let Some(parsed) = ssh_config::read_config(&RealFs, &env) else { return Err("No ~/.ssh/config".to_string()) };
        let all = ssh_config::candidates(&parsed, &RealFs, &env, &self.servers);
        let picked: Vec<String> = all.iter().filter(|c| c.ticked() && c.error.is_none() && !c.name_taken && self.servers.by_name(&c.name).is_none()).map(|c| c.alias.clone()).collect();
        let report = ssh_config::apply_import(&mut self.servers, &all, &picked, None);
        self.save()?;
        Ok(report.created)
    }

    /// Refresh from config: the imported Device `name` takes what its `Host`
    /// in ~/.ssh/config says now (address, port, user, sign-in, Jump Server).
    /// The changes, as "address a → b"; empty when it is the same.
    pub fn refresh_from_config(&mut self, name: &str) -> Result<Vec<String>, String> {
        let env = Env::current();
        let Some(parsed) = ssh_config::read_config(&RealFs, &env) else { return Err("No ~/.ssh/config".to_string()) };
        let all = ssh_config::candidates(&parsed, &RealFs, &env, &self.servers);
        let Some(i) = self.servers.servers.iter().position(|s| s.name == name) else { return Err(format!("No Device called {name}")) };
        let Some(Origin::SshConfig { alias }) = self.servers.servers[i].origin.clone() else { return Err(format!("{name} was not imported from ~/.ssh/config")) };
        let Some(c) = all.iter().find(|c| c.alias == alias) else { return Err(format!("Host {alias} is no longer in ~/.ssh/config; {name} is kept")) };
        let changes = ssh_config::changes_for(&self.servers.servers[i], c, &self.servers);
        if changes.is_empty() {
            return Ok(Vec::new());
        }
        let fields: Vec<&str> = changes.iter().map(|f| f.field).collect();
        let mut server = self.servers.servers[i].clone();
        ssh_config::apply_changes(&mut server, c, &fields, &self.servers);
        self.servers.servers[i] = server;
        self.save()?;
        Ok(changes.iter().map(|f| f.describe()).collect())
    }

    /// A Device from a Quick Connect string (`ops@10.0.9.14[:port][:/path]`): its name.
    pub fn quick_connect(&mut self, typed: &str) -> Result<(String, Option<String>), String> {
        let typed = typed.trim();
        if let Some(d) = self.devices().into_iter().find(|d| d.name == typed) {
            return Ok((d.name, None));
        }
        let (target, path) = match crate::remote::quick::parse(typed) {
            Ok(t) => {
                let path = Some(t.path.clone());
                (t, path)
            }
            // No path: `user@host[:port]` alone.
            Err(_) => match crate::remote::quick::parse(&format!("{typed}:/")) {
                Ok(t) => (t, None),
                Err(e) => return Err(e),
            },
        };
        if let Some(d) = self.devices().into_iter().find(|d| d.host == target.host && (target.user.is_none() || target.user.as_deref() == Some(d.user.as_str()))) {
            return Ok((d.name, path));
        }
        let user = target.user.clone().or_else(crate::fs_util::user_name).unwrap_or_default();
        let name = self.free_name(&target.host);
        let mut s = Server::new(&name, &target.host, &user, AuthMethod::Agent { socket: Default::default(), preferred_key: None });
        s.port = target.port.unwrap_or(22);
        s.origin = Some(Origin::QuickConnect);
        self.servers.save(s).map_err(|e| e.message())?;
        self.save()?;
        Ok((name, path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        Store { servers: ServerStore::default(), extras: Vec::new() }
    }

    fn ssh(host: &str, user: &str, port: u16) -> Device {
        let mut d = Device::new("prod", Kind::Ssh);
        d.host = host.into();
        d.user = user.into();
        d.port = port;
        d
    }

    #[test]
    fn ssh_needs_host_user_and_a_port() {
        let s = store();
        assert_eq!(s.validate("", &ssh("", "ops", 22)), Err(Invalid::at("set-host", "Enter a host")));
        // An empty User is the login name, as OpenSSH.
        assert_eq!(s.validate("", &ssh("10.0.0.9", " ", 22)).is_ok(), crate::fs_util::user_name().is_some());
        assert_eq!(s.validate("", &ssh("10.0.0.9", "ops", 0)), Err(Invalid::at("set-port", PORT_MESSAGE)));
        assert_eq!(s.validate("", &ssh("10.0.0.9", "ops", 22)), Ok(()));
    }

    #[test]
    fn where_to_reach_it_is_asked_without_a_name() {
        let mut d = ssh("10.0.0.9", "ops", 22);
        d.name.clear();
        assert_eq!(Store::validate_reach(&d), Ok(()), "a Test needs no name");
        assert_eq!(store().validate("", &d), Err(Invalid::at("set-name", "A Device needs a name")));
        assert_eq!(Store::validate_reach(&ssh("", "ops", 22)), Err(Invalid::at("set-host", HOST_MESSAGE)));
        assert_eq!(Store::validate_reach(&ssh("10.0.0.9", "ops", 0)), Err(Invalid::at("set-port", PORT_MESSAGE)));
    }

    #[test]
    fn keepalive_outside_its_range_is_refused_with_the_range() {
        use crate::remote::server::AgentSocket;
        let s = store();
        let mut d = ssh("10.0.0.9", "ops", 22);
        d.keepalive_secs = 2;
        assert_eq!(s.validate("", &d), Err(Invalid::at("set-keepalive", "Keepalive must be 5–300 s")));
        d.keepalive_secs = 15;
        d.keepalive_missed = 11;
        assert_eq!(s.validate("", &d), Err(Invalid::at("set-keepalive-missed", KEEPALIVE_MISSED_MESSAGE)));
        d.keepalive_missed = 4;
        assert_eq!(s.validate("", &d), Ok(()));
        assert_eq!(d.keepalive_line(), "A silent connection counts as lost after 60 s");
        d.agent = AgentSocket::Path(" ".into());
        assert_eq!(s.validate("", &d), Err(Invalid::at("set-agent-socket", "Enter the path of the agent's socket")));
    }

    #[test]
    fn the_agent_choice_becomes_the_socket_and_the_key_the_preferred_key() {
        use crate::remote::server::{AgentSocket, AuthMethod};
        let mut d = ssh("10.0.0.9", "ops", 22);
        d.agent = AgentChoice::Secretive.socket(&d.agent);
        d.preferred_key = " ~/.ssh/work.pub ".into();
        assert_eq!(d.auth(), AuthMethod::Agent { socket: AgentSocket::Secretive, preferred_key: Some("~/.ssh/work.pub".into()) });
        d.agent = AgentChoice::Other.socket(&d.agent);
        d.agent = AgentSocket::Path("/run/agent.sock".into());
        d.preferred_key.clear();
        assert_eq!(d.auth(), AuthMethod::Agent { socket: AgentSocket::Path("/run/agent.sock".into()), preferred_key: None });
        assert_eq!(AgentChoice::Other.socket(&d.agent), AgentSocket::Path("/run/agent.sock".into()), "Other keeps the typed path");
    }

    #[test]
    fn the_agent_choices_follow_the_os() {
        use crate::files::picker::Platform;
        let labels = |p| AgentChoice::for_os(p).iter().map(|c| c.label()).collect::<Vec<_>>();
        assert_eq!(labels(Platform::MacOs), ["System", "1Password", "Secretive", "Other socket…"]);
        assert_eq!(labels(Platform::Linux), ["System", "1Password", "Other socket…"]);
        assert_eq!(labels(Platform::Windows), ["System", "1Password", "Pageant"]);
    }

    #[test]
    fn adb_needs_a_serial_or_an_address() {
        let s = store();
        let mut d = Device::new("pixel", Kind::Adb);
        assert_eq!(s.validate("", &d), Err(Invalid::at("set-adb-serial", "Enter a serial (USB) or an address (Wi-Fi)")));
        d.adb_serial = "R58N".into();
        assert_eq!(s.validate("", &d), Ok(()));
        d.port = 0;
        assert_eq!(s.validate("", &d), Ok(()), "over USB there is no port to ask for");
        d.port = 5555;
        d.adb_serial.clear();
        d.host = "192.168.1.20".into();
        assert_eq!(s.validate("", &d), Ok(()));
        d.port = 0;
        assert_eq!(s.validate("", &d), Err(Invalid::at("set-port", PORT_MESSAGE)));
    }

    #[test]
    fn any_usb_device_needs_no_serial_and_is_kept() {
        use crate::adb::Any;
        let s = store();
        let mut d = Device::new("any-usb", Kind::Adb);
        d.adb_any = Some(Any::Usb);
        assert_eq!(s.validate("", &d), Ok(()));
        assert_eq!(d.default_name(), "any-usb");
        d.adb_any = Some(Any::Emulator);
        assert_eq!(d.default_name(), "any-emulator");
        assert_eq!(d.address(), "adb · Any emulator");
        let e = Extra { name: "any-usb".into(), kind: Kind::Adb, adb_any: Some(Any::Usb), ..Extra::default() };
        let text = serde_json::to_string(&e).unwrap();
        assert!(text.contains(r#""adb_any":"usb""#), "{text}");
        assert_eq!(serde_json::from_str::<Extra>(&text).unwrap().adb_any, Some(Any::Usb));
        // An older Device has none and writes nothing.
        let old: Extra = serde_json::from_str(r#"{"name":"pixel-7","kind":"Adb","adb_serial":"R58N"}"#).unwrap();
        assert_eq!(old.adb_any, None);
        assert!(!serde_json::to_string(&old).unwrap().contains("adb_any"));
    }

    #[test]
    fn an_older_adb_device_goes_through_this_computer() {
        let e: Extra = serde_json::from_str(r#"{"name":"pixel-7","kind":"Adb","adb_serial":"R58N"}"#).unwrap();
        assert_eq!(e.adb_server, AdbHost::Local);
        assert!(!serde_json::to_string(&e).unwrap().contains("adb_server"), "This Computer writes nothing");
        let e: Extra = serde_json::from_str(r#"{"name":"p","kind":"Adb","adb_server":{"Ssh":{"device":"lab-box"}}}"#).unwrap();
        assert_eq!(e.adb_server.ssh_device(), Some("lab-box"));
    }

    #[test]
    fn the_ssh_device_in_use_is_not_deleted_and_its_rename_is_followed() {
        let mut s = store();
        let mut lab = ssh("10.0.0.9", "ops", 22);
        lab.name = "lab-box".into();
        s.servers = ServerStore::default();
        // Not saved to disk: only the model is checked.
        s.servers.save(Server::new("lab-box", "10.0.0.9", "ops", AuthMethod::Password)).unwrap();
        s.extras.push(Extra { name: "pixel-7".into(), kind: Kind::Adb, adb_server: AdbHost::Ssh { device: "lab-box".into() }, ..Extra::default() });
        assert_eq!(s.adb_through("lab-box"), ["pixel-7"]);
        assert_eq!(s.remove("lab-box"), Err("pixel-7 reaches its adb server through lab-box: change it first".to_string()));
        assert!(s.servers.by_name("lab-box").is_some());
    }

    #[test]
    fn the_server_is_said_where_it_is_not_this_computer() {
        let mut d = Device::new("pixel-7", Kind::Adb);
        d.adb_serial = "R58N123ABC".into();
        assert_eq!(d.address(), "adb · USB · R58N123ABC");
        d.adb_server = AdbHost::Ssh { device: "lab-box".into() };
        assert_eq!(d.address(), "adb · USB · R58N123ABC on lab-box");
        assert_eq!(d.short(), "USB · R58N123ABC on lab-box");
        d.adb_server = AdbHost::Address { host: "10.0.0.9".into(), port: 5037 };
        assert_eq!(d.address(), "adb · USB · R58N123ABC at 10.0.0.9:5037");
    }

    #[test]
    fn the_adb_server_of_a_device_is_asked_for_what_it_needs() {
        let mut d = Device::new("pixel", Kind::Adb);
        d.adb_serial = "R58N".into();
        d.adb_server = AdbHost::Address { host: " ".into(), port: 5037 };
        assert_eq!(store().validate("", &d), Err(Invalid::at("set-adb-host", "Enter the address of the adb server")));
        d.adb_server = AdbHost::Address { host: "10.0.0.9".into(), port: 0 };
        assert_eq!(store().validate("", &d), Err(Invalid::at("set-adb-port", PORT_MESSAGE)));
        d.adb_server = AdbHost::Address { host: "10.0.0.9".into(), port: 5037 };
        assert_eq!(store().validate("", &d), Ok(()));
        d.adb_server = AdbHost::Ssh { device: String::new() };
        assert!(store().validate("", &d).is_err());
        d.adb_server = AdbHost::Ssh { device: "lab-box".into() };
        assert_eq!(store().validate("", &d), Ok(()));
    }

    #[test]
    fn browser_needs_a_port_serial_does_not() {
        let s = store();
        let mut d = Device::new("chrome", Kind::Browser);
        assert_eq!(s.validate("", &d), Ok(()));
        d.port = 0;
        assert_eq!(s.validate("", &d), Err(Invalid::at("set-port", PORT_MESSAGE)));
        let mut board = Device::new("board", Kind::Serial);
        board.port = 0;
        assert_eq!(s.validate("", &board), Ok(()));
    }
}
