//! ADB Devices in the Devices dock (openspec adb-logcat 7.2 and adb-files
//! 5.2; headless, `nsh-testing`) over a `FakeRemote`: Add Device offers ADB;
//! Settings lists what adb sees and a press fills the serial; a double press
//! connects and shows Device Files beside the Device Shell, as for SSH (no
//! what-to-read panel); a phone asking "Allow USB debugging" connects with no
//! press once allowed; an offline device waits; one not plugged in fails with
//! its words; Serial keeps its "not built yet" card. Files start at
//! `/sdcard/` with the `logcat` row first and its App field; a name with a
//! quote and a semicolon is deleted alone; Install APK… ends "Installed" or
//! the device's reason with its hint, and a dropped `.apk` is only uploaded;
//! an unreadable folder says so instead of showing nothing; a ticked logcat
//! and Follow reads the Logcat. Its own test binary: the config folder and
//! the fake are per process.

use log_core::adb::DeviceState;
use log_core::adb::advanced::{LogcatAdvanced, LogcatLayout};
use log_core::device::{self, Device, FakeRemote, Kind, Store};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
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

/// The top edge of `id` in the Add Device dialog (the Settings page beneath holds the same ids).
fn top_of(app: &Headless, id: &str) -> f32 {
    app.screen().layout(&format!("id:add-dialog >> id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} is not shown")).bounds.origin.y.0
}

fn uri(p: &Path) -> String {
    format!("file://{}", p.display())
}

/// Index of the first text that is exactly `t` (the order the rows are drawn in).
fn at(app: &Headless, t: &str) -> Option<usize> {
    texts(app).iter().position(|x| x == t)
}

/// A name a shell would split and run if the path were pasted into a command line.
const QUOTED: &str = "it's; rm -rf x.txt";

fn adb(name: &str, serial: &str) -> Device {
    let mut d = Device::new(name, Kind::Adb);
    d.adb_serial = serial.into();
    d
}

