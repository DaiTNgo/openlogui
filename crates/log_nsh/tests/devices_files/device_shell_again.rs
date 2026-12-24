//! Enter starts the Device Shell again whenever there is none (headless, over the played Shells of
//! `device_shell_input`): what the terminal says in each case, one try at a time, and nothing else
//! that was typed reaches the new Shell (`.scratch/device-shell-stability/issues/14-*.md`).

use crate::device_shell_input::{Played, has_part, paste, settle, shows, start_shell, texts, until};
use log_core::device::ShellEnd;
use log_nsh::devices::set_retry_wait;
use nsh_testing::Headless;
use std::sync::atomic::Ordering;

const TRY_NOW: &str = "Connection lost. Reconnecting… Press Enter to try now.";
const GAVE_UP: &str = "Could not reconnect: Network is unreachable. Press Enter to try again.";
const ASKS: &str = "Connection lost. Press Enter to connect again.";
const ENDED: &str = "The shell ended. Press Enter for a new one.";
const NOT_STARTED: &str = "Could not start a shell: No terminal left. Press Enter to try again.";

/// Puts the app's own wait back, however the test ends.
struct Waits;

impl Waits {
    fn of(ms: u64) -> Self {
        set_retry_wait(Some(ms));
        Waits
    }
}

impl Drop for Waits {
    fn drop(&mut self) {
        set_retry_wait(None);
    }
}

fn enter(app: &mut Headless) {
    app.type_text("id:dev-shell", "\n").unwrap();
}

/// Keys and a paste with a line break: none of them is an Enter.
fn other_keys(app: &mut Headless) {
    app.type_text("id:dev-shell", "rm").unwrap();
    app.press_key("up").unwrap();
    paste(app, "ls\n");
    assert!(!shows(app, "id:dev-paste"), "a paste with no Shell is not asked about");
}

/// How many lines on screen hold `t`.
fn count(app: &Headless, t: &str) -> usize {
    texts(app).iter().filter(|x| x.contains(t)).count()
}

/// The new Shell `n` runs, what was on the screen stays, and nothing typed before reached it.
fn goes_on(app: &mut Headless, played: &Played, n: usize) {
    until(app, "a new Shell", |_| played.shells() == n + 1);
    played.print(n, "again$ ");
    until(app, "its prompt", |a| has_part(a, "again$"));
    settle(app, 200);
    assert!(has_part(app, "ready$"), "what was on the screen stays: {:?}", texts(app));
    assert_eq!(played.got(n), "", "nothing typed before is sent");
    app.type_text("id:dev-shell", "w").unwrap();
    until(app, "it takes keys", |_| played.got(n) == "w");
}

/// The network goes down and the Shell with it.
fn cut(app: &mut Headless, played: &Played, shell: usize) {
    played.fake.set_down(true);
    played.end(shell, ShellEnd::Lost);
    until(app, "lost", |a| shows(a, "id:dev-lost") && has_part(a, TRY_NOW));
}

#[test]
fn enter_starts_a_new_shell_after_exit() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, played) = start_shell(root.path());
    played.exit(0);
    until(&mut app, "the line", |a| has_part(a, ENDED));
    other_keys(&mut app);
    settle(&mut app, 200);
    assert_eq!(played.shells(), 1, "only Enter starts one");
    // Pressed again and again: one Shell.
    for _ in 0..5 {
        enter(&mut app);
    }
    until(&mut app, "a new Shell", |_| played.shells() > 1);
    settle(&mut app, 300);
    assert_eq!((played.shells(), played.connects()), (2, 1));
}

#[test]
fn what_is_typed_without_a_shell_never_reaches_the_next_one() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, played) = start_shell(root.path());
    played.exit(0);
    until(&mut app, "the line", |a| has_part(a, ENDED));
    other_keys(&mut app);
    enter(&mut app);
    goes_on(&mut app, &played, 1);
}

#[test]
fn enter_tries_a_shell_that_could_not_start_again() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, played) = start_shell(root.path());
    played.no_shell.store(true, Ordering::SeqCst);
    played.exit(0);
    until(&mut app, "the line", |a| has_part(a, ENDED));
    enter(&mut app);
    until(&mut app, "why not", |a| has_part(a, NOT_STARTED));
    other_keys(&mut app);
    enter(&mut app);
    until(&mut app, "why not, again", |a| count(a, NOT_STARTED) == 2);
    played.no_shell.store(false, Ordering::SeqCst);
    enter(&mut app);
    goes_on(&mut app, &played, 1);
    assert_eq!(played.connects(), 1, "the connection was there all along");
}

#[test]
fn enter_reconnects_now_and_the_waiting_retry_is_dropped() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    // The timer would fire 1.5 s after the loss.
    let _waits = Waits::of(1500);
    let (mut app, played) = start_shell(root.path());
    cut(&mut app, &played, 0);
    other_keys(&mut app);
    settle(&mut app, 200);
    assert_eq!(played.connects(), 1, "only Enter tries");
    played.fake.set_down(false);
    // Again and again, shortly before the timer: one connection, one Shell.
    settle(&mut app, 300);
    for _ in 0..5 {
        enter(&mut app);
    }
    until(&mut app, "a new Shell", |a| played.shells() == 2 && !shows(a, "id:dev-lost"));
    settle(&mut app, 2500);
    assert_eq!((played.connects(), played.shells()), (2, 2));
}

