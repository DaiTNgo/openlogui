//! The Terminal's own shell when its Log Space is closed or goes Dormant
//! while the shell is not free (headless, over a `FakeRemote`; ticket
//! device-shell-stability/08): a command running gets a ⌃C, then its shell is
//! closed; one that starts is closed; the Terminal takes a line of another
//! Log Space at once, whose own command is left alone; a Log Space that wakes
//! gets a new shell.

use crate::shell_remote::*;

const API: &str = "/var/log/api/api.log";
const DB: &str = "/var/log/db/db.log";
const WORKER: &str = "/var/log/api/worker.log";
const LINE: &str = "2026-12-08 10:00:01.000 INFO api starting\n";

fn remote() -> std::sync::Arc<ShellRemote> {
    let r = ShellRemote::new();
    for f in [API, DB, WORKER] {
        r.fake.put(f, LINE);
    }
    r
}

/// Starts `tail -f file` and waits until the Device runs it.
fn tail(app: &mut nsh_testing::Headless, r: &ShellRemote, file: &str) {
    enter(app, &format!("!tail -f {file}"));
    until(app, "the tail runs", |a| shows(a, "id:term-stop") && r.ran(&format!("tail -f {file}")));
}

/// The last two things the `i`th shell was sent are a ⌃C and a close.
fn stopped_and_closed(r: &ShellRemote, i: usize) -> bool {
    r.sent(i).ends_with(&[CTRL_C.to_string(), CLOSE.to_string()])
}

#[test]
fn closing_a_log_space_ends_its_running_command_only() {
    let _serial = crate::serial();
    let r = remote();
    let (mut app, root) = start_app("terminal_shell_close", "liveWindow\t20\n", &r);
    let a = follow(&mut app, API);
    let b = follow(&mut app, DB);
    choose(&mut app, a);
    tail(&mut app, &r, API);

    // ---- Closed while its command runs, with another Log Space on the same Device.
    close(&mut app, a);
    until(&mut app, "a ⌃C, then the close", |_| stopped_and_closed(&r, 0));
    assert!(r.fake.cancelled.lock().unwrap().iter().any(|c| c == &format!("tail -f {API}")));
    assert!(!shows(&app, "id:term-stop"), "{:?}", texts(&app));
    // The other Log Space's Terminal takes a line at once, in a shell of its own.
    run(&mut app, "!echo from-b", "from-b");
    assert_eq!(r.asked(), 2);
    assert!(!has(&app, RESTARTED), "{:?}", texts(&app));

    // ---- A command of another Log Space goes on.
    let c = follow(&mut app, WORKER);
    run(&mut app, "!echo from-c", "from-c");
    assert_eq!(r.asked(), 3);
    choose(&mut app, b);
    tail(&mut app, &r, DB);
    close(&mut app, c);
    until(&mut app, "the free shell closed", |_| r.sent(2).last().is_some_and(|s| s == CLOSE));
    settle(&mut app, 600);
    assert!(shows(&app, "id:term-stop"), "still running: {:?}", texts(&app));
    assert!(!r.sent(1).iter().any(|s| s == CTRL_C || s == CLOSE), "{:?}", r.sent(1));
    assert!(!r.sent(2).iter().any(|s| s == CTRL_C), "a free shell is only closed: {:?}", r.sent(2));
    // Its own Stop leaves its shell there.
    app.press("id:term-stop").unwrap();
    until(&mut app, "stopped", |a| !shows(a, "id:term-stop"));
    run(&mut app, "!echo kept", "kept");
    assert_eq!(r.asked(), 3);

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_dormant_log_space_ends_its_command_and_wakes_with_a_new_shell() {
    let _serial = crate::serial();
    let r = remote();
    // A Warm Tab Budget of 0: a tab left is Dormant at once.
    let (mut app, root) = start_app("terminal_shell_dormant", "warmBudget\t0\nliveWindow\t20\n", &r);
    let a = follow(&mut app, API);
    enter(&mut app, "!cd /var/log");
    until(&mut app, "the prompt says the folder", |a| has(a, "prod-2 /var/log ›"));
    tail(&mut app, &r, API);
    follow(&mut app, DB);
    until(&mut app, "a ⌃C, then the close", |_| stopped_and_closed(&r, 0));
    run(&mut app, "!echo from-b", "from-b");
    assert_eq!(r.asked(), 2);

    // ---- Chosen again: a new shell in the login folder, nothing kept of the old one.
    choose(&mut app, a);
    until(&mut app, "the other one Dormant now", |_| r.sent(1).last().is_some_and(|s| s == CLOSE));
    run(&mut app, "!pwd", "/home/deploy");
    assert_eq!(r.asked(), 3);
    assert!(!has(&app, RESTARTED), "the old slot is gone: {:?}", texts(&app));

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn closing_a_log_space_while_its_shell_starts_closes_the_shell() {
    let _serial = crate::serial();
    let r = remote();
    let (mut app, root) = start_app("terminal_shell_close_start", "liveWindow\t20\n", &r);
    let a = follow(&mut app, API);
    follow(&mut app, DB);
    choose(&mut app, a);
    r.fake.rc_hangs.store(true, std::sync::atomic::Ordering::SeqCst);
    enter(&mut app, "!pwd");
    until(&mut app, "the shell starts", |a| shows(a, "id:term-stop") && !r.sent(0).is_empty());
    close(&mut app, a);
    // Long before the start would be given up (10 s).
    until(&mut app, "the close", |_| r.sent(0).last().is_some_and(|s| s == CLOSE));
    assert!(!r.ran("pwd"), "the line did not run on its own either");
    r.fake.rc_hangs.store(false, std::sync::atomic::Ordering::SeqCst);
    run(&mut app, "!echo from-b", "from-b");
    assert_eq!(r.asked(), 2);

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}
