//! Small words and parsing of Log Spaces with no UI in them: what a tab says
//! while its file is not there yet, and the path a `file:` URL names.

use std::path::PathBuf;

/// What a tab says while its file is not there yet: "Waiting for ~/app/logs/flutter.log".
pub fn waiting_text(path: &str) -> String {
    format!("Waiting for {path}")
}

/// The path of a `file:` URL (percent-decoded), or the text itself when it is a plain path.
pub fn file_path(uri: &str) -> Option<PathBuf> {
    let Some(rest) = uri.strip_prefix("file://") else { return uri.starts_with('/').then(|| PathBuf::from(uri)) };
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Some(b) = std::str::from_utf8(&bytes[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    Some(PathBuf::from(String::from_utf8_lossy(&out).into_owned()))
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
    fn says_what_it_waits_for() {
        assert_eq!(waiting_text("~/app/logs/flutter.log"), "Waiting for ~/app/logs/flutter.log");
    }
}
