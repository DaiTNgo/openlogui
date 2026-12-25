//! Add Device (openspec add-device-dialog; headless, `nsh-testing`): the
//! button opens a dialog with the Device Settings form; nothing is written
//! until Add; the reason a save fails shows in the dialog; Duplicate goes
//! through the dialog; a kind change puts the usual port back. Its own
//! test binary: the config folder and the fake are per process.

use log_core::adb::DeviceState;
use log_core::device::{self, FakeRemote, Kind, Store};
use nsh_core::element::Root;
use nsh_core::geometry::{Point, Points, Size};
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

/// The box of `id` on screen: x, y, width, height.
fn bounds(app: &Headless, id: &str) -> (f32, f32, f32, f32) {
    let b = app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} is not shown")).bounds;
    (b.origin.x.0, b.origin.y.0, b.size.width.0, b.size.height.0)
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

#[test]
fn add_device_dialog() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_add_device_dialog_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    // A home with a ~/.ssh of its own: two Hosts (one with a user, port, key and Jump Server), two
    // keys (one without its .pub).
    let home_ssh = root.join("home").join(".ssh");
    std::fs::create_dir_all(&home_ssh).unwrap();
    std::fs::write(
        home_ssh.join("config"),
        format!(
            "Host bastion\n  HostName 10.9.0.1\n\nHost prod-db\n  HostName 10.9.0.7\n  User dba\n  Port 2222\n  IdentityFile {}\n  ProxyJump bastion\n",
            home_ssh.join("id_ed25519").display()
        ),
    )
    .unwrap();
    for file in ["id_ed25519", "id_ed25519.pub", "id_rsa"] {
        std::fs::write(home_ssh.join(file), "key").unwrap();
    }
    // SAFETY: set before the engine starts, in this test binary's only test.
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
        std::env::set_var("HOME", root.join("home"));
        std::env::set_var("USER", "tester");
    }
    let fake = FakeRemote::new();
    fake.adb_found(Ok(vec![FakeRemote::adb_device("R58N", "Pixel_7", DeviceState::Device), FakeRemote::adb_device("emulator-5554", "sdk_gphone64_arm64", DeviceState::Device)]));
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);

    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);
    let saved = |name: &str| Store::load().devices().into_iter().find(|d| d.name == name);
    let none_saved = || Store::load().devices().is_empty();
    let top_left = Point { x: Points(5.0), y: Points(5.0) };
    let text_of = |app: &Headless, id: &str| app.screen().input_text(id).ok().flatten().map(str::to_string).unwrap_or_default();
    let open_dialog = |app: &mut Headless| {
        app.press("id:open-files").unwrap();
        until(app, "the dialog", |a| shows(a, "id:add-dialog-add"));
    };

    // Add, then Save in "Name this Device": under `name`, or (None) under the default.
    let add_as = |app: &mut Headless, name: Option<&str>| {
        app.press("id:add-dialog-add").unwrap();
        until(app, "the name dialog", |a| shows(a, "id:name-dialog-save"));
        if let Some(name) = name {
            app.clear("id:set-name").unwrap();
            app.type_text("id:set-name", name).unwrap();
        }
        app.press("id:name-dialog-save").unwrap();
    };

    // ---- The button with nothing else open: the dialog (the bug: it did nothing), nothing written.
    app.press("id:dock-devices").unwrap();
    settle(&mut app, 200);
    open_dialog(&mut app);
    assert!(none_saved(), "nothing is written before Add");
    assert!(shows(&app, "id:set-kind-ssh") && shows(&app, "id:set-kind-adb") && shows(&app, "id:set-host"), "{:?}", texts(&app));
    assert!(!shows(&app, "id:set-delete") && !shows(&app, "id:set-refresh-config") && !shows(&app, "id:set-save"), "a new Device has no Remove, Source or Save");
    assert!(!shows(&app, "id:set-name"), "the form has no Name");
    // The card is the picker's width and the section index's, below its top, inside the window, and its foot (Add)
    // is in view however long the form: the body scrolls, not the card.
    let (cx, cy, cw, ch) = bounds(&app, "add-dialog");
    let (ax, ay, aw, ah) = bounds(&app, "add-dialog-add");
    assert_eq!(cw.round() as i32, 680 + 140, "the card's width: the form's 680 and the section index's 140");
    // The form has room: it is not collapsed to nothing between the head and the foot.
    let (_, ny, _, nh) = bounds(&app, "set-host");
    assert!(ch > 250.0 && nh > 10.0 && ny >= cy && ny + nh <= cy + ch, "the form shows in the card: host {:?} in card {:?}", (ny, nh), (cy, ch));
    assert!(cy >= 71.0 && cy + ch <= 900.0, "the card is inside the window: {:?}", (cx, cy, cw, ch));
    assert!(ax >= cx && ax + aw <= cx + cw && ay >= cy && ay + ah <= cy + ch + 0.5, "Add is inside the card: {:?} in {:?}", (ax, ay, aw, ah), (cx, cy, cw, ch));

    assert!(shows(&app, "text:10.0.0.5 or host.example.com"), "Host says what goes in it: {:?}", texts(&app));

    // ---- The section index at the left of the form lists what the kind shows; a click scrolls to it
    // and marks it; scrolling the body moves the mark.
    let entry = |name: &str| format!("id:add-dialog-index-{name}");
    let marked = |app: &Headless, name: &str| app.screen().accessibility_state(&entry(name)).unwrap().selected;
    let (ix, _, iw, _) = bounds(&app, "add-dialog-index");
    let (bx, _, _, _) = bounds(&app, "add-dialog-body");
    assert!(ix >= cx && ix + iw <= bx + 0.5 && (iw - 140.0).abs() < 1.0, "the index is a 140 pt column left of the body: index {:?} body x {bx}", (ix, iw));
    for name in ["address", "sign-in", "route", "keepalive", "port-forwards"] {
        assert!(shows(&app, &entry(name)), "SSH lists {name}: {:?}", texts(&app));
    }
    for name in ["connection", "network"] {
        assert!(shows(&app, &entry(&format!("group-{name}"))), "SSH heads the group {name}: {:?}", texts(&app));
    }
    // Tags and Agents are asked by the name dialog, not by the form.
    let no_device_group = |app: &Headless| !shows(app, &entry("tags")) && !shows(app, &entry("agents")) && !shows(app, &entry("group-device")) && !shows(app, "id:set-tag-new") && !shows(app, "id:set-agents");
    assert!(no_device_group(&app), "{:?}", texts(&app));
    assert!(marked(&app, "address") && !marked(&app, "port-forwards"), "the top of the form is in view: Address is marked");
    // A lower window: the SSH form, without a Device group, must still scroll to its end.
    app.set_viewport(Size { width: Points(1400.0), height: Points(700.0) }).unwrap();
    settle(&mut app, 100);
    app.press(&entry("sign-in")).unwrap();
    assert!(marked(&app, "sign-in") && !marked(&app, "address"), "a click marks its section");
    settle(&mut app, 800);
    app.scroll("id:add-dialog-body", Points(-5.0)).unwrap();
    settle(&mut app, 100);
    assert!(marked(&app, "sign-in") && !marked(&app, "route"), "the section in view stays marked as the body scrolls a little");
    app.scroll("id:add-dialog-body", Points(5000.0)).unwrap();
    settle(&mut app, 100);
    assert!(marked(&app, "port-forwards") && !marked(&app, "sign-in"), "the end of the form: Port forwards is marked");
    app.press(&entry("address")).unwrap();
    settle(&mut app, 800);
    app.scroll("id:add-dialog-body", Points(-5000.0)).ok();
    settle(&mut app, 100);
    assert!(marked(&app, "address") && !marked(&app, "port-forwards"), "back at the top: Address is marked");
    // Another kind, another set: a Browser has no Sign in or Route.
    app.press("id:set-kind-browser").unwrap();
    until(&mut app, "the Browser's index", |a| !shows(a, &entry("sign-in")) && shows(a, &entry("browser")));
    for name in ["address", "browser"] {
        assert!(shows(&app, &entry(name)), "a Browser lists {name}");
    }
    assert!(no_device_group(&app), "{:?}", texts(&app));
    assert!(!shows(&app, &entry("route")) && !shows(&app, &entry("group-network")), "a Browser lists no Route or Network group");
    // An ADB Device: the device block (list, pairing, by hand) is the first entry, then adb server and Logcat.
    app.press("id:set-kind-adb").unwrap();
    until(&mut app, "the ADB's index", |a| shows(a, &entry("logcat")) && !shows(a, &entry("browser")));
    for name in ["adb-device", "adb-server", "logcat"] {
        assert!(shows(&app, &entry(name)), "an ADB Device lists {name}");
    }
    assert!(no_device_group(&app), "{:?}", texts(&app));
    assert!(bounds(&app, "add-dialog-index-adb-device").1 < bounds(&app, "add-dialog-index-adb-server").1, "the device comes first");
    assert!(marked(&app, "adb-device") && !marked(&app, "adb-server"), "the top of the form is in view: adb device is marked");
    assert!(!shows(&app, &entry("sign-in")) && !shows(&app, &entry("route")), "an ADB Device lists no Sign in or Route");
    app.press("id:set-kind-ssh").unwrap();
    until(&mut app, "the SSH index again", |a| shows(a, &entry("sign-in")) && shows(a, &entry("route")));
    app.set_viewport(Size { width: Points(1400.0), height: Points(900.0) }).unwrap();
    settle(&mut app, 100);

    // ---- Add with nothing typed: the dialog stays, the reason is on its foot (an empty Name is not it).
    app.press("id:add-dialog-add").unwrap();
    until(&mut app, "the reason", |a| shows(a, "id:add-dialog-error"));
    assert!(has_part(&app, "Enter a host") && !shows(&app, "id:name-dialog"), "no name is asked yet: {:?}", texts(&app));
    // Each wrong field says so under itself, the foot counts them, their index entry is marked.
    assert!(shows(&app, "id:set-host-error") && has_part(&app, "1 field needs attention"), "{:?}", texts(&app));
    assert!(!shows(&app, "id:set-user-error"), "an empty User is the login name: not an error");
    // The wrong fields are on screen: the index has no dot for them.
    assert!(!shows(&app, "id:add-dialog-index-address-error"), "{:?}", texts(&app));
    // One below the fold has a dot on its entry, which goes once it is in view.
    let keepalive = text_of(&app, "id:set-keepalive");
    app.clear("id:set-keepalive").unwrap();
    app.type_text("id:set-keepalive", "x").unwrap();
    app.press("id:add-dialog-add").unwrap();
    until(&mut app, "the dot below the fold", |a| shows(a, "id:add-dialog-index-keepalive-error"));
    app.press("id:add-dialog-index-keepalive").unwrap();
    until(&mut app, "no dot once in view", |a| !shows(a, "id:add-dialog-index-keepalive-error"));
    app.clear("id:set-keepalive").unwrap();
    app.type_text("id:set-keepalive", &keepalive).unwrap();
    app.press("id:add-dialog-index-address").unwrap();
    settle(&mut app, 800);
    assert!(none_saved());

    // ---- A user, no host: "Enter a host"; an edit clears the line.
    app.type_text("id:set-user", "pi").unwrap();
    app.press("id:add-dialog-add").unwrap();
    until(&mut app, "the host is asked", |a| has_part(a, "Enter a host"));
    assert!(shows(&app, "id:add-dialog-add") && none_saved());
    app.type_text("id:set-host", "10.0.0.5").unwrap();
    until(&mut app, "the line goes with the edit", |a| !has_part(a, "Enter a host"));

    // ---- Enter in a one-line field is Add: the name is asked (the host by default); saved, closed,
    // the row accented, no tab, not connected.
    app.type_text("id:set-host", "\n").unwrap();
    until(&mut app, "the name dialog", |a| shows(a, "id:name-dialog-save"));
    assert_eq!(text_of(&app, "id:set-name"), "10.0.0.5", "the default is the host");
    app.clear("id:set-name").unwrap();
    app.type_text("id:set-name", "lab-1").unwrap();
    app.press("id:name-dialog-save").unwrap();
    until(&mut app, "added", |a| !shows(a, "id:add-dialog-add") && shows(a, "id:dev-lab-1"));
    assert!(shows(&app, "id:dev-just-added") && has_part(&app, "Added lab-1"), "{:?}", texts(&app));
    assert!(!shows(&app, "id:tab-page-device-lab-1") && !shows(&app, "id:dev-settings"), "Add opens no tab");
    let d = saved("lab-1").expect("saved");
    assert_eq!((d.kind, d.host.as_str(), d.user.as_str(), d.port), (Kind::Ssh, "10.0.0.5", "pi", 22));
    until(&mut app, "the accent goes", |a| !shows(a, "id:dev-just-added") && shows(a, "id:dev-lab-1"));

    // ---- Backdrop: closes an untouched dialog, not a changed one; Esc and Cancel drop what was typed.
    open_dialog(&mut app);
    app.press_at("id:add-dialog-backdrop", top_left).unwrap();
    until(&mut app, "an untouched dialog closes on the backdrop", |a| !shows(a, "id:add-dialog-add"));
    open_dialog(&mut app);
    app.type_text("id:set-host", "x").unwrap();
    app.press_at("id:add-dialog-backdrop", top_left).unwrap();
    settle(&mut app, 200);
    assert!(shows(&app, "id:add-dialog-add") && text_of(&app, "id:set-host") == "x", "a changed dialog stays");
    app.press_key("escape").unwrap();
    until(&mut app, "Esc closes", |a| !shows(a, "id:add-dialog-add"));
    open_dialog(&mut app);
    assert_eq!(text_of(&app, "id:set-host"), "", "what was typed is gone");
    app.type_text("id:set-host", "y").unwrap();
    app.press("id:add-dialog-cancel").unwrap();
    until(&mut app, "Cancel closes", |a| !shows(a, "id:add-dialog-add"));
    assert_eq!(Store::load().devices().len(), 1, "Cancel saves nothing");

    // ---- A name taken: said in the name dialog, which offers a free one; Esc returns to the form.
    open_dialog(&mut app);
    app.type_text("id:set-host", "10.0.0.6").unwrap();
    app.type_text("id:set-user", "pi").unwrap();
    add_as(&mut app, Some("lab-1"));
    until(&mut app, "the name is taken", |a| has_part(a, "A Device is already called lab-1") && shows(a, "id:name-dialog-use-free"));
    app.press_key("escape").unwrap();
    until(&mut app, "back to the form", |a| !shows(a, "id:name-dialog") && shows(a, "id:add-dialog-add"));
    assert_eq!(text_of(&app, "id:set-host"), "10.0.0.6", "what was typed stays");
    app.press_key("escape").unwrap();
    until(&mut app, "closed", |a| !shows(a, "id:add-dialog-add"));

    // ---- A name typed is kept; the default is the host (the next free one when taken), a Browser
    // browser-<port>, an ADB Device its serial.
    open_dialog(&mut app);
    app.type_text("id:set-host", "bench-host").unwrap();
    app.type_text("id:set-user", "pi").unwrap();
    add_as(&mut app, Some("typed-name"));
    until(&mut app, "added under the typed name", |a| !shows(a, "id:add-dialog-add") && shows(a, "id:dev-typed-name"));
    assert_eq!(saved("typed-name").map(|d| d.host), Some("bench-host".to_string()));
    open_dialog(&mut app);
    app.type_text("id:set-host", "bench-host").unwrap();
    app.type_text("id:set-user", "pi").unwrap();
    add_as(&mut app, None);
    until(&mut app, "added under the host", |a| !shows(a, "id:add-dialog-add") && shows(a, "id:dev-bench-host"));
    assert!(has_part(&app, "Added bench-host"), "{:?}", texts(&app));
    assert_eq!(saved("bench-host").map(|d| d.host), Some("bench-host".to_string()));
    open_dialog(&mut app);
    app.type_text("id:set-host", "bench-host").unwrap();
    app.type_text("id:set-user", "pi").unwrap();
    add_as(&mut app, None);
    until(&mut app, "the host is taken: the next free name", |a| !shows(a, "id:add-dialog-add") && shows(a, "id:dev-bench-host 2"));
    assert!(saved("bench-host 2").is_some());
    open_dialog(&mut app);
    app.press("id:set-kind-browser").unwrap();
    until(&mut app, "the Browser form", |a| shows(a, "id:set-browser-open"));
    assert!(shows(&app, "text:127.0.0.1"), "an empty Browser Host is this computer: {:?}", texts(&app));
    add_as(&mut app, None);
    until(&mut app, "the Browser added", |a| !shows(a, "id:add-dialog-add") && shows(a, "id:dev-browser-9222"));
    assert_eq!(saved("browser-9222").map(|d| (d.kind, d.port)), Some((Kind::Browser, 9222)));
    open_dialog(&mut app);
    app.press("id:set-kind-adb").unwrap();
    until(&mut app, "the ADB form", |a| shows(a, "id:set-adb-by-hand"));
    app.press("id:set-adb-by-hand").unwrap();
    until(&mut app, "the serial by hand", |a| shows(a, "id:set-adb-serial"));
    app.type_text("id:set-adb-serial", "bench-usb").unwrap();
    add_as(&mut app, None);
    until(&mut app, "the ADB Device added under its serial", |a| !shows(a, "id:add-dialog-add") && shows(a, "id:dev-bench-usb"));
    assert_eq!(saved("bench-usb").map(|d| d.adb_serial), Some("bench-usb".to_string()));

    // ---- The name dialog asks Tags and Agents (off by default; with Allow devices off, the line
    // says when agents will see the Device). The SSH form has no Device group either. Back keeps
    // what was chosen, a tag still in the field included; Save writes it, and Duplicate copies the tags (never the agents grant).
    let in_dialog = |id: &str| format!("id:name-dialog >> id:{id}");
    let agents_on = |app: &Headless| app.screen().accessibility_state("label:Agents may use this Device").unwrap().checked == Some(nsh_core::Checked::True);
    open_dialog(&mut app);
    app.press("id:set-kind-ssh").unwrap();
    until(&mut app, "the SSH form", |a| shows(a, "id:set-user"));
    assert!(no_device_group(&app), "{:?}", texts(&app));
    app.type_text("id:set-host", "tagged-host").unwrap();
    app.type_text("id:set-user", "root").unwrap();
    app.press("id:add-dialog-add").unwrap();
    until(&mut app, "the name dialog", |a| shows(a, "id:name-dialog-save"));
    assert!(has_part(&app, "Agents will see it once Allow devices is on in Settings › Agents."), "{:?}", texts(&app));
    assert!(!agents_on(&app), "off by default");
    app.type_text(&in_dialog("set-tag-new"), "lab").unwrap();
    app.submit(&in_dialog("set-tag-new")).unwrap();
    until(&mut app, "the chip", |a| shows(a, "id:set-tag-x-lab"));
    assert!(shows(&app, "id:name-dialog"), "Enter in the tag field adds the tag, it does not save");
    app.press(&in_dialog("set-agents")).unwrap();
    until(&mut app, "ticked", |a| agents_on(a));
    app.type_text(&in_dialog("set-tag-new"), "pending").unwrap();
    app.press("id:name-dialog-back").unwrap();
    until(&mut app, "back to the form", |a| !shows(a, "id:name-dialog"));
    app.press("id:add-dialog-add").unwrap();
    until(&mut app, "the name dialog again", |a| shows(a, "id:name-dialog-save"));
    assert!(shows(&app, "id:set-tag-x-lab") && agents_on(&app), "{:?}", texts(&app));
    assert_eq!(text_of(&app, "id:name-dialog >> id:set-tag-new"), "pending");
    app.clear("id:set-name").unwrap();
    app.type_text("id:set-name", "tagged").unwrap();
    app.press("id:name-dialog-save").unwrap();
    until(&mut app, "added", |a| !shows(a, "id:add-dialog-add") && shows(a, "id:dev-tagged"));
    let tagged = saved("tagged").expect("saved");
    assert_eq!((tagged.tags, tagged.agents), (vec!["lab".to_string(), "pending".to_string()], true));
    app.right_click("id:dev-tagged").unwrap();
    app.choose_menu_item("Duplicate").unwrap();
    until(&mut app, "the dialog", |a| shows(a, "id:add-dialog-add"));
    app.press("id:add-dialog-add").unwrap();
    until(&mut app, "the name dialog", |a| shows(a, "id:name-dialog-save"));
    assert!(shows(&app, "id:set-tag-x-lab") && shows(&app, "id:set-tag-x-pending") && !agents_on(&app), "the copy's tags, and agents are never carried over: {:?}", texts(&app));
    assert_eq!(text_of(&app, "id:name-dialog >> id:set-tag-new"), "");
    app.press_key("escape").unwrap();
    app.press_key("escape").unwrap();
    until(&mut app, "closed", |a| !shows(a, "id:add-dialog-add"));

    // ---- Nothing to reach, or a port that is not a port: the line says so, nothing is saved, and
    // what was typed is not turned into another port.
    let port_line = "Port is a number from 1 to 65535";
    let before = Store::load().devices().len();
    open_dialog(&mut app);
    app.press("id:set-kind-adb").unwrap();
    until(&mut app, "the ADB form", |a| shows(a, "id:set-adb-by-hand"));
    app.press("id:add-dialog-add").unwrap();
    until(&mut app, "a serial or an address is asked", |a| has_part(a, "Enter a serial (USB) or an address (Wi-Fi)"));
    assert_eq!(Store::load().devices().len(), before, "an ADB Device with nothing to reach is not saved");
    app.press("id:set-adb-by-hand").unwrap();
    until(&mut app, "the serial by hand", |a| shows(a, "id:set-adb-serial"));
    app.type_text("id:set-adb-serial", "R58N").unwrap();
    until(&mut app, "the line goes with the edit", |a| !has_part(a, "Enter a serial"));
    // Over USB there is no port to ask for; over Wi-Fi the address comes with one.
    assert!(!shows(&app, "id:set-port"), "no Port over USB");
    app.press("id:set-adb-by-wifi").unwrap();
    until(&mut app, "the address and port by hand", |a| shows(a, "id:set-host") && shows(a, "id:set-port") && !shows(a, "id:set-adb-serial"));
    assert_eq!(text_of(&app, "id:set-port"), "5555");
    // The switch clears nothing; an address typed is what replaces the serial.
    app.press("id:set-adb-by-usb").unwrap();
    until(&mut app, "the serial kept", |a| a.screen().input_text("id:set-adb-serial") == Ok(Some("R58N")));
    app.press("id:set-adb-by-wifi").unwrap();
    until(&mut app, "the address again", |a| shows(a, "id:set-host"));
    app.type_text("id:set-host", "10.0.0.9").unwrap();
    until(&mut app, "the address replaces the serial", |a| has_part(a, "This Device connects to: Address 10.0.0.9:5555") && !has_part(a, "serial R58N"));
    app.clear("id:set-port").unwrap();
    app.type_text("id:set-port", "70000").unwrap();
    app.press("id:add-dialog-add").unwrap();
    until(&mut app, "a port out of range is refused", |a| has_part(a, port_line));
    app.clear("id:set-port").unwrap();
    app.type_text("id:set-port", "22a").unwrap();
    app.press("id:add-dialog-add").unwrap();
    until(&mut app, "a port that is not digits is refused", |a| has_part(a, port_line));
    assert_eq!(text_of(&app, "id:set-port"), "22a", "the field keeps what was typed");
    assert_eq!(Store::load().devices().len(), before);
    app.press("id:set-kind-browser").unwrap();
    until(&mut app, "the Browser form", |a| shows(a, "id:set-browser-open"));
    app.clear("id:set-port").unwrap();
    app.press("id:add-dialog-add").unwrap();
    until(&mut app, "a Browser with no port is refused", |a| has_part(a, port_line));
    assert_eq!(Store::load().devices().len(), before);
    app.press("id:add-dialog-cancel").unwrap();
    until(&mut app, "closed", |a| !shows(a, "id:add-dialog-add"));
    open_dialog(&mut app);
    app.type_text("id:set-host", "10.0.0.9").unwrap();
    app.type_text("id:set-user", "pi").unwrap();
    app.clear("id:set-port").unwrap();
    app.press("id:add-dialog-add").unwrap();
    until(&mut app, "a cleared SSH port is refused", |a| has_part(a, port_line));
    assert!(saved("lab-4").is_none(), "a cleared port is not saved as 22");
    app.type_text("id:set-port", "2222").unwrap();
    until(&mut app, "the line goes with the edit", |a| !has_part(a, port_line));
    add_as(&mut app, Some("lab-4"));
    until(&mut app, "added with the port typed", |a| !shows(a, "id:add-dialog-add") && shows(a, "id:dev-lab-4"));
    assert_eq!(saved("lab-4").map(|d| d.port), Some(2222));

    // ---- A kind change puts the usual port back, unless the user typed one.
    open_dialog(&mut app);
    assert_eq!(text_of(&app, "id:set-port"), "22");
    app.press("id:set-kind-adb").unwrap();
    until(&mut app, "the ADB form", |a| shows(a, "id:set-adb-by-hand") && shows(a, "id:set-adb-found"));
    assert!(!shows(&app, "id:set-port"), "ADB over USB has no Port");
    app.press("id:set-adb-by-hand").unwrap();
    until(&mut app, "the switch", |a| shows(a, "id:set-adb-by-wifi"));
    app.press("id:set-adb-by-wifi").unwrap();
    until(&mut app, "the Wi-Fi port", |a| shows(a, "id:set-port"));
    assert_eq!(text_of(&app, "id:set-port"), "5555");
    app.press("id:set-kind-ssh").unwrap();
    until(&mut app, "the SSH form", |a| shows(a, "id:set-user"));
    assert_eq!(text_of(&app, "id:set-port"), "22");
    app.type_text("id:set-port", "22").unwrap();
    app.press("id:set-kind-adb").unwrap();
    until(&mut app, "the ADB form again", |a| shows(a, "id:set-adb-by-hand"));
    app.press("id:set-adb-by-hand").unwrap();
    until(&mut app, "the switch", |a| shows(a, "id:set-adb-by-wifi"));
    app.press("id:set-adb-by-wifi").unwrap();
    until(&mut app, "the Wi-Fi port again", |a| shows(a, "id:set-port"));
    assert_eq!(text_of(&app, "id:set-port"), "2222", "a typed port stays");
    app.press("id:add-dialog-cancel").unwrap();
    until(&mut app, "closed", |a| !shows(a, "id:add-dialog-add"));

    // ---- ADB: what adb sees fills the serial and gives the default name; Pair with code… is there.
    open_dialog(&mut app);
    app.press("id:set-kind-adb").unwrap();
    until(&mut app, "what adb sees", |a| shows(a, "id:set-adb-found-R58N") && shows(a, "id:set-adb-found-emulator-5554"));
    assert!(shows(&app, "id:set-adb-pair-open"), "{:?}", texts(&app));
    app.press("id:set-adb-found-R58N").unwrap();
    until(&mut app, "the form points at the row", |a| has_part(a, "This Device connects to: Serial R58N"));
    app.press("id:add-dialog-add").unwrap();
    until(&mut app, "the name dialog", |a| shows(a, "id:name-dialog-save"));
    let named = text_of(&app, "id:set-name");
    assert!(!named.is_empty(), "the default is the model's");
    app.press("id:name-dialog-save").unwrap();
    until(&mut app, "the ADB Device added", |a| !shows(a, "id:add-dialog-add") && shows(a, &format!("id:dev-{named}")));
    let d = saved(&named).expect("saved");
    assert_eq!((d.kind, d.adb_serial.as_str(), d.port), (Kind::Adb, "R58N", 5555));

    // ---- A name typed in the dialog stays after Back.
    open_dialog(&mut app);
    app.type_text("id:set-host", "kept-host").unwrap();
    app.type_text("id:set-user", "pi").unwrap();
    app.press("id:add-dialog-add").unwrap();
    until(&mut app, "the name dialog", |a| shows(a, "id:name-dialog-back"));
    app.clear("id:set-name").unwrap();
    app.type_text("id:set-name", "bench-phone").unwrap();
    app.press("id:name-dialog-back").unwrap();
    until(&mut app, "back to the form", |a| !shows(a, "id:name-dialog"));
    app.press("id:add-dialog-add").unwrap();
    until(&mut app, "the name dialog again", |a| shows(a, "id:name-dialog-back"));
    assert_eq!(text_of(&app, "id:set-name"), "bench-phone");
    app.press("id:name-dialog-back").unwrap();
    app.press("id:add-dialog-cancel").unwrap();
    until(&mut app, "closed", |a| !shows(a, "id:add-dialog-add"));

    // ---- Duplicate: the dialog filled, nothing saved until Add.
    let before = Store::load().devices().len();
    app.right_click("id:dev-lab-1").unwrap();
    app.choose_menu_item("Duplicate").unwrap();
    until(&mut app, "the dialog", |a| shows(a, "id:add-dialog-add"));
    assert_eq!(text_of(&app, "id:set-host"), "10.0.0.5");
    app.press("id:add-dialog-add").unwrap();
    until(&mut app, "the name dialog", |a| shows(a, "id:name-dialog-back"));
    assert_eq!(text_of(&app, "id:set-name"), "lab-1 copy");
    app.press("id:name-dialog-back").unwrap();
    assert_eq!(Store::load().devices().len(), before, "nothing saved yet");
    app.press("id:add-dialog-cancel").unwrap();
    until(&mut app, "closed", |a| !shows(a, "id:add-dialog-add"));
    assert_eq!(Store::load().devices().len(), before, "Cancel saves no copy");
    app.right_click("id:dev-lab-1").unwrap();
    app.choose_menu_item("Duplicate").unwrap();
    until(&mut app, "the dialog", |a| shows(a, "id:add-dialog-add"));
    add_as(&mut app, None);
    until(&mut app, "the copy", |a| !shows(a, "id:add-dialog-add") && shows(a, "id:dev-lab-1 copy"));
    let c = saved("lab-1 copy").expect("saved");
    assert_eq!((c.host.as_str(), c.user.as_str()), ("10.0.0.5", "pi"));
    assert!(!shows(&app, "id:tab-page-device-lab-1 copy"), "Add opens no tab");
    app.right_click("id:dev-lab-1").unwrap();
    app.choose_menu_item("Duplicate").unwrap();
    until(&mut app, "the dialog", |a| shows(a, "id:add-dialog-add"));
    app.press("id:add-dialog-add").unwrap();
    until(&mut app, "the name dialog", |a| shows(a, "id:name-dialog-back"));
    assert_eq!(text_of(&app, "id:set-name"), "lab-1 copy 2", "another name");
    app.press_key("escape").unwrap();
    app.press_key("escape").unwrap();
    until(&mut app, "closed", |a| !shows(a, "id:add-dialog-add"));

    // ---- The filter that hides the new row goes.
    app.type_text("id:dev-filter", "bench").unwrap();
    until(&mut app, "filtered", |a| !shows(a, "id:dev-lab-1"));
    open_dialog(&mut app);
    app.type_text("id:set-host", "10.0.0.7").unwrap();
    app.type_text("id:set-user", "pi").unwrap();
    add_as(&mut app, Some("lab-2"));
    until(&mut app, "the row shows", |a| shows(a, "id:dev-lab-2"));
    assert_eq!(text_of(&app, "id:dev-filter"), "", "the filter is cleared");

    // ---- ⌘Enter adds from anywhere in the form.
    open_dialog(&mut app);
    app.type_text("id:set-host", "10.0.0.8").unwrap();
    app.type_text("id:set-user", "pi").unwrap();
    app.press_key("mod+enter").unwrap();
    until(&mut app, "the name dialog", |a| shows(a, "id:name-dialog-save"));
    app.clear("id:set-name").unwrap();
    app.type_text("id:set-name", "lab-3").unwrap();
    app.press_key("mod+enter").unwrap();
    until(&mut app, "added by ⌘Enter", |a| !shows(a, "id:add-dialog-add") && shows(a, "id:dev-lab-3"));
    assert!(saved("lab-3").is_some());

    // ---- SSH: a pasted address is split; the User field shows the local login name.
    open_dialog(&mut app);
    assert!(shows(&app, "text:tester"), "User shows the local login name: {:?}", texts(&app));
    let paste = |app: &mut Headless, id: &str, text: &str| {
        let mut p = nsh_core::PasteEvent::default();
        p.text = text.to_string();
        app.paste(id, &p).unwrap();
    };
    paste(&mut app, "id:set-host", "deploy@10.20.4.12:2222");
    until(&mut app, "the address split", |a| text_of(a, "id:set-user") == "deploy" && text_of(a, "id:set-port") == "2222");
    assert_eq!(text_of(&app, "id:set-host"), "10.20.4.12");
    assert!(has_part(&app, "Filled user and port from the address"), "{:?}", texts(&app));
    app.clear("id:set-host").unwrap();
    paste(&mut app, "id:set-host", "ssh -p 2200 ops@box");
    until(&mut app, "the ssh command split", |a| text_of(a, "id:set-user") == "ops" && text_of(a, "id:set-port") == "2200");
    assert_eq!(text_of(&app, "id:set-host"), "box");
    // Typed text is split when the field is left, not key by key.
    app.clear("id:set-host").unwrap();
    app.type_text("id:set-host", "dba@db.internal:2022").unwrap();
    assert_eq!(text_of(&app, "id:set-host"), "dba@db.internal:2022", "typing does not split");
    app.type_text("id:set-user", "").unwrap(); // focus moves to User: Host loses it
    until(&mut app, "the typed address split on leaving", |a| text_of(a, "id:set-user") == "dba" && text_of(a, "id:set-port") == "2022");
    assert_eq!(text_of(&app, "id:set-host"), "db.internal");

    // ---- SSH: the Hosts of ~/.ssh/config are offered under Host and fill the form, Source included.
    app.clear("id:set-host").unwrap();
    until(&mut app, "every Host of the config", |a| shows(a, "id:set-host-pick-bastion") && shows(a, "id:set-host-pick-prod-db"));
    // The popup is over the form: it moves no field, and Esc shuts it before the dialog.
    let user_at = bounds(&app, "set-user");
    app.press_key("escape").unwrap();
    until(&mut app, "the popup shut, the dialog not", |a| !shows(a, "id:set-host-suggestions") && shows(a, "id:add-dialog-add"));
    assert_eq!(bounds(&app, "set-user"), user_at);
    app.press_key("down").unwrap();
    until(&mut app, "Down opens it again", |a| shows(a, "id:set-host-suggestions"));
    assert_eq!(bounds(&app, "set-user"), user_at);
    app.type_text("id:set-host", "prod").unwrap();
    until(&mut app, "the list narrows", |a| shows(a, "id:set-host-pick-prod-db") && !shows(a, "id:set-host-pick-bastion"));
    app.clear("id:set-host").unwrap();
    until(&mut app, "the list is whole again", |a| shows(a, "id:set-host-pick-bastion"));
    app.press("id:set-host-pick-bastion").unwrap();
    until(&mut app, "bastion filled", |a| text_of(a, "id:set-host") == "10.9.0.1");
    assert_eq!((text_of(&app, "id:set-user").as_str(), text_of(&app, "id:set-port").as_str()), ("tester", "22"), "no User in the config: the local login name");
    assert!(has_part(&app, "Filled from Host bastion of ~/.ssh/config"), "{:?}", texts(&app));
    add_as(&mut app, None);
    until(&mut app, "bastion added", |a| !shows(a, "id:add-dialog-add") && shows(a, "id:dev-bastion"));
    let b = saved("bastion").expect("saved");
    assert_eq!((b.host.as_str(), b.user.as_str(), b.port, b.imported.as_deref()), ("10.9.0.1", "tester", 22, Some("bastion")), "Source is the Host, as Import sets it");
    open_dialog(&mut app);
    app.type_text("id:set-host", "prod").unwrap();
    until(&mut app, "the popup", |a| shows(a, "id:set-host-pick-prod-db"));
    app.press("id:set-host-pick-prod-db").unwrap();
    until(&mut app, "prod-db filled", |a| text_of(a, "id:set-port") == "2222" && shows(a, "id:set-key"));
    assert_eq!((text_of(&app, "id:set-host").as_str(), text_of(&app, "id:set-user").as_str()), ("10.9.0.7", "dba"));
    assert_eq!(text_of(&app, "id:set-key"), home_ssh.join("id_ed25519").display().to_string());
    add_as(&mut app, None);
    until(&mut app, "prod-db added", |a| !shows(a, "id:add-dialog-add") && shows(a, "id:dev-prod-db"));
    let p = saved("prod-db").expect("saved");
    assert_eq!((p.sign_in, p.jump.as_deref(), p.imported.as_deref()), (device::SignIn::Key, Some("bastion"), Some("prod-db")));
    assert_eq!(p.key_path, home_ssh.join("id_ed25519").display().to_string());

    // ---- SSH: Key file has Browse… and a menu of the keys of ~/.ssh that have a .pub.
    open_dialog(&mut app);
    app.press("id:set-signin-key-file").unwrap();
    until(&mut app, "the Key file field", |a| shows(a, "id:set-key") && shows(a, "id:set-key-browse") && shows(a, "id:set-key-menu"));
    app.press("id:set-key-menu").unwrap();
    app.choose_menu_item("id_ed25519").unwrap();
    until(&mut app, "the key from the menu", |a| text_of(a, "id:set-key") == home_ssh.join("id_ed25519").display().to_string());
    app.on_open_dialog(vec![home_ssh.join("id_rsa")]).unwrap();
    app.press("id:set-key-browse").unwrap();
    until(&mut app, "the key from Browse…", |a| text_of(a, "id:set-key") == home_ssh.join("id_rsa").display().to_string());
    app.press("id:add-dialog-cancel").unwrap();
    until(&mut app, "closed", |a| !shows(a, "id:add-dialog-add"));

    // ---- Settings of a saved Device shows the same line in its foot bar.
    app.press("id:dev-lab-1").unwrap();
    until(&mut app, "Settings", |a| shows(a, "id:dev-settings") && shows(a, "id:set-host"));
    app.clear("id:set-host").unwrap();
    app.press("id:set-save").unwrap();
    until(&mut app, "the line in the foot bar", |a| shows(a, "id:set-error") && has_part(a, "Enter a host"));
    assert_eq!(saved("lab-1").map(|d| d.host), Some("10.0.0.5".to_string()), "the Device is as it was");
    // Rename…: an emptied name is refused there, a typed one renames the Device.
    app.type_text("id:set-host", "10.0.0.5").unwrap();
    let top = |app: &Headless, id: &str| app.screen().layout(id).unwrap().unwrap().bounds.origin.y.0;
    let below = top(&app, "id:set-host");
    app.press("id:set-rename").unwrap();
    until(&mut app, "the name is a field", |a| shows(a, "id:set-name"));
    assert!(!shows(&app, "id:name-dialog-backdrop") && !shows(&app, "id:set-rename"), "in the head, no dialog: {:?}", texts(&app));
    assert_eq!(top(&app, "id:set-host"), below, "nothing under the head moves");
    // Esc puts the name back.
    app.clear("id:set-name").unwrap();
    app.type_text("id:set-name", "other").unwrap();
    app.press_key("escape").unwrap();
    until(&mut app, "the name as it was", |a| !shows(a, "id:set-name") && shows(a, "id:set-rename"));
    assert!(saved("lab-1").is_some() && saved("other").is_none());
    app.press("id:set-rename").unwrap();
    until(&mut app, "the field again", |a| shows(a, "id:set-name"));
    app.clear("id:set-name").unwrap();
    app.submit("id:set-name").unwrap();
    until(&mut app, "an emptied name is refused", |a| has_part(a, "A Device needs a name"));
    assert_eq!(top(&app, "id:set-host"), below, "nor does the refusal move it");
    assert!(saved("lab-1").is_some(), "the Device is as it was");
    app.type_text("id:set-name", "lab-one").unwrap();
    app.submit("id:set-name").unwrap();
    until(&mut app, "renamed", |a| !shows(a, "id:set-name") && shows(a, "id:dev-lab-one"));
    assert!(saved("lab-1").is_none() && saved("lab-one").is_some());
}
