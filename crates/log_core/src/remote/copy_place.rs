//! Where the copy of a Device's file (Open a copy) lies below the copies
//! folder, and which file of which Device a copy there is of.
//!
//! On macOS and Linux: `<device>/<path>`, as it is. Windows cannot write
//! every name and takes `App.log` and `app.log` for one file, so there the
//! place is written so that it can be read back, with nothing kept beside it:
//!
//! - what Windows refuses in a name is its UTF-8 bytes as `%3a` (`%` too);
//! - capital letters stay, and which characters are capitals goes in a folder
//!   put in front, `%~<hex>~`: two files that differ only by case lie in two
//!   folders. Without capitals there is no such folder.
//!
//! `/var/log/App-10:00.log` of `web1` is `%~0002~\web1\var\log\App-10%3a00.log`.
//! The place depends on the Device and the path alone, and no two files share one.

use crate::unpack::{Platform, is_reserved};
use std::path::{Path, PathBuf};

/// Where below `root` the copy of the file `path` of `device` lies.
pub fn copy_place(root: &Path, device: &str, path: &str, platform: Platform) -> PathBuf {
    match platform {
        Platform::Unix => root.join(device).join(path.trim_start_matches('/')),
        Platform::Windows => {
            let mut place = root.to_path_buf();
            place.extend(windows_parts(device, path));
            place
        }
    }
}

/// The Device and the path on it that `place`, a file below `root`, is the
/// copy of. None: it is no copy's place. A copy made on Windows before its
/// names were changed there reads as it lies.
pub fn copy_origin(root: &Path, place: &Path, platform: Platform) -> Option<(String, String)> {
    let parts: Vec<String> = place.strip_prefix(root).ok()?.components().map(|c| c.as_os_str().to_str().map(str::to_string)).collect::<Option<_>>()?;
    let as_it_lies = |parts: &[String]| match parts {
        [device, on @ ..] if !on.is_empty() => Some((device.clone(), format!("/{}", on.join("/")))),
        _ => None,
    };
    match platform {
        Platform::Unix => as_it_lies(&parts).filter(|(device, on)| copy_place(root, device, on, platform) == place),
        Platform::Windows => {
            let marked = parts.first().is_some_and(|p| p.starts_with(CAPITALS));
            let names = parts[usize::from(marked)..].iter().map(|p| unescaped(p)).collect::<Option<Vec<_>>>();
            // Only what this file wrote reads back to the same place.
            let ours = names.and_then(|n| as_it_lies(&n)).filter(|(device, on)| windows_parts(device, on) == parts);
            ours.or_else(|| if marked { None } else { as_it_lies(&parts) })
        }
    }
}

/// How the folder that says which characters are capitals starts. No escaped name does.
const CAPITALS: &str = "%~";

fn windows_parts(device: &str, path: &str) -> Vec<String> {
    let names: Vec<&str> = std::iter::once(device).chain(path.split('/').filter(|p| !p.is_empty())).collect();
    let capitals = capitals(&names.join("/"));
    let folder = (!capitals.is_empty()).then(|| format!("{CAPITALS}{capitals}~"));
    folder.into_iter().chain(names.into_iter().map(escaped)).collect()
}

/// Which characters of `text` are ASCII capitals: a hex digit for every four,
/// the first character its lowest bit, up to the last capital (none: empty).
fn capitals(text: &str) -> String {
    let marks: Vec<bool> = text.chars().map(|c| c.is_ascii_uppercase()).collect();
    let digits: String = marks
        .chunks(4)
        .map(|four| {
            let bits = four.iter().enumerate().fold(0, |bits, (i, &capital)| bits | (u32::from(capital) << i));
            char::from_digit(bits, 16).unwrap_or('0')
        })
        .collect();
    digits.trim_end_matches('0').to_string()
}

/// `name` as Windows can write it. Letters with a case outside ASCII are
/// escaped too: the capitals' folder does not tell them apart.
fn escaped(name: &str) -> String {
    let last = name.chars().count().saturating_sub(1);
    let reserved = is_reserved(name);
    let mut out = String::with_capacity(name.len());
    for (i, c) in name.chars().enumerate() {
        let cased = !c.is_ascii() && (c.to_lowercase().ne([c]) || c.to_uppercase().ne([c]));
        let refused = c.is_control() || "<>:\"|?*/\\%".contains(c) || (i == last && matches!(c, '.' | ' ')) || (i == 0 && reserved);
        if cased || refused {
            let mut bytes = [0; 4];
            c.encode_utf8(&mut bytes).bytes().for_each(|b| out.push_str(&format!("%{b:02x}")));
        } else {
            out.push(c);
        }
    }
    out
}

