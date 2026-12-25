//! The app follows the text size of the system (headless, `nsh-testing`; coding-guides-review 01):
//! what is worked out from text grows with it, also when it changes while the app runs, and the
//! Interface Text Size multiplies it.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::time::Duration;

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// The app on Windows, whose system has a text size, at `scale`.
fn start(scale: f32) -> Headless {
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::Windows, idiom: Idiom::Desktop, font_scale: scale, ..Environment::default() };
    config.viewport = Size { width: Points(1600.0), height: Points(1000.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 1500);
    app
}

/// Left edge, width and height of `id`.
fn frame(app: &Headless, id: &str) -> (f32, f32, f32) {
    let b = app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} is not shown")).bounds;
    (b.origin.x.0, b.size.width.0, b.size.height.0)
}

/// What is worked out from text: a row's height, the Gutter's width, the LEVEL column's.
fn measures(app: &Headless) -> [f32; 3] {
    [frame(app, "row-0").2, frame(app, "gutter-1").1, frame(app, "cell-level-1").1]
}

fn system(app: &mut Headless, scale: f32) {
    app.set_environment("fontScale", |e| e.font_scale = scale).unwrap();
    settle(app, 500);
}

#[test]
fn measures_follow_the_system_s_text_size_and_the_setting_multiplies_it() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_text_size_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    let log = root.join("app.log");
    std::fs::write(&log, (0..40).map(|i| format!("2026-12-08 10:00:{i:02}.000 INFO com.example.Checkout request {i}\n")).collect::<String>()).unwrap();
    // SAFETY: set before the engine starts, with `serial()` held.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(Some(log));

    let mut app = start(1.0);
    let usual = measures(&app);
    assert_eq!(usual[0], 22.0, "a row at the usual size");
    assert_eq!(frame(&app, "titlebar").2, 34.0, "a bar at the usual size");

    // A change while the app runs is followed, there and back.
    system(&mut app, 1.5);
    let large = measures(&app);
    assert_eq!(large[0], 33.0, "a row holds text half as large again");
    assert!(large[1] > usual[1] + 10.0, "the Gutter: {usual:?} -> {large:?}");
    assert!(large[2] > usual[2], "a column: {usual:?} -> {large:?}");
    assert_eq!(frame(&app, "titlebar").2, 51.0, "a bar with text grows with it (`size::text_h`)");
    // The number is drawn inside its Gutter.
    let (x, wide, _) = frame(&app, "gutter-1");
    let (nx, nw, _) = frame(&app, "number-1");
    assert!(nx >= x && nx + nw <= x + wide + 0.6, "the number {nx}+{nw} in the Gutter {x}+{wide}");
    system(&mut app, 1.0);
    assert_eq!(measures(&app), usual, "back as it was");
    drop(app);

    // At start too. Then 110% is larger than 100%, not 1.1 in place of the system's 1.5.
    let mut app = start(1.5);
    assert_eq!(measures(&app), large, "the same at start");
    app.press("id:settings").unwrap();
    settle(&mut app, 300);
    app.press("id:set-page-look").unwrap();
    settle(&mut app, 300);
    let label = |app: &Headless| {
        let (_, w, _) = frame(app, "set-textSize-label");
        w
    };
    let at_100 = label(&app);
    app.press("id:set-textSize-110").unwrap();
    settle(&mut app, 500);
    let at_110 = label(&app);
    assert!(at_110 > at_100, "110% is larger than 100%: {at_100} -> {at_110}");
    app.press("id:set-textSize-90").unwrap();
    settle(&mut app, 500);
    assert!(label(&app) < at_100, "90% is smaller: {}", label(&app));
    // Back at 100% the system's is followed again.
    app.press("id:set-textSize-100").unwrap();
    settle(&mut app, 500);
    assert_eq!(label(&app), at_100);
    system(&mut app, 1.0);
    assert!(label(&app) < at_100, "the system's change is seen at 100%");
    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}
