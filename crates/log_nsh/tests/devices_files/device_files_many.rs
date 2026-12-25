//! Device Files over folders of thousands (`.scratch/coding-guides-review-2026-12-25` ticket 03): only the
//! rows near those in sight are made, a key draws the rows it touches, and what is far out of sight is
//! scrolled to. The picker on a Device stops at as many rows as that of this Mac.
//! Headless (`nsh-testing`), over a `FakeRemote`.

use log_core::device::{self, FakeRemote, Store};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use log_nsh::diagnostics::probe;
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A screen of rows is about 30; the list keeps as much ready over and under it.
const ROWS_MADE_MAX: usize = 120;
/// Letters typed this long after the last start a new name.
const TYPE_AHEAD_MS: u64 = 1200;

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

fn has_part(app: &Headless, t: &str) -> bool {
    app.screen().texts().iter().any(|x| x.contains(t))
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// Waits up to 10 s for `f`.
fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..200 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", app.screen().texts());
}

fn typed(app: &Headless, sel: &str) -> Option<String> {
    app.screen().input_text(sel).unwrap().map(|t| t.to_string())
}

/// Goes to a name of the list by its first letters.
fn type_ahead(app: &mut Headless, name: &str) {
    settle(app, TYPE_AHEAD_MS);
    for c in name.chars() {
        app.press_key(&c.to_string()).unwrap();
    }
    settle(app, 200);
}

/// The app with the Device `prod-2` open on `/srv/big/` (300 folders `d000`…, 5,000 files `f0000.log`…).
/// `/srv/logs/` holds 205 files.
fn open(tag: &str) -> (Headless, Arc<FakeRemote>, PathBuf) {
    let root = std::env::temp_dir().join(format!("log_nsh_files_many_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    // SAFETY: set before the engine starts, while `serial()` is held.
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", agent)).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    // More than the picker draws: what a glob counts is not cut by the setting.
    std::fs::write(root.join("cfg/settings.tsv"), "globFiles\t300\n").unwrap();
    let mut store = Store::load();
    let mut d = store.devices().into_iter().find(|d| d.name == "prod-2").unwrap();
    d.default_logs = "/srv/big/".into();
    store.put("prod-2", &d).unwrap();

    let fake = FakeRemote::new();
    for i in 0..300 {
        fake.put(&format!("/srv/big/d{i:03}/x.log"), "x\n");
    }
    for i in 0..5000 {
        fake.put(&format!("/srv/big/f{i:04}.log"), "x\n");
    }
    for i in 0..205 {
        fake.put(&format!("/srv/logs/f{i:03}.log"), "x\n");
    }
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);

    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);
    app.press("id:dock-devices").unwrap();
    settle(&mut app, 200);
    probe::take();
    app.press("id:dev-prod-2").unwrap();
    app.press("id:dev-prod-2").unwrap();
    until(&mut app, "listed", |a| shows(a, "id:dev-file-d000"));
    settle(&mut app, 300);
    // The Shell has the keyboard once connected, and on macOS a press on a row leaves it there: a field takes it.
    app.press("id:dev-files-filter-toggle").unwrap();
    settle(&mut app, 200);
    app.press("id:dev-files-filter-close").unwrap();
    settle(&mut app, 200);
    (app, fake, root)
}

fn names(v: &[String]) -> BTreeSet<&str> {
    v.iter().map(String::as_str).collect()
}

