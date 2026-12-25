//! Transfers in the title bar (headless, `nsh-testing`, over a `FakeRemote`): they show in a log tab and not in
//! their Device's tab, a failure stays until Transfers showed it, two Devices are one item whose press opens
//! the one that failed, the palette button and the gear keep their places, and nothing overlaps at 720 pt.

use log_core::device::{self, FakeRemote, Store};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

const HEIGHT: f32 = 900.0;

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

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// Waits up to 6 s for `f`.
fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..120 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

fn starts(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x.starts_with(t))
}

/// The left and right edge of `id` on screen.
fn span(app: &Headless, id: &str) -> (f32, f32) {
    let b = app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} is not shown")).bounds;
    (b.origin.x.0, b.origin.x.0 + b.size.width.0)
}

fn places(app: &Headless) -> [(f32, f32); 2] {
    [span(app, "palette-button"), span(app, "settings")]
}

/// A log open in tab 1, and prod-2 and db-1, the Devices named in `open` connected and on their Files.
fn start(tag: &str, file: &str, open: &[&str]) -> (Headless, Arc<FakeRemote>, PathBuf) {
    let root = std::env::temp_dir().join(format!("log_nsh_title_transfers_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // SAFETY: set before the engine starts; tests take turns (`serial`).
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
        // One file at a time: two files make the percentage move in two steps.
        std::env::set_var("LOG_NSH_XFER_AT_ONCE", "1");
    }
    let mut servers = ServerStore::default();
    for (name, host) in [("prod-2", "10.20.4.12"), ("db-1", "10.20.4.13")] {
        let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
        servers.save(Server::new(name, host, "deploy", agent)).unwrap();
    }
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    let mut store = Store::load();
    for mut d in store.devices() {
        if d.name == "prod-2" || d.name == "db-1" {
            d.default_logs = "/srv/app/".into();
            let name = d.name.clone();
            store.put(&name, &d).unwrap();
        }
    }
    let fake = FakeRemote::new();
    fake.put("/srv/app/app.log", "a\n");
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);
    let log = root.join(file);
    std::fs::write(&log, "2026-12-08 09:00:00.000 INFO one\n").unwrap();
    log_nsh::set_open_path(Some(log));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(HEIGHT) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 800);
    app.press("id:dock-devices").unwrap();
    settle(&mut app, 200);
    for name in open {
        app.press(&format!("id:dev-{name}")).unwrap();
        app.press(&format!("id:dev-{name}")).unwrap();
        until(&mut app, "listed", |a| shows(a, "id:dev-file-app.log"));
    }
    (app, fake, root)
}

/// Drops files of these names on the Files of the Device tab shown.
fn drop_files(app: &mut Headless, root: &Path, names: &[&str]) {
    let uris = names
        .iter()
        .map(|n| {
            let p = root.join(n);
            std::fs::write(&p, vec![1u8; 100]).unwrap();
            format!("file://{}", p.display())
        })
        .collect();
    app.drop_files("id:dev-drop-target", uris).unwrap();
}

