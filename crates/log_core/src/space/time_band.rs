//! How long between lines: the Time band of the Inspector (the current line against the line above
//! it, the line above of the same MODULE (else of the same process), the line below it, the first
//! line and, on a Live Log Space, the last Break). Timestamps are read from the Line Index
//! (`Space::own_time`); a Continuation Line goes by its Parent Line's.
//! No nsh in here.

use crate::duration_fmt::Span;
use super::Space;

/// How far back the Time band looks for a line of the same MODULE or process
/// (and how far down for the next line with a time).
pub const LOOK_BACK: usize = 200_000;

// ----- the Time band ----------------------------------------------------------

/// What a look back for a row found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Back {
    At(usize),
    /// None above, up to the first row.
    Absent,
    /// None within the limit.
    TooFar,
}

/// Looks back from row `base` (not counting it), over at most `limit` rows,
/// for the nearest row with a timestamp of its own that `hit` takes
/// (Continuation Lines are passed over).
pub fn back(space: &Space, base: usize, limit: usize, mut hit: impl FnMut(usize) -> bool) -> Back {
    let stop = base.saturating_sub(limit);
    for r in (stop..base).rev() {
        if space.own_time(r).is_some() && hit(r) {
            return Back::At(r);
        }
    }
    if stop == 0 { Back::Absent } else { Back::TooFar }
}

/// The nearest row below row `n` (by its timed row) with a timestamp of its own.
pub fn next(space: &Space, n: usize) -> Option<usize> {
    let base = space.timed_row(n)?;
    (base + 1..space.len().min(base.saturating_add(LOOK_BACK))).find(|&r| space.own_time(r).is_some())
}

/// What a line shares with the lines it is measured against: its MODULE, else
/// (a Log Format without one) its process.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Key {
    Module(String),
    /// A `pid`, and the file it was read in: one `pid` on two Devices is two processes.
    Process(String, usize),
}

/// The [`Key`] of row `n`, when it has one (blocking: its line is read again).
pub fn key_of(space: &Space, n: usize) -> Option<Key> {
    let module = space.module_of(n);
    if !module.is_empty() {
        return Some(Key::Module(module));
    }
    let pid = space.pid_of(n);
    if pid.is_empty() {
        return None;
    }
    space.at(n).map(|(f, _)| Key::Process(pid, f))
}

/// The look back for the line above of the same [`Key`] as row `n` (by its
/// timed row), over at most `limit` rows (blocking: lines are read again).
pub fn look(space: &Space, n: usize, limit: usize) -> Back {
    let Some(base) = space.timed_row(n) else { return Back::Absent };
    match key_of(space, base) {
        Some(key) => back(space, base, limit, |r| key_of(space, r).as_ref() == Some(&key)),
        None => Back::Absent,
    }
}

/// Whether the band has a row for a Break: not on a Static Log Space, else from the last Break above (a Live one: the row drawn
/// under it, if any).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Static,
    Break(Option<usize>),
}

/// Which row of the band.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Prev,
    Module,
    Process,
    Next,
    First,
    Break,
}

impl Kind {
    pub fn test_id(self) -> &'static str {
        match self {
            Kind::Prev => "time-prev",
            Kind::Module => "time-module",
            Kind::Process => "time-process",
            Kind::Next => "time-next",
            Kind::First => "time-first",
            Kind::Break => "time-break",
        }
    }
}

/// What a row of the band says after its label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mark {
    /// The row it is measured against, and how long between them.
    At(usize, Span),
    /// The look back is running: "…".
    Looking,
    /// Not found within the limit: "none nearby".
    NoneNearby,
}

impl Mark {
    pub fn text(&self) -> String {
        match self {
            Mark::At(_, s) => s.signed(),
            Mark::Looking => "…".to_string(),
            Mark::NoneNearby => "none nearby".to_string(),
        }
    }

    /// The row a press goes to.
    pub fn row(&self) -> Option<usize> {
        match self {
            Mark::At(r, _) => Some(*r),
            _ => None,
        }
    }
}

/// One row of the band.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Since {
    pub kind: Kind,
    pub label: String,
    pub mark: Mark,
}

