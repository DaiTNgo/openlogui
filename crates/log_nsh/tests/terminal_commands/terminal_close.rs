//! Close and Hide of the Log Terminal (ADR-0039, amendment 2026-12-22),
//! headless with `nsh-testing`: Hide keeps the shell and its command; Close
//! asks while a command runs, ends the shell, keeps the lines, and opening
//! the panel again starts nothing until Enter. Unix only (the pty runs the
//! user's shell).

#![cfg(unix)]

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

fn has(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
}

fn mentions(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x.contains(t))
}

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// Waits up to 15 s for `f`.
fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..300 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

fn press(app: &mut Headless, id: &str) {
    app.press(&format!("id:{id}")).unwrap();
    settle(app, 150);
}

fn run_line(app: &mut Headless, line: &str) {
    app.type_text("id:log-terminal-screen", &format!("{line}\n")).unwrap();
    settle(app, 300);
}

fn alive(pid: u32) -> bool {
    std::process::Command::new("kill").arg("-0").arg(pid.to_string()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success())
}

/// "Close Log Terminal" from the Command Palette.
fn close(app: &mut Headless) {
    app.press_key("mod+k").unwrap();
    settle(app, 200);
    app.type_text("id:pal-input", "close log terminal").unwrap();
    settle(app, 200);
    press(app, "pal-log_terminal-close");
}

fn open_panel(app: &mut Headless) {
    press(app, "live-terminal");
    until(app, "the panel", |a| shows(a, "id:log-terminal-screen"));
}

#[test]
fn hide_keeps_the_shell_and_close_ends_it_and_keeps_the_lines() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_terminal_close_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    // SAFETY: set before the engine starts; `serial` keeps the other tests out.
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    device::set_remote(FakeRemote::new() as Arc<dyn device::Remote>);
    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);

    app.press_key("mod+o").unwrap();
    settle(&mut app, 200);
    press(&mut app, "pk-terminal");
    until(&mut app, "the shell is up", |a| shows(a, "id:log-terminal-screen") && !has(a, "Starting the shell…"));
    settle(&mut app, 600);

    // ---- Hide keeps the shell and what it runs.
    let pid_file = root.join("prog.pid");
    // A short line: the Log Space is named after the command, and a long name
    // leaves the Command Palette's field no width.
    std::fs::write(root.join("p.sh"), format!("echo $$ > {}\necho marker-kept\nexec sleep 120\n", pid_file.display())).unwrap();
    run_line(&mut app, &format!("cd {}", root.display()));
    run_line(&mut app, "sh p.sh");
    until(&mut app, "it runs", |a| has(a, "marker-kept") && std::fs::read_to_string(&pid_file).is_ok_and(|t| t.trim().parse::<u32>().is_ok()));
    let pid: u32 = std::fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();
    app.press_key("ctrl+`").unwrap();
    settle(&mut app, 500);
    assert!(!shows(&app, "id:log-terminal"), "hidden");
    assert!(alive(pid), "Hide keeps the command");
    open_panel(&mut app);
    assert!(mentions(&app, " · running · "), "{:?}", texts(&app));

    // ---- Close while a command runs asks; Cancel ends nothing.
    close(&mut app);
    assert!(shows(&app, "id:log-terminal-ask") && mentions(&app, "End the shell and `"), "{:?}", texts(&app));
    press(&mut app, "log-terminal-ask-cancel");
    assert!(!shows(&app, "id:log-terminal-ask"));
    assert!(alive(pid), "Cancel keeps the command");
    // Enter is Cancel: it has the focus.
    close(&mut app);
    settle(&mut app, 200);
    app.press_key("enter").unwrap();
    settle(&mut app, 300);
    assert!(!shows(&app, "id:log-terminal-ask") && alive(pid), "Enter keeps the command");

    // ---- Close: the command ends, the panel hides, the lines stay with their Break.
    close(&mut app);
    press(&mut app, "log-terminal-ask-go");
    until(&mut app, "the command ended", |_| !alive(pid));
    assert!(!shows(&app, "id:log-terminal"), "the panel is hidden");
    until(&mut app, "the Break of the run", |a| mentions(a, "stopped · exit 130"));
    assert!(has(&app, "marker-kept"), "{:?}", texts(&app));

    // ---- Opened again it starts nothing; Enter does.
    open_panel(&mut app);
    settle(&mut app, 600);
    assert!(mentions(&app, "Shell stopped"), "{:?}", texts(&app));
    app.press_key("enter").unwrap();
    until(&mut app, "a new shell", |a| !mentions(a, "Shell stopped") && !has(a, "Starting the shell…"));
    settle(&mut app, 600);

    // ---- An idle shell is closed without a question.
    let shell_file = root.join("shell.pid");
    run_line(&mut app, &format!("cd {}", root.display()));
    run_line(&mut app, "echo $$ > shell.pid");
    until(&mut app, "the shell's pid", |a| !mentions(a, " · running · ") && std::fs::read_to_string(&shell_file).is_ok_and(|t| t.trim().parse::<u32>().is_ok()));
    let shell: u32 = std::fs::read_to_string(&shell_file).unwrap().trim().parse().unwrap();
    close(&mut app);
    assert!(!shows(&app, "id:log-terminal-ask"), "nothing to ask");
    until(&mut app, "the idle shell ended", |_| !alive(shell));
    assert!(!shows(&app, "id:log-terminal"));
}
