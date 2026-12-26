//! ADB over Wi-Fi (openspec adb-wifi; headless, over a `FakeRemote`): Enter by hand has two
//! choices (USB serial, Wi-Fi address), "Any USB device" and "Any emulator" are rows of the list,
//! and a new "any" Device is named `any-usb`; port 5555 says it is not encrypted, other ports do not; Pair with QR code…
//! shows a code, pairs when a phone scans it and fills Address and Port, says when nobody
//! scanned, and says that adb's mDNS is off when the connect address is not found; Switch to
//! Wi-Fi (in the tab and in Settings) moves a Device connected over USB to its Wi-Fi address,
//! keeping the serial, and says when the phone has no Wi-Fi address; an "any USB device" with
//! two phones asks "Which one?", and the status bar names the phone. Its own test binary: the
//! config folder and the fake are per process.

use log_core::adb::DeviceState;
use log_core::device::{self, Device, FakeRemote, Kind, Store};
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

fn has_part(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x.contains(t))
}

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..100 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

fn adb(name: &str, serial: &str) -> Device {
    let mut d = Device::new(name, Kind::Adb);
    d.adb_serial = serial.into();
    d
}

#[test]
fn adb_over_wifi() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_devices_adb_wifi_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    // SAFETY: set before the engine starts, in this test binary's only test.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };

    let mut store = Store::load();
    for d in [adb("spare", "S0spare"), adb("pixel", "R58N123ABC"), adb("no-wifi", "N0wifi1")] {
        store.put(&d.name.clone(), &d).unwrap();
    }
    let mut any = Device::new("any-usb", Kind::Adb);
    any.adb_any = Some(log_core::adb::Any::Usb);
    store.put("any-usb", &any).unwrap();

    let fake = FakeRemote::new();
    fake.adb_found(Ok(vec![FakeRemote::adb_device("R58N123ABC", "Pixel_7", DeviceState::Device)]));
    fake.adb_pairs("192.168.1.20", Some(("192.168.1.20", 40123)));
    fake.adb_pairs("192.168.1.79", None);
    fake.adb_wifi("no-wifi", Err("no wlan0"));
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

    // ---- Enter by hand: two choices; the two "any" ones are the last rows of the list and need no field.
    app.press("id:dev-spare").unwrap();
    // A Device with a serial has Enter by hand open already.
    until(&mut app, "spare's Settings", |a| shows(a, "id:dev-settings") && shows(a, "id:set-adb-by-hand"));
    until(&mut app, "the two choices and the two rows", |a| shows(a, "id:set-adb-by-usb") && shows(a, "id:set-adb-by-wifi") && shows(a, "id:set-adb-any-usb") && shows(a, "id:set-adb-any-emulator"));
    assert!(!shows(&app, "id:set-adb-by-any-usb") && !shows(&app, "id:set-adb-by-any-emulator"), "{:?}", texts(&app));
    app.press("id:set-adb-any-usb").unwrap();
    until(&mut app, "Any USB device", |a| has_part(a, "This Device connects to: Any USB device") && a.screen().input_text("id:set-adb-serial") == Ok(Some("")));
    assert!(app.screen().accessibility_state("id:set-adb-any-usb").unwrap().selected, "the row is marked");
    app.press("id:set-adb-any-emulator").unwrap();
    until(&mut app, "Any emulator", |a| has_part(a, "This Device connects to: Any emulator"));
    assert!(!app.screen().accessibility_state("id:set-adb-any-usb").unwrap().selected);
    // ---- Port 5555 is the one `adb tcpip` opens: said; a paired port is not.
    app.press("id:set-adb-by-wifi").unwrap();
    until(&mut app, "the address fields", |a| shows(a, "id:set-host") && shows(a, "id:set-port"));
    assert!(has_part(&app, "This Device connects to: Any emulator"), "the switch changes nothing: {:?}", texts(&app));
    app.type_text("id:set-host", "192.168.1.30").unwrap();
    until(&mut app, "the unencrypted note on 5555", |a| shows(a, "id:set-adb-tcpip-note") && has_part(a, "Not encrypted. On Android 11 and newer, pair instead."));
    app.clear("id:set-port").unwrap();
    app.type_text("id:set-port", "40123").unwrap();
    until(&mut app, "no note on a paired port", |a| !shows(a, "id:set-adb-tcpip-note"));
    app.press("id:set-revert").unwrap();

    // ---- Pair with QR code…: a code to scan; nobody scans in time: it says so, with Try again.
    fake.qr_waits(400);
    app.press("id:set-adb-pair-qr-open").unwrap();
    until(&mut app, "the code and how to scan it", |a| shows(a, "id:set-adb-qr-code") && has_part(a, "Pair device with QR code"));
    until(&mut app, "nobody scanned", |a| has_part(a, "No phone scanned the code.") && shows(a, "id:set-adb-qr-again"));
    assert!(!shows(&app, "id:set-adb-qr-code"), "a code nobody scanned is gone: {:?}", texts(&app));
    // ---- Try again; a phone scans it: Address and Port are filled, and the password is nowhere on screen.
    fake.qr_waits(30_000);
    fake.adb_scans("192.168.1.20", 37099);
    app.press("id:set-adb-qr-again").unwrap();
    until(&mut app, "paired and filled", |a| has_part(a, "Paired with 192.168.1.20. Address and Port are filled from what adb found: 192.168.1.20:40123"));
    until(&mut app, "Address and Port by hand", |a| a.screen().input_text("id:set-host") == Ok(Some("192.168.1.20")) && a.screen().input_text("id:set-port") == Ok(Some("40123")));
    let qr = fake.qr_texts();
    assert_eq!(qr.len(), 2, "one code per try: {qr:?}");
    let last = &qr[1];
    assert!(last.starts_with("WIFI:T:ADB;S:log_nsh-") && last.ends_with(";;"), "{last}");
    let password = last.split(";P:").nth(1).and_then(|p| p.split(';').next()).unwrap().to_string();
    assert_eq!(password.len(), 10);
    assert!(!has_part(&app, &password), "the password is never shown as text");
    assert!(fake.paired.lock().unwrap().iter().any(|(a, _)| a == "192.168.1.20:37099"), "paired at the service the phone advertised");
    app.press("id:set-adb-qr-close").unwrap();
    // ---- mDNS off: paired, the connect address is not found, and the sentence says why.
    fake.adb_mdns_off(true);
    fake.adb_scans("192.168.1.79", 37100);
    app.press("id:set-adb-pair-qr-open").unwrap();
    until(&mut app, "the mDNS sentence", |a| has_part(a, "adb's mDNS is off, so it cannot find the phone's connect port. Set ADB_MDNS=1 and restart the adb server, or type the Address and Port that Wireless debugging shows."));
    app.press("id:set-adb-qr-close").unwrap();
    app.press("id:set-revert").unwrap();

    // ---- A new Device given Any USB device is named any-usb, with no serial.
    app.press("id:open-files").unwrap();
    until(&mut app, "the Add Device dialog", |a| shows(a, "id:add-dialog-add"));
    app.press("id:add-dialog >> id:set-kind-adb").unwrap();
    until(&mut app, "the ADB form", |a| shows(a, "id:add-dialog >> id:set-adb-any-emulator"));
    app.press("id:add-dialog >> id:set-adb-any-emulator").unwrap();
    until(&mut app, "Any emulator in the dialog", |a| has_part(a, "This Device connects to: Any emulator"));
    app.press("id:add-dialog-add").unwrap();
    until(&mut app, "the name dialog", |a| shows(a, "id:name-dialog-save"));
    app.press("id:name-dialog-save").unwrap();
    until(&mut app, "the dialog closed", |a| !shows(a, "id:add-dialog-add"));
    let saved = Store::load().devices().into_iter().find(|d| d.name == "any-emulator").expect("named any-emulator");
    assert_eq!((saved.adb_any, saved.adb_serial.as_str(), saved.host.as_str()), (Some(log_core::adb::Any::Emulator), "", ""));

    // ---- Switch to Wi-Fi in the tab, while connected over USB: the Device moves to its address and keeps its serial.
    app.press("id:dev-pixel").unwrap();
    app.press("id:dev-pixel").unwrap();
    until(&mut app, "connected over USB", |a| shows(a, "id:dev-files-panel") && shows(a, "id:dev-wifi"));
    let all = ["dev-upload", "dev-download", "dev-mkdir", "dev-delete", "dev-install", "dev-bugreport", "dev-wifi", "dev-hidden", "dev-refresh"];
    crate::device_window::toolbar_is_whole(&app, "id:", &all);
    app.press("id:dev-wifi").unwrap();
    until(&mut app, "the result", |a| has_part(a, "pixel is now on Wi-Fi at 192.168.1.20:5555. You can unplug it. This channel is not encrypted, and the phone stops listening when it restarts: Switch to Wi-Fi again then."));
    let moved = Store::load().devices().into_iter().find(|d| d.name == "pixel").unwrap();
    assert_eq!((moved.host.as_str(), moved.port, moved.adb_serial.as_str()), ("192.168.1.20", 5555, "R58N123ABC"));
    assert_eq!(fake.switched(), vec!["pixel".to_string()]);

    // ---- Switch to Wi-Fi in Settings, for a phone with no Wi-Fi address: the words, and nothing changes.
    app.press("id:dev-no-wifi").unwrap();
    app.press("id:dev-no-wifi").unwrap();
    until(&mut app, "connected", |a| shows(a, "id:dev-files-panel"));
    app.press("id:dev-state").unwrap();
    settle(&mut app, 150);
    app.press("id:dev-m-settings").unwrap();
    until(&mut app, "Switch to Wi-Fi in Settings", |a| shows(a, "id:set-adb-wifi-go"));
    app.press("id:set-adb-wifi-go").unwrap();
    until(&mut app, "no Wi-Fi address", |a| has_part(a, "no-wifi has no Wi-Fi address: connect it to Wi-Fi first"));
    assert_eq!(Store::load().devices().into_iter().find(|d| d.name == "no-wifi").unwrap().host, "");

    // ---- Any USB device with two phones asks "Which one?"; the status bar names the phone picked.
    fake.adb_found(Ok(vec![
        FakeRemote::adb_device("R58N123ABC", "Pixel_7", DeviceState::Device),
        FakeRemote::adb_device("R52T999", "Galaxy_Tab", DeviceState::Device),
    ]));
    app.press("id:dev-any-usb").unwrap();
    app.press("id:dev-any-usb").unwrap();
    until(&mut app, "Which one?", |a| has_part(a, "Which one?") && has_part(a, "1 Pixel 7 (R58N123ABC) · 2 Galaxy Tab (R52T999)"));
    app.type_text("id:dev-shell", "2\n").unwrap();
    until(&mut app, "connected to the second", |a| has_part(a, "adb · Any USB · Galaxy Tab (R52T999)"));
}
