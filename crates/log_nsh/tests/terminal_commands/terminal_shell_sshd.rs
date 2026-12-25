//! The Terminal's own shell over a real sshd (headless): the marks that tell
//! one command from the next, with real shells, also through a flood (ticket
//! device-shell-stability/10). Needs the test sshd (`scripts/ssh-test-env.sh`),
//! as `log_core`'s `device_shell_sshd`, whose support it uses; skipped without it.
#![cfg(unix)]

#[path = "../../../log_core/tests/ssh_support/mod.rs"]
mod ssh_support;

use crate::shell_remote::{count, enter, follow_on, has, launch, run, settle, shows, texts, until};
use log_core::device::{self, Connection, Remote};
use nsh_testing::Headless;
use ssh_support::{Sshd, connect, remote, router, sshd};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A Live Log Space on a Device for each of `shells` that is installed: the
/// Devices' names with their shells, and the file followed.
fn devices(sshd: &Sshd, shells: &[&'static str]) -> (Vec<(String, &'static str)>, std::path::PathBuf) {
    let log = sshd.dir.join(format!("terminal-{}.log", std::process::id()));
    std::fs::write(&log, "2026-12-08 10:00:01.000 INFO api starting\n").unwrap();
    // Their host keys are trusted before the app starts: it asks nothing.
    let first = remote();
    let mut found = Vec::new();
    for &shell in shells {
        if !sshd.has(shell) {
            continue;
        }
        let d = sshd.device(&format!("t-{shell}"), shell, sshd.port);
        connect(&first, &d).unwrap();
        first.disconnect(&d);
        found.push((d.name, shell));
    }
    device::set_remote(Arc::new(router()) as Arc<dyn Remote>);
    (found, log)
}

/// Starts `line` and waits until it runs.
fn start(app: &mut Headless, line: &str) {
    enter(app, line);
    until(app, "it runs", |a| shows(a, "id:term-stop"));
    settle(app, 500);
}

fn stop(app: &mut Headless) {
    app.press("id:term-stop").unwrap();
    until(app, "stopped", |a| !shows(a, "id:term-stop"));
}

#[test]
fn state_status_and_stop_with_real_shells() {
    let _serial = crate::serial();
    let Some(sshd) = sshd() else { return };
    let (found, log) = devices(&sshd, &["bash", "zsh", "dash"]);
    let mut app = launch();
    for (i, (name, shell)) in found.iter().enumerate() {
        follow_on(&mut app, name, &log.to_string_lossy());
        let prompt = format!("{name} /usr/lib ›");
        enter(&mut app, "!cd /usr/lib");
        until(&mut app, "the prompt says the folder", |a| has(a, &prompt));
        run(&mut app, "!export LEVEL=debug; f() { echo \"f-$1\"; }", &prompt);
        run(&mut app, &format!("!echo \"[$LEVEL]-{shell}\"; f {shell}"), &format!("[debug]-{shell}"));
        assert!(has(&app, &format!("f-{shell}")), "{:?}", texts(&app));
        // An exit status, and a `return`, each its own number.
        run(&mut app, &format!("!(exit 1{i})"), &format!("exit 1{i}"));
        run(&mut app, &format!("!return 2{i}"), &format!("exit 2{i}"));
        // Stop: the shell stays, as it was.
        start(&mut app, "!sleep 300");
        stop(&mut app);
        run(&mut app, &format!("!echo \"kept-$LEVEL-$PWD-{shell}\""), &format!("kept-debug-/usr/lib-{shell}"));
        let restarted = format!("Shell restarted on {name}; variables and aliases were lost");
        assert!(!has(&app, &restarted), "{:?}", texts(&app));
    }
    drop(app);
    let _ = std::fs::remove_file(&log);
}

#[test]
fn a_flood_keeps_its_marks_and_ends_with_a_stop() {
    let _serial = crate::serial();
    let Some(sshd) = sshd() else { return };
    let (found, log) = devices(&sshd, &["bash"]);
    let Some((name, _)) = found.first() else { return };
    let mut app = launch();
    follow_on(&mut app, name, &log.to_string_lossy());
    let prompt = format!("{name} /usr/lib ›");
    enter(&mut app, "!cd /usr/lib; export LEVEL=debug");
    until(&mut app, "the prompt says the folder", |a| has(a, &prompt));

    // 200 MB, then an exit status.
    enter(&mut app, &format!("!yes {} | head -c 200000000; (exit 7)", "a".repeat(99)));
    let started = Instant::now();
    while !(has(&app, "exit 7") && !shows(&app, "id:term-stop")) {
        assert!(started.elapsed() < Duration::from_secs(300), "never ends: {:?}", texts(&app));
        settle(&mut app, 50);
    }
    assert!(has(&app, &prompt), "{:?}", texts(&app));

    // One that does not end: Stop, and the same shell takes the next line.
    start(&mut app, "!yes flood");
    until(&mut app, "the flood shows", |a| count(a, "flood") > 3);
    stop(&mut app);
    run(&mut app, "!echo \"kept-$LEVEL-$PWD\"", "kept-debug-/usr/lib");
    assert!(!texts(&app).iter().any(|t| t.starts_with("Shell restarted")), "{:?}", texts(&app));
    drop(app);
    let _ = std::fs::remove_file(&log);
}

#[test]
fn a_shell_that_is_not_posix_runs_each_line_on_its_own_and_says_it_once() {
    let _serial = crate::serial();
    let Some(sshd) = sshd() else { return };
    let (found, log) = devices(&sshd, &["csh", "fish"]);
    let mut app = launch();
    for (name, shell) in &found {
        follow_on(&mut app, name, &log.to_string_lossy());
        run(&mut app, &format!("!echo one-{shell}"), &format!("one-{shell}"));
        run(&mut app, &format!("!echo two-{shell}"), &format!("two-{shell}"));
        let note = format!("{name}'s shell ({shell}) is not supported; each command runs on its own and nothing is kept");
        assert_eq!(count(&app, &note), 1, "{:?}", texts(&app));
    }
    drop(app);
    let _ = std::fs::remove_file(&log);
}
