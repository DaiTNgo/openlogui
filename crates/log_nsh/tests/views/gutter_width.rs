//! The Gutter's width (headless, `nsh-testing`; .scratch/gutter-line-numbers/01):
//! room for 4, 6, 8 or 10 digits, the least that holds the Log Space's largest
//! line number, the same in the Main View and the Bottom View, and the columns
//! start where it ends. A Live Log Space takes the next step when its lines
//! need it and does not go back after Clear. With line numbers off (the Columns
//! panel's switch, or the palette) both views have a narrow Gutter without
//! numbers that still selects and bookmarks, in every Log Space and after a
//! restart. The Live part runs over a
//! `FakeRemote`: no network.

use log_core::device::{self, FakeRemote};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::sync::Arc;
use std::time::Duration;

const APP: &str = "/var/log/api/app.log";

fn lines(from: usize, to: usize) -> String {
    (from..to).map(|i| format!("2026-12-08 {:02}:{:02}:{:02}.000 INFO msg {i}\n", i / 3600, i / 60 % 60, i % 60)).collect()
}

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// Waits up to 5 s for `f`.
fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..100 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", app.screen().texts());
}

/// Left edge and width of `id`.
fn x_w(app: &Headless, id: &str) -> (f32, f32) {
    let b = app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} is not shown")).bounds;
    (b.origin.x.0, b.size.width.0)
}

/// How wide the Gutter is, by the header; the first column of row `row` (1-based) starts where it ends, as its header does.
fn gutter(app: &Headless, pre: &str, row: usize) -> f32 {
    let columns = format!("{pre}columns");
    let head = x_w(app, &format!("{columns}-head-time")).0;
    let wide = head - x_w(app, &columns).0;
    let (x, w) = x_w(app, &format!("{pre}gutter-{row}"));
    assert!((w - wide).abs() < 0.6, "{columns}: the row's Gutter is {w}, the header leaves {wide}");
    let cell = if pre.is_empty() { format!("cell-time-{row}") } else { format!("{pre}time-{row}") };
    assert!((x_w(app, &cell).0 - (x + w)).abs() < 0.6, "{columns}: the time starts where the Gutter ends");
    wide
}

fn start() -> Headless {
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(1000.0) };
    config.environment.window = config.viewport;
    Headless::start(config).unwrap()
}

/// Whether a number is drawn in the Gutter `id`.
fn numbered(app: &Headless, id: &str, number: &str) -> bool {
    app.screen().count(&format!("id:{id} >> text:{number}")).unwrap_or(0) > 0
}

fn open(app: &mut Headless, path: &str) {
    app.press_key("mod+o").unwrap();
    settle(app, 150);
    app.clear("id:pk-input").unwrap();
    app.type_text("id:pk-input", path).unwrap();
    settle(app, 200);
}