#[test]
fn a_running_transfer_shows_in_a_log_tab_and_not_in_its_device_tab() {
    let _serial = crate::serial();
    let (mut app, fake, root) = start("running", "app.log", &["prod-2"]);
    app.press("id:tab-1").unwrap();
    settle(&mut app, 200);
    let before = places(&app);
    assert!(!shows(&app, "id:title-xchip"), "nothing to say");

    app.press("id:tab-page-device-prod-2").unwrap();
    settle(&mut app, 200);
    fake.set_upload_ms(2500);
    drop_files(&mut app, &root, &["one.bin", "two.bin"]);
    until(&mut app, "under way", |a| shows(a, "id:dev-xchip"));
    assert!(!shows(&app, "id:title-xchip"), "its own tab says it already");

    app.press("id:tab-1").unwrap();
    until(&mut app, "a quarter", |a| has(a, "25% · 2 files"));
    assert_eq!(places(&app), before, "nothing moves as it comes");
    until(&mut app, "risen", |a| has(a, "75% · 2 files"));
    until(&mut app, "ended well", |a| has(a, "Uploaded 2 files"));
    until(&mut app, "gone by itself", |a| !shows(a, "id:title-xchip"));
    assert_eq!(places(&app), before, "nothing moves as it goes");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_failure_stays_until_transfers_was_on_screen() {
    let _serial = crate::serial();
    let (mut app, fake, root) = start("failed", "app.log", &["prod-2"]);
    fake.cut_uploads(true);
    drop_files(&mut app, &root, &["other.bin"]);
    until(&mut app, "failed", |a| has(a, "1 transfer failed"));

    app.press("id:tab-1").unwrap();
    until(&mut app, "said in the log tab", |a| shows(a, "id:title-xchip"));
    app.press("id:settings").unwrap();
    settle(&mut app, 3000);
    assert!(shows(&app, "id:title-xchip"), "it stays: {:?}", texts(&app));
    app.press("id:tab-1").unwrap();
    settle(&mut app, 300);
    assert!(shows(&app, "id:title-xchip") && has(&app, "1 transfer failed"), "{:?}", texts(&app));

    app.press("id:title-xchip").unwrap();
    until(&mut app, "Transfers", |a| shows(a, "id:dev-transfers") && !shows(a, "id:dev-xchip"));
    app.press("id:tab-1").unwrap();
    settle(&mut app, 300);
    assert!(!shows(&app, "id:title-xchip"), "seen: not said again");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn two_devices_are_one_item_and_a_press_opens_the_one_that_failed() {
    let _serial = crate::serial();
    let (mut app, fake, root) = start("two", "app.log", &["prod-2", "db-1"]);
    // db-1 fails first, so that prod-2's is the Transfer that started last.
    fake.cut_uploads(true);
    drop_files(&mut app, &root, &["bad.bin"]);
    until(&mut app, "failed", |a| has(a, "1 transfer failed"));
    fake.cut_uploads(false);
    fake.set_upload_ms(5000);
    app.press("id:tab-page-device-prod-2").unwrap();
    until(&mut app, "its Files", |a| shows(a, "id:dev-drop-target"));
    drop_files(&mut app, &root, &["big.bin"]);
    until(&mut app, "under way", |a| shows(a, "id:dev-xchip"));

    app.press("id:tab-1").unwrap();
    until(&mut app, "one item", |a| shows(a, "id:title-xchip"));
    assert_eq!(app.screen().count("id:title-xchip").unwrap(), 1);
    app.press("id:title-xchip").unwrap();
    until(&mut app, "db-1's Transfers", |a| shows(a, "id:dev-transfers") && has_part(a, "db-1:"));
    // The panel lists db-1's, not prod-2's (the status bar's note may still name prod-2).
    assert!(has(&app, "bad.bin → db-1:/srv/app/") && !has(&app, "big.bin → prod-2:/srv/app/"), "{:?}", texts(&app));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn leaving_the_device_tab_after_the_first_file_does_not_start_the_percentage_over() {
    let _serial = crate::serial();
    let (mut app, fake, root) = start("over", "app.log", &["prod-2"]);
    fake.set_upload_ms(4000);
    drop_files(&mut app, &root, &["one.bin", "two.bin"]);
    // Past the half: the first has ended.
    until(&mut app, "the first ended", |a| starts(a, "75%"));
    app.press("id:tab-1").unwrap();
    until(&mut app, "said", |a| shows(a, "id:title-xchip"));
    assert!(has(&app, "75% · 2 files"), "{:?}", texts(&app));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_visit_to_the_device_tab_does_not_lower_the_percentage() {
    let _serial = crate::serial();
    let (mut app, fake, root) = start("visit", "app.log", &["prod-2"]);
    fake.set_upload_ms(4000);
    drop_files(&mut app, &root, &["one.bin", "two.bin"]);
    app.press("id:tab-1").unwrap();
    until(&mut app, "a quarter", |a| has(a, "25% · 2 files"));
    app.press("id:tab-page-device-prod-2").unwrap();
    until(&mut app, "the first ended", |a| starts(a, "75%"));
    app.press("id:tab-1").unwrap();
    until(&mut app, "said", |a| shows(a, "id:title-xchip"));
    assert!(has(&app, "75% · 2 files"), "{:?}", texts(&app));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_failure_is_said_while_another_runs_and_then_the_running_one() {
    let _serial = crate::serial();
    let (mut app, fake, root) = start("first", "app.log", &["prod-2", "db-1"]);
    fake.cut_uploads(true);
    drop_files(&mut app, &root, &["bad.bin"]);
    until(&mut app, "failed", |a| has(a, "1 transfer failed"));
    fake.cut_uploads(false);
    fake.set_upload_ms(8000);
    app.press("id:tab-page-device-prod-2").unwrap();
    until(&mut app, "its Files", |a| shows(a, "id:dev-drop-target"));
    drop_files(&mut app, &root, &["big.bin"]);
    until(&mut app, "under way", |a| shows(a, "id:dev-xchip"));

    app.press("id:tab-1").unwrap();
    until(&mut app, "the failure", |a| shows(a, "id:title-xchip") && has(a, "1 transfer failed"));
    let name = app.screen().accessibility(Some("id:title-xchip")).unwrap().unwrap().name;
    assert_eq!(name, "1 transfer failed on db-1 — show Transfers");
    app.press("id:title-xchip").unwrap();
    until(&mut app, "db-1's Transfers", |a| shows(a, "id:dev-transfers") && has_part(a, "db-1:"));
    app.press("id:tab-1").unwrap();
    until(&mut app, "seen: the running one", |a| has(a, "50% · big.bin"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn at_720_with_a_long_log_space_name_nothing_overlaps() {
    let _serial = crate::serial();
    let file = format!("{}.log", "f".repeat(116));
    let (mut app, fake, root) = start("narrow", &file, &["prod-2"]);
    fake.set_upload_ms(8000);
    drop_files(&mut app, &root, &["one.bin", "two.bin"]);
    app.press("id:tab-1").unwrap();
    until(&mut app, "said", |a| shows(a, "id:title-xchip"));
    app.set_viewport(Size { width: Points(720.0), height: Points(HEIGHT) }).unwrap();
    settle(&mut app, 400);
    let (space, chip, [palette, gear]) = (span(&app, "space"), span(&app, "title-xchip"), places(&app));
    assert!(space.1 <= chip.0 + 0.5, "the name ends before the item: {space:?} {chip:?}");
    assert!(chip.1 <= palette.0 + 0.5, "the item ends before the palette button: {chip:?} {palette:?}");
    assert!(palette.1 <= gear.0 + 0.5 && gear.1 <= 720.5, "{palette:?} {gear:?}");
    // Under `Medium` for certain, whatever room the window's controls take.
    app.set_viewport(Size { width: Points(700.0), height: Points(HEIGHT) }).unwrap();
    until(&mut app, "only the icon and the percentage", |a| has(a, "25%"));
    let _ = std::fs::remove_dir_all(root);
}
