//! A Device's tab in a window of its own (ADR-0057, `.scratch/tab-in-own-window/issues/02`; headless, over the
//! Shells of `device_shell_input`): the Shell, its connection and its Transfers go on through the move, the
//! window has a right dock and keys of its own, and what the Device asks shows there.

use crate::device_shell_input::{Played, has_part, settle, shows, start_shell, start_shell_on, texts, until};
use log_core::device::{Foreground, ShellEnd};
use nsh_core::geometry::{Points, point};
use nsh_core::platform::Os;
use nsh_testing::{DragOptions, Headless};
use std::sync::Arc;

const IN: &str = "id:page-window >> id:";
const TAB: &str = "id:tabbar >> id:tab-page-device-prod-2";

fn within(id: &str) -> String {
    format!("{IN}{id}")
}

fn windows(app: &mut Headless) -> Vec<String> {
    app.window_ids().unwrap()
}

fn focused(app: &mut Headless, id: &str) -> bool {
    app.window_state(id).unwrap().is_some_and(|s| s.focused)
}

/// Open in New Window in the menu of prod-2's tab.
fn move_out(app: &mut Headless) {
    app.right_click(TAB).unwrap();
    settle(app, 100);
    app.choose_menu_item("Open in New Window").unwrap();
    until(app, "the window", |a| shows(a, &within("device-tab")));
    settle(app, 300);
}

/// Connects `other` in the main window; its Shell is the second one.
fn open_other(app: &mut Headless, played: &Arc<Played>) {
    settle(app, 700);
    app.press("id:dev-other").unwrap();
    app.press("id:dev-other").unwrap();
    until(app, "the other Shell", |_| played.shells() == 2);
    played.print(1, "other$ ");
    until(app, "its prompt", |a| has_part(a, "other$"));
    settle(app, 300);
}

fn width(app: &Headless, sel: &str) -> f32 {
    app.screen().layout(sel).unwrap().unwrap_or_else(|| panic!("no {sel}")).bounds.size.width.0
}

/// Every button of Files' toolbar (`ids`) is there, inside the toolbar and in one row.
pub fn toolbar_is_whole(app: &Headless, of: &str, ids: &[&str]) {
    let at = |id: &str| app.screen().layout(&format!("{of}{id}")).unwrap().unwrap_or_else(|| panic!("no {id}")).bounds;
    let bar = at("dev-files-toolbar");
    let (left, right) = (bar.origin.x.0, bar.origin.x.0 + bar.size.width.0);
    let mut last = left;
    for id in ids {
        let b = at(id);
        assert!(b.origin.x.0 >= last - 0.5 && b.origin.x.0 + b.size.width.0 <= right + 0.5, "{id} in {} pt: {b:?}, the bar ends at {right}", bar.size.width.0);
        assert!(b.size.width.0 >= 23.5, "{id} is not squeezed: {b:?}");
        last = b.origin.x.0 + b.size.width.0;
    }
}

/// The menu of the state in the window's status bar.
fn state_menu(app: &mut Headless, item: &str) {
    app.press(&within("dev-state")).unwrap();
    until(app, "the menu of the state", |a| shows(a, &format!("id:{item}")));
    app.press(&format!("id:{item}")).unwrap();
    settle(app, 200);
}

