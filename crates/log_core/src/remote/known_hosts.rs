//! Host keys the user trusts, kept by the app apart from `~/.ssh/known_hosts`.

use crate::files::config_file::ConfigFile;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// What a host key is, compared with the trusted one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostKeyStatus {
    /// Never seen at this address: the user must confirm the fingerprint.
    Unknown,
    Trusted,
    /// Another key than the trusted one: the connection is refused.
    Changed { trusted: String },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownHosts {
    /// `host:port` to the SHA256 fingerprint of its key.
    hosts: BTreeMap<String, String>,
}

impl KnownHosts {
    pub(crate) fn check(&self, address: &str, fingerprint: &str) -> HostKeyStatus {
        match self.hosts.get(address) {
            None => HostKeyStatus::Unknown,
            Some(known) if known == fingerprint => HostKeyStatus::Trusted,
            Some(known) => HostKeyStatus::Changed { trusted: known.clone() },
        }
    }

    /// Trust `fingerprint` for `address`; replaces a key that changed.
    pub(crate) fn trust(&mut self, address: &str, fingerprint: &str) {
        self.hosts.insert(address.to_string(), fingerprint.to_string());
    }

    pub fn load(path: &Path) -> Self {
        ConfigFile::at(path, "known hosts").read_json().unwrap_or_default()
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        ConfigFile::at(path, "known hosts").write_json(self)
    }
}
