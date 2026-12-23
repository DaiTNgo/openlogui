//! The value list of a column, the same in the Filter and the Scope (ADR 0049;
//! headless, `nsh-testing`): selected values come first (Show, then Hide) under
//! "Selected · n", but only at the next sort (the card opens, or the search
//! changes), so a press never moves a row. The Scope list has the search field,
//! no 200 cut, and keeps listing a hidden value the kept lines no longer have.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::Duration;

/// MODULE's values, most frequent first, with their line counts.
const MODULES: [(&str, usize); 5] = [("api", 200), ("db", 125), ("auth", 90), ("web", 60), ("job", 25)];
const BY_FREQUENCY: [&str; 5] = ["api", "db", "auth", "web", "job"];
/// `svc` has more values than the old cut of the Scope list.
const SERVICES: usize = 250;

/// Whether something on screen is labelled `t`: the status bar says its line count in a label, not in text.
fn bar_says(app: &Headless, t: &str) -> bool {
    app.screen().count(&format!("label:{t}")).unwrap_or(0) > 0
}

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn has(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
}

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

fn wait_until(app: &mut Headless, what: &str, ok: impl Fn(&Headless) -> bool) {
    for _ in 0..80 {
        if ok(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("{what}: {:?}", texts(app));
}

fn y(app: &Headless, id: &str) -> f32 {
    app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} not shown")).bounds.origin.y.0
}

/// The MODULE values listed, top to bottom. `p` is the panel: `f` Filter, `s` Scope.
fn order(app: &Headless, p: &str) -> Vec<&'static str> {
    let mut v: Vec<(&'static str, f32)> = BY_FREQUENCY.into_iter().filter(|m| shows(app, &format!("{p}val-module-{m}"))).map(|m| (m, y(app, &format!("{p}val-module-{m}")))).collect();
    v.sort_by(|a, b| a.1.total_cmp(&b.1));
    v.into_iter().map(|(m, _)| m).collect()
}

/// Where each MODULE value is inside its list (what is above the list may change height).
fn places(app: &Headless, p: &str) -> Vec<(&'static str, f32)> {
    let top = y(app, &format!("{p}list-module"));
    BY_FREQUENCY.into_iter().map(|m| (m, y(app, &format!("{p}val-module-{m}")) - top)).collect()
}

fn no_label(app: &Headless, p: &str) {
    assert!(!shows(app, &format!("{p}sel-module")), "no label: {:?}", texts(app));
    assert!(!texts(app).iter().any(|t| t.starts_with("Selected ·")), "no label: {:?}", texts(app));
}

/// Closes the MODULE card and opens it again.
fn reopen(app: &mut Headless, p: &str) {
    app.press(&format!("id:{p}col-module")).unwrap();
    wait_until(app, "MODULE closed", |a| !shows(a, &format!("{p}list-module")));
    app.press(&format!("id:{p}col-module")).unwrap();
    wait_until(app, "MODULE open", |a| shows(a, &format!("{p}list-module")));
    settle(app, 200);
}

fn log() -> String {
    let modules: Vec<&str> = MODULES.iter().flat_map(|(m, n)| std::iter::repeat_n(*m, *n)).collect();
    let mut s = String::new();
    for (i, module) in modules.iter().enumerate() {
        let (m, sec, svc) = (i / 60, i % 60, i % SERVICES);
        writeln!(s, r#"{{"time":"2026-12-08T10:{m:02}:{sec:02}.000Z","level":"INFO","logger":"{module}","svc":"s{svc:03}","msg":"call {i}"}}"#).unwrap();
    }
    s
}

/// The app on `log()`, with its own config folder.
fn start(name: &str) -> (Headless, PathBuf) {
    let root = std::env::temp_dir().join(format!("log_nsh_value_lists_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("calls.log");
    std::fs::write(&path, log()).unwrap();
    // SAFETY: set before the engine starts; the caller holds `serial()`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(Some(path));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(1000.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 1500);
    wait_until(&mut app, "read", |a| bar_says(a, "500 lines"));
    (app, root)
}

#[test]
fn filter_values_move_to_the_top_only_when_the_list_is_sorted_again() {
    let _serial = crate::serial();
    let (mut app, root) = start("filter");
    wait_until(&mut app, "MODULE column", |a| shows(a, "fcol-module"));
    app.press("id:fcol-module").unwrap();
    wait_until(&mut app, "MODULE values", |a| shows(a, "fval-module-job"));

    // Nothing selected: most frequent first, no label.
    assert_eq!(order(&app, "f"), BY_FREQUENCY);
    no_label(&app, "f");

    // Three ticks in a row (job Show, web Hide, auth Show): no row moves, no label comes.
    let before = places(&app, "f");
    for id in ["job", "web", "web", "auth"] {
        app.press(&format!("id:fval-module-{id}")).unwrap();
        settle(&mut app, 300);
        assert_eq!(places(&app, "f"), before, "after a press on {id}: {:?}", texts(&app));
        no_label(&app, "f");
    }

    // Opened again: Show, then Hide (web, though more frequent than job), then the rest.
    reopen(&mut app, "f");
    assert_eq!(order(&app, "f"), ["auth", "job", "web", "api", "db"]);
    assert!(shows(&app, "fsel-module") && has(&app, "Selected · 3"), "{:?}", texts(&app));
    assert!(y(&app, "fsel-module") < y(&app, "fval-module-auth"), "the label heads the group");

    // Searching lists only the matches, the selected one first; the other selected values are not shown.
    app.type_text("id:ffind-module", "a").unwrap();
    wait_until(&mut app, "matches", |a| order(a, "f") == ["auth", "api"]);
    assert!(shows(&app, "fsel-module"), "{:?}", texts(&app));
    app.clear("id:ffind-module").unwrap();
    wait_until(&mut app, "all again", |a| order(a, "f") == ["auth", "job", "web", "api", "db"]);

    // A Custom Value added is Show: it joins the selected group.
    app.type_text("id:ffind-module", "au").unwrap();
    wait_until(&mut app, "+ Add", |a| shows(a, "fadd-module"));
    app.press("id:fadd-module").unwrap();
    wait_until(&mut app, "custom value", |a| shows(a, "fcustom-module-au") && has(a, "Selected · 4"));
    assert!(y(&app, "fsel-module") < y(&app, "fcustom-module-au"));
    assert!(y(&app, "fcustom-module-au") < y(&app, "fval-module-api"), "selected values sit above the rest");

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn scope_values_are_the_same_list() {
    let _serial = crate::serial();
    let (mut app, root) = start("scope");
    app.press("id:panel-scope").unwrap();
    wait_until(&mut app, "Scope cards", |a| shows(a, "scol-module") && shows(a, "scol-svc"));

    // More than 200 values are all listed.
    app.press("id:scol-svc").unwrap();
    wait_until(&mut app, "svc values", |a| shows(a, "sval-svc-s000"));
    for svc in 0..SERVICES {
        assert!(shows(&app, &format!("sval-svc-s{svc:03}")), "missing s{svc:03}");
    }
    assert!(shows(&app, "sfind-svc"), "the Scope has the search field");
    app.press("id:scol-svc").unwrap();
    wait_until(&mut app, "svc closed", |a| !shows(a, "slist-svc"));

    // Nothing selected: most frequent first, no label.
    app.press("id:scol-module").unwrap();
    wait_until(&mut app, "MODULE values", |a| shows(a, "sval-module-job"));
    assert!(shows(&app, "sfind-module"));
    assert_eq!(order(&app, "s"), BY_FREQUENCY);
    no_label(&app, "s");

    // Hide auth (two presses: Show, then Hide): its lines go, its row stays where it was.
    let before = places(&app, "s");
    app.press("id:sval-module-auth").unwrap();
    wait_until(&mut app, "only auth kept", |a| bar_says(a, "90 lines"));
    settle(&mut app, 500);
    assert_eq!(places(&app, "s"), before, "Show moves no row: {:?}", texts(&app));
    app.press("id:sval-module-auth").unwrap();
    wait_until(&mut app, "auth not kept", |a| bar_says(a, "410 lines"));
    settle(&mut app, 500);
    assert_eq!(places(&app, "s"), before, "Hide moves no row: {:?}", texts(&app));
    no_label(&app, "s");

    // Opened again: the hidden value, no longer detected, is listed and on top.
    reopen(&mut app, "s");
    assert_eq!(order(&app, "s"), ["auth", "api", "db", "web", "job"]);
    assert!(shows(&app, "ssel-module") && has(&app, "Selected · 1"), "{:?}", texts(&app));

    // Searching lists only the matches, the selected one first.
    app.type_text("id:sfind-module", "a").unwrap();
    wait_until(&mut app, "matches", |a| order(a, "s") == ["auth", "api"]);
    app.clear("id:sfind-module").unwrap();
    wait_until(&mut app, "all again", |a| order(a, "s") == ["auth", "api", "db", "web", "job"]);

    // It can be turned off from here: the lines come back.
    app.press("id:sval-module-auth").unwrap();
    wait_until(&mut app, "off", |a| bar_says(a, "500 lines"));
    settle(&mut app, 500);

    // Three ticks in a row (job Show, web Hide, auth Show) on a sorted list: no row moves, no label comes,
    // though each read keeps fewer of the values.
    reopen(&mut app, "s");
    assert_eq!(order(&app, "s"), BY_FREQUENCY);
    no_label(&app, "s");
    let before = places(&app, "s");
    for (id, lines) in [("job", "25 lines"), ("web", "85 lines"), ("web", "25 lines"), ("auth", "115 lines")] {
        app.press(&format!("id:sval-module-{id}")).unwrap();
        wait_until(&mut app, lines, |a| bar_says(a, &lines));
        settle(&mut app, 500);
        assert_eq!(places(&app, "s"), before, "after a press on {id}: {:?}", texts(&app));
        no_label(&app, "s");
    }

    // Opened again: Show, then Hide, then whatever the kept lines still have.
    reopen(&mut app, "s");
    assert_eq!(order(&app, "s")[..3], ["auth", "job", "web"]);
    assert!(shows(&app, "ssel-module") && has(&app, "Selected · 3"), "{:?}", texts(&app));
    assert!(y(&app, "ssel-module") < y(&app, "sval-module-auth"), "the label heads the group");

    // A Custom Value added from the search field joins the selected group.
    app.type_text("id:sfind-module", "ap").unwrap();
    wait_until(&mut app, "+ Add", |a| shows(a, "sadd-module"));
    app.press("id:sadd-module").unwrap();
    wait_until(&mut app, "custom value", |a| shows(a, "scustom-module-ap") && has(a, "Selected · 4"));
    assert!(y(&app, "ssel-module") < y(&app, "scustom-module-ap"));

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}
