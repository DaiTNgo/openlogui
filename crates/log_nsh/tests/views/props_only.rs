//! Guard: a kit component is set by its props; a screen says only where it stands (ADR-0047).
//!
//! In a method chain that starts at a kit component, outside `kit/`, this counts the style calls that are neither a
//! prop nor placement. `CEILINGS` holds what is left per file: a count can only go down. A file that is not listed
//! may have none. A one-off says why with `// style-ok: reason` on the line of the call.
//!
//! - A component: a `pub(crate) fn` of `src/kit/*.rs`, but for the text and paint helpers and the raw parts.
//! - A prop: a method of a kit builder (`Btn`, `Segments`, `ListRow`…). The method that returns a `View`
//!   (`.on_press`, `.on_change`, `.face`) ends the builder: from there on every style call counts.
//! - Placement: `flex_1`, `flex_none`, `flex_grow`, `flex_shrink`, `min_w(px(0.0))`, `max_w`, `w_full`, `self_*`,
//!   margins, `absolute` and its sides, `overflow_hidden`, `truncate`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// (file under `src/`, style calls)
const CEILINGS: &[(&str, usize)] = &[];

/// Text and paint helpers: what they make is styled where it is used.
const HELPERS: &[&str] = &["ui", "mono", "log_mono", "colored", "icon", "more_dots", "spacer", "dot", "tip", "tip_live", "tip_wrapped", "tip_bubble", "sans", "mono_family", "mono_stack", "no_ground", "soft_ground"];

