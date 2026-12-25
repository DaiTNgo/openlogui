//! `!` lines of the Terminal as one step of a command that does what they did: a step starts in the
//! home folder and shares no shell with another, so the folder is put before them, and they are joined.

/// The folder and home of a shell.
pub(crate) type Place = (String, String);

/// A `!` line that ran, to be part of a step.
#[derive(Clone, Copy)]
pub(crate) struct Ran<'a> {
    /// The line without its `!`.
    pub text: &'a str,
    /// Where the shell was when it got the line; `None`: the login folder, or no shell of the Terminal's.
    pub from: Option<&'a Place>,
    /// Where the shell was when the line ended, if it told.
    pub to: Option<&'a Place>,
}

/// `lines`, in the order they were typed, as one step: ` && ` between them, so that the first failure
/// stops the rest, and the folder before the first and before each typed in another one.
/// Each but the last must be [`joinable`].
pub(crate) fn step_of(lines: &[Ran]) -> String {
    let mut parts = Vec::new();
    let mut before: Option<&Ran> = None;
    for l in lines {
        let cd = match before {
            None => cd_to(l.from),
            Some(b) if stays(b, l) => None,
            Some(_) => Some(cd_to(l.from).unwrap_or_else(|| "cd ~".to_string())),
        };
        parts.extend(cd);
        parts.push(l.text.trim().to_string());
        before = Some(l);
    }
    if parts.len() > 1 {
        // `cd x && a || b` would run `b` when there is no `x`.
        parts.iter_mut().for_each(|p| *p = grouped(p));
    }
    parts.join(" && ")
}

/// Whether ` && ` and another line can follow `line`: not after one that ends with `&`, `|` or `\`, nor
/// one with a comment or a here-document, which would take the next line in.
pub(crate) fn joinable(line: &str) -> bool {
    let s = scan(line.trim());
    !s.open && s.comment.is_none()
}

/// The shell is where `next` was typed once `line` ended.
fn stays(line: &Ran, next: &Ran) -> bool {
    match (line.to, next.from) {
        (Some(a), Some(b)) => a.0 == b.0,
        // Neither ran in the Terminal's own shell: each started at home, and only a `cd` leaves it.
        (None, None) => !line.text.split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "cd" | "pushd" | "popd")),
        _ => false,
    }
}

/// `cd …` from the home folder to `place`; `None` when it is home, or not known. A folder under home is
/// said as `~/…`, so the step fits another user too.
fn cd_to(place: Option<&Place>) -> Option<String> {
    let (dir, home) = place.filter(|(dir, home)| dir != home && !dir.is_empty())?;
    // Outside the quotes: a quoted `~` is no home.
    let (tilde, rest) = match dir.strip_prefix(&format!("{home}/")).filter(|_| home.len() > 1) {
        Some(rest) => ("~/", rest),
        None => ("", dir.as_str()),
    };
    let plain = rest.chars().all(|c| c.is_ascii_alphanumeric() || "/._-+,:@%".contains(c));
    let rest = if plain { rest.to_string() } else { super::shell::quote(rest) };
    Some(format!("cd {tilde}{rest}"))
}

/// `line` in `{ …; }` when it is several commands that ` && ` would take apart.
fn grouped(line: &str) -> String {
    let s = scan(line);
    // What is after the last command: a `;`, or a comment, which would hide the `}`.
    let whole = |at: Option<usize>| at.map_or(line, |at| &line[..at]).trim_end();
    if !s.several {
        return whole(s.ended).to_string();
    }
    let line = whole(s.ended.or(s.comment));
    if s.background {
        return format!("{{ {line} }}");
    }
    if s.open {
        return line.to_string();
    }
    format!("{{ {line}; }}")
}

/// What [`scan`] finds in a line, outside its quotes.
#[derive(Default)]
struct Scan {
    /// A `;`, `||` or `&` with more after it.
    several: bool,
    /// Where the `;` starts that nothing but a comment comes after (not an escaped one).
    ended: Option<usize>,
    /// The last command is sent to the background: it ends with `&`.
    background: bool,
    /// Where a `#` comment starts.
    comment: Option<usize>,
    /// The line goes on after its end: it ends with an operator or `\`, or has a here-document or a
    /// quote that is not closed.
    open: bool,
}