#[test]
fn a_folder_of_thousands_makes_a_screen_of_rows_and_a_key_draws_two() {
    let _serial = crate::serial();
    let (mut app, _fake, root) = open("rows");
    let made = probe::take().file_rows;
    assert!((10..=ROWS_MADE_MAX).contains(&names(&made).len()), "rows made: {}", names(&made).len());
    assert!(!shows(&app, "id:dev-file-f4999.log"));

    // ---- ↓ makes no row again, and draws the row left and the row it goes to.
    app.press("id:dev-file-d000").unwrap();
    type_ahead(&mut app, "f2500");
    assert!(shows(&app, "id:dev-file-f2500.log"), "type-ahead scrolls to it");
    assert!(!shows(&app, "id:dev-file-d000"), "the rows left behind are gone");
    for _ in 0..3 {
        app.press_key("up").unwrap();
    }
    settle(&mut app, 200);
    probe::take();
    app.press_key("down").unwrap();
    settle(&mut app, 200);
    let c = probe::take();
    assert!(c.file_rows.is_empty(), "rows made again: {:?}", c.file_rows);
    assert_eq!(names(&c.file_row_looks), BTreeSet::from(["f2497.log", "f2498.log"]), "rows drawn");

    // ---- End, Home, a page.
    app.press_key("end").unwrap();
    settle(&mut app, 200);
    assert!(shows(&app, "id:dev-file-f4999.log") && has_part(&app, "1 selected: f4999.log"));
    app.press_key("pageup").unwrap();
    settle(&mut app, 200);
    assert!(!has_part(&app, "1 selected: f4999.log") && has_part(&app, "1 selected: f49"), "{:?}", app.screen().texts());
    app.press_key("home").unwrap();
    settle(&mut app, 200);
    assert!(shows(&app, "id:dev-file-d000") && shows(&app, "id:dev-sort-name"));

    // ---- Back up from a folder: the folder left, far down, is in sight and selected.
    type_ahead(&mut app, "d250");
    assert!(shows(&app, "id:dev-file-d250"));
    app.press_key("enter").unwrap();
    until(&mut app, "in d250/", |a| shows(a, "id:dev-file-x.log") && !shows(a, "id:dev-file-d250"));
    app.press_key("mod+up").unwrap();
    until(&mut app, "the folder left", |a| shows(a, "id:dev-file-d250") && has_part(a, "1 selected · 0 files to read"));

    // ---- The Filter makes the rows in sight only.
    app.press_key("mod+f").unwrap();
    until(&mut app, "the Filter", |a| shows(a, "id:dev-files-filter"));
    probe::take();
    app.type_text("id:dev-files-filter", "f4").unwrap();
    // The list stays where it was scrolled to, over the rows kept.
    until(&mut app, "filtered", |a| has_part(a, "f4") && !shows(a, "id:dev-file-d250"));
    settle(&mut app, 200);
    let made = probe::take().file_rows;
    assert!(names(&made).len() <= 2 * ROWS_MADE_MAX, "rows made: {}", names(&made).len());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_name_being_typed_stays_while_the_list_changes_and_scrolls() {
    let _serial = crate::serial();
    let (mut app, fake, root) = open("name");
    let local = root.join("a-new.bin");
    std::fs::write(&local, vec![1u8; 100]).unwrap();
    fake.set_upload_ms(2500);
    app.press("id:dev-file-d000").unwrap();
    type_ahead(&mut app, "f0010");
    app.drop_files("id:dev-drop-target", vec![format!("file://{}", local.display())]).unwrap();
    app.press_key("f2").unwrap();
    until(&mut app, "the name field", |a| shows(a, "id:dev-rename-name"));
    app.clear("id:dev-rename-name").unwrap();
    app.type_text("id:dev-rename-name", "kept.log").unwrap();

    // A field that lost the focus would save the name: nothing is renamed while it is typed.
    let still = |app: &Headless, when: &str| {
        assert_eq!(typed(app, "id:dev-rename-name").as_deref(), Some("kept.log"), "{when}");
        assert!(!fake.has("/srv/big/kept.log"), "the field lost the focus {when}");
    };
    settle(&mut app, 400);
    still(&app, "while a transfer goes on");
    until(&mut app, "uploaded", |_| fake.has("/srv/big/a-new.bin"));
    settle(&mut app, 600);
    still(&app, "once the folder is listed again");
    app.scroll("id:dev-files", Points(2500.0)).unwrap();
    settle(&mut app, 200);
    app.scroll("id:dev-files", Points(-2500.0)).unwrap();
    settle(&mut app, 200);
    still(&app, "scrolled away and back");
    app.submit("id:dev-rename-name").unwrap();
    until(&mut app, "renamed", |a| fake.has("/srv/big/kept.log") && has_part(a, "1 selected: kept.log") && shows(a, "id:dev-file-kept.log"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_picker_on_a_device_draws_its_first_rows_and_a_glob_counts_them_all() {
    let _serial = crate::serial();
    let (mut app, _fake, root) = open("picker");
    app.press_key("mod+o").unwrap();
    settle(&mut app, 200);
    app.clear("id:pk-input").unwrap();
    app.type_text("id:pk-input", "prod-2:/srv/logs/").unwrap();
    until(&mut app, "listed", |a| shows(a, "id:pk-rfile-f199.log"));
    assert!(!shows(&app, "id:pk-rfile-f200.log"), "the first 200 rows");
    assert!(has_part(&app, "5 more here: type a file's name, or a pattern such as *.log, to pick it."), "{:?}", app.screen().texts());
    // The glob picks among all 205, those not drawn too.
    app.type_text("id:pk-input", "*.log").unwrap();
    until(&mut app, "the glob's files", |a| has_part(a, "205 files now"));
    let _ = std::fs::remove_dir_all(&root);
}

/// How long one ↓ takes in a folder of 5,300: run it on the commit before and after a change
/// (`cargo nextest run --test devices_files one_key --run-ignored all --no-capture`).
/// It uses no counter, so that it runs on older code too.
#[test]
#[ignore = "a measure, not a check"]
fn one_key_in_a_folder_of_thousands_measured() {
    let _serial = crate::serial();
    let (mut app, _fake, root) = open("measure");
    app.press("id:dev-file-d000").unwrap();
    settle(&mut app, 600);
    let mut took: Vec<f64> = (0..20)
        .map(|_| {
            let t = Instant::now();
            app.press_key("down").unwrap();
            t.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    took.sort_by(f64::total_cmp);
    println!("one ↓ among 5,300 rows: median {:.1} ms, worst {:.1} ms", took[took.len() / 2], took[took.len() - 1]);
    let _ = std::fs::remove_dir_all(&root);
}