/// Parts a look is built from, not components.
const RAW_PARTS: &[&str] = &["row_btn", "pressable", "btn_face", "bare_field", "text_input"];

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// The source with comments and the insides of strings and chars turned into spaces; line breaks stay.
fn mask(src: &str) -> String {
    let s = src.as_bytes();
    let mut out = s.to_vec();
    let at = |i: usize| s.get(i).copied().unwrap_or(0);
    let mut blank = |from: usize, to: usize| {
        for b in &mut out[from..to.min(s.len())] {
            if *b != b'\n' {
                *b = b' ';
            }
        }
    };
    let mut i = 0;
    while i < s.len() {
        match s[i] {
            b'/' if at(i + 1) == b'/' => {
                let from = i;
                while i < s.len() && s[i] != b'\n' {
                    i += 1;
                }
                blank(from, i);
            }
            b'/' if at(i + 1) == b'*' => {
                let (from, mut depth) = (i, 1);
                i += 2;
                while i < s.len() && depth > 0 {
                    if s[i] == b'/' && at(i + 1) == b'*' {
                        depth += 1;
                        i += 2;
                    } else if s[i] == b'*' && at(i + 1) == b'/' {
                        depth -= 1;
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                blank(from, i);
            }
            b'"' => {
                let from = i + 1;
                i += 1;
                while i < s.len() && s[i] != b'"' {
                    i += if s[i] == b'\\' { 2 } else { 1 };
                }
                blank(from, i);
                i += 1;
            }
            // r"..", r#".."#, br"..": no escapes, closed by as many `#` as opened it.
            b'r' if (i == 0 || !is_ident(s[i - 1]) || (matches!(s[i - 1], b'b' | b'c') && (i == 1 || !is_ident(s[i - 2])))) && matches!(at(i + 1), b'"' | b'#') => {
                let hashes = s[i + 1..].iter().take_while(|&&b| b == b'#').count();
                if at(i + 1 + hashes) != b'"' {
                    i += 1; // a raw identifier, `r#type`
                    continue;
                }
                let from = i + 2 + hashes;
                let close = format!("\"{}", "#".repeat(hashes));
                let to = src.get(from..).and_then(|rest| rest.find(&close)).map_or(s.len(), |n| from + n);
                blank(from, to);
                i = to + close.len();
            }
            // A char, not a lifetime: `'('` and `'"'` must not open anything.
            b'\'' => {
                let end = if at(i + 1) == b'\\' {
                    s.get(i + 3..).and_then(|rest| rest.iter().position(|&b| b == b'\'')).map(|n| i + 3 + n)
                } else {
                    src.get(i + 1..).and_then(|rest| rest.chars().next()).map(|c| i + 1 + c.len_utf8()).filter(|&j| at(j) == b'\'')
                };
                match end {
                    Some(j) => {
                        blank(i + 1, j);
                        i = j + 1;
                    }
                    None => i += 1,
                }
            }
            _ => i += 1,
        }
    }
    String::from_utf8(out).expect("whole characters were blanked")
}

fn skip_space(s: &[u8], mut i: usize) -> usize {
    while i < s.len() && s[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

fn ident_end(s: &[u8], mut i: usize) -> usize {
    while i < s.len() && is_ident(s[i]) {
        i += 1;
    }
    i
}

/// Where the bracket at `open` closes (just after it), in masked code.
fn after_group(s: &[u8], open: usize) -> usize {
    let mut depth = 0usize;
    for (i, b) in s.iter().enumerate().skip(open) {
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
    }
    s.len()
}

/// Past the `<..>` at `i`, if one is there. The `>` of a `->` inside does not close it.
fn after_generics(s: &[u8], mut i: usize) -> usize {
    if s.get(i) != Some(&b'<') {
        return i;
    }
    let mut depth = 0usize;
    while i < s.len() {
        match s[i] {
            b'<' => depth += 1,
            b'>' if s[i - 1] != b'-' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    s.len()
}

/// The methods called on the expression that ends at `i`: `(name, where it is, its arguments)`.
fn chain(code: &str, mut i: usize) -> Vec<(&str, usize, &str)> {
    let s = code.as_bytes();
    let mut out = Vec::new();
    loop {
        i = skip_space(s, i);
        if s.get(i) != Some(&b'.') {
            return out;
        }
        let from = skip_space(s, i + 1);
        let to = ident_end(s, from);
        let open = if s[to..].starts_with(b"::<") { after_generics(s, to + 2) } else { to };
        if s.get(open) != Some(&b'(') {
            return out;
        }
        i = after_group(s, open);
        out.push((&code[from..to], from, &code[open..i]));
    }
}

/// The return type of the `fn` whose name ends at `i`, `""` for none.
fn returns(code: &str, i: usize) -> &str {
    let s = code.as_bytes();
    let params = after_generics(s, i);
    if s.get(params) != Some(&b'(') {
        return "";
    }
    let after = code[after_group(s, params)..].trim_start();
    let Some(t) = after.strip_prefix("->") else { return "" };
    t.split(['{', ';']).next().unwrap_or("").split(" where").next().unwrap_or("").trim()
}

fn type_name(t: &str) -> &str {
    t.split('<').next().unwrap_or(t).trim()
}

#[derive(Default)]
struct Kit {
    /// A component's name and the type it returns.
    components: BTreeMap<String, String>,
    /// `(builder, method)` for the methods that hand out the finished `View`.
    ends: BTreeSet<(String, String)>,
}

impl Kit {
    fn read(&mut self, src: &str) {
        let code = mask(src);
        let s = code.as_bytes();
        let mut start = 0;
        for line in code.split_inclusive('\n') {
            if let Some(rest) = line.strip_prefix("pub(crate) fn ") {
                let from = start + line.len() - rest.len();
                let to = ident_end(s, from);
                let name = &code[from..to];
                if !HELPERS.contains(&name) && !RAW_PARTS.contains(&name) {
                    self.components.insert(name.to_string(), type_name(returns(&code, to)).to_string());
                }
            } else if line.starts_with("impl") && !line.contains(" for ") {
                let from = skip_space(s, after_generics(s, start + 4));
                let ty = &code[from..ident_end(s, from)];
                if let Some(open) = code[from..].find('{').map(|n| from + n) {
                    let body = &code[open..after_group(s, open)];
                    for (i, _) in body.match_indices("fn ") {
                        let from = open + i + 3;
                        let to = ident_end(s, from);
                        if returns(&code, to) == "View" {
                            self.ends.insert((ty.to_string(), code[from..to].to_string()));
                        }
                    }
                }
            }
            start += line.len();
        }
    }
}

/// A call that changes the look or the size, and does not only say where the thing stands.
fn is_style(name: &str, args: &str) -> bool {
    let family = |f: &str| name == f || name.strip_prefix(f).is_some_and(|rest| rest.starts_with('_'));
    if name == "min_w" {
        let a: String = args.chars().filter(|c| !c.is_whitespace()).collect();
        return a != "(px(0.0))" && a != "(px(0.))";
    }
    if name == "w_full" || name == "min_w_0" {
        return false;
    }
    ["h", "w", "size", "p", "px", "py", "pt", "pb", "pl", "pr", "gap", "items", "justify", "font"].iter().any(|f| family(f))
        || ["rounded", "border", "shadow"].iter().any(|f| name.starts_with(f))
        || matches!(name, "min_h" | "max_h" | "bg" | "hover" | "opacity" | "line_height" | "icon_size" | "icon_color" | "box_size")
        || matches!(name, "text_color" | "text_size" | "text_xs" | "text_sm" | "text_base" | "text_lg" | "text_xl" | "text_2xl")
}

/// The style calls of a chain on a finished element, those inside `.when(.., |v| ..)` and `.map(|v| ..)` with them.
fn styled<'a>(code: &'a str, methods: &[(&'a str, usize, &'a str)], out: &mut Vec<(&'a str, usize, &'a str)>) {
    let s = code.as_bytes();
    for &(name, at, args) in methods {
        if name == "map" || name.starts_with("when") {
            // `|v| v.a().b()`: the chain on the closure's own parameter.
            let open = at + code[at..].find('(').unwrap_or(0);
            if let Some((bar, rest)) = args.split_once('|') {
                if let Some((param, _)) = rest.split_once('|') {
                    let body = open + bar.len() + param.len() + 2;
                    let mut from = skip_space(s, body);
                    if s.get(from) == Some(&b'{') {
                        from = skip_space(s, from + 1);
                    }
                    let to = ident_end(s, from);
                    if &code[from..to] == param.trim().trim_start_matches("mut ") {
                        styled(code, &chain(code, to), out);
                    }
                }
            }
        } else if is_style(name, args) {
            out.push((name, at, args));
        }
    }
}

/// Whether the name at `from` is the kit's: not a method, not a definition, and not another module's.
fn is_kit_call(code: &str, from: usize) -> bool {
    let before = &code[..from];
    if before.ends_with('.') || before.trim_end().ends_with("fn") {
        return false;
    }
    if !before.ends_with("::") {
        return true;
    }
    let path = before.trim_end_matches(|c: char| c.is_ascii_alphanumeric() || c == '_' || c == ':');
    let path = &before[path.len()..];
    path.starts_with("kit::") || path.starts_with("crate::kit::")
}

struct Hit {
    line: usize,
    component: String,
    call: String,
}

/// Every style call on a kit component in `src` that no `style-ok:` allows.
fn find(kit: &Kit, src: &str) -> Vec<Hit> {
    let code = mask(src);
    let s = code.as_bytes();
    let line_of = |i: usize| s[..i].iter().filter(|&&b| b == b'\n').count() + 1;
    // In the source, but not in the masked code: it has to be a comment (or a string, which no one writes).
    let allowed: BTreeSet<usize> = src.lines().enumerate().filter(|(_, l)| l.split_once("// style-ok:").is_some_and(|(_, why)| !why.trim().is_empty())).map(|(n, _)| n + 1).collect();
    // A free function of this file takes the name from the kit's.
    let own: BTreeSet<&str> = code
        .lines()
        .filter(|l| l.starts_with("fn ") || (l.starts_with("pub") && l.contains(" fn ")))
        .filter_map(|l| l.split_once("fn ").map(|(_, rest)| &rest[..ident_end(rest.as_bytes(), 0)]))
        .collect();
    let mut hits = Vec::new();
    let mut i = 0;
    while i < s.len() {
        if !is_ident(s[i]) {
            i += 1;
            continue;
        }
        let (from, to) = (i, ident_end(s, i));
        i = to;
        let name = &code[from..to];
        let Some(ty) = kit.components.get(name) else { continue };
        let open = if s[to..].starts_with(b"::<") { after_generics(s, to + 2) } else { to };
        if s.get(open) != Some(&b'(') || !is_kit_call(&code, from) || (own.contains(name) && !code[..from].ends_with("::")) {
            continue;
        }
        let methods = chain(&code, after_group(s, open));
        let builder = kit.ends.iter().any(|(t, _)| t == ty);
        let first = match builder {
            true => methods.iter().position(|(m, _, _)| kit.ends.contains(&(ty.clone(), m.to_string()))).map_or(methods.len(), |n| n + 1),
            false => 0,
        };
        let mut found = Vec::new();
        styled(&code, &methods[first..], &mut found);
        for (method, at, args) in found {
            let line = line_of(at);
            if !allowed.contains(&line) {
                // The arguments as written: the masked ones have lost their strings.
                let open = args.as_ptr() as usize - code.as_ptr() as usize;
                let written: String = src[open..open + args.len()].split_whitespace().collect::<Vec<_>>().join(" ");
                let short: String = written.chars().take(60).collect();
                hits.push(Hit { line, component: name.to_string(), call: format!(".{method}{short}") });
            }
        }
    }
    hits.sort_by_key(|h| h.line);
    hits
}

fn sources(root: &Path, dir: &Path, out: &mut BTreeMap<String, String>) {
    for e in std::fs::read_dir(dir).expect("src folder") {
        let p = e.expect("entry").path();
        let rel = p.strip_prefix(root).expect("under src").to_string_lossy().replace('\\', "/");
        if p.is_dir() {
            if rel != "kit" {
                sources(root, &p, out);
            }
        } else if rel.ends_with(".rs") {
            out.insert(rel, std::fs::read_to_string(&p).expect("source"));
        }
    }
}

fn real_kit(root: &Path) -> Kit {
    let mut kit = Kit::default();
    for e in std::fs::read_dir(root.join("kit")).expect("kit folder") {
        let p = e.expect("entry").path();
        if p.extension().is_some_and(|x| x == "rs") {
            kit.read(&std::fs::read_to_string(&p).expect("source"));
        }
    }
    kit
}

#[test]
fn kit_components_are_set_by_props_only() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let kit = real_kit(&root);
    let mut files = BTreeMap::new();
    sources(&root, &root, &mut files);
    let found: BTreeMap<&str, Vec<Hit>> = files.iter().map(|(f, src)| (f.as_str(), find(&kit, src))).filter(|(_, h)| !h.is_empty()).collect();
    let ceilings: BTreeMap<&str, usize> = CEILINGS.iter().copied().collect();
    let mut wrong = Vec::new();
    for (file, hits) in &found {
        let max = ceilings.get(file).copied().unwrap_or_default();
        if hits.len() > max {
            wrong.push(format!("{file}: {} style calls on kit components (at most {max})", hits.len()));
            wrong.extend(hits.iter().map(|h| format!("  {file}:{} {} on {}(): use a prop of the component, or add one in `kit`", h.line, h.call, h.component)));
        }
    }
    for (file, max) in &ceilings {
        let n = found.get(file).map_or(0, Vec::len);
        if n < *max {
            wrong.push(format!("{file}: fewer than its ceiling now, lower it to {n}"));
        }
    }
    if !wrong.is_empty() {
        let today: String = found.iter().map(|(f, h)| format!("    (\"{f}\", {}),\n", h.len())).collect();
        panic!("{}\n\nA one-off says why on its line: `// style-ok: reason`.\n\nToday's counts:\n{today}", wrong.join("\n"));
    }
}

const SMALL_KIT: &str = r#"
pub(crate) fn btn(label: &str) -> Btn {}
pub(crate) fn field() -> Input {}
pub(crate) fn note(t: &str) -> Text {}
pub(crate) fn pick<T: Fn(u8) -> bool>(items: Vec<T>) -> Pick<T> {}
pub(crate) fn row_btn() -> View {}
pub(crate) fn ui(s: &str) -> Text {}
impl Btn {
    pub(crate) fn size(mut self, size: u8) -> Self {}
    pub(crate) fn on_press(self, press: impl Fn() + 'static) -> View {}
    pub(crate) fn face(self) -> View {}
}
impl<T: Fn(u8) -> bool> Pick<T> {
    pub(crate) fn on_change(self, f: impl Fn(T) + 'static) -> View {}
}
"#;

fn calls_found(src: &str) -> Vec<String> {
    let mut kit = Kit::default();
    kit.read(SMALL_KIT);
    find(&kit, src).into_iter().map(|h| format!("{} {}{}", h.line, h.component, h.call)).collect()
}

#[test]
fn props_and_placement_are_not_counted() {
    let src = r#"
        btn("a").size(Row).min_w(80.0).on_press(go).mt_1().self_start().flex_1();
        field().flex_none().min_w(px(0.0)).max_w(px(9.0)).w_full().mx(px(2.0)).value(v).truncate();
        pick(items).width(3.0).on_change(f).flex_shrink_0().absolute().top(px(1.0)).overflow_hidden();
        row_btn().px_2(); ui("x").text_color(c); view().child(note(t)).px_2();
        x.note("n").px_2(); other::note(t).px_2(); fn note(t: u8) {}
    "#;
    assert_eq!(calls_found(src), Vec::<String>::new());
}

#[test]
fn style_on_a_component_is_counted_once_its_builder_has_ended() {
    let src = "
        btn(label).size(Row).face().px_2().child(x);
        crate::kit::note(t)
            // why
            .text_color(c);
        field().min_w(px(4.0)).h(px(size::ROW_H));
        pick::<u8>(items).on_change(f).gap_1();
        note(t).when(narrow, |n| n.pt_1().mt_1()).map(|n| { n.bg(c) });
    ";
    assert_eq!(
        calls_found(src),
        ["2 btn.px_2()", "5 note.text_color(c)", "6 field.min_w(px(4.0))", "6 field.h(px(size::ROW_H))", "7 pick.gap_1()", "8 note.pt_1()", "8 note.bg(c)"]
    );
}

#[test]
fn comments_and_strings_do_not_confuse_it() {
    let src = r##"
        // note(t).px_2()
        /* note(t).px_2() /* nested */ ( */
        let a = "note(t).px_2() \" ( "; let b = r#"field().px_2() " ( "#; let c = ['(', '"', '\''];
        fn f<'a>(x: &'a str) { note(") // no comment").px_2(); }
        note("é (") /* ) */ .py_1();
    "##;
    assert_eq!(calls_found(src), ["5 note.px_2()", "6 note.py_1()"]);
}

#[test]
fn style_ok_with_a_reason_allows_its_line_only() {
    let src = "
        note(t).px_2(); // style-ok: lines up with the grid
        note(t).px_2(); // style-ok:
        note(t)
            .px_2() // style-ok: the same
            .py_1();
    ";
    assert_eq!(calls_found(src), ["3 note.px_2()", "6 note.py_1()"]);
}

/// The guard finds nothing if it stops understanding how the kit is written.
#[test]
fn it_reads_the_builders_of_the_real_kit() {
    let kit = real_kit(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
    for (name, ty) in [("btn", "Btn"), ("ibtn", "Btn"), ("segments", "Segments"), ("dropdown", "Dropdown"), ("checkbox", "Checkbox"), ("switch", "Switch"), ("field", "Input")] {
        assert_eq!(kit.components.get(name).map(String::as_str), Some(ty), "{name}");
    }
    for (ty, end) in [("Btn", "on_press"), ("Btn", "face"), ("Segments", "on_change"), ("Dropdown", "on_change"), ("Checkbox", "on_change"), ("Switch", "on_change")] {
        assert!(kit.ends.contains(&(ty.to_string(), end.to_string())), "{ty}::{end}");
    }
}
