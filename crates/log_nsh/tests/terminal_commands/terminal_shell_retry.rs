//! When the Terminal's own shell is tried again after it could not be had
//! (headless, over a `FakeRemote`; ticket device-shell-stability/09): at once
//! after a lost connection, so lines keep their state as soon as the Device
//! is back; not for a minute when it hangs or is refused; never on a Device
//! with no shell to give. Each line still runs.

use crate::shell_remote::*;
use nsh_testing::Headless;
use std::sync::Arc;
use std::sync::atomic::Ordering;

const API: &str = "/var/log/api/api.log";

/// The app on a Live Log Space of prod-2.
fn on_prod2(test: &str) -> (Headless, std::path::PathBuf, Arc<ShellRemote>) {
    let r = ShellRemote::new();
    r.fake.put(API, "2026-12-08 10:00:01.000 INFO api starting\n");
    let (mut app, root) = start_app(test, "liveWindow\t20\n", &r);
    follow(&mut app, API);
    (app, root, r)
}

#[test]
fn after_a_reconnect_lines_keep_their_state_at_once() {
    let _serial = crate::serial();
    let (mut app, root, r) = on_prod2("terminal_shell_reconnect");
    enter(&mut app, "!cd /var/log");
    until(&mut app, "the prompt says the folder", |a| has(a, "prod-2 /var/log ›"));

    // ---- The connection is down: the line fails, and says so.
    r.fake.set_down(true);
    r.fake.drop_shells();
    settle(&mut app, 100);
    run(&mut app, "!pwd", "Could not open a shell on prod-2 (Network is unreachable); this command runs on its own");
    assert!(has(&app, "Network is unreachable"), "{:?}", texts(&app));

    // ---- Back: the very next line has a shell, in the last folder.
    r.fake.set_down(false);
    run(&mut app, "!pwd", "/var/log");
    assert_eq!(count(&app, RESTARTED), 1, "{:?}", texts(&app));
    enter(&mut app, "!cd /tmp");
    until(&mut app, "the prompt says the new folder", |a| has(a, "prod-2 /tmp ›"));
    run(&mut app, "!pwd", "/tmp");
    // The first shell, the try while down, the one after.
    assert_eq!(r.asked(), 3);

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_shell_that_hangs_is_not_tried_again_for_a_minute() {
    let _serial = crate::serial();
    let (mut app, root, r) = on_prod2("terminal_shell_hangs");
    r.fake.rc_hangs.store(true, Ordering::SeqCst);
    enter(&mut app, "!echo one");
    // Given up after 10 s.
    settle(&mut app, 8000);
    let hung = "The shell on prod-2 did not start (its rc file may be waiting for input); commands run on their own for a minute";
    until(&mut app, "given up", |a| has(a, hung));
    until(&mut app, "the line ran on its own", |a| has(a, "one") && !shows(a, "id:term-stop"));
    assert!(r.sent(0).last().is_some_and(|s| s == CLOSE), "{:?}", r.sent(0));
    // The next line does not wait for another start.
    run(&mut app, "!echo two", "two");
    assert_eq!(r.asked(), 1);
    assert_eq!(count(&app, hung), 1, "{:?}", texts(&app));

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_refused_session_is_not_a_lost_connection() {
    let _serial = crate::serial();
    let (mut app, root, r) = on_prod2("terminal_shell_refused");
    r.signed_in.store(true, Ordering::SeqCst);

    // Connected, but one more session is refused (`MaxSessions`).
    *r.refuses.lock().unwrap() = Some("Failed to open channel (ConnectFailed)".to_string());
    run(&mut app, "!echo one", "one");
    run(&mut app, "!echo two", "two");
    let refused = "Could not open a shell on prod-2 (Failed to open channel (ConnectFailed)); commands run on their own for a minute";
    assert_eq!(count(&app, refused), 1, "{:?}", texts(&app));
    assert_eq!(r.asked(), 1);

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

/// A Device with no `pipe` (ADB without shell v2).
#[test]
fn a_device_with_no_shell_to_give_says_it_once() {
    let _serial = crate::serial();
    let (mut app, root, r) = on_prod2("terminal_shell_none");
    *r.refuses.lock().unwrap() = Some("{} cannot run commands".to_string());
    run(&mut app, "!echo one", "one");
    run(&mut app, "!echo two", "two");
    let none = "prod-2 has no shell for the Terminal; each command runs on its own and nothing is kept";
    assert_eq!(count(&app, none), 1, "{:?}", texts(&app));
    assert_eq!(r.asked(), 1);

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}
