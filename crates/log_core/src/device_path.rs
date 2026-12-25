//! Paths on a Device as text: always split on `/`, on every platform. A path
//! of this computer is `local_path`'s.

/// The folder part of an absolute path (`/` for a file at the root).
pub(crate) fn dirname(path: &str) -> String {
    match path.trim_end_matches('/').rfind('/') {
        Some(0) | None => "/".to_string(),
        Some(i) => path[..i].to_string(),
    }
}

/// The path `name` inside `dir`.
pub(crate) fn join(dir: &str, name: &str) -> String {
    if dir.ends_with('/') { format!("{dir}{name}") } else { format!("{dir}/{name}") }
}