#[test]
fn the_gutter_is_as_wide_as_its_line_numbers_need() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_gutter_width_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    let (short, long) = (root.join("short.log"), root.join("long.log"));
    std::fs::write(&short, lines(0, 9_999)).unwrap();
    std::fs::write(&long, lines(0, 10_000)).unwrap();
    // SAFETY: set before the engine starts, with `serial()` held.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    let mut servers = ServerStore::default();
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", AuthMethod::Agent { socket: Default::default(), preferred_key: None })).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    let fake = FakeRemote::new();
    fake.put(APP, &lines(0, 6));
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);

    log_nsh::set_open_path(Some(short.clone()));
    let mut app = start();
    until(&mut app, "9,999 lines", |a| shows(a, "cell-time-1"));
    settle(&mut app, 1000);

    // ---- 9,999 lines: four digits, in both views.
    let four = gutter(&app, "", 1);
    assert!(four < 60.0, "less than the 80 it was: {four}");
    app.press_key("mod+j").unwrap();
    settle(&mut app, 200);
    app.type_text("id:search", "msg").unwrap();
    // It opens at its last lines.
    until(&mut app, "the Bottom View lists", |a| shows(a, "fp-time-9999"));
    settle(&mut app, 300);
    assert_eq!(gutter(&app, "fp-", 9_999), four, "one width for both views");

    // ---- One line more: six digits, also while its first rows show.
    open(&mut app, &long.display().to_string());
    app.submit("id:pk-input").unwrap();
    until(&mut app, "10,000 lines", |a| shows(a, "tab-2") && shows(a, "cell-time-1"));
    settle(&mut app, 1000);
    let six = gutter(&app, "", 1);
    assert!(six > four + 10.0 && six < 80.0, "{four} → {six}");
    // Each Log Space has its own.
    app.press("id:tab-1").unwrap();
    settle(&mut app, 500);
    assert_eq!(gutter(&app, "", 1), four, "the first Log Space is as it was");

    // ---- Live: the next step when the lines need it, and not back.
    open(&mut app, &format!("prod-2:{APP}"));
    until(&mut app, "the Live file", |a| shows(a, "pk-follow"));
    settle(&mut app, 300);
    app.press("id:pk-follow").unwrap();
    until(&mut app, "following", |a| shows(a, "live-clear") && shows(a, "cell-time-6"));
    settle(&mut app, 300);
    assert_eq!(gutter(&app, "", 6), four, "six lines");
    fake.grow(APP, &lines(6, 10_003));
    until(&mut app, "the 10,003rd line", |a| shows(a, "cell-time-10003"));
    settle(&mut app, 500);
    assert_eq!(gutter(&app, "", 10_003), six, "Live: a step wider");
    app.press("id:live-clear").unwrap();
    settle(&mut app, 300);
    fake.grow(APP, &lines(10_003, 10_005));
    until(&mut app, "lines after Clear", |a| shows(a, "cell-time-2"));
    settle(&mut app, 500);
    assert_eq!(gutter(&app, "", 2), six, "Live: not narrower after Clear");

    // ---- Line numbers off, from the Columns panel: every Log Space, both views.
    app.press("id:tab-1").unwrap();
    until(&mut app, "the first Log Space", |a| shows(a, "cell-time-1") && shows(a, "fp-time-9999"));
    assert!(numbered(&app, "gutter-1", "1") && numbered(&app, "fp-gutter-9999", "9999"));
    app.press("id:panel-columns").unwrap();
    until(&mut app, "the switch", |a| shows(a, "col-line-numbers"));
    app.press("id:col-line-numbers").unwrap();
    settle(&mut app, 400);
    let bare = gutter(&app, "", 1);
    assert_eq!(bare, 32.0, "no numbers");
    assert_eq!(gutter(&app, "fp-", 9_999), bare, "the Bottom View too");
    assert!(!numbered(&app, "gutter-1", "1") && !numbered(&app, "fp-gutter-9999", "9999"));
    assert!(!shows(&app, "cols-show-all"), "no column is hidden");
    assert!(app.screen().count("label:Line 2. Click, drag or Shift-click to select lines").unwrap() > 0, "the Gutter says the number");
    // It still selects and bookmarks.
    app.press("id:gutter-2").unwrap();
    app.press_key("b").unwrap();
    settle(&mut app, 300);
    assert!(app.screen().texts().iter().any(|t| t.starts_with("Bookmarked")), "{:?}", app.screen().texts());
    app.press("id:tab-2").unwrap();
    until(&mut app, "the second Log Space", |a| shows(a, "cell-time-1") && !shows(a, "fp-time-9999"));
    settle(&mut app, 300);
    assert_eq!(gutter(&app, "", 1), bare, "the second Log Space too");
    drop(app);

    // ---- Kept over a restart; the palette shows them again.
    log_nsh::set_open_path(Some(short));
    let mut app = start();
    until(&mut app, "open again", |a| shows(a, "cell-time-1"));
    settle(&mut app, 1000);
    assert_eq!(gutter(&app, "", 1), bare, "kept");
    app.press_key("mod+k").unwrap();
    settle(&mut app, 200);
    app.type_text("id:pal-input", "Toggle Line Numbers").unwrap();
    settle(&mut app, 200);
    app.submit("id:pal-input").unwrap();
    settle(&mut app, 400);
    assert_eq!(gutter(&app, "", 1), four, "shown again");
    assert!(numbered(&app, "gutter-1", "1"));

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}
