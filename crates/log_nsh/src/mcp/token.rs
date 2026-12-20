//! The bearer token of the MCP Server: made once, kept owner-only in the config folder, compared in constant time.

use std::path::{Path, PathBuf};

/// The token file's name in the config folder.
pub const TOKEN_FILE: &str = "mcp-token";

/// Compares in a time that depends on the length only, not on where the
/// bytes differ.
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// The token kept in `dir`/[`TOKEN_FILE`]: read, or made (32 random bytes,
/// hex) and written owner-only the first time, or when the file holds no
/// token. Never logged.
pub fn token_in(dir: &Path) -> std::io::Result<String> {
    let path = dir.join(TOKEN_FILE);
    if let Ok(text) = std::fs::read_to_string(&path) {
        let t = text.trim();
        if t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Ok(t.to_string());
        }
    }
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| std::io::Error::other(e.to_string()))?;
    let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    std::fs::create_dir_all(dir)?;
    write_owner_only(&path, &token)?;
    Ok(token)
}

/// The token file: `path` (for tests and the README).
pub fn token_path() -> PathBuf {
    crate::files::paths::config_dir().join(TOKEN_FILE)
}

#[cfg(unix)]
fn write_owner_only(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path)?;
    // A file there before keeps its mode on open: made owner-only here.
    f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    f.write_all(text.as_bytes())?;
    f.sync_all()
}

/// On Windows the file inherits the ACL of the per-user config folder
/// (`%APPDATA%\log_nsh`), readable by that user only.
#[cfg(not(unix))]
fn write_owner_only(path: &Path, text: &str) -> std::io::Result<()> {
    std::fs::write(path, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ct_eq_compares_whole_tokens() {
        assert!(ct_eq(b"abc", b"abc"));
        assert!(!ct_eq(b"abc", b"abd"));
        assert!(!ct_eq(b"abc", b"abcd"));
        assert!(ct_eq(b"", b""));
    }

    #[test]
    fn the_token_is_made_once_and_kept() {
        let dir = std::env::temp_dir().join(format!("log_nsh_mcp_token_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let a = token_in(&dir).unwrap();
        assert_eq!(a.len(), 64);
        assert!(a.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(token_in(&dir).unwrap(), a, "read again, not made anew");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.join(TOKEN_FILE)).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        // A broken file is replaced.
        std::fs::write(dir.join(TOKEN_FILE), "nope").unwrap();
        let b = token_in(&dir).unwrap();
        assert_ne!(a, b);
        assert_eq!(b.len(), 64);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
