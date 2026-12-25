//! Small words and parsing of Log Spaces with no UI in them: what a tab says
//! while its file is not there yet, and the path a `file:` URL names.

use std::path::PathBuf;

/// What a tab says while its file is not there yet: "Waiting for ~/app/logs/flutter.log".
pub fn waiting_text(path: &str) -> String {
    format!("Waiting for {path}")
}

/// The path a `file:` URL names, or the text itself when it is a plain path;
/// None for anything else (`https://…`).
pub fn file_path(uri: &str) -> Option<PathBuf> {
    file_path_on(uri, cfg!(windows))
}

fn file_path_on(uri: &str, windows: bool) -> Option<PathBuf> {
    let is_path = uri.starts_with("file://") || uri.starts_with('/') || (windows && (uri.starts_with("\\\\") || has_drive(uri)));
    is_path.then(|| PathBuf::from(path_of_file_url(uri, windows)))
}

/// Whether `p` starts with a drive (`C:`).
fn has_drive(p: &str) -> bool {
    matches!(p.as_bytes(), [d, b':', ..] if d.is_ascii_alphabetic())
}

/// The path of this computer a `file:` URL of a drop names, its `%xx`
/// decoded; a plain path stays as it is. `windows`: `file:///C:/x` is `C:/x`,
/// and `file://host/share/x` (a network folder) is `\\host\share\x`.
pub fn path_of_file_url(url: &str, windows: bool) -> String {
    let Some(rest) = url.strip_prefix("file://") else { return url.to_string() };
    let b = rest.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    let p = String::from_utf8_lossy(&out).into_owned();
    let p = p.strip_prefix("localhost/").map(|r| format!("/{r}")).unwrap_or(p);
    if !windows {
        return p;
    }
    match p.strip_prefix('/') {
        // `/C:/x`: the drive's path.
        Some(rest) if has_drive(rest) => rest.to_string(),
        Some(_) => p,
        None if p.is_empty() || has_drive(&p) => p,
        // `host/share/x`: a network folder.
        None => format!("\\\\{}", p.replace('/', "\\")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_file_urls() {
        assert_eq!(file_path("file:///tmp/a%20b/app.log"), Some(PathBuf::from("/tmp/a b/app.log")));
        assert_eq!(file_path("file://localhost/tmp/x.log"), Some(PathBuf::from("/tmp/x.log")));
        assert_eq!(file_path("/tmp/y.log"), Some(PathBuf::from("/tmp/y.log")));
        assert_eq!(file_path("https://x"), None);
    }

    #[test]
    fn a_dropped_windows_file_is_a_windows_path() {
        let on = |uri: &str| file_path_on(uri, true).map(|p| p.to_string_lossy().into_owned());
        assert_eq!(on("file:///C:/a%20b/app.log").as_deref(), Some("C:/a b/app.log"));
        assert_eq!(on("file://srv/share/x.log").as_deref(), Some("\\\\srv\\share\\x.log"));
        assert_eq!(on("C:\\logs\\100%25.log").as_deref(), Some("C:\\logs\\100%25.log"), "a plain path is not decoded");
        assert_eq!(on("https://x"), None);
        assert_eq!(file_path_on("C:/x.log", false), None);
    }

    #[test]
    fn a_file_url_is_a_path_on_each_system() {
        assert_eq!(path_of_file_url("file:///Users/me/a%20b.log", false), "/Users/me/a b.log");
        assert_eq!(path_of_file_url("file://localhost/Users/me/a.log", false), "/Users/me/a.log");
        assert_eq!(path_of_file_url("file:///Users/me/100%é.log", false), "/Users/me/100%é.log", "a % that codes nothing");
        assert_eq!(path_of_file_url("file:///C:/Users/me/app.log", true), "C:/Users/me/app.log");
        assert_eq!(path_of_file_url("file:///D:/build/conf", true), "D:/build/conf");
        assert_eq!(path_of_file_url("file://server/share/logs/app.log", true), "\\\\server\\share\\logs\\app.log");
        assert_eq!(path_of_file_url("file://localhost/C:/x.log", true), "C:/x.log");
    }

    #[test]
    fn says_what_it_waits_for() {
        assert_eq!(waiting_text("~/app/logs/flutter.log"), "Waiting for ~/app/logs/flutter.log");
    }
}
