//! No menu item without a Command (mcp-parity 16, ADR-0025: an agent may do what the user can).
//!
//! `tests/menu_items.txt` has a line for each menu item of the source, saying how an agent does the same:
//! `<answer> <- <file>: <label as written>`. The answer is the Commands' ids, or `user: <why no Command>`, or
//! `gap: <ticket>` for one still missing, or `listed: <where>` for the inside of a helper whose items have lines of
//! their own. A new item fails here until its line is added.
//!
//! Seen: what the menu builders ([`BUILDERS`]) are called with, the Log Spaces menu's `Item { label: … }`, and the
//! items of a file's own `let item = |label…`. Not seen: buttons and drags; a new value of an item whose label is
//! worked out (one line stands for all of them); the choices of a `dropdown` field. The menu bar
//! (`shell/app_menu.rs`) is made of Command ids already.

use crate::agent_commands::off_ui;
use crate::command_dialogs::{Setup, setup};
use log_nsh::mcp::view_testing as vt;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const BUILDERS: &[&str] = &["MenuItem::new(", "menu_row(", "menu_row_with(", "menu_check_row(", "menu_choice_row("];
/// A closure of a file that makes the items of its menu, and the call of it.
const LOCAL: (&str, &str) = ("let item = |label", "item(");
/// The menus' own parts and the menu bar.
const LEFT_OUT: &[&str] = &["kit/", "shell/app_menu.rs"];
/// A label longer than this is cut in the list.
const LABEL_MAX: usize = 90;

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The expression at the start of `s`, up to the `,` or closing bracket after it, on one line.
fn expression(s: &str) -> String {
    let (mut depth, mut text, mut skip) = (0, false, false);
    let mut end = s.len();
    for (i, c) in s.char_indices() {
        if text {
            match c {
                _ if skip => skip = false,
                '\\' => skip = true,
                '"' => text = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => text = true,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' | ',' if depth == 0 => {
                end = i;
                break;
            }
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
    }
    let one = s[..end].split_whitespace().collect::<Vec<_>>().join(" ");
    match one.char_indices().nth(LABEL_MAX) {
        Some((i, _)) => format!("{}…", &one[..i]),
        None => one,
    }
}

/// The labels of the menu items `source` makes, as written.
fn labels(source: &str) -> Vec<String> {
    let source = source.split("#[cfg(test)]\nmod tests").next().unwrap_or_default();
    // Comments name the builders too.
    let source: String = source.lines().filter(|l| !l.trim_start().starts_with("//")).flat_map(|l| [l, "\n"]).collect();
    let mut calls = BUILDERS.to_vec();
    if source.contains(LOCAL.0) {
        calls.push(LOCAL.1);
    }
    let mut found = Vec::new();
    for call in calls {
        for (at, _) in source.match_indices(call) {
            let before = &source[..at];
            // `row_menu_row(` is another function, `fn menu_row(` is not a call.
            if !before.ends_with(is_word) && !before.ends_with("fn ") {
                found.push((at, expression(&source[at + call.len()..])));
            }
        }
    }
    for (at, open) in source.match_indices("Item {") {
        let before = &source[..at];
        if before.ends_with(is_word) || before.ends_with("::") || before.ends_with("struct ") {
            continue;
        }
        let body = &source[at + open.len()..];
        // `sub` is the first field of the Log Spaces menu's `Item` (another `Item` is not a menu's); with one it is
        // the head of a submenu, whose items are seen where they are made.
        if body.trim_start().starts_with("sub: None")
            && let Some(label) = body.find("label")
        {
            found.push((at, expression(body[label + "label".len()..].trim_start_matches(':').trim_start())));
        }
    }
    found.sort();
    found.into_iter().map(|(_, l)| l).collect()
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// Every menu item of `src/`: `<file>: <label>`, one of each for the items that read the same.
fn items() -> Vec<String> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut all = Vec::new();
    files(&src, &mut all);
    all.sort();
    let mut out = Vec::new();
    for path in all {
        let name = path.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/");
        if !LEFT_OUT.iter().any(|l| name.starts_with(l)) {
            out.extend(labels(&std::fs::read_to_string(&path).unwrap()).into_iter().map(|l| format!("{name}: {l}")));
        }
    }
    out
}

/// The lines of the list: the answer and the item.
fn listed() -> Vec<(&'static str, &'static str)> {
    include_str!("../menu_items.txt")
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| l.split_once(" <- ").unwrap_or_else(|| panic!("no ` <- ` in: {l}")))
        .collect()
}

fn counts<'a>(items: impl Iterator<Item = &'a str>) -> BTreeMap<&'a str, i32> {
    let mut out = BTreeMap::new();
    for i in items {
        *out.entry(i).or_default() += 1;
    }
    out
}

#[test]
fn every_menu_item_says_how_an_agent_does_the_same() {
    let items = items();
    let (made, said) = (counts(items.iter().map(String::as_str)), counts(listed().into_iter().map(|(_, i)| i)));
    let more = |a: &BTreeMap<&str, i32>, b: &BTreeMap<&str, i32>| -> String {
        a.iter().filter(|(i, n)| **n > b.get(*i).copied().unwrap_or(0)).map(|(i, _)| format!("\n  <- {i}")).collect()
    };
    let (new, gone) = (more(&made, &said), more(&said, &made));
    assert!(
        new.is_empty(),
        "Menu items with no line in tests/menu_items.txt. Give each a Command an agent can run and add `<id> <- …`, or \
         `user: <why> <- …` when only the user may do it (.scratch/mcp-parity/README.md):{new}"
    );
    assert!(gone.is_empty(), "Lines of tests/menu_items.txt with no such menu item any more: remove them:{gone}");
}

#[test]
fn the_commands_the_menu_items_name_are_there() {
    let _serial = crate::serial();
    vt::enable();
    let Setup { mut app, root, .. } = setup("menu_parity");
    let ids: BTreeSet<String> = off_ui(&mut app, vt::registry()).into_iter().map(|c| c.id).collect();
    let mut bad = String::new();
    for (answer, item) in listed() {
        let ok = match answer.split_once(": ") {
            Some(("user" | "gap" | "listed", why)) => !why.trim().is_empty(),
            Some(_) => false,
            None => !answer.trim().is_empty() && answer.split_whitespace().all(|id| ids.contains(id)),
        };
        if !ok {
            bad += &format!("\n  {answer} <- {item}");
        }
    }
    assert!(bad.is_empty(), "Not a Command, `user: why`, `gap: ticket` or `listed: where`:{bad}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_scan_sees_each_way_an_item_is_made() {
    let source = r##"
// MenuItem::new("in a comment")
fn menu_row(label: &str) {}
let item = |label: &str| menu_row(label.to_string(), "");
let a = [MenuItem::new("Plain, with a comma"), MenuItem::new(format!("Hide {column} “{}”", f(a, b))).on_select(go)];
list.child(item("Local", 1)).child(menu_check_row(
    "On its own line",
    on,
));
out.push(Item { sub: None, label: if stopped {
    "Resume"
} else { "Stop" }, sep });
out.push(Item { sub: Some(items), label: "The head of a submenu", sep });
out.push(Item { value, label: "no menu" });
#[cfg(test)]
mod tests { fn t() { MenuItem::new("in a test"); } }
"##;
    let want = [
        "label.to_string()",
        "\"Plain, with a comma\"",
        "format!(\"Hide {column} “{}”\", f(a, b))",
        "\"Local\"",
        "\"On its own line\"",
        "if stopped { \"Resume\" } else { \"Stop\" }",
    ];
    assert_eq!(labels(source), want);
}
