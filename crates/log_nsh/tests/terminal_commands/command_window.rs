//! A Command's tab in a window of its own (ADR-0057, `.scratch/tab-in-own-window/issues/01`): what runs goes on
//! through the move, closing the window gives the tab back, and what is asked or said there shows there.

use super::command_dialogs::{Setup, key, palette, press, settle, setup, setup_on, shows, texts};
use log_core::device::{self, FakeRemote};
use nsh_core::geometry::{Points, point};
use nsh_core::platform::Os;
use nsh_testing::{DragOptions, Headless};
use std::path::Path;
use std::sync::Arc;

const FOLLOW: &str = "tail -f /var/log/api/api.log";
const MINE: &str = "[[command]]\nname = \"one\"\nrun = \"echo one\"\n\n[[command]]\nname = \"two\"\nrun = \"echo two\"\n\n[[command]]\nname = \"follow\"\nrun = \"tail -f /var/log/api/api.log\"\n";

/// The app with /one, /two and /follow in My commands.
fn start(tag: &str, os: Os) -> (Setup, Arc<FakeRemote>) {
    let fake = FakeRemote::new();
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);
    let mut s = if os == Os::MacOs { setup(tag) } else { setup_on(tag, os) };
    std::fs::write(s.cfg.join("commands.toml"), MINE).unwrap();
    until(&mut s.app, "the commands", |a| shows(a, "id:cmds-row-follow"));
    (s, fake)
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

fn windows(app: &mut Headless) -> Vec<String> {
    app.window_ids().unwrap()
}

/// Where the tab of `n` starts.
fn left(app: &Headless, n: &str) -> f32 {
    app.screen().layout(&format!("id:tab-page-command-{n}")).unwrap().unwrap().bounds.origin.x.0
}

/// The Commands tabs of the strip, left to right.
fn strip(app: &Headless) -> Vec<&'static str> {
    let mut v: Vec<(f32, &str)> = ["one", "two", "follow", "uno"]
        .into_iter()
        .filter(|n| shows(app, &format!("id:tabbar >> id:tab-page-command-{n}")))
        .map(|n| (left(app, n), n))
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v.into_iter().map(|(_, n)| n).collect()
}

/// `n` in a tab that stays.
fn open_kept(app: &mut Headless, n: &str) {
    settle(app, 700);
    press(app, &format!("cmds-row-{n}"));
    settle(app, 700);
    if shows(app, &format!("label:/{n} · Command — preview")) {
        app.right_click(&format!("id:tab-page-command-{n}")).unwrap();
        settle(app, 100);
        app.choose_menu_item("Keep Tab").unwrap();
        settle(app, 200);
    }
}

fn move_out(app: &mut Headless, n: &str) {
    app.right_click(&format!("id:tab-page-command-{n}")).unwrap();
    settle(app, 100);
    app.choose_menu_item("Open in New Window").unwrap();
    settle(app, 400);
}

fn focused(app: &mut Headless, id: &str) -> bool {
    app.window_state(id).unwrap().is_some_and(|s| s.focused)
}

fn running(app: &Headless) -> bool {
    texts(app).iter().any(|t| t == "Running on stg-1")
}

