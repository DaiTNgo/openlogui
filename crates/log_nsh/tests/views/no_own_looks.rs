//! Guard: a feature does not draw its own component (`nsh-base-components` 12 and 19, ADR-0047).
//!
//! A look is written once, in `src/kit/`. This counts, per file outside `kit/`, what a feature draws by hand.
//! `CEILINGS` holds today's counts: they can only go down. A file that is not listed may have none.
//!
//! - `press`: `.on_press(` / `.on_mouse_down(` on a box made here (`view()`, `row_btn()`, …). Use `btn`, `ibtn`, `link_btn`…
//! - `surface`: a `view()` with rounded corners and an edge or a ground. Use `card`, `pill`, `chip`…
//! - `input`: a bare `input()`. Use `field`, `bare_field`, or `text_input` for a look of its own.
//! - `sans`: `text(..).font_family(sans())`. Use `note`, `note_line`, `ui`.
//! - `token-ok`: a size of its own. Use `kit::size`.
//!
//! What is left is a row with its own content, or a drawing of the domain (the grid, rulers, the waterfall, the Terminal).

use std::collections::BTreeMap;
use std::path::Path;

const KINDS: [&str; 5] = ["press", "surface", "input", "sans", "token-ok"];

/// (file under `src/`, press, surface, input, sans, token-ok)
const CEILINGS: &[(&str, [usize; 5])] = &[
    ("commands/tab.rs", [1, 2, 0, 0, 0]),
    ("compare/picker.rs", [0, 1, 0, 0, 1]),
    ("compare/view.rs", [1, 0, 0, 0, 2]),
    ("devices/add_dialog.rs", [0, 0, 0, 0, 3]),
    ("devices/dock.rs", [1, 1, 0, 1, 1]),
    ("devices/files/dialogs.rs", [1, 0, 0, 0, 0]),
    ("devices/files/list.rs", [1, 0, 0, 0, 0]),
    ("devices/files/rows.rs", [1, 1, 0, 0, 0]),
    ("devices/files/transfers.rs", [0, 2, 0, 0, 0]),
    ("devices/form_index.rs", [0, 1, 0, 0, 3]),
    ("devices/logcat_advanced.rs", [1, 0, 0, 0, 2]),
    ("devices/settings/connect.rs", [0, 0, 0, 0, 1]),
    ("devices/settings/pair.rs", [0, 1, 0, 0, 2]),
    ("devices/settings/route.rs", [0, 0, 0, 0, 1]),
    ("devices/settings/sign_in.rs", [0, 0, 0, 0, 1]),
    ("devices/settings/test_foot.rs", [0, 0, 0, 0, 2]),
    ("files/picker/parts.rs", [0, 0, 0, 0, 14]),
    ("focus/patterns/details.rs", [0, 0, 0, 0, 1]),
    ("focus/patterns/list.rs", [1, 0, 0, 0, 1]),
    ("formats/editor/page.rs", [0, 2, 0, 0, 0]),
    ("formats/editor/telemetry.rs", [1, 0, 0, 0, 0]),
    ("highlight/format_templates.rs", [0, 1, 0, 0, 0]),
    ("highlight/panel.rs", [1, 1, 0, 0, 0]),
    ("live/console/panel.rs", [1, 0, 0, 0, 0]),
    ("live/edit.rs", [0, 0, 0, 0, 1]),
    ("live/picker.rs", [1, 0, 0, 0, 0]),
    ("live/sources.rs", [0, 0, 0, 0, 3]),
    ("marks/bookmarks.rs", [2, 0, 0, 0, 0]),
    ("mcp/settings_block.rs", [0, 0, 0, 0, 1]),
    ("otel/traces/detail.rs", [0, 0, 0, 0, 1]),
    ("otel/traces/layout.rs", [0, 0, 0, 0, 2]),
    ("otel/traces/list.rs", [0, 0, 0, 0, 3]),
    ("otel/traces/waterfall.rs", [1, 0, 0, 0, 1]),
    ("palette/card.rs", [0, 0, 0, 0, 1]),
    ("settings/appearance.rs", [0, 0, 0, 0, 2]),
    ("settings/font_picker.rs", [0, 0, 0, 0, 1]),
    ("settings/keymap_page.rs", [1, 0, 0, 0, 0]),
    ("settings/page.rs", [0, 0, 0, 1, 1]),
    ("settings/row.rs", [0, 0, 0, 0, 1]),
    ("shell/bottom_tabs.rs", [0, 0, 0, 0, 1]),
    ("shell/bottom_view.rs", [0, 4, 0, 0, 0]),
    ("shell/start.rs", [0, 0, 0, 1, 0]),
    ("shell/status_bar.rs", [0, 0, 0, 0, 1]),
    ("shell/tab_bar.rs", [1, 2, 0, 0, 0]),
    // The bare spot that takes the second click of a double click: nothing to see.
    ("shell/tab_strip.rs", [1, 0, 0, 0, 0]),
    ("view/bar.rs", [0, 1, 0, 0, 0]),
    ("view/grid/gutter.rs", [2, 1, 0, 0, 0]),
    ("view/grid/header.rs", [0, 0, 0, 1, 0]),
    ("view/grid/list.rs", [1, 0, 0, 0, 0]),
    ("view/grid/ruler_lanes.rs", [1, 0, 0, 0, 0]),
    ("view/nav.rs", [0, 0, 0, 1, 0]),
    ("view/ruler_lens.rs", [0, 1, 0, 0, 3]),
    ("view/share.rs", [0, 1, 0, 0, 3]),
];

