//! The Logcat's kernel buffer and last boot's log (openspec adb-logcat, decision 16,
//! tasks 10.3, 10.4, 10.6; headless, `nsh-testing`) over a `FakeRemote`: the
//! kernel tick on the picker's row; the note when the device keeps no kernel
//! log; "Open last boot's log" adds `<device>:logcat (last boot)[ · apps]`, a
//! one-time Run that says how it ended and is not run again when its
//! connection is lost and back. Its own test binary: the config folder and
//! the fake are per process.

use log_core::adb::DeviceState;
use log_core::device::{self, FakeRemote, LogcatSpec};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::sync::Arc;
use std::time::Duration;

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn has(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
}

fn has_part(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x.contains(t))
}

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

fn menu(app: &Headless) -> Vec<String> {
    app.menu().unwrap_or_default().into_iter().map(|e| e.label).filter(|l| !l.is_empty() && !l.starts_with('-')).collect()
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
    panic!("never: {what}\n{:?}", texts(app));
}

fn line(i: usize, level: &str, tag: &str, msg: &str) -> String {
    format!("2026-12-17 09:00:{:02}.{:03} +0700  1234  1250 {level} {tag}: {msg}\n", i % 60, i)
}

#[test]
fn kernel_buffer_and_last_boot_log() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_logcat_kernel_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    // SAFETY: set before the engine starts, in this test binary's only test.
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    let fake = FakeRemote::new();
    fake.adb_found(Ok(vec![FakeRemote::adb_device("R58N12", "Pixel_7", DeviceState::Device)]));
    fake.adb_apps(&["com.example.maps", "com.example.mail"]);
    fake.adb_no_kernel("pixel-7");
    fake.put("logcat", &(line(1, "I", "ActivityManager", "Start proc com.example.maps") + &line(2, "E", "MapsCore", "tile fetch failed")));
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);

    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);

    // ---- The kernel tick on the picker's row: off by default, on it reads the kernel buffer too.
    app.press_key("mod+o").unwrap();
    until(&mut app, "Android devices", |a| shows(a, "id:pk-android-R58N12"));
    assert!(shows(&app, "id:pk-android-kernel-R58N12"), "the row has a kernel tick");
    app.type_text("id:pk-android-app-R58N12", "com.example.maps").unwrap();
    app.press("id:pk-android-kernel-R58N12").unwrap();
    settle(&mut app, 100);
    app.press("id:pk-android-follow-R58N12").unwrap();
    until(&mut app, "following", |a| has_part(a, "tile fetch failed"));
    let strings = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let maps = LogcatSpec { buffers: strings(&["main", "system", "crash", "kernel"]), packages: strings(&["com.example.maps"]), advanced: Default::default() };
    assert_eq!(fake.logcats(), vec![maps.clone()], "the kernel buffer is read when ticked");

    // ---- The device keeps no kernel log: Sources says so under the Logcat.
    app.press("id:live-more").unwrap();
    app.choose_menu_item("Sources…").unwrap();
    until(&mut app, "the kernel note", |a| has_part(a, "pixel-7 keeps no kernel log"));
    app.press_key("escape").unwrap();
    settle(&mut app, 100);

    // ---- Open last boot's log: a source of its own, read once; the phone kept no log.
    app.right_click("id:space-1").unwrap();
    settle(&mut app, 100);
    assert!(menu(&app).iter().any(|x| x == "Open last boot's log"), "{:?}", menu(&app));
    app.choose_menu_item("Open last boot's log").unwrap();
    app.press("id:live-more").unwrap();
    app.choose_menu_item("Sources…").unwrap();
    until(&mut app, "no log of the last boot", |a| has_part(a, "pixel-7 kept no log of its last boot"));
    assert!(has(&app, "pixel-7:logcat (last boot) · com.example.maps"), "{:?}", texts(&app));
    assert_eq!(fake.last_boots(), vec![maps.clone()], "the same buffers and apps as the Logcat");

    // ---- Its connection is lost and back: it is not run again.
    fake.lose("logcat-last-boot");
    settle(&mut app, 2500);
    fake.restore("logcat-last-boot");
    settle(&mut app, 300);
    assert_eq!(fake.last_boots().len(), 1, "never run again");
    assert!(!fake.told("logcat-last-boot").iter().any(|c| matches!(c, log_core::live::SourceCommand::Reconnect)), "never asked to reconnect: {:?}", fake.told("logcat-last-boot"));
    app.press_key("escape").unwrap();
    settle(&mut app, 100);

    // ---- A phone that kept a log: its lines come, and "last boot's log read" says it ended.
    fake.put("logcat-last-boot", &(line(1, "I", "Boot", "boot reason: cold") + &line(2, "I", "Boot", "kernel up")));
    app.press_key("mod+o").unwrap();
    until(&mut app, "Android devices again", |a| shows(a, "id:pk-android-R58N12"));
    app.clear("id:pk-android-app-R58N12").unwrap();
    app.type_text("id:pk-android-app-R58N12", "com.example.mail").unwrap();
    settle(&mut app, 100);
    app.press("id:pk-android-follow-R58N12").unwrap();
    until(&mut app, "the second Logcat", |a| shows(a, "id:space-2"));
    app.right_click("id:space-2").unwrap();
    settle(&mut app, 100);
    app.choose_menu_item("Open last boot's log").unwrap();
    until(&mut app, "its lines", |a| has_part(a, "boot reason: cold"));
    app.press("id:live-more").unwrap();
    app.choose_menu_item("Sources…").unwrap();
    until(&mut app, "the end message", |a| has(a, "last boot's log read"));
    assert!(has(&app, "pixel-7:logcat (last boot) · com.example.mail"), "{:?}", texts(&app));
    assert_eq!(fake.last_boots().len(), 2);
}