/// The name [`escaped`] wrote as `part`; None when it wrote no such one.
fn unescaped(part: &str) -> Option<String> {
    let mut out = Vec::with_capacity(part.len());
    let mut bytes = part.bytes();
    while let Some(b) = bytes.next() {
        if b != b'%' {
            out.push(b);
            continue;
        }
        let mut digit = || char::from(bytes.next()?).to_digit(16);
        let (high, low) = (digit()?, digit()?);
        out.push((high * 16 + low) as u8);
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use Platform::{Unix, Windows};

    const ROOT: &str = "/cache/device-copies";

    fn place(device: &str, path: &str, platform: Platform) -> String {
        let place = copy_place(Path::new(ROOT), device, path, platform);
        place.strip_prefix(ROOT).unwrap().components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
    }

    fn origin(place: &str, platform: Platform) -> Option<(String, String)> {
        copy_origin(Path::new(ROOT), &Path::new(ROOT).join(place), platform)
    }

    fn of(device: &str, path: &str) -> Option<(String, String)> {
        Some((device.to_string(), path.to_string()))
    }

    /// Files no two of which may share a place, though Windows takes many of them for one.
    const FILES: [(&str, &str); 24] = [
        ("10.0.0.5:2222", "/var/log/app-10:00.log"),
        ("10.0.0.5_2222", "/var/log/app-10:00.log"),
        ("web1", "/v/a:b.log"),
        ("web1", "/v/a_b.log"),
        ("web1", "/v/a%3ab.log"),
        ("web1", "/v/a\\b.log"),
        ("web1", "/v/a/b.log"),
        ("web1", "/v/App.log"),
        ("web1", "/v/app.log"),
        ("web1", "/v/apP.log"),
        ("web1", "/V/app.log"),
        ("Web1", "/v/app.log"),
        ("a/b", "/v/app.log"),
        ("a", "/b/v/app.log"),
        ("web1", "/v/nul.txt"),
        ("web1", "/v/NUL.txt"),
        ("web1", "/v/con"),
        ("web1", "/v/end."),
        ("web1", "/v/end"),
        ("web1", "/v/end. "),
        ("web1", "/v/../x"),
        ("web1", "/v/\u{110}\u{1ec7}.log"),
        ("web1", "/v/\u{111}\u{1ec7}.log"),
        ("web1", "/v/%~1~/\u{65e5}\u{672c}?.log"),
    ];

    #[test]
    fn a_copy_on_windows_says_its_device_and_path_and_shares_its_place_with_no_other() {
        let mut taken = std::collections::HashSet::new();
        for (device, path) in FILES {
            let at = place(device, path, Windows);
            assert_eq!(origin(&at, Windows), of(device, path), "{at}");
            assert!(taken.insert(at.to_lowercase()), "{at} is another file's place too");
            for part in at.split('/') {
                assert!(!part.contains(['<', '>', ':', '"', '|', '?', '*', '\\']) && !part.ends_with(['.', ' ']) && !is_reserved(part), "{at}");
            }
        }
    }

    #[test]
    fn a_place_on_windows_is_the_same_every_time() {
        assert_eq!(place("web1", "/var/log/app.log", Windows), "web1/var/log/app.log", "as before");
        assert_eq!(place("10.0.0.5:2222", "/var/log/app-10:00.log", Windows), "10.0.0.5%3a2222/var/log/app-10%3a00.log");
        assert_eq!(place("web1", "/v/NUL.txt", Windows), "%~083~/web1/v/%4eUL.txt");
        assert_eq!(capitals("App.log"), "1");
        assert_eq!(capitals("app.log"), "");
    }

    #[test]
    fn a_copy_made_on_windows_before_reads_as_it_lies() {
        for at in ["web1/var/log/App.log", "web1/v/100%.log", "web1/v/a%20b.log", "Web1/v/app.log"] {
            let (device, on) = at.split_once('/').unwrap();
            assert_eq!(origin(at, Windows), of(device, &format!("/{on}")));
        }
    }

    #[test]
    fn macos_and_linux_keep_the_path_as_it_is() {
        for (device, path) in [("10.0.0.5:2222", "/var/log/App-10:00.log"), ("web1", "/v/a%3ab?. "), ("web1", "/v/NUL.txt")] {
            assert_eq!(place(device, path, Unix), format!("{device}{path}"));
            assert_eq!(origin(&format!("{device}{path}"), Unix), of(device, path));
        }
    }

    #[test]
    fn what_is_no_copy_has_no_origin() {
        for platform in [Unix, Windows] {
            assert_eq!(copy_origin(Path::new(ROOT), Path::new("/x/app.log"), platform), None);
            assert_eq!(copy_origin(Path::new(ROOT), Path::new(ROOT), platform), None);
            assert_eq!(origin("web1", platform), None);
        }
        assert_eq!(origin("%~1~/web1/app.log", Windows), None, "no place the app writes");
    }
}