const BOXES: &[&str] = &["view()", "row_btn()", "btn_face(", "pressable()"];

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Where the bracket at `open` closes (just after it). Strings are skipped.
fn after_group(s: &[u8], open: usize) -> usize {
    let (mut depth, mut i) = (0usize, open);
    while i < s.len() {
        match s[i] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            b'"' => {
                i += 1;
                while i < s.len() && s[i] != b'"' {
                    i += if s[i] == b'\\' { 2 } else { 1 };
                }
            }
            _ => {}
        }
        i += 1;
    }
    s.len()
}

/// The methods called on the expression that ends at `i`: `(name, its arguments)`.
fn chain(src: &str, mut i: usize) -> Vec<(&str, &str)> {
    let s = src.as_bytes();
    let mut out = Vec::new();
    loop {
        while i < s.len() && s[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= s.len() || s[i] != b'.' {
            return out;
        }
        let from = i + 1;
        let mut to = from;
        while to < s.len() && is_ident(s[to]) {
            to += 1;
        }
        if to >= s.len() || s[to] != b'(' {
            return out;
        }
        i = after_group(s, to);
        out.push((&src[from..to], &src[to..i]));
    }
}

/// Every place `call` starts, as a whole word.
fn calls<'a>(src: &'a str, call: &'a str) -> impl Iterator<Item = usize> + 'a {
    src.match_indices(call).map(|(i, _)| i).filter(move |&i| i == 0 || !is_ident(src.as_bytes()[i - 1]) && src.as_bytes()[i - 1] != b'.')
}

fn count(src: &str) -> [usize; 5] {
    let marks = src.matches("token-ok").count();
    // Comments go: a `//` line in a chain would end it, and prose may name a call.
    let code: String = src.lines().map(|l| if l.trim_start().starts_with("//") { "" } else { l.split(" // ").next().unwrap_or(l) }).collect::<Vec<_>>().join("\n");
    let mut n = [0, 0, 0, 0, marks];
    for b in BOXES {
        for i in calls(&code, b) {
            let open = i + b.find('(').expect("a call");
            let methods = chain(&code, after_group(code.as_bytes(), open));
            let has = |f: &dyn Fn(&str) -> bool| methods.iter().any(|(m, _)| f(m));
            n[0] += has(&|m| m == "on_press" || m == "on_mouse_down") as usize;
            n[1] += (*b == "view()" && has(&|m| m.starts_with("rounded")) && has(&|m| m == "bg" || m.starts_with("border"))) as usize;
        }
    }
    n[2] = calls(&code, "input()").count();
    for i in calls(&code, "text(") {
        n[3] += chain(&code, after_group(code.as_bytes(), i + 4)).iter().any(|(m, a)| *m == "font_family" && *a == "(sans())") as usize;
    }
    n
}

fn collect(root: &Path, dir: &Path, out: &mut BTreeMap<String, [usize; 5]>) {
    for e in std::fs::read_dir(dir).expect("src folder") {
        let p = e.expect("entry").path();
        let rel = p.strip_prefix(root).expect("under src").to_string_lossy().replace('\\', "/");
        if p.is_dir() {
            if rel != "kit" {
                collect(root, &p, out);
            }
        } else if rel.ends_with(".rs") {
            let n = count(&std::fs::read_to_string(&p).expect("source"));
            if n != [0; 5] {
                out.insert(rel, n);
            }
        }
    }
}

#[test]
fn features_draw_no_new_component_of_their_own() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = BTreeMap::new();
    collect(&root, &root, &mut found);
    let ceilings: BTreeMap<&str, [usize; 5]> = CEILINGS.iter().copied().collect();
    let mut wrong = Vec::new();
    for (file, n) in &found {
        let max = ceilings.get(file.as_str()).copied().unwrap_or_default();
        for (k, kind) in KINDS.iter().enumerate() {
            if n[k] > max[k] {
                wrong.push(format!("{file}: {kind} {} (at most {}): build it from `kit`, or add the look there", n[k], max[k]));
            }
        }
    }
    for (file, max) in &ceilings {
        let n = found.get(*file).copied().unwrap_or_default();
        if (0..5).any(|k| n[k] < max[k]) {
            wrong.push(format!("{file}: fewer than its ceiling now, lower it to {n:?}"));
        }
    }
    if !wrong.is_empty() {
        let today: String = found.iter().map(|(f, n)| format!("    (\"{f}\", {n:?}),\n")).collect();
        panic!("{}\n\nToday's counts:\n{today}", wrong.join("\n"));
    }
}

