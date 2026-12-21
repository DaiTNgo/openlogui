//! The companion of a copy: `.log.sources`, which says which Source File each line of a copy as one file came from (written by `live::copy_one_file`, read when a Static Log Space opens the `.log`).

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What follows a copy's file name to name its companion (`app.log.sources`).
pub const COMPANION_EXT: &str = "sources";

/// The first line of a companion.
const MAGIC: &str = "nsh-sources 1";

/// The Source File of each line of a copy: the names listed in its
/// companion, and for each line the index of its name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SourceMap {
    names: Vec<Arc<str>>,
    rows: Vec<u16>,
}

impl SourceMap {
    /// `rows[i]` is the index in `names` of line `i`'s Source File.
    pub fn new(names: &[String], rows: Vec<u16>) -> Self {
        SourceMap { names: names.iter().map(|n| Arc::from(n.as_str())).collect(), rows }
    }

    /// How many lines it covers.
    pub fn rows(&self) -> usize {
        self.rows.len()
    }

    /// The Source Files' names, in the order of their indexes.
    pub fn names(&self) -> &[Arc<str>] {
        &self.names
    }

    /// The index of line `line`'s Source File.
    pub fn file_of(&self, line: usize) -> Option<usize> {
        self.rows.get(line).map(|&i| i as usize)
    }

    /// The name of line `line`'s Source File.
    pub fn name_of(&self, line: usize) -> Option<&Arc<str>> {
        self.names.get(self.file_of(line)?)
    }
}

/// Writes the companion: the header with `names`, then `rows`.
pub fn write_sources(out: &mut impl Write, names: &[String], rows: &[u16]) -> io::Result<()> {
    writeln!(out, "{MAGIC}")?;
    writeln!(out, "{}", names.len())?;
    for n in names {
        // A name is one line of the header.
        writeln!(out, "{}", n.replace(['\n', '\r'], " "))?;
    }
    let mut buf = Vec::with_capacity(rows.len().min(1 << 16) * 2);
    for chunk in rows.chunks(1 << 16) {
        buf.clear();
        for r in chunk {
            buf.extend_from_slice(&r.to_le_bytes());
        }
        out.write_all(&buf)?;
    }
    Ok(())
}

fn bad(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.to_string())
}

/// Takes the line at the start of `rest`, without its line break.
fn take_line<'a>(rest: &mut &'a [u8]) -> io::Result<&'a str> {
    let cur: &'a [u8] = *rest;
    let end = cur.iter().position(|&b| b == b'\n').ok_or_else(|| bad("the header ends too soon"))?;
    let (line, tail) = cur.split_at(end);
    *rest = &tail[1..];
    std::str::from_utf8(line).map_err(|_| bad("a name is not text"))
}

/// Reads a companion. An error says why it is not one.
pub fn read_sources(input: &mut impl Read) -> io::Result<SourceMap> {
    let mut all = Vec::new();
    input.read_to_end(&mut all)?;
    let mut rest: &[u8] = &all;
    if take_line(&mut rest)? != MAGIC {
        return Err(bad("not a sources file"));
    }
    let count: usize = take_line(&mut rest)?.trim().parse().map_err(|_| bad("the count of files is not a number"))?;
    let mut names = Vec::new();
    for _ in 0..count {
        names.push(take_line(&mut rest)?.to_string());
    }
    if rest.len() % 2 != 0 {
        return Err(bad("the indexes end in the middle of one"));
    }
    let rows: Vec<u16> = rest.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    if rows.iter().any(|&i| i as usize >= names.len()) {
        return Err(bad("a line names a file that is not listed"));
    }
    Ok(SourceMap::new(&names, rows))
}

/// The companion of the copy `log`: its path with `.sources` after it.
pub fn companion_path(log: &Path) -> PathBuf {
    let mut s = log.as_os_str().to_os_string();
    s.push(".");
    s.push(COMPANION_EXT);
    PathBuf::from(s)
}

/// The companion of `log` as it matches a file of `lines` lines: one index
/// for each. None when `log` is not a `.log`, has no companion, or the
/// companion is not for this file (the user changed the `.log`).
pub fn load_for(log: &Path, lines: usize) -> Option<Arc<SourceMap>> {
    if !log.extension().is_some_and(|e| e.eq_ignore_ascii_case("log")) {
        return None;
    }
    let side = companion_path(log);
    let mut f = match std::fs::File::open(&side) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return None,
        Err(e) => {
            log::warn!("read sources failed: {} ({}): {}", log_core::fail::file_name(&side), side.display(), log_core::fail::describe(&e));
            return None;
        }
    };
    match read_sources(&mut io::BufReader::new(&mut f)) {
        Ok(m) if m.rows() == lines => Some(Arc::new(m)),
        Ok(m) => {
            log::warn!("sources ignored: {} has {} lines, {} lists {}", log_core::fail::file_name(log), lines, log_core::fail::file_name(&side), m.rows());
            None
        }
        Err(e) => {
            log::warn!("sources ignored: {} ({}): {}", log_core::fail::file_name(&side), side.display(), log_core::fail::describe(&e));
            None
        }
    }
}