#[test]
fn the_shell_goes_on_through_the_window_and_back() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, played) = start_shell(root.path());
    played.print(0, "one\r\ntwo\r\n\x1b[?1049h\x1b[Htop is running");
    until(&mut app, "top", |a| has_part(a, "top is running"));

    move_out(&mut app);
    assert_eq!(windows(&mut app), ["main", "page-1"]);
    assert!(!shows(&app, TAB) && shows(&app, "id:statusbar") && !shows(&app, "id:statusbar >> id:dev-state"));
    assert!(has_part(&app, "top is running"), "{:?}", texts(&app));
    assert!(shows(&app, &within("statusbar-device")) && shows(&app, &within("device-dock")));
    assert!(!shows(&app, &within("dock-devices")), "the left dock is the main window's");
    app.type_text(&within("dev-shell"), "q").unwrap();
    until(&mut app, "typed", |_| played.got(0).ends_with('q'));
    played.print(0, "\x1b[?1049lthree$ ");
    until(&mut app, "the scrollback", |a| has_part(a, "two") && has_part(a, "three$") && !has_part(a, "top is running"));

    // A double click in the dock brings the window forward, on its Shell.
    app.press("id:dock-spaces").unwrap();
    app.press("id:dock-devices").unwrap();
    settle(&mut app, 700);
    app.press("id:dev-prod-2").unwrap();
    app.press("id:dev-prod-2").unwrap();
    settle(&mut app, 400);
    assert!(focused(&mut app, "page-1") && shows(&app, &within("dev-shell")) && !shows(&app, TAB));

    // Closing the window asks nothing and disconnects nothing.
    played.fake.run_in_shells(Foreground::Busy(Some("make".into())), 0);
    app.press_window_close("page-1").unwrap();
    settle(&mut app, 400);
    assert_eq!(windows(&mut app), ["main"]);
    assert!(shows(&app, TAB) && !shows(&app, "id:dev-ending"));
    assert!(played.fake.disconnected.lock().unwrap().is_empty());
    app.press(TAB).unwrap();
    until(&mut app, "all of it", |a| has_part(a, "two") && has_part(a, "three$"));
    assert_eq!((played.connects(), played.shells()), (1, 1), "one connection and one Shell all along");

    // × in the window asks there, at the ×.
    move_out(&mut app);
    app.press(&within("close-tab-page-device-prod-2")).unwrap();
    until(&mut app, "asked", |a| shows(a, "id:dev-ending"));
    assert_eq!(app.screen().count("id:dev-ending").unwrap(), 1);
    assert!(focused(&mut app, "page-1") && has_part(&app, "make is running in its shell and will be cut."));
    app.press("id:dev-ending-cancel").unwrap();
    until(&mut app, "kept", |a| !shows(a, "id:dev-ending"));
    assert_eq!(windows(&mut app), ["main", "page-1"]);
    app.press(&within("close-tab-page-device-prod-2")).unwrap();
    until(&mut app, "asked again", |a| shows(a, "id:dev-ending"));
    app.press("id:dev-ending-go").unwrap();
    until(&mut app, "disconnected", |_| *played.fake.disconnected.lock().unwrap() == ["prod-2"]);
    settle(&mut app, 300);
    assert_eq!(windows(&mut app), ["main"]);
    assert!(!shows(&app, TAB));
}

#[test]
fn each_window_has_its_dock_its_keys_and_its_shell() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, played) = start_shell(root.path());
    move_out(&mut app);
    open_other(&mut app, &played);
    let main_dock = "id:device-dock";
    assert_eq!(app.screen().count(main_dock).unwrap(), 2, "one in each window");

    // Typing goes to the Shell of its window. (A double click on its row brings it forward.)
    settle(&mut app, 700);
    app.press("id:dev-prod-2").unwrap();
    app.press("id:dev-prod-2").unwrap();
    settle(&mut app, 400);
    assert!(focused(&mut app, "page-1"));
    app.type_text(&within("dev-shell"), "aaa").unwrap();
    settle(&mut app, 200);
    assert!(played.got(0).ends_with("aaa") && !played.got(1).contains('a'), "{:?} {:?}", played.got(0), played.got(1));

    // The keys of the dock are the window's they are pressed in.
    app.press_key("mod+alt+b").unwrap();
    settle(&mut app, 200);
    assert!(!shows(&app, &within("device-dock")), "{} docks", app.screen().count(main_dock).unwrap());
    assert_eq!(app.screen().count(main_dock).unwrap(), 1, "the main window's stays");
    app.press_key("mod+alt+2").unwrap();
    settle(&mut app, 200);
    assert!(shows(&app, &within("dev-transfers")) && app.screen().count("id:dev-transfers").unwrap() == 1, "Transfers there only");
    app.press_key("mod+alt+1").unwrap();
    settle(&mut app, 200);
    assert!(!shows(&app, "id:dev-transfers"));

    // Its splitter moves its dock, not the main window's.
    let before = width(&app, &within("device-dock"));
    app.drag(&within("window-dock-splitter"), point(Points(-60.0), Points(0.0)), DragOptions::default()).unwrap();
    settle(&mut app, 200);
    assert_eq!(width(&app, &within("device-dock")), before + 60.0);
    app.press_window_close("page-1").unwrap();
    settle(&mut app, 300);
    assert_eq!(width(&app, main_dock), before, "the main window's dock kept its width");
}

#[test]
fn off_macos_ctrl_w_is_the_shells() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, played) = start_shell_on(root.path(), Os::Windows);
    move_out(&mut app);
    app.type_text(&within("dev-shell"), "x").unwrap();
    app.press_key("ctrl+w").unwrap();
    settle(&mut app, 300);
    assert!(played.got(0).ends_with("x\x17"), "a word deleted: {:?}", played.got(0));
    assert_eq!(windows(&mut app), ["main", "page-1"]);

    // The app's keys over a Shell go on in the main window.
    open_other(&mut app, &played);
    app.press_key("ctrl+p").unwrap();
    settle(&mut app, 300);
    assert!(shows(&app, "id:pk-input"), "Ctrl+P opens the picker: {:?}", played.got(1));
}