#[test]
fn after_the_last_retry_it_says_so_and_enter_and_retry_now_still_connect() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    // 100, 200, 400, 800 and 800 ms.
    let _waits = Waits::of(100);
    let (mut app, played) = start_shell(root.path());
    cut(&mut app, &played, 0);
    assert!(has_part(&app, "Connection lost · retrying"), "{:?}", texts(&app));
    until_long(&mut app, "it gave up", |a| has_part(a, GAVE_UP));
    assert_eq!(played.connects(), 6, "the first connection and five retries");
    let said = texts(&app);
    assert!(!said.iter().any(|t| t.contains("retrying (") || t.contains("· retrying")), "{said:?}");
    assert!(has_part(&app, "stopped trying") && has_part(&app, "Connection lost · stopped retrying"), "{said:?}");
    assert_eq!(app.screen().count("label:/connection lost, retrying/").unwrap(), 0, "nor the dock");
    assert_eq!((count(&app, TRY_NOW), count(&app, GAVE_UP)), (1, 1), "each line once: {said:?}");
    other_keys(&mut app);

    // ---- Enter fails: the automatic tries start over, and nothing is said twice.
    enter(&mut app);
    until_long(&mut app, "it gave up again", |a| played.connects() == 12 && has_part(a, "stopped trying"));
    settle(&mut app, 1000);
    assert_eq!(played.connects(), 12, "five more, from the first wait");
    assert_eq!((count(&app, TRY_NOW), count(&app, GAVE_UP)), (1, 1), "{:?}", texts(&app));

    // ---- Enter connects.
    played.fake.set_down(false);
    enter(&mut app);
    goes_on(&mut app, &played, 1);
    assert!(!shows(&app, "id:dev-lost"));

    // ---- Lost again, and given up again: Retry now connects too.
    cut(&mut app, &played, 1);
    until_long(&mut app, "it gave up", |a| has_part(a, "stopped trying"));
    played.fake.set_down(false);
    app.press("id:dev-retry").unwrap();
    until(&mut app, "a new Shell", |a| played.shells() == 3 && !shows(a, "id:dev-lost"));
}

/// Waits up to 9 s for `f`: all the retries of [`Waits::of`] 100.
fn until_long(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..180 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

#[test]
fn a_device_that_asks_waits_for_enter() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let _waits = Waits::of(100);
    let (mut app, played) = start_shell(root.path());
    played.asks.store(true, Ordering::SeqCst);
    app.press("id:dev-coded").unwrap();
    app.press("id:dev-coded").unwrap();
    until(&mut app, "its question", |a| has_part(a, "Verification code:"));
    app.type_text("id:dev-shell", "42\n").unwrap();
    until(&mut app, "its Shell", |_| played.shells() == 2);
    played.print(1, "ready$ ");
    until(&mut app, "its prompt", |a| has_part(a, "ready$"));
    played.end(1, ShellEnd::Lost);
    until(&mut app, "the line", |a| has_part(a, ASKS));
    assert!(has_part(&app, "Connection lost · waits for you") && !has_part(&app, "retrying"), "{:?}", texts(&app));
    settle(&mut app, 1000);
    assert_eq!(played.connects(), 2, "it is not tried by itself");
    enter(&mut app);
    until(&mut app, "asked again in the terminal", |a| count(a, "Verification code:") == 2);
    app.type_text("id:dev-shell", "42\n").unwrap();
    goes_on(&mut app, &played, 2);
}

#[test]
fn the_line_and_the_new_shell_show_on_the_normal_screen() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let _waits = Waits::of(60_000);
    let (mut app, played) = start_shell(root.path());
    // A full-screen program: the alternate screen, a scroll region, no cursor, a color, and the
    // application cursor and bracketed paste modes.
    played.print(0, "\x1b[?1049h\x1b[2;5r\x1b[?25l\x1b[31m\x1b[?1h\x1b[?2004h\x1b[Hfull screen");
    until(&mut app, "the program", |a| has_part(a, "full screen") && !has_part(a, "ready$"));
    played.end(0, ShellEnd::Lost);
    until(&mut app, "the line", |a| has_part(a, TRY_NOW));
    assert!(has_part(&app, "ready$") && !has_part(&app, "full screen"), "{:?}", texts(&app));
    enter(&mut app);
    until(&mut app, "a new Shell", |_| played.shells() == 2);
    played.print(1, "again$ ");
    until(&mut app, "its prompt", |a| has_part(a, "again$"));
    assert!(has_part(&app, "ready$") && has_part(&app, TRY_NOW), "{:?}", texts(&app));
    // The modes the program left on are off: an arrow and a paste come plain.
    app.press_key("up").unwrap();
    until(&mut app, "a plain arrow", |_| played.got(1) == "\x1b[A");
    paste(&mut app, "ls");
    until(&mut app, "a plain paste", |_| played.got(1) == "\x1b[Als");
}