#[test]
fn it_counts_hand_made_controls_and_not_kit_ones() {
    let own = r#"
        view().px_2() // a note
            .rounded_md()
            .bg(theme().accent)
            // why
            .on_press(move || go("a ) b"))
            .child(text(t).text_xs().font_family(sans()));
        input().flex_1();
        let w = 3.0; // token-ok: only here
    "#;
    assert_eq!(count(own), [1, 1, 1, 1, 1]);
    let kit = r#"
        view().gap_2().child(btn("Save", "save").on_press(save)).child(field().value(v)).child(note(t, NoteTone::Hint));
        w.input();
    "#;
    assert_eq!(count(kit), [0; 5]);
}

/// Whether a box made here takes a press and has a `switch(` or a `checkbox(` among its parts.
fn presses_around_a_control(code: &str) -> bool {
    BOXES.iter().any(|b| {
        calls(code, b).any(|i| {
            let methods = chain(code, after_group(code.as_bytes(), i + b.find('(').expect("a call")));
            methods.iter().any(|(m, _)| *m == "on_press" || *m == "on_mouse_down")
                && methods.iter().any(|(_, a)| calls(a, "switch(").next().is_some() || calls(a, "checkbox(").next().is_some())
        })
    })
}

/// A row with a switch or a tick is one Tab stop and toggles once (`ui-behaviors/03`): give the control its row as
/// `.label(..)`. A press on a box made by hand around it would be a second one.
#[test]
fn a_row_with_a_switch_or_a_tick_is_one_tab_stop() {
    fn look(dir: &Path, wrong: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).expect("src folder") {
            let p = e.expect("entry").path();
            if p.is_dir() {
                if !p.ends_with("src/kit") {
                    look(&p, wrong);
                }
                continue;
            }
            let src = std::fs::read_to_string(&p).unwrap_or_default();
            let code: String = src.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
            if presses_around_a_control(&code) {
                wrong.push(p.display().to_string());
            }
        }
    }
    assert!(presses_around_a_control(r#"row_btn().on_press(flip).child(dynamic(move || switch(name, id).checked(on).on_change(f)))"#));
    assert!(!presses_around_a_control(r#"view().child(switch(name, id).label(row).on_change(f)); row_btn().on_press(go).child(p.switch(key))"#));
    let mut wrong = Vec::new();
    look(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut wrong);
    assert!(wrong.is_empty(), "give the switch or checkbox its row as .label(..): {wrong:?}");
}

/// The system's corrections are on by default (nsh 0.11 applies them on Windows too): the one `input()`
/// of this app, `kit::text_input`, turns them off. `kit` is looked at here, unlike above.
#[test]
fn every_text_input_has_the_system_s_corrections_off() {
    fn look(root: &Path, dir: &Path, found: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).expect("src folder") {
            let p = e.expect("entry").path();
            if p.is_dir() {
                look(root, &p, found);
                continue;
            }
            let src = std::fs::read_to_string(&p).unwrap_or_default();
            let code: String = src.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
            let rel = p.strip_prefix(root).expect("under src").to_string_lossy().replace('\\', "/");
            found.extend(calls(&code, "input()").map(|i| format!("{rel}: {}", code[i..].lines().next().unwrap_or_default())));
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    look(&root, &root, &mut found);
    assert_eq!(found, ["kit/fields.rs: input().auto_correct(false)"], "start a text field from `kit::text_input()`");
}

/// Files that show the pointing hand, each on a link to outside the app (ADR-0047). None today.
const HANDS: [&str; 0] = [];

/// A control keeps the arrow. `kit` is looked at here too.
#[test]
fn the_pointing_hand_is_only_on_links_to_outside_the_app() {
    fn look(root: &Path, dir: &Path, found: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).expect("src folder") {
            let p = e.expect("entry").path();
            if p.is_dir() {
                look(root, &p, found);
                continue;
            }
            let src = std::fs::read_to_string(&p).unwrap_or_default();
            let rel = p.strip_prefix(root).expect("under src").to_string_lossy().replace('\\', "/");
            if HANDS.contains(&rel.as_str()) {
                continue;
            }
            let hands = src.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//") && ["cursor_pointer", "Cursor::Pointer", "cursor-pointer"].iter().any(|h| l.contains(h)));
            found.extend(hands.map(|(i, l)| format!("{rel}:{}: {}", i + 1, l.trim())));
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    look(&root, &root, &mut found);
    assert!(found.is_empty(), "a control keeps the arrow; resize, grab and text cursors are fine:\n{}", found.join("\n"));
}
