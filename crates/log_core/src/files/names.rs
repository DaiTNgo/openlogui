//! The names files get in a Log Space: each file's name, numbered when it is taken.

use std::path::PathBuf;

/// `name`, or, when `taken` has it, `name` with the first free number before
/// its extension: `payments` -> `payments 2`, `app.log` -> `app 2.log`.
pub fn numbered(name: &str, taken: &[String]) -> String {
    if !taken.iter().any(|t| t == name) {
        return name.to_string();
    }
    // The extension starts at the first dot that is not the first character (`.env` has none).
    let (base, ext) = match name.char_indices().skip(1).find(|&(_, c)| c == '.') {
        Some((i, _)) => name.split_at(i),
        None => (name, ""),
    };
    (2..).map(|n| format!("{base} {n}{ext}")).find(|n| !taken.iter().any(|t| t == n)).unwrap()
}

/// The names `paths` get in a Log Space whose files are already called
/// `taken`: each file's name, numbered when it is taken (or given to a file
/// before it in `paths`).
pub fn file_names(paths: &[PathBuf], taken: &[String]) -> Vec<String> {
    let mut used = taken.to_vec();
    paths
        .iter()
        .map(|p| {
            let n = numbered(&p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), &used);
            used.push(n.clone());
            n
        })
        .collect()
}

/// What a Log Space of `paths` is called: the file's name for one file, else
/// the folder they share (`payments`), else the first file's stem.
pub fn space_name(paths: &[std::path::PathBuf]) -> String {
    use std::path::Path;
    let stem = |p: &Path| p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let whole = |p: &Path| p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    match paths {
        [] => String::new(),
        [one] => whole(one),
        [first, rest @ ..] => {
            let dir = first.parent();
            if rest.iter().all(|p| p.parent() == dir) {
                if let Some(name) = dir.and_then(|d| d.file_name()) {
                    return name.to_string_lossy().into_owned();
                }
            }
            stem(first)
        }
    }
}