/// Reads `line` as a shell does, as far as [`Scan`] needs it.
fn scan(line: &str) -> Scan {
    let b = line.as_bytes();
    let mut s = Scan::default();
    let mut quote: Option<u8> = None;
    // An operator that takes a line apart, waiting for more after it.
    let mut parted = false;
    let mut i = 0;
    while i < b.len() {
        let (c, last, next) = (b[i], if i == 0 { b' ' } else { b[i - 1] }, b.get(i + 1).copied());
        if let Some(q) = quote {
            match c {
                b'\\' if q == b'"' => i += 1,
                _ if c == q => quote = None,
                _ => {}
            }
            i += 1;
            continue;
        }
        match c {
            b'#' if b" \t;&|()".contains(&last) => {
                s.comment = Some(i);
                break;
            }
            b' ' | b'\t' => {
                i += 1;
                continue;
            }
            _ => {}
        }
        s.several |= parted;
        parted = false;
        s.background = false;
        if c != b';' {
            s.ended = None;
        }
        s.open = false;
        match (c, next) {
            (b'\\', None) => s.open = true,
            (b'\\', _) => i += 1,
            (b'\'' | b'"' | b'`', _) => quote = Some(c),
            (b';', _) => {
                parted = true;
                s.ended = s.ended.or(Some(i));
            }
            (b'|', Some(b'|')) => {
                (parted, s.open) = (true, true);
                i += 1;
            }
            (b'&', Some(b'&')) => {
                s.open = true;
                i += 1;
            }
            // `|&` is a pipe.
            (b'|', n) => {
                s.open = true;
                i += usize::from(n == Some(b'&'));
            }
            // `2>&1`, `<&3`, `&>out` send output, and part nothing.
            (b'&', n) if b"<>".contains(&last) || n == Some(b'>') => {}
            (b'&', _) => (parted, s.open, s.background) = (true, true, true),
            (b'<', Some(b'<')) if b.get(i + 2) == Some(&b'<') => i += 2,
            (b'<', Some(b'<')) => {
                s.open = true;
                return s;
            }
            _ => {}
        }
        i += 1;
    }
    s.open |= quote.is_some();
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(dir: &str) -> Place {
        (dir.to_string(), "/home/u".to_string())
    }

    /// Lines typed in the folder given with each, which none of them leaves.
    fn joined(lines: &[(&str, &str)]) -> String {
        let places: Vec<Place> = lines.iter().map(|(dir, _)| place(dir)).collect();
        let ran: Vec<Ran> = lines.iter().zip(&places).map(|((_, text), p)| Ran { text, from: Some(p), to: Some(p) }).collect();
        step_of(&ran)
    }

    #[test]
    fn a_step_starts_where_its_line_was_typed() {
        let one = |from: Option<&Place>| step_of(&[Ran { text: "./deploy.sh", from, to: from }]);
        let at = |dir: &str, home: &str| one(Some(&(dir.to_string(), home.to_string())));
        assert_eq!(one(None), "./deploy.sh");
        assert_eq!(at("/home/u", "/home/u"), "./deploy.sh");
        assert_eq!(at("/home/u/app", "/home/u"), "cd ~/app && ./deploy.sh");
        assert_eq!(at("/home/user2", "/home/u"), "cd /home/user2 && ./deploy.sh");
        assert_eq!(at("/srv/api", "/home/u"), "cd /srv/api && ./deploy.sh");
        // Android's home is `/`, or none is told.
        assert_eq!(at("/sdcard", "/"), "cd /sdcard && ./deploy.sh");
        assert_eq!(at("/sdcard", ""), "cd /sdcard && ./deploy.sh");
        assert_eq!(at("/home/u/my app", "/home/u"), "cd ~/'my app' && ./deploy.sh");
        assert_eq!(at("/srv/it's", "/home/u"), r"cd '/srv/it'\''s' && ./deploy.sh");
        // Whole, however long: the prompt's words are cut.
        let long = format!("/srv/{}", "a".repeat(60));
        assert_eq!(at(&long, "/home/u"), format!("cd {long} && ./deploy.sh"));
    }

    #[test]
    fn lines_are_joined_in_one_shell() {
        assert_eq!(joined(&[("/home/u/app", "export TAG=v2.4"), ("/home/u/app", "./deploy.sh staging")]), "cd ~/app && export TAG=v2.4 && ./deploy.sh staging");
        assert_eq!(joined(&[("/home/u", "make"), ("/srv", "ls"), ("/srv", "du"), ("/home/u", "id")]), "make && cd /srv && ls && du && cd ~ && id");
    }

    #[test]
    fn the_folder_a_line_leaves_the_shell_in_counts() {
        let (home, sub) = (place("/home/u"), place("/home/u/sub"));
        let first = Ran { text: "cd sub && make", from: Some(&home), to: Some(&sub) };
        assert_eq!(step_of(&[first, Ran { text: "ls", from: Some(&sub), to: Some(&sub) }]), "cd sub && make && ls");
        assert_eq!(step_of(&[first, Ran { text: "ls", from: Some(&home), to: Some(&home) }]), "cd sub && make && cd ~ && ls");
        // On its own, a line starts at home.
        let own = |text| Ran { text, from: None, to: None };
        assert_eq!(step_of(&[own("make"), own("ls")]), "make && ls");
        assert_eq!(step_of(&[own("cd sub && make"), own("ls")]), "cd sub && make && cd ~ && ls");
    }

    #[test]
    fn several_commands_keep_their_meaning() {
        let after = |text: &str| joined(&[("/srv", text)]);
        assert_eq!(after("a; b"), "cd /srv && { a; b; }");
        assert_eq!(after("a || b"), "cd /srv && { a || b; }");
        assert_eq!(after("a & b"), "cd /srv && { a & b; }");
        assert_eq!(after("a; b &"), "cd /srv && { a; b & }");
        assert_eq!(after("a; b # why"), "cd /srv && { a; b; }");
        assert_eq!(after("a;"), "cd /srv && a");
        assert_eq!(after("a && b | c 2>&1"), "cd /srv && a && b | c 2>&1");
        assert_eq!(after("echo 'a; b' \"c || d\" e\\;f"), "cd /srv && echo 'a; b' \"c || d\" e\\;f");
        // An escaped `;` or `&` is a word of the command.
        assert_eq!(after("find . -exec ls {} \\;"), "cd /srv && find . -exec ls {} \\;");
        assert_eq!(after("find . -exec ls {} \\; ;"), "cd /srv && find . -exec ls {} \\;");
        assert_eq!(after("a; find . -exec ls {} \\;"), "cd /srv && { a; find . -exec ls {} \\;; }");
        assert_eq!(after("ls; echo \\&"), "cd /srv && { ls; echo \\&; }");
        assert_eq!(joined(&[("/home/u", "find . -exec ls {} \\;"), ("/home/u", "b")]), "find . -exec ls {} \\; && b");
        // The last line, as it was typed.
        assert_eq!(after("serve &"), "cd /srv && serve &");
        assert_eq!(joined(&[("/home/u", "a; b # why")]), "a; b # why");
        assert_eq!(joined(&[("/home/u", "a; b"), ("/home/u", "c")]), "{ a; b; } && c");
    }

    #[test]
    fn lines_that_nothing_can_follow() {
        for no in ["serve &", "a |", "a ||", "a &&", "a \\", "a # why", "# why", "cat <<EOF", "cat <<-'E'", "echo 'a"] {
            assert!(!joinable(no), "{no}");
        }
        for yes in ["a", "a; b", "a;", "a || b", "a & b", "echo '# a' \"&\"", "echo a#b $#", "echo '&'", "echo \\&", "a 2>&1", "a &>out", "cat <<< x", "echo \"it's\""] {
            assert!(joinable(yes), "{yes}");
        }
    }
}