fn done(root: &Path) {
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_run_goes_on_through_the_window_and_back() {
    let _serial = crate::serial();
    let (Setup { mut app, root, .. }, fake) = start("win_run", Os::MacOs);
    let cancelled = || fake.cancelled.lock().unwrap().iter().filter(|c| *c == FOLLOW).count();
    let ran = || fake.ran.lock().unwrap().iter().filter(|c| *c == FOLLOW).count();
    let line = |a: &Headless| texts(a).iter().any(|t| t == "following /var/log/api/api.log");

    app.press("id:cmds-row-follow").unwrap();
    app.press("id:cmds-row-follow").unwrap();
    until(&mut app, "Run on", |a| shows(a, "id:cmd-pick"));
    press(&mut app, "cmd-pick-stg-1");
    until(&mut app, "following", |a| line(a) && running(a));

    move_out(&mut app, "follow");
    assert_eq!(windows(&mut app), ["main", "page-1"]);
    assert!(strip(&app).is_empty(), "it left the strip");
    // The log it covered shows in the main window; the run is in its own.
    assert!(shows(&app, "id:gridbox") && shows(&app, "id:page-window >> id:page-command"), "{:?}", texts(&app));
    assert!(running(&app) && line(&app), "{:?}", texts(&app));
    assert_eq!((ran(), cancelled()), (1, 0));

    // Its row brings the window forward; the main one stays on the log.
    settle(&mut app, 700);
    press(&mut app, "cmds-row-follow");
    assert!(focused(&mut app, "page-1") && strip(&app).is_empty() && shows(&app, "id:gridbox"));

    app.press_window_close("page-1").unwrap();
    settle(&mut app, 300);
    assert_eq!(windows(&mut app), ["main"]);
    assert_eq!(strip(&app), ["follow"]);
    assert!(shows(&app, "id:gridbox"), "back, not in front");
    assert_eq!((ran(), cancelled()), (1, 0));
    press(&mut app, "tab-page-command-follow");
    assert!(running(&app) && line(&app), "{:?}", texts(&app));

    // × of the tab in its window closes the tab: the run ends on the Device, and the window goes.
    move_out(&mut app, "follow");
    press(&mut app, "close-tab-page-command-follow");
    until(&mut app, "the run ended", |_| cancelled() == 1);
    assert_eq!(windows(&mut app), ["main"]);
    assert!(strip(&app).is_empty());
    done(&root);
}

#[test]
fn the_tab_goes_back_to_its_place_and_the_strip_leaves_it_alone() {
    let _serial = crate::serial();
    let (Setup { mut app, root, .. }, _fake) = start("win_place", Os::MacOs);
    for n in ["one", "two", "follow"] {
        open_kept(&mut app, n);
    }
    assert_eq!(strip(&app), ["one", "two", "follow"]);
    move_out(&mut app, "two");
    assert_eq!(strip(&app), ["one", "follow"]);

    // Its tab's menu there: back, and closing itself only.
    app.right_click("id:page-window-head >> id:tab-page-command-two").unwrap();
    settle(&mut app, 100);
    let menu: Vec<String> = app.menu().unwrap().into_iter().map(|e| e.label).collect();
    assert!(menu.iter().any(|l| l == "Back to Tab") && !menu.iter().any(|l| l == "Open in New Window" || l.starts_with("Close Other")), "{menu:?}");
    app.choose_menu_item("Back to Tab").unwrap();
    settle(&mut app, 300);
    assert_eq!(strip(&app), ["one", "two", "follow"]);

    // The same in a strip the user dragged.
    let by = left(&app, "one") - left(&app, "follow");
    app.drag("id:tab-page-command-follow", point(Points(by), Points(0.0)), DragOptions::default()).unwrap();
    settle(&mut app, 300);
    let dragged = strip(&app);
    assert_ne!(dragged, ["one", "two", "follow"]);
    move_out(&mut app, "two");
    press(&mut app, "page-window-back");
    assert_eq!(strip(&app), dragged);

    // Close All Tabs is the strip's.
    move_out(&mut app, "two");
    app.right_click("id:tab-page-command-one").unwrap();
    settle(&mut app, 100);
    app.choose_menu_item("Close All Tabs").unwrap();
    settle(&mut app, 400);
    assert!(strip(&app).is_empty());
    assert_eq!(windows(&mut app), ["main", "page-1"]);
    assert!(shows(&app, "id:page-window >> id:page-command"));
    done(&root);
}

#[test]
fn what_is_asked_and_said_in_the_window_shows_there() {
    let _serial = crate::serial();
    let (Setup { mut app, root, cfg, .. }, _fake) = start("win_ask", Os::MacOs);
    open_kept(&mut app, "one");
    move_out(&mut app, "one");

    press(&mut app, "cmd-more");
    app.choose_menu_item("Rename…").unwrap();
    settle(&mut app, 300);
    assert_eq!(app.screen().count("id:cmd-rename").unwrap(), 1, "asked once");
    assert!(focused(&mut app, "page-1"));
    app.clear("id:cmd-rename-name").unwrap();
    app.type_text("id:cmd-rename-name", "uno").unwrap();
    press(&mut app, "cmd-rename-save");
    settle(&mut app, 300);
    assert_eq!(windows(&mut app), ["main", "page-1"], "a rename keeps the window");
    assert!(shows(&app, "id:page-window-head >> id:tab-page-command-uno") && strip(&app).is_empty(), "{:?}", texts(&app));
    assert!(std::fs::read_to_string(cfg.join("commands.toml")).unwrap().contains("name = \"uno\""));

    // The note is in the window the user is in, and goes with them.
    assert_eq!(app.screen().count("id:toast").unwrap(), 1, "{:?}", texts(&app));
    assert!(shows(&app, "id:page-window-status >> id:toast"));
    press(&mut app, "dock-devices");
    assert!(!shows(&app, "id:page-window-status >> id:toast") && shows(&app, "id:statusbar >> id:toast"));

    // What shows in the main window brings it forward.
    press(&mut app, "cmd-more");
    assert!(focused(&mut app, "page-1"));
    let shortcut = app.menu().unwrap().into_iter().map(|e| e.label).find(|l| l.starts_with("Shortcut…")).unwrap();
    app.choose_menu_item(&shortcut).unwrap();
    settle(&mut app, 400);
    assert!(focused(&mut app, "main") && shows(&app, "id:tab-page-settings"));

    // Deleted from its ⋯: tab and window go.
    press(&mut app, "cmd-more");
    app.choose_menu_item("Delete").unwrap();
    settle(&mut app, 400);
    assert_eq!(windows(&mut app), ["main"]);
    done(&root);
}

#[test]
fn a_new_theme_and_a_closed_main_window_leave_it_open() {
    let _serial = crate::serial();
    let (Setup { mut app, root, .. }, _fake) = start("win_theme", Os::MacOs);
    open_kept(&mut app, "one");
    move_out(&mut app, "one");
    // Back in the main window, whose keys the palette's are.
    press(&mut app, "dock-devices");
    palette(&mut app, "dark", "appearance-dark");
    settle(&mut app, 600);
    assert_eq!(windows(&mut app), ["main", "page-1"]);
    assert!(shows(&app, "id:page-window >> id:page-command"));

    app.press_window_close("main").unwrap();
    settle(&mut app, 300);
    assert_eq!(windows(&mut app), ["page-1"]);
    app.press_window_close("page-1").unwrap();
    settle(&mut app, 300);
    assert!(!app.quit());
    app.reopen().unwrap();
    until(&mut app, "the tab is back in the main window", |a| strip(a) == ["one"]);
    done(&root);
}

#[test]
fn off_macos_ctrl_w_closes_the_window_and_the_main_one_ends_the_app() {
    let _serial = crate::serial();
    let (Setup { mut app, root, .. }, _fake) = start("win_windows", Os::Windows);
    open_kept(&mut app, "one");
    open_kept(&mut app, "two");
    move_out(&mut app, "one");
    app.type_text("id:page-window >> id:cmd-script", "!").unwrap();
    key(&mut app, "ctrl+w");
    settle(&mut app, 300);
    assert_eq!(windows(&mut app), ["main"]);
    assert_eq!(strip(&app), ["one", "two"], "the tab is back, and none was closed");

    move_out(&mut app, "one");
    app.press_window_close("main").unwrap();
    settle(&mut app, 500);
    assert!(app.quit(), "{:?}", windows(&mut app));
    done(&root);
}
