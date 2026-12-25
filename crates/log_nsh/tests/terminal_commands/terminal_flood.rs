//! A flood of output (headless, over a `FakeRemote` that is held while the
//! app does not read; ticket device-shell-stability/10): a `!` line, a
//! Terminal Command in the Terminal and one in its Commands tab end as they
//! should, their console keeps the newest lines and says so, and Stop is
//! heard at once.

use crate::shell_remote::*;
use nsh_testing::Headless;

const API: &str = "/var/log/api/api.log";
/// 80,000 lines; and 100 GB, which only a Stop ends.
const COMMANDS: &str = r#"
[[command]]
name = "flood"
run = "flood 8"

[[command]]
name = "forever"
run = "flood 100000"
"#;
const OLDER_GONE: &str = "Older lines are gone: a console keeps the newest 10,000 (8 MB at most)";

/// [`until`] for up to 60 s: a debug build is slow with this many lines.
fn until_long(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..1200 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

/// What Copy all of the console `id` gives.
fn copied(app: &mut Headless, id: &str) -> Vec<String> {
    app.right_click(&format!("id:{id}")).unwrap();
    settle(app, 100);
    app.choose_menu_item("Copy all").unwrap();
    settle(app, 100);
    app.screen().clipboard().unwrap_or_default().lines().map(str::to_string).collect()
}

/// The console kept its newest lines, all of the flood but the last few.
fn assert_bounded(lines: &[String]) {
    assert_eq!(lines[0], OLDER_GONE);
    assert!(lines.len() <= 10_000 && lines.len() > 9_000, "{} lines", lines.len());
    assert!(lines[1..9_000].iter().all(|l| l.trim_end().ends_with("flood")));
}

fn flooding(app: &Headless) -> bool {
    texts(app).iter().any(|t| t.trim_end().ends_with("flood flood"))
}

#[test]
fn a_flood_of_a_line_keeps_its_exit_status_and_the_shell() {
    let _serial = crate::serial();
    let r = ShellRemote::new();
    r.fake.put(API, "2026-12-08 10:00:01.000 INFO api starting\n");
    let (mut app, root) = start_app("terminal_flood_line", "liveWindow\t20\n", &r);
    follow(&mut app, API);
    enter(&mut app, "!cd /var/log");
    until(&mut app, "the prompt says the folder", |a| has(a, "prod-2 /var/log ›"));

    enter(&mut app, "!flood 8; false");
    until_long(&mut app, "the flood ends", |a| has(a, "exit 1") && !shows(a, "id:term-stop"));
    assert!(has(&app, "prod-2 /var/log ›"), "{:?}", texts(&app));
    // Its result line is found though the lines before it moved up.
    until(&mut app, "the result line", |a| texts(a).iter().any(|t| t.contains("new lines in ")));
    assert_bounded(&copied(&mut app, "term-console"));

    // ---- Stop, in the middle of one that goes on.
    enter(&mut app, "!flood 100000");
    until_long(&mut app, "the flood shows", |a| shows(a, "id:term-stop") && flooding(a));
    settle(&mut app, 500);
    app.press("id:term-stop").unwrap();
    until(&mut app, "stopped", |a| has(a, "Stopped") && !shows(a, "id:term-stop"));
    run(&mut app, "!pwd", "/var/log");
    assert!(r.sent(0).iter().any(|s| s == CTRL_C));
    assert_eq!(r.asked(), 1, "the same shell");
    assert!(!has(&app, RESTARTED), "{:?}", texts(&app));

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_flood_of_a_terminal_command_is_bounded_and_hears_stop() {
    let _serial = crate::serial();
    let r = ShellRemote::new();
    r.fake.put(API, "2026-12-08 10:00:01.000 INFO api starting\n");
    let (mut app, root) = start_app_with("terminal_flood_command", "liveWindow\t20\n", COMMANDS, &r);
    follow(&mut app, API);
    let stopped = |r: &ShellRemote, n: usize| r.fake.cancelled.lock().unwrap().iter().filter(|c| *c == "flood 100000").count() == n;

    // ---- In the Terminal.
    enter(&mut app, "/flood");
    until_long(&mut app, "the flood ends", |a| !shows(a, "id:term-stop") && texts(a).iter().any(|t| t.starts_with("ran on prod-2 · ")));
    assert_bounded(&copied(&mut app, "term-console"));
    enter(&mut app, "/forever");
    until(&mut app, "it runs", |a| shows(a, "id:term-stop") && r.ran("flood 100000"));
    settle(&mut app, 500);
    app.press("id:term-stop").unwrap();
    until(&mut app, "ended on the Device", |a| !shows(a, "id:term-stop") && stopped(&r, 1));

    // ---- In its Commands tab.
    app.press("id:dock-commands").unwrap();
    until(&mut app, "the Commands dock", |a| shows(a, "id:cmds-row-flood"));
    let double = |app: &mut Headless, id: &str| {
        app.press(id).unwrap();
        app.press(id).unwrap();
        settle(app, 150);
    };
    double(&mut app, "id:cmds-row-flood");
    until_long(&mut app, "the flood ends", |a| texts(a).iter().any(|t| t.starts_with("Done on ")));
    assert_bounded(&copied(&mut app, "cmd-res-console"));
    double(&mut app, "id:cmds-row-forever");
    until_long(&mut app, "it runs", |a| has(a, "Stop") && flooding(a));
    app.press("id:cmd-try").unwrap();
    until(&mut app, "ended on the Device", |a| texts(a).iter().any(|t| t.starts_with("Stopped on ")) && stopped(&r, 2));

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}