#[test]
fn what_the_device_asks_shows_in_its_window() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, _played) = start_shell(root.path());
    move_out(&mut app);

    // A Test's host key.
    state_menu(&mut app, "dev-m-settings");
    until(&mut app, "Settings", |a| shows(a, &within("dev-settings")));
    app.clear("id:set-host").unwrap();
    app.type_text("id:set-host", "newkey.lab").unwrap();
    app.press("id:set-test").unwrap();
    until(&mut app, "the host key question", |a| shows(a, "id:set-test-hostkey"));
    assert_eq!(app.screen().count("id:set-test-hostkey").unwrap(), 1, "asked once");
    let at = app.screen().layout("id:set-test-hostkey").unwrap().unwrap().bounds;
    assert!(at.origin.x.0 + at.size.width.0 <= 1000.0, "centered in the window, not in the main one: {at:?}");
    app.press("id:set-test-refuse").unwrap();
    until(&mut app, "refused", |a| !shows(a, "id:set-test-hostkey"));
    assert!(focused(&mut app, "page-1"));

    // A copy opened from its Files is a log: the main window comes forward with it.
    state_menu(&mut app, "dev-m-settings");
    until(&mut app, "listed", |a| shows(a, "id:dev-file-app.log"));
    app.press("id:dev-file-app.log").unwrap();
    settle(&mut app, 200);
    assert!(focused(&mut app, "page-1"));
    app.press("id:dev-copy").unwrap();
    until(&mut app, "the log", |a| shows(a, "id:gridbox"));
    settle(&mut app, 200);
    assert!(focused(&mut app, "main") && windows(&mut app).len() == 2);

    // Duplicate shows in the main window, which comes forward.
    app.right_click(&within("tab-page-device-prod-2")).unwrap();
    settle(&mut app, 100);
    app.choose_menu_item("Duplicate").unwrap();
    until(&mut app, "the dialog", |a| shows(a, "id:add-dialog-add"));
    assert!(focused(&mut app, "main"));
}

#[test]
fn a_renamed_or_deleted_device_keeps_or_closes_its_window() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, _played) = start_shell(root.path());
    move_out(&mut app);
    state_menu(&mut app, "dev-m-settings");
    app.press("id:set-rename").unwrap();
    until(&mut app, "the name field", |a| shows(a, "id:set-name"));
    app.clear("id:set-name").unwrap();
    app.type_text("id:set-name", "prod-9").unwrap();
    app.submit("id:set-name").unwrap();
    until(&mut app, "renamed", |a| shows(a, &within("tab-page-device-prod-9")));
    settle(&mut app, 300);
    assert_eq!(windows(&mut app), ["main", "page-1"]);
    assert!(!shows(&app, "id:tabbar >> id:tab-page-device-prod-9"));

    app.right_click(&within("tab-page-device-prod-9")).unwrap();
    settle(&mut app, 100);
    app.choose_menu_item("Delete Device…").unwrap();
    until(&mut app, "asked", |a| shows(a, "id:dev-delete-go"));
    app.press("id:dev-delete-go").unwrap();
    until(&mut app, "deleted", |a| !shows(a, "id:dev-prod-9"));
    settle(&mut app, 300);
    assert_eq!(windows(&mut app), ["main"]);
}

#[test]
fn a_lost_connection_comes_back_and_an_upload_goes_on() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, played) = start_shell(root.path());
    until(&mut app, "listed", |a| shows(a, "id:dev-drop-target"));
    played.fake.set_upload_ms(3000);
    let file = root.path().join("one.bin");
    std::fs::write(&file, vec![1u8; 100]).unwrap();
    app.drop_files("id:dev-drop-target", vec![format!("file://{}", file.display())]).unwrap();
    until(&mut app, "under way", |a| shows(a, "id:dev-xchip"));
    move_out(&mut app);
    assert!(shows(&app, &within("dev-xchip")), "it goes on: {:?}", texts(&app));
    assert!(shows(&app, "id:title-xchip"), "and is said in the main window, which may be all the user sees");
    app.press_window_close("page-1").unwrap();
    settle(&mut app, 200);
    move_out(&mut app);
    settle(&mut app, 1500);
    until(&mut app, "uploaded", |a| !shows(a, "id:dev-xchip"));
    assert!(!has_part(&app, "transfer failed"), "{:?}", texts(&app));
    assert_eq!(played.connects(), 1);

    log_nsh::devices::set_retry_wait(Some(300));
    played.fake.set_down(true);
    played.end(0, ShellEnd::Lost);
    until(&mut app, "lost", |a| shows(a, &within("dev-lost")));
    played.fake.set_down(false);
    until(&mut app, "a new Shell", |_| played.shells() == 2);
    log_nsh::devices::set_retry_wait(None);
    settle(&mut app, 300);
    assert_eq!(windows(&mut app), ["main", "page-1"]);
    assert!(shows(&app, &within("dev-shell")) && !shows(&app, TAB));
}