/// The rows of row `n`'s Time band, in their fixed order: Prev, Module or
/// Process, Next, First, Break. A row with nothing to measure against is left out.
/// `looked`: what the look back found (None while it runs). `process`: the
/// name of the line's process, said in place of its `pid` when known.
pub fn band(space: &Space, n: usize, origin: Origin, looked: Option<Back>, process: Option<&str>) -> Vec<Since> {
    let Some(base) = space.timed_row(n) else { return Vec::new() };
    let Some(t) = space.own_time(base) else { return Vec::new() };
    let at = |r: usize| space.own_time(r).map(|from| Mark::At(r, Span::between(from, t)));
    let mut out = Vec::new();
    let mut push = |kind: Kind, label: String, mark: Option<Mark>| {
        if let Some(mark) = mark {
            out.push(Since { kind, label, mark });
        }
    };
    let prev = match back(space, base, LOOK_BACK, |_| true) {
        Back::At(r) => at(r),
        _ => None,
    };
    push(Kind::Prev, "Previous line".into(), prev);
    let same = || match looked {
        None => Some(Mark::Looking),
        Some(Back::At(r)) => at(r),
        Some(Back::TooFar) => Some(Mark::NoneNearby),
        Some(Back::Absent) => None,
    };
    match key_of(space, base) {
        Some(Key::Module(m)) => push(Kind::Module, format!("Previous {m}"), same()),
        Some(Key::Process(pid, _)) => {
            let who = process.map_or_else(|| format!("pid {pid}"), str::to_string);
            push(Kind::Process, format!("Previous {who}"), same());
        }
        None => {}
    }
    // The line below: how long until it, so measured the other way round.
    let after = next(space, n).and_then(|r| space.own_time(r).map(|to| Mark::At(r, Span::between(t, to))));
    push(Kind::Next, "Next line".into(), after);
    let first = (0..base).find(|&r| space.own_time(r).is_some()).and_then(at);
    push(Kind::First, "Since first line".into(), first);
    if let Origin::Break(Some(b)) = origin
        && b <= base
    {
        push(Kind::Break, "Since last Break".into(), (b..=base).find(|&r| space.own_time(r).is_some()).and_then(at));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::SpaceFile;
    use crate::parsed_file::ParsedFile;

    fn space(files: &[(&str, &str)]) -> Space {
        let files = files.iter().map(|(name, text)| SpaceFile::read(name.to_string(), name.into(), ParsedFile::from_text(text))).collect();
        Space::of_read("s".into(), files, crate::space::Reading::default(), 4, 2)
    }

    const ONE: &str = "2026-12-08 10:00:00.000 INFO [DB] open\n\
2026-12-08 10:00:01.000 INFO [API] request\n\
2026-12-08 10:00:01.240 INFO [DB] query\n\
    at db.Pool.run\n\
2026-12-08 10:00:01.252 WARN [API] slow\n\
2026-12-08 10:14:32.100 INFO [DB] close\n";

    fn said(b: &[Since]) -> Vec<(String, String)> {
        b.iter().map(|s| (s.label.clone(), s.mark.text())).collect()
    }

    fn pairs(v: &[(&str, &str)]) -> Vec<(String, String)> {
        v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    fn full(s: &Space, n: usize, origin: Origin) -> Vec<Since> {
        band(s, n, origin, Some(look(s, n, LOOK_BACK)), None)
    }

    #[test]
    fn a_line_between_two_others() {
        let s = space(&[("api.log", ONE)]);
        let b = full(&s, 4, Origin::Static);
        assert_eq!(said(&b), pairs(&[("Previous line", "+12 ms"), ("Previous API", "+252 ms"), ("Next line", "+14 m 30 s"), ("Since first line", "+1.3 s")]));
        assert_eq!(b.iter().map(|s| s.mark.row()).collect::<Vec<_>>(), vec![Some(2), Some(1), Some(5), Some(0)]);
    }

    #[test]
    fn what_has_nothing_to_measure_against_is_left_out() {
        let s = space(&[("api.log", ONE)]);
        assert_eq!(said(&full(&s, 0, Origin::Static)), pairs(&[("Next line", "+1 s")]), "the first line");
        assert_eq!(said(&full(&s, 5, Origin::Static)), pairs(&[("Previous line", "+14 m 30 s"), ("Previous DB", "+14 m 30 s"), ("Since first line", "+14 m 32 s")]), "the last line");
        let s = space(&[("plain.log", "just text\nmore text\n")]);
        assert_eq!(full(&s, 1, Origin::Static), Vec::new(), "no timestamp");
    }

    #[test]
    fn a_continuation_line_goes_by_its_parent_line() {
        let s = space(&[("api.log", ONE)]);
        assert_eq!(full(&s, 3, Origin::Static), full(&s, 2, Origin::Static));
        assert_eq!(said(&full(&s, 3, Origin::Static))[0], ("Previous line".to_string(), "+240 ms".to_string()));
    }

    #[test]
    fn looking_then_none_nearby() {
        let s = space(&[("api.log", ONE)]);
        let b = band(&s, 4, Origin::Static, None, None);
        assert_eq!((b[1].kind, b[1].mark.text()), (Kind::Module, "…".to_string()));
        // DB above row 5 is 3 rows up: a limit of 2 does not reach it.
        let looked = look(&s, 5, 2);
        assert_eq!(looked, Back::TooFar);
        let b = band(&s, 5, Origin::Static, Some(looked), None);
        assert_eq!((b[1].label.as_str(), b[1].mark.text(), b[1].mark.row()), ("Previous DB", "none nearby".to_string(), None));
    }

    #[test]
    fn no_module_no_pid_no_row_and_many_files_add_none() {
        let api = "2026-12-08 10:00:00.000 INFO [API] a\n2026-12-08 10:00:03.000 INFO [API] b\n";
        let worker = "2026-12-08 10:00:01.000 INFO plain one\n2026-12-08 10:00:02.500 INFO plain two\n";
        let s = space(&[("api.log", api), ("worker.log", worker)]);
        // Rows: api a, worker one, worker two, api b.
        assert_eq!(said(&full(&s, 3, Origin::Static)), pairs(&[("Previous line", "+500 ms"), ("Previous API", "+3 s"), ("Since first line", "+3 s")]));
        assert_eq!(full(&s, 2, Origin::Static).iter().map(|s| s.kind).collect::<Vec<_>>(), vec![Kind::Prev, Kind::Next, Kind::First]);
    }

    #[test]
    fn without_a_module_the_process_is_measured() {
        use crate::index::file::IndexedFile;
        let text = "2026-12-08 10:00:00.000 7 a\n2026-12-08 10:00:01.000 9 b\n2026-12-08 10:00:03.000 7 c\n";
        let format = crate::log_format::compile_template("%{TIMESTAMP:timestamp} %{INT:pid} %{GREEDY:message}").unwrap();
        let source = std::sync::Arc::new(crate::index::BytesSource::new(text.as_bytes().to_vec()));
        let options = crate::index::indexing::IndexOptions { format: Some(std::sync::Arc::new(format)), ..Default::default() };
        let parsed = ParsedFile::from_indexed(IndexedFile::index_now(source, options).unwrap());
        let s = Space::of_read("s".into(), vec![SpaceFile::read("p.log".into(), "p.log".into(), parsed)], crate::space::Reading::default(), 4, 2);
        assert_eq!(said(&full(&s, 2, Origin::Static)), pairs(&[("Previous line", "+2 s"), ("Previous pid 7", "+3 s"), ("Since first line", "+3 s")]));
        let b = band(&s, 2, Origin::Static, Some(look(&s, 2, LOOK_BACK)), Some("com.example.maps"));
        assert_eq!((b[1].kind, b[1].label.as_str()), (Kind::Process, "Previous com.example.maps"));
    }

    #[test]
    fn live_since_last_break_and_none_without_one() {
        let s = space(&[("app.log", ONE)]);
        let b = full(&s, 5, Origin::Break(Some(2)));
        assert_eq!(b.last().map(|s| (s.kind, s.mark.text())), Some((Kind::Break, "+14 m 30 s".to_string())));
        assert!(!full(&s, 5, Origin::Break(None)).iter().any(|s| s.kind == Kind::Break));
    }

    #[test]
    fn a_late_line_is_measured_from_the_row_above_with_a_minus() {
        use crate::index::view_rows::{ViewRows, pack};
        // Received: 10:00:00 (a), 09:59:58 (b, a Late Line), 10:00:09 (a).
        let files = vec![
            SpaceFile::read("a.log".into(), "a.log".into(), ParsedFile::from_text("2026-12-08 10:00:00 INFO a one\n2026-12-08 10:00:09 INFO a three\n")),
            SpaceFile::read("b.log".into(), "b.log".into(), ParsedFile::from_text("2026-12-08 09:59:58 INFO b late\n")),
        ];
        let rows = ViewRows::Merged(vec![pack(0, 0), pack(1, 0), pack(0, 1)].into());
        let s = Space::of_arrival_with("r".into(), files, rows, crate::space::Reading::default(), vec![None, None], 4, 2);
        assert_eq!(s.late(1), Some(2.0));
        let b = full(&s, 1, Origin::Static);
        assert_eq!(said(&b)[0], ("Previous line".to_string(), "\u{2212}2 s".to_string()));
        assert_eq!(b[0].mark.row(), Some(0));
        // The next row compares with the row above it, the Late Line.
        let b = full(&s, 2, Origin::Static);
        assert_eq!(said(&b)[0], ("Previous line".to_string(), "+11 s".to_string()));
    }
}
