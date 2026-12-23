//! The Add Device form does not shift (ssh-add-ux-review 12): in each state, everything above the
//! part that changed stays where it was (so the scroll offset does too), and a press on a segment
//! or a switch keeps the keyboard focus on its control (rule 11).

use log_core::device::{self, FakeRemote};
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

/// Where each of `ids` is.
fn at(app: &Headless, ids: &[&str]) -> Vec<(String, f32, f32)> {
    ids.iter()
        .map(|id| {
            let b = app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} is not shown")).bounds;
            (id.to_string(), b.origin.x.0, b.origin.y.0)
        })
        .collect()
}

fn checked(app: &Headless, id: &str) -> bool {
    app.screen().accessibility_state(&format!("id:{id}")).unwrap().checked == Some(nsh_core::Checked::True)
}

/// Focuses the field `from` and Tabs `tabs` times, onto a group of segments.
fn tab_from(app: &mut Headless, from: &str, tabs: usize) {
    app.type_text(&format!("id:{from}"), "").unwrap();
    for _ in 0..tabs {
        app.press_key("tab").unwrap();
    }
    settle(app, 100);
}

/// Presses `key` on the focused group and waits: `id` is chosen then. A second press in a row
/// only works while the focus is still on the control, which a remade one has lost.
fn chooses(app: &mut Headless, key: &str, id: &str) {
    app.press_key(key).unwrap();
    settle(app, 150);
    assert!(checked(app, id), "{key} chooses {id} (the focus stayed)");
}

#[test]
fn add_device_form_does_not_shift() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_device_form_positions_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    std::fs::create_dir_all(root.join("home")).unwrap();
    // SAFETY: set before the engine starts, in this test binary's only test.
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
        std::env::set_var("HOME", root.join("home"));
        std::env::set_var("USER", "tester");
    }
    device::set_remote(FakeRemote::new() as Arc<dyn device::Remote>);

    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);
    app.press("id:dock-devices").unwrap();
    settle(&mut app, 200);
    app.press("id:open-files").unwrap();
    until(&mut app, "the dialog", |a| shows(a, "id:add-dialog-add"));

    // ---- Empty, an error, a long text.
    let top = ["set-kind-ssh", "set-host", "set-user", "set-port", "set-signin-ssh-agent", "set-route-direct", "set-keepalive", "set-fwd-add"];
    let empty = at(&app, &top);
    app.press("id:add-dialog-add").unwrap();
    until(&mut app, "the reason", |a| shows(a, "id:set-host-error"));
    assert!(!shows(&app, "id:set-user-error"), "an empty User is the login name");
    assert_eq!(at(&app, &top), empty, "an error moves nothing");
    app.type_text("id:set-host", "a-very-long-host-name-that-goes-on-and-on.and-on.internal.example.com").unwrap();
    settle(&mut app, 100);
    assert_eq!(at(&app, &top), empty, "a long text moves nothing");

    // ---- Each way to sign in: nothing moves but what is inside the pane.
    for way in ["key-file", "password", "ssh-agent"] {
        app.press(&format!("id:set-signin-{way}")).unwrap();
        settle(&mut app, 100);
        assert_eq!(at(&app, &top), empty, "sign in: {way}");
    }
    // By keyboard: two arrows in a row on each control, so the focus survives the first.
    tab_from(&mut app, "set-port", 1);
    chooses(&mut app, "right", "set-signin-key-file");
    chooses(&mut app, "right", "set-signin-password");
    chooses(&mut app, "right", "set-signin-ssh-agent");
    assert_eq!(at(&app, &top), empty);
    app.press_key("tab").unwrap();
    chooses(&mut app, "right", "set-agent-1password");
    chooses(&mut app, "right", "set-agent-secretive");
    chooses(&mut app, "left", "set-agent-1password");
    assert_eq!(at(&app, &top), empty, "the agent");

    // ---- The switch: its line changes in place, and a second Space turns it back.
    tab_from(&mut app, "set-preferred-key", 2);
    app.press_key("space").unwrap();
    until(&mut app, "the line says it stops", |a| texts(a).iter().any(|t| t.starts_with("Never reconnects")));
    assert_eq!(at(&app, &top), empty, "the switch on");
    app.press_key("space").unwrap();
    until(&mut app, "off again: the focus stayed", |a| !texts(a).iter().any(|t| t.starts_with("Never reconnects")));
    assert_eq!(at(&app, &top), empty, "the switch off");

    // ---- Each Route, scrolled down to it: what is above it stays, so the scroll did.
    app.press("id:add-dialog-index-route").unwrap();
    settle(&mut app, 800);
    let above = ["set-host", "set-user", "set-signin-ssh-agent", "set-asks", "set-route-direct"];
    let scrolled = at(&app, &above);
    for way in ["jump", "proxy", "command", "direct"] {
        app.press(&format!("id:set-route-{way}")).unwrap();
        settle(&mut app, 200);
        assert_eq!(at(&app, &above), scrolled, "route: {way}");
    }
    tab_from(&mut app, "set-preferred-key", 3);
    chooses(&mut app, "right", "set-route-jump");
    chooses(&mut app, "right", "set-route-proxy");
    app.press_key("tab").unwrap();
    chooses(&mut app, "right", "set-proxy-socks4");
    chooses(&mut app, "right", "set-proxy-http");
    assert_eq!(at(&app, &above), scrolled);
    app.press("id:set-route-direct").unwrap();
    settle(&mut app, 100);

    // ---- A forward rule, and its type.
    let over = ["set-host", "set-route-direct", "set-keepalive", "set-fwd-add"];
    let before = at(&app, &over);
    app.press("id:set-fwd-add").unwrap();
    until(&mut app, "the rule", |a| shows(a, "id:set-fwd-0-local"));
    assert_eq!(at(&app, &over), before, "a new rule goes under the button");
    // Focus scrolls to what it is on: positions are compared from there.
    tab_from(&mut app, "set-keepalive-missed", 2);
    let before = at(&app, &over);
    chooses(&mut app, "right", "set-fwd-0-remote");
    // Back to Local, as tall as Remote (at the end of the scroll a shorter rule would move the view).
    chooses(&mut app, "left", "set-fwd-0-local");
    assert_eq!(at(&app, &over), before, "the rule's type");

    // ---- Test: running, its question, its result are in the foot and a dialog.
    let all = ["set-host", "set-user", "set-route-direct", "set-keepalive", "set-fwd-add"];
    app.press("id:set-fwd-0-delete").unwrap();
    app.clear("id:set-host").unwrap();
    app.type_text("id:set-host", "newkey.lab").unwrap();
    settle(&mut app, 100);
    let before = at(&app, &all);
    app.press("id:set-test").unwrap();
    until(&mut app, "the host key question", |a| shows(a, "id:set-test-hostkey"));
    assert_eq!(at(&app, &all), before, "Test running, question open");
    app.press("id:set-test-trust").unwrap();
    until(&mut app, "signed in", |a| texts(a).iter().any(|t| t.contains("Signed in as tester")) || texts(a).iter().any(|t| t.contains("Signed in")));
    assert_eq!(at(&app, &all), before, "Test result");

    // ---- Connect with keeps the focus across kinds.
    app.press("id:add-dialog-index-address").unwrap();
    settle(&mut app, 800);
    app.type_text("id:set-host", "").unwrap();
    app.press_key("shift+tab").unwrap();
    settle(&mut app, 100);
    chooses(&mut app, "right", "set-kind-adb");
    chooses(&mut app, "right", "set-kind-browser");
}