#[test]
fn adb_devices_in_the_dock() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_devices_adb_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    // SAFETY: set before the engine starts, in this test binary's only test.
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
        // What Install APK… "picks" in a test: the paths listed in this file, one a line (written before each press).
        std::env::set_var("LOG_NSH_APK_PICK", root.join("pick.txt"));
    }
    let apks = root.join("apks");
    std::fs::create_dir_all(&apks).unwrap();
    for f in ["shop.apk", "other.apk", "dropped.apk"] {
        std::fs::write(apks.join(f), vec![7u8; 2048]).unwrap();
    }
    let pick = |names: &[&str]| {
        let lines: Vec<String> = names.iter().map(|n| apks.join(n).display().to_string()).collect();
        std::fs::write(root.join("pick.txt"), lines.join("\n")).unwrap();
    };
    let mut store = Store::load();
    for d in [adb("pixel", "R58Nunauth"), adb("tablet", "T1offline"), adb("old", "gone1"), adb("spare", "S0spare")] {
        store.put(&d.name.clone(), &d).unwrap();
    }
    let mut wifi = Device::new("wifi-phone", Kind::Adb);
    wifi.host = "192.168.50.20".into();
    wifi.port = 5556;
    store.put("wifi-phone", &wifi).unwrap();
    store.put("uart", &Device::new("uart", Kind::Serial)).unwrap();
    // A Device with default apps stored before the form lost its app field, and a layout with no pid.
    let mut keeper = adb("keeper", "K0keeper");
    keeper.set_app("com.example.maps, com.example.mail");
    keeper.logcat_advanced = LogcatAdvanced { layout: LogcatLayout::Tag, ..Default::default() };
    store.put("keeper", &keeper).unwrap();
    let fake = FakeRemote::new();
    fake.adb_found(Ok(vec![FakeRemote::adb_device("R58Nunauth", "Pixel_7", DeviceState::Unauthorized), FakeRemote::adb_device("emulator-5554", "sdk_gphone64_arm64", DeviceState::Device)]));
    fake.adb_apps(&["com.example.maps", "com.example.mail"]);
    // The phone's storage: Files of an ADB Device starts at /sdcard/.
    for f in ["/sdcard/notes.txt", "/sdcard/DCIM/a.jpg", "/sdcard/Android/readme.txt"] {
        fake.put(f, "x");
    }
    let quoted = format!("/sdcard/Download/{QUOTED}");
    // Names a shell would make of the quoted one, were it split: none of them may go with it.
    let neighbours = ["/sdcard/Download/keep.txt", "/sdcard/Download/x.txt", "/sdcard/Download/it", "/sdcard/Download/rm", "/sdcard/Download/-rf"];
    fake.put(&quoted, "q");
    for f in neighbours {
        fake.put(f, "n");
    }
    // A folder adb may not read.
    fake.unreadable("/data/");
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

    // ---- Settings of an ADB Device: what adb sees; a press fills the serial.
    app.press("id:dev-spare").unwrap();
    until(&mut app, "spare's Settings", |a| shows(a, "id:dev-settings") && shows(a, "id:set-adb-found"));
    until(&mut app, "the devices adb sees", |a| shows(a, "id:set-adb-found-emulator-5554") && shows(a, "id:set-adb-found-R58Nunauth"));
    assert!(shows(&app, "id:set-adb-buffers") && !shows(&app, "id:set-adb-app") && shows(&app, "id:set-adb-pair-open"), "{:?}", texts(&app));
    app.press("id:set-adb-found-emulator-5554").unwrap();
    until(&mut app, "the serial filled", |a| a.screen().input_text("id:set-adb-serial") == Ok(Some("emulator-5554")));
    assert!(has_part(&app, "This Device connects to: Serial emulator-5554"), "{:?}", texts(&app));
    app.press("id:set-revert").unwrap();
    until(&mut app, "the saved serial back", |a| a.screen().input_text("id:set-adb-serial") == Ok(Some("S0spare")));
    assert!(has_part(&app, "This Device connects to: Serial S0spare"), "{:?}", texts(&app));

    // ---- Settings of a Device saved over Wi-Fi shows the Wi-Fi side of Enter by hand: its address and port, no serial.
    app.press("id:dev-wifi-phone").unwrap();
    until(&mut app, "wifi-phone's Settings", |a| shows(a, "id:dev-settings") && shows(a, "id:set-adb-by-wifi"));
    until(&mut app, "its address and port by hand", |a| a.screen().input_text("id:set-host") == Ok(Some("192.168.50.20")) && a.screen().input_text("id:set-port") == Ok(Some("5556")));
    assert!(!shows(&app, "id:set-adb-serial"), "{:?}", texts(&app));
    assert!(has_part(&app, "This Device connects to: Address 192.168.50.20:5556"), "{:?}", texts(&app));
    app.press("id:set-adb-by-usb").unwrap();
    until(&mut app, "the serial side", |a| shows(a, "id:set-adb-serial") && !shows(a, "id:set-host") && !shows(a, "id:set-port"));
    assert!(has_part(&app, "This Device connects to: Address 192.168.50.20:5556") && !shows(&app, "id:set-revert"), "the switch changes nothing: {:?}", texts(&app));
    app.press("id:set-adb-by-wifi").unwrap();
    until(&mut app, "the Wi-Fi side back", |a| a.screen().input_text("id:set-host") == Ok(Some("192.168.50.20")) && !shows(a, "id:set-adb-serial"));

    // ---- Stored default apps never block a Save, which keeps them as they are.
    app.press("id:dev-keeper").unwrap();
    until(&mut app, "keeper's Settings", |a| shows(a, "id:set-adb-logcat") && a.screen().input_text("id:set-adb-serial").is_ok());
    assert!(!shows(&app, "id:set-adb-app") && !shows(&app, "id:set-adb-blocked"), "{:?}", texts(&app));
    app.press("id:set-adb-buffer-events").unwrap();
    app.press("id:set-save").unwrap();
    let saved = || Store::load().devices().into_iter().find(|d| d.name == "keeper").unwrap();
    until(&mut app, "keeper saved", |_| saved().logcat_buffers.iter().any(|b| b == "events"));
    assert_eq!(saved().app(), "com.example.maps, com.example.mail");
    assert_eq!(saved().logcat_advanced.layout, LogcatLayout::Tag);

    // ---- Add Device offers ADB: the dialog opens over the Settings still shown, ADB is picked inside it, the form asks for a serial.
    assert!(!shows(&app, "id:add-dialog-add"));
    app.press("id:open-files").unwrap();
    until(&mut app, "the Add Device dialog", |a| shows(a, "id:add-dialog-add"));
    app.press("id:add-dialog >> id:set-kind-adb").unwrap();
    until(&mut app, "the ADB form in the dialog", |a| shows(a, "id:add-dialog-add") && shows(a, "id:add-dialog >> id:set-adb-by-hand") && shows(a, "id:add-dialog >> id:set-adb-found"));
    // ---- The device block comes first (list, pairing, Enter by hand, what it connects to), then adb server and Logcat; nothing is picked, no Port is shown for USB.
    until(&mut app, "the devices adb sees", |a| shows(a, "id:add-dialog >> id:set-adb-found-emulator-5554"));
    let order = ["set-kind-adb", "set-adb-found", "set-adb-any-usb", "set-adb-any-emulator", "set-adb-pair-open", "set-adb-by-hand", "set-adb-summary", "set-adb-server-local", "set-adb-buffers"];
    assert!(order.windows(2).all(|w| top_of(&app, w[0]) < top_of(&app, w[1])), "{:?}", texts(&app));
    assert!(has_part(&app, "Nothing picked yet"), "{:?}", texts(&app));
    assert!(!shows(&app, "id:add-dialog >> id:set-adb-serial") && !shows(&app, "id:add-dialog >> id:set-host") && !shows(&app, "id:add-dialog >> id:set-port"), "Enter by hand starts closed: {:?}", texts(&app));
    // ---- The Logcat part has buffers and Advanced, no app field: the app is chosen where the Logcat is viewed.
    assert!(!has_part(&app, "The buffers and options a new Logcat"), "a tooltip now: {:?}", texts(&app));
    assert!(shows(&app, "id:add-dialog >> id:set-adb-buffers") && !shows(&app, "id:add-dialog >> id:set-adb-app"), "{:?}", texts(&app));
    app.press("id:add-dialog >> id:set-adb-found-emulator-5554").unwrap();
    until(&mut app, "the form points at the row", |a| has_part(a, "This Device connects to: Serial emulator-5554"));
    app.press("id:add-dialog >> id:set-adb-by-hand").unwrap();
    until(&mut app, "the serial by hand", |a| a.screen().input_text("id:add-dialog >> id:set-adb-serial") == Ok(Some("emulator-5554")));
    // Looking at the Wi-Fi fields and coming back keeps the pick.
    app.press("id:add-dialog >> id:set-adb-by-wifi").unwrap();
    until(&mut app, "the Wi-Fi fields", |a| a.screen().input_text("id:add-dialog >> id:set-host") == Ok(Some("")));
    assert!(has_part(&app, "This Device connects to: Serial emulator-5554"), "{:?}", texts(&app));
    app.press("id:add-dialog >> id:set-adb-by-usb").unwrap();
    until(&mut app, "the pick still there", |a| a.screen().input_text("id:add-dialog >> id:set-adb-serial") == Ok(Some("emulator-5554")));
    app.press("id:add-dialog >> id:set-adb-by-hand").unwrap();
    until(&mut app, "Enter by hand closed", |a| !shows(a, "id:add-dialog >> id:set-adb-serial"));
    app.press("id:add-dialog-cancel").unwrap();
    until(&mut app, "the dialog closed", |a| !shows(a, "id:add-dialog-add"));

    // ---- Pair with code…: a normal-width button; once paired, the device is looked up by mDNS and Address and Port take its connect endpoint, said in the note.
    fake.adb_pairs("192.168.1.77", Some(("192.168.1.77", 40123)));
    fake.adb_pairs("192.168.1.78", None);
    app.press("id:open-files").unwrap();
    until(&mut app, "the Add Device dialog", |a| shows(a, "id:add-dialog-add"));
    app.press("id:add-dialog >> id:set-kind-adb").unwrap();
    until(&mut app, "the ADB form in the dialog", |a| shows(a, "id:set-adb-pair-open"));
    let layout = app.screen().layout("id:add-dialog >> id:set-adb-pair-open").unwrap().expect("the Pair button").bounds;
    let card = app.screen().layout("id:add-dialog").unwrap().expect("the card").bounds;
    assert!(layout.size.width.0 < card.size.width.0 / 2.0, "Pair with code… is a normal-width button, not a full-width bar: {} of {}", layout.size.width.0, card.size.width.0);
    app.press("id:add-dialog >> id:set-adb-pair-open").unwrap();
    until(&mut app, "the pairing fields", |a| shows(a, "id:set-adb-pair-addr") && shows(a, "id:set-adb-pair-code"));
    app.type_text("id:add-dialog >> id:set-adb-pair-addr", "192.168.1.9:37000").unwrap();
    app.type_text("id:add-dialog >> id:set-adb-pair-code", "123456").unwrap();
    app.press("id:add-dialog >> id:set-adb-pair-go").unwrap();
    until(&mut app, "a pairing that fails says why", |a| has_part(a, "Failed to pair to 192.168.1.9:37000"));
    assert!(!shows(&app, "id:add-dialog >> id:set-host"), "nothing is filled by a failed pairing");
    app.clear("id:add-dialog >> id:set-adb-pair-addr").unwrap();
    app.type_text("id:add-dialog >> id:set-adb-pair-addr", "192.168.1.78:37000").unwrap();
    app.press("id:add-dialog >> id:set-adb-pair-go").unwrap();
    until(&mut app, "paired, with no connect address found", |a| has_part(a, "Paired with 192.168.1.78. adb did not find its connect address"));
    assert!(!shows(&app, "id:add-dialog >> id:set-host"), "nothing to fill: Enter by hand stays closed");
    app.clear("id:add-dialog >> id:set-adb-pair-addr").unwrap();
    app.type_text("id:add-dialog >> id:set-adb-pair-addr", "192.168.1.77:37000").unwrap();
    app.type_text("id:add-dialog >> id:set-adb-pair-code", "123456").unwrap();
    app.press("id:add-dialog >> id:set-adb-pair-go").unwrap();
    until(&mut app, "paired, and its connect address filled", |a| has_part(a, "Paired with 192.168.1.77. Address and Port are filled from what adb found: 192.168.1.77:40123"));
    until(&mut app, "Address and Port by hand", |a| a.screen().input_text("id:add-dialog >> id:set-host") == Ok(Some("192.168.1.77")) && a.screen().input_text("id:add-dialog >> id:set-port") == Ok(Some("40123")));
    assert!(!shows(&app, "id:add-dialog >> id:set-adb-serial") && has_part(&app, "This Device connects to: Address 192.168.1.77:40123"), "{:?}", texts(&app));
    assert_eq!(fake.paired.lock().unwrap().iter().map(|(a, _)| a.clone()).collect::<Vec<_>>(), vec!["192.168.1.9:37000", "192.168.1.78:37000", "192.168.1.77:37000"]);
    app.press("id:add-dialog-cancel").unwrap();
    until(&mut app, "the dialog closed", |a| !shows(a, "id:add-dialog-add"));

    // ---- adb missing or its server down: the list says so with its fix (Settings is hidden by the dialog: the place is named), and follows adb once it answers.
    fake.adb_found(Err("adb was not found.".to_string()));
    app.press("id:open-files").unwrap();
    until(&mut app, "the Add Device dialog", |a| shows(a, "id:add-dialog-add"));
    app.press("id:add-dialog >> id:set-kind-adb").unwrap();
    until(&mut app, "the error and its fix", |a| shows(a, "id:set-adb-found-error") && shows(a, "id:set-adb-found-fix") && shows(a, "id:set-adb-retry"));
    assert!(has_part(&app, "Settings › Devices › ADB program") && !shows(&app, "id:add-dialog >> id:set-adb-settings-link"), "plain text in the dialog: {:?}", texts(&app));
    app.press("id:add-dialog >> id:set-adb-retry").unwrap();
    until(&mut app, "the error again", |a| shows(a, "id:set-adb-found-error"));
    fake.adb_found(Ok(vec![FakeRemote::adb_device("R58Nunauth", "Pixel_7", DeviceState::Unauthorized), FakeRemote::adb_device("emulator-5554", "sdk_gphone64_arm64", DeviceState::Device)]));
    until(&mut app, "the list is back", |a| shows(a, "id:set-adb-found-emulator-5554") && !shows(a, "id:set-adb-found-error"));
    app.press("id:add-dialog-cancel").unwrap();
    until(&mut app, "the dialog closed", |a| !shows(a, "id:add-dialog-add"));

    // ---- Asking "Allow USB debugging": the words, then connected with no press once allowed.
    app.press("id:dev-pixel").unwrap();
    app.press("id:dev-pixel").unwrap();
    until(&mut app, "asks to allow", |a| has_part(a, "Allow USB debugging on the phone"));
    fake.allow("R58Nunauth");
    // Device Files beside the Device Shell, as for SSH: no what-to-read panel.
    until(&mut app, "connected", |a| shows(a, "id:dev-shell") && shows(a, "id:dev-files-panel") && shows(a, "id:dev-logcat"));
    assert!(!shows(&app, "id:dev-reads") && !shows(&app, "id:dev-adb-logcat") && !shows(&app, "id:dev-adb-command"), "{:?}", texts(&app));
    assert!(shows(&app, "id:dev-install"), "Install APK… is on an ADB Device's Files: {:?}", texts(&app));

    // ---- On its own Settings the fix of a missing adb is a link to Settings › Devices.
    app.press("id:dev-state").unwrap();
    settle(&mut app, 150);
    app.press("id:dev-m-settings").unwrap();
    until(&mut app, "its Settings", |a| shows(a, "id:dev-settings") && shows(a, "id:set-adb-found"));
    fake.adb_found(Err("adb was not found.".to_string()));
    until(&mut app, "the fix is a link", |a| shows(a, "id:set-adb-settings-link"));
    app.press("id:set-adb-settings-link").unwrap();
    until(&mut app, "Settings › Devices", |a| shows(a, "id:row-adbProgram"));
    fake.adb_found(Ok(vec![FakeRemote::adb_device("R58Nunauth", "Pixel_7", DeviceState::Device)]));
    app.press("id:dev-pixel").unwrap();
    until(&mut app, "back on the Device", |a| shows(a, "id:set-back"));
    app.press("id:set-back").unwrap();
    until(&mut app, "its Files again", |a| shows(a, "id:dev-files-panel") && shows(a, "id:dev-install"));

    // ---- Files starts at /sdcard/, the logcat row first of the folder.
    until(&mut app, "/sdcard/ listed", |a| shows(a, "id:dev-file-Download") && shows(a, "id:dev-file-notes.txt"));
    assert!(!shows(&app, "id:dev-file-a.jpg"), "a.jpg is in DCIM/");
    let (logcat, first_dir) = (at(&app, "logcat"), at(&app, "Android/"));
    assert!(logcat.is_some() && first_dir.is_some() && logcat < first_dir, "logcat before every file: {:?}", texts(&app));
    assert!(has_part(&app, "main, system, crash"), "what it reads: {:?}", texts(&app));
    assert!(!shows(&app, "id:dev-newfile"), "no New file over adb");
    // Its App field: the apps of the phone, found as typed.
    app.type_text("id:dev-logcat-app", "mai").unwrap();
    until(&mut app, "only the apps that match", |a| has_part(a, "com.example.mail") && !has_part(a, "com.example.maps"));
    // A press in the field is not one on the list: what is typed next is still the field's.
    app.press("id:dev-logcat-app").unwrap();
    app.press_key("l").unwrap();
    until(&mut app, "the field keeps the keyboard", |a| a.screen().input_text("id:dev-logcat-app").unwrap().is_some_and(|t| t == "mail"));
    app.clear("id:dev-logcat-app").unwrap();
    // Its menu: Follow in a Log Space and Logcat settings…, no Open a copy.
    app.press("id:dev-more-logcat").unwrap();
    until(&mut app, "its menu", |a| shows(a, "id:dev-m-logcat-follow-new") && shows(a, "id:dev-m-logcat-follow-open") && shows(a, "id:dev-m-logcat-settings"));
    assert!(!shows(&app, "id:dev-m-copy"), "{:?}", texts(&app));
    app.press_key("escape").unwrap();
    until(&mut app, "its menu closed", |a| !shows(a, "id:dev-m-logcat-follow-new"));

    // ---- A name with a quote and a semicolon is deleted alone.
    app.clear("id:dev-path").unwrap();
    app.type_text("id:dev-path", "/sdcard/Download/").unwrap();
    app.submit("id:dev-path").unwrap();
    until(&mut app, "Download/ listed", |a| shows(a, "id:dev-file-keep.txt") && shows(a, &format!("id:dev-file-{QUOTED}")));
    assert!(at(&app, "logcat").is_some(), "logcat is first in every folder: {:?}", texts(&app));
    app.press(&format!("id:dev-more-{QUOTED}")).unwrap();
    settle(&mut app, 150);
    app.press("id:dev-m-delete").unwrap();
    until(&mut app, "asks", |a| shows(a, "id:dev-delete-go"));
    app.press("id:dev-delete-go").unwrap();
    until(&mut app, "deleted", |a| !fake.has(&quoted) && !shows(a, &format!("id:dev-file-{QUOTED}")));
    for f in neighbours {
        assert!(fake.has(f), "{f} must stay: only the quoted path goes");
    }

    // ---- Install APK…: each picked file is a Transfer "Install <name>", ending "Installed".
    pick(&["shop.apk"]);
    app.press("id:dev-install").unwrap();
    app.press("id:dev-panel-transfers").unwrap();
    until(&mut app, "installed", |a| has_part(a, "Install shop.apk") && has_part(a, "Installed"));
    assert_eq!(fake.installs(), vec![("pixel".to_string(), "shop.apk".to_string())]);
    // The phone refuses: its reason, then the hint of what to turn on.
    fake.set_install("pixel", Err("INSTALL_FAILED_USER_RESTRICTED".into()));
    app.press("id:dev-panel-files").unwrap();
    pick(&["other.apk"]);
    app.press("id:dev-install").unwrap();
    app.press("id:dev-panel-transfers").unwrap();
    until(&mut app, "refused with its hint", |a| has_part(a, "INSTALL_FAILED_USER_RESTRICTED \u{2014} On Xiaomi, turn on Developer options \u{203a} Install via USB"));
    assert_eq!(fake.installs().len(), 2, "{:?}", fake.installs());
    assert!(!(1..400).any(|i| shows(&app, &format!("id:dev-x-retry-{i}"))), "an install has no Retry: its files are not copies");

    // ---- Take bug report: the phone's percentage, then a Transfer, then the zip opens as an Archive.
    let stage = root.join("bug_stage");
    std::fs::create_dir_all(&stage).unwrap();
    std::fs::write(stage.join("bugreport-pixel.txt"), "12-19 10:42:07.000  1000   626   626 I SystemServer: hello\n").unwrap();
    std::fs::write(stage.join("version.txt"), "1\n").unwrap();
    let made = std::process::Command::new("zip").current_dir(&stage).arg("-q").arg(root.join("bugreport-pixel.zip")).args(["bugreport-pixel.txt", "version.txt"]).status().map(|s| s.success()).unwrap_or(false);
    assert!(made, "zip(1) makes the report");
    fake.put_bytes("/bugreports/bugreport-pixel.zip", &std::fs::read(root.join("bugreport-pixel.zip")).unwrap());
    app.press("id:dev-panel-files").unwrap();
    assert!(shows(&app, "id:dev-bugreport"), "Take bug report is on an ADB Device's Files: {:?}", texts(&app));
    assert!(!shows(&app, "id:dev-bugreport-cancel"));
    fake.set_upload_ms(3000);
    app.press("id:dev-bugreport").unwrap();
    until(&mut app, "the percentage and Cancel", |a| has_part(a, "Taking bug report\u{2026} ") && shows(a, "id:dev-bugreport-cancel"));
    // One at a time: the button is off while one runs.
    assert!(app.screen().accessibility_state("id:dev-bugreport").unwrap().disabled, "one bug report at a time");
    // The Transfer "Bug report pixel" is short: the new Log Space takes the screen once it ends.
    until(&mut app, "the zip is in the Download folder", |_| root.join("downloads/bugreport-pixel.zip").exists());
    // Opened as an Archive: only the text entry is unpacked, beside the zip.
    until(&mut app, "the report text unpacked", |_| root.join("downloads/bugreport-pixel/bugreport-pixel.txt").exists());
    assert!(!root.join("downloads/bugreport-pixel/version.txt").exists(), "only the ticked entry is unpacked");
    assert_eq!(fake.bug_reports(), vec!["pixel".to_string()], "one at a time");
    // The note "Unpacked to …" has a button, so the state is its dot: read its name (ADR-0050).
    until(&mut app, "the Static Log Space is open", |a| a.screen().accessibility(Some("id:static-state")).ok().flatten().is_some_and(|n| n.name == "Static \u{b7} 1 file"));
    // Free again: back to the Device's tab (the new Log Space took the screen).
    app.press("id:tab-page-device-pixel").unwrap();
    until(&mut app, "free again", |a| shows(a, "id:dev-bugreport") && !shows(a, "id:dev-bugreport-status"));
    // Cancel while the phone makes it: nothing is downloaded.
    fake.set_upload_ms(6000);
    app.press("id:dev-bugreport").unwrap();
    until(&mut app, "running again", |a| shows(a, "id:dev-bugreport-cancel"));
    app.press("id:dev-bugreport-cancel").unwrap();
    until(&mut app, "cancelled", |a| !shows(a, "id:dev-bugreport-status") && has_part(a, "Bug report cancelled"));
    assert_eq!(fake.bug_reports().len(), 2);
    assert!(!root.join("downloads/bugreport-pixel (1).zip").exists(), "a cancelled report downloads nothing");
    // A phone that cannot (or was lost): its words, and the button is back.
    fake.set_upload_ms(150);
    fake.set_bug_report("pixel", Err("pixel cannot make a bug report zip (Android 7 or newer is needed)".into()));
    app.press("id:dev-bugreport").unwrap();
    until(&mut app, "its words", |a| has_part(a, "pixel cannot make a bug report zip (Android 7 or newer is needed)"));
    until(&mut app, "free after a failure", |a| shows(a, "id:dev-bugreport") && !shows(a, "id:dev-bugreport-status"));
    fake.set_bug_report("pixel", Err("pixel was lost while taking the bug report".into()));
    app.press("id:dev-bugreport").unwrap();
    until(&mut app, "lost words", |a| has_part(a, "pixel was lost while taking the bug report"));

    // ---- A dropped .apk is uploaded like any file, not installed.
    app.press("id:dev-panel-files").unwrap();
    app.drop_files("id:dev-drop-target", vec![uri(&apks.join("dropped.apk"))]).unwrap();
    until(&mut app, "uploaded", |_| fake.has("/sdcard/Download/dropped.apk"));
    settle(&mut app, 200);
    assert_eq!(fake.installs().len(), 2, "a drop does not install: {:?}", fake.installs());

    // ---- A folder adb may not read says so, not an empty list.
    app.clear("id:dev-path").unwrap();
    app.type_text("id:dev-path", "/data/").unwrap();
    app.submit("id:dev-path").unwrap();
    until(&mut app, "the sentence", |a| shows(a, "id:dev-list-error") && has_part(a, "pixel does not let adb read /data/"));
    assert!(shows(&app, "id:dev-logcat"), "the logcat row is there in every folder: {:?}", texts(&app));
    app.clear("id:dev-path").unwrap();
    app.type_text("id:dev-path", "/sdcard/").unwrap();
    app.submit("id:dev-path").unwrap();
    until(&mut app, "readable again", |a| shows(a, "id:dev-file-notes.txt") && !shows(a, "id:dev-list-error"));

    // ---- Offline: waits, and connects once back.
    app.press("id:dev-tablet").unwrap();
    app.press("id:dev-tablet").unwrap();
    until(&mut app, "waits while offline", |a| has_part(a, "offline: waiting"));
    fake.allow("T1offline");
    until(&mut app, "back", |a| shows(a, "id:dev-shell") && shows(a, "id:dev-files-panel"));

    // ---- Not plugged in: fails with its words.
    app.press("id:dev-old").unwrap();
    app.press("id:dev-old").unwrap();
    until(&mut app, "not plugged in", |a| has_part(a, "is not plugged in"));

    // ---- Serial is not built: its card stays.
    app.press("id:dev-uart").unwrap();
    app.press("id:dev-uart").unwrap();
    until(&mut app, "Serial's card", |a| shows(a, "id:dev-unsupported"));

    // ---- Back on the phone: the Logcat row ticked, Follow reads the Logcat in one Live Log Space.
    app.press("id:dev-pixel").unwrap();
    app.press("id:dev-pixel").unwrap();
    until(&mut app, "pixel's Files", |a| shows(a, "id:dev-logcat") && shows(a, "id:dev-file-notes.txt"));
    app.press("id:dev-logcat").unwrap();
    until(&mut app, "Follow logcat", |a| has_part(a, "Follow logcat"));
    app.press("id:dev-follow").unwrap();
    until(&mut app, "the Follow menu", |a| shows(a, "id:dev-follow-new"));
    app.press("id:dev-follow-new").unwrap();
    until(&mut app, "the Logcat followed", |_| fake.logcats().len() == 1);
}
