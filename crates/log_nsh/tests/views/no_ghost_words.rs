//! Guard: no words in `ghost` (`faint-text-contrast` 01).
//!
//! `ghost` has a contrast of 1.6 to 2.5:1, and text to be read needs 4.5:1. It is for separators, dots and what is
//! off. A line that writes text (`ui(`, `mono(`, `text(`, `Op::Text`) and has `.ghost()` on it fails: use
//! `muted_foreground`, or `faint` where the words are secondary.
//!
//! A mark that is written as text says so on its line, `// ghost-ok: reason`, or is in `MARKS`. Only one line is
//! looked at: a color chosen some lines away from its text is not seen here.

use std::path::Path;

/// (file under `src/`, a part of the line, why it may stay `ghost`)
const MARKS: &[(&str, &str, &str)] = &[
    ("commands/tab.rs", "mono(pre)", "the mark before a line of the result"),
    ("filter/panel.rs", "ui(\"–\")", "between two values"),
    ("formats/editor/page.rs", "ui(\"›\")", "between the parts of a path"),
    ("kit/overlay.rs", "if enabled {", "an item of a menu that is off"),
    ("live/console/panel.rs", "mono(pre)", "the mark before a line of the console"),
    ("settings/keymap_page.rs", "ui(\"—\")", "in place of a shortcut"),
    ("shell/status_bar.rs", "dot(theme().ghost(), size::DOT)", "the dot; its words have their own color"),
    ("shell/title.rs", "ui(\"/\")", "between the parts of a path"),
    ("view/grid/row.rs", "log_mono(\"_\")", "a continued row"),
];

const WRITERS: &[&str] = &["ui(", "mono(", "log_mono(", "text(", "Op::Text"];

/// Whether `line` has `call` as a whole word that is not a method.
fn has_call(line: &str, call: &str) -> bool {
    line.match_indices(call).any(|(i, _)| i == 0 || !matches!(line.as_bytes()[i - 1], b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'.'))
}

/// Whether the line writes text and has `ghost` on it, with no reason given.
fn writes_in_ghost(line: &str) -> bool {
    if line.trim_start().starts_with("//") {
        return false;
    }
    let (code, comment) = line.split_once(" // ").unwrap_or((line, ""));
    let said = comment.split_once("ghost-ok:").is_some_and(|(_, why)| why.trim().chars().count() >= 3);
    !said && code.contains(".ghost()") && WRITERS.iter().any(|w| has_call(code, w))
}

fn look(root: &Path, dir: &Path, found: &mut Vec<(String, usize, String)>) {
    for e in std::fs::read_dir(dir).expect("src folder") {
        let p = e.expect("entry").path();
        if p.is_dir() {
            look(root, &p, found);
            continue;
        }
        let rel = p.strip_prefix(root).expect("under src").to_string_lossy().replace('\\', "/");
        if !rel.ends_with(".rs") {
            continue;
        }
        let src = std::fs::read_to_string(&p).expect("source");
        found.extend(src.lines().enumerate().filter(|(_, l)| writes_in_ghost(l)).map(|(i, l)| (rel.clone(), i + 1, l.trim().to_string())));
    }
}

#[test]
fn no_words_are_written_in_ghost() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    look(&root, &root, &mut found);
    let is_mark = |file: &str, line: &str| MARKS.iter().any(|(f, part, _)| *f == file && line.contains(part));
    let mut wrong: Vec<String> = found
        .iter()
        .filter(|(file, _, line)| !is_mark(file, line))
        .map(|(file, n, line)| format!("src/{file}:{n}: words in `ghost`, use `muted_foreground` or `faint` (a mark: `// ghost-ok: reason`): {line}"))
        .collect();
    for (file, part, why) in MARKS {
        if !found.iter().any(|(f, _, line)| f == file && line.contains(part)) {
            wrong.push(format!("{file}: `{part}` ({why}) is not there any more, take it out of MARKS"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn it_sees_text_in_ghost_and_leaves_marks_alone() {
    for bad in [
        r#".child(ui("Not run").text_xs().text_color(theme().ghost()))"#,
        r#"mono(path).text_color(theme().ghost())"#,
        r#"t.child(text(s).text_color(theme().ghost())); // a note"#,
        r#"ops.push(Op::Text { x, y, text: n, color: pal.ghost() });"#,
        r#"ui("a").text_color(theme().ghost()) // ghost-ok:"#,
    ] {
        assert!(writes_in_ghost(bad), "{bad}");
    }
    for good in [
        r#"dot(theme().ghost(), size::DOT)"#,
        r#"icon(Lucide::Pin, size::ICON).text_color(theme().ghost())"#,
        r#"ui("a").text_color(theme().faint())"#,
        r#"ui("·").text_color(theme().ghost()) // ghost-ok: a separator"#,
        r#"// ui("a").text_color(theme().ghost())"#,
    ] {
        assert!(!writes_in_ghost(good), "{good}");
    }
}
