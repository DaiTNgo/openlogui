//! What going back to a log costs when it was looked at in the Preview Tab (ADR-0056), against a tab kept:
//! a log of `LOG_NSH_COST_LINES` lines, then another, then the first again. A kept tab is what every tab
//! was before.
//!
//! LOG_NSH_COST_LINES=300000 cargo nextest run --test perf preview_tab_cost --run-ignored all --no-capture

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::io::Write;
use std::time::{Duration, Instant};

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

/// Presses the row of Log Space `i` (twice: its tab is kept), and how long until its first line and its whole count show.
fn go(app: &mut Headless, i: usize, twice: bool, lines: usize) -> (Duration, Duration) {
    app.wait(Duration::from_millis(1000)).unwrap();
    let t = Instant::now();
    let row = format!("id:space-{i}");
    app.press(&row).unwrap();
    if twice {
        app.press(&row).unwrap();
    }
    let mut first = None;
    loop {
        if first.is_none() && app.screen().texts().iter().any(|t| t.contains(&format!("file{i} line 0 "))) {
            first = Some(t.elapsed());
        }
        // The status bar says its line count in a label, not in text.
        let n = lines.to_string();
        let n = n.as_bytes().rchunks(3).rev().map(|c| std::str::from_utf8(c).unwrap()).collect::<Vec<_>>().join(",");
        let whole = [&n, &n.replace(',', "\u{202f}"), &n.replace(',', " "), &n.replace(',', ".")].iter().any(|n| shows(app, &format!("label:{n} lines")));
        if let (Some(f), true) = (first, whole) {
            return (f, t.elapsed());
        }
        assert!(t.elapsed() < Duration::from_secs(40), "never whole: {:?}", app.screen().texts());
        app.wait(Duration::from_millis(5)).unwrap();
    }
}

#[test]
#[ignore]
fn preview_tab_cost() {
    let _serial = crate::serial();
    let lines: usize = std::env::var("LOG_NSH_COST_LINES").ok().and_then(|v| v.parse().ok()).unwrap_or(300_000);
    let root = tempfile::tempdir().unwrap();
    // SAFETY: under `serial()`, before the engine starts.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.path().join("cfg")) };
    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(1000.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    app.wait(Duration::from_millis(800)).unwrap();
    for f in 1..=2 {
        // One line more in the second: the count says which one shows.
        let n = lines + f - 1;
        let path = root.path().join(format!("big{f}.log"));
        let mut out = std::io::BufWriter::new(std::fs::File::create(&path).unwrap());
        for i in 0..n {
            writeln!(out, "2026-12-08 {:02}:{:02}:{:02}.{:03} INFO api file{f} line {i} handled the request", i / 3_600_000 % 24, i / 60_000 % 60, i / 1000 % 60, i % 1000).unwrap();
        }
        out.flush().unwrap();
        println!("big{f}.log: {n} lines, {} MB", std::fs::metadata(&path).unwrap().len() / 1_000_000);
        app.press("id:open-files").unwrap();
        app.wait(Duration::from_millis(200)).unwrap();
        app.type_text("id:pk-input", &path.display().to_string()).unwrap();
        app.wait(Duration::from_millis(200)).unwrap();
        app.submit("id:pk-input").unwrap();
        let row = format!("id:space-{f}");
        let t = Instant::now();
        while !shows(&app, &row) {
            assert!(t.elapsed() < Duration::from_secs(40), "never opened");
            app.wait(Duration::from_millis(50)).unwrap();
        }
        app.wait(Duration::from_millis(1500)).unwrap();
    }
    for (how, twice) in [("kept tabs (before)", true), ("Preview Tab (after)", false)] {
        for i in [1, 2] {
            let x = format!("id:close-tab-{i}");
            if shows(&app, &x) {
                app.press(&x).unwrap();
                app.wait(Duration::from_millis(500)).unwrap();
            }
        }
        for (step, i) in [("A", 1), ("B", 2), ("A again", 1), ("B again", 2)] {
            let (first, whole) = go(&mut app, i, twice, lines + i - 1);
            println!("{how}: {step}: first line {first:.0?}, whole {whole:.0?}");
        }
    }
}
