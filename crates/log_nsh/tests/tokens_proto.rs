//! THROWAWAY prototype of ticket 03 (`.scratch/tailwind-builders`): colors as
//! nsh-core `Tokens`. Two cheap checks (run by default, no engine needed for
//! the first two) and one probe (ignored, run by hand):
//!
//! ```sh
//! cargo test --release --features testing --test tokens_proto -- --ignored --nocapture
//! ```
//!
//! The probe times, per mode (`Pal` today, `Step1`, `Step2`; see `proto.rs`):
//! the engine thread's commits (nsh's `nsh::perf` trace) while a Theme is
//! switched, and the commits and resident memory of building the rows. NOT
//! measured: the main thread applying and drawing the batch (no GPU here).

use log_core::zed_theme::Catalog;
use log_nsh::proto::{self, Mode};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// A Zed theme through `Tokens` and back is the same `0xRRGGBB` for every token of every theme.
#[test]
fn tokens_hold_every_color_exactly() {
    let c = Catalog::load(None);
    let mut bad = Vec::new();
    let mut n = 0;
    for t in &c.themes {
        let tk = proto::to_tokens(&t.tokens);
        for (name, want) in [("BG", t.tokens.BG), ("FG", t.tokens.FG), ("ACCENT", t.tokens.ACCENT), ("LV_ERROR", t.tokens.LV_ERROR), ("SELECTED", t.tokens.SELECTED), ("LINE", t.tokens.LINE)] {
            n += 1;
            if proto::resolve(&tk, name) != want {
                bad.push((t.name.clone(), name, want, proto::resolve(&tk, name)));
            }
        }
        // every name of the app is there
        for name in proto::NAMES {
            assert!(tk.color(name).is_some(), "{name}");
        }
        assert_eq!(tk.number("dark") == Some(1.0), t.tokens.dark);
    }
    println!("{} themes, {} names each, {n} spot checks, {} exact-roundtrip failures: {bad:?}", c.themes.len(), proto::NAMES.len(), bad.len());
    assert!(bad.is_empty(), "{bad:?}");
}

/// Every one of the ~100 names in every theme, not only a sample.
#[test]
fn tokens_roundtrip_all_names_all_themes() {
    let c = Catalog::load(None);
    let mut total = 0usize;
    let mut off = 0usize;
    for t in &c.themes {
        let tk = proto::to_tokens(&t.tokens);
        for (name, v) in tk.colors() {
            if name.starts_with("BACKDROP") || name.starts_with("ANSI") || name.starts_with("FIELD") || name == "dark" {
                continue;
            }
            total += 1;
            let got = proto::resolve(&tk, name);
            // the zed value of that name, by the macro-made list: compare through pal's own copy
            let _ = v;
            let want = zed_value(&t.tokens, name);
            if got != want {
                off += 1;
            }
        }
    }
    println!("{total} color reads over {} themes: {off} not exact", c.themes.len());
    assert_eq!(off, 0);
}

fn zed_value(z: &log_core::zed_theme::Tokens, name: &str) -> u32 {
    macro_rules! find {
        ($($n:ident = $v:expr),* $(,)?) => {
            match name { $(stringify!($n) => z.$n,)* other => panic!("{other}") }
        };
    }
    log_core::for_each_color_token!(find)
}

/// `tokens()` outside the engine thread: what an off-thread reader (`spawn_blocking`) would hit.
#[test]
fn tokens_off_thread_panics() {
    let r = std::thread::spawn(|| {
        let _ = proto::tk("BG");
    })
    .join();
    println!("tokens() on a plain thread: {}", if r.is_err() { "panics" } else { "returns" });
    assert!(r.is_err());
}

// ---------------------------------------------------------------------------

static PHASE: AtomicUsize = AtomicUsize::new(usize::MAX);
/// (phase, µs, mount items) of each commit.
static COMMITS: Mutex<Vec<(usize, u64, u64)>> = Mutex::new(Vec::new());

struct Probe;

fn number_before(s: &str, suffix: &str) -> Option<u64> {
    let end = s.find(suffix)?;
    let start = s[..end].rfind(|c: char| !c.is_ascii_digit()).map_or(0, |i| i + 1);
    s[start..end].parse().ok()
}

impl log::Log for Probe {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.target() == "nsh::perf"
    }
    fn log(&self, r: &log::Record) {
        let phase = PHASE.load(Relaxed);
        if r.target() != "nsh::perf" || phase == usize::MAX {
            return;
        }
        let line = r.args().to_string();
        let Some(rest) = line.strip_prefix("commit: ") else { return };
        let (Some(us), Some(items)) = (number_before(rest, "µs ("), number_before(rest, " mount items")) else { return };
        COMMITS.lock().unwrap().push((phase, us, items));
    }
    fn flush(&self) {}
}

fn take(phase: usize) -> (usize, f64, f64, u64) {
    let c = COMMITS.lock().unwrap();
    let mine: Vec<_> = c.iter().filter(|c| c.0 == phase).collect();
    let us: u64 = mine.iter().map(|c| c.1).sum();
    let max = mine.iter().map(|c| c.1).max().unwrap_or(0);
    let items: u64 = mine.iter().map(|c| c.2).sum();
    (mine.len(), us as f64 / 1000.0, max as f64 / 1000.0, items)
}

fn rss_mb() -> f64 {
    let out = std::process::Command::new("ps").args(["-o", "rss=", "-p", &std::process::id().to_string()]).output().unwrap();
    String::from_utf8_lossy(&out.stdout).trim().parse::<f64>().unwrap_or(0.0) / 1024.0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn until(app: &mut Headless, what: &str, secs: u64, f: impl Fn(&Headless) -> bool) {
    for _ in 0..(secs * 20) {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}");
}

fn config(root: Root) -> EngineConfig {
    let mut config = EngineConfig::new(root);
    config.trace = true;
    config.content_culling = true;
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(1000.0) };
    config.environment.window = config.viewport;
    config
}

fn bg(app: &Headless, id: &str) -> Option<u32> {
    app.screen().view_style(&format!("id:{id}")).ok().flatten().and_then(|s| s.background_color).map(|c| c >> 8)
}

const SWITCHES: usize = 12;

/// Real app on a 10,000-line file (only the rows on screen are built: the list is virtual).
fn real_app(mode: Mode, root_dir: &std::path::Path, path: &std::path::Path) {
    proto::set_mode(mode);
    log_nsh::set_open_path(Some(path.to_path_buf()));
    PHASE.store(0, Relaxed);
    COMMITS.lock().unwrap().clear();
    let rss0 = rss_mb();
    let t = Instant::now();
    let mut app = Headless::start(config(Root::of::<log_nsh::App>())).unwrap();
    until(&mut app, "rows", 60, |a| shows(a, "row-0"));
    let first = t.elapsed();
    settle(&mut app, 1500);
    PHASE.store(usize::MAX, Relaxed);
    let rss1 = rss_mb();
    let (n, us, max, items) = take(0);
    println!("  [{mode:?}] real app start->rows {first:.1?}; commits while starting+settling: {n}, {us:.1} ms, biggest {max:.1} ms, {items} mount items; RSS {rss0:.0}->{rss1:.0} MB");
    let row_before = bg(&app, "row-5");

    // Open the theme list over the Main View (Command Palette), then preview themes with the arrow keys.
    app.press_key("mod+k").unwrap();
    settle(&mut app, 200);
    app.clear("id:pal-input").unwrap();
    app.type_text("id:pal-input", "Theme: Select").unwrap();
    settle(&mut app, 150);
    app.submit("id:pal-input").unwrap();
    settle(&mut app, 600);
    assert!(shows(&app, "theme-picker"), "the theme list opens");
    assert!(shows(&app, "row-0"), "the Main View stays under the list");
    for k in 0..SWITCHES {
        PHASE.store(1, Relaxed);
        let t = Instant::now();
        app.press_key(if k % 2 == 0 { "down" } else { "up" }).unwrap();
        let call = t.elapsed();
        settle(&mut app, 500);
        PHASE.store(usize::MAX, Relaxed);
        if k == 0 {
            println!("  [{mode:?}] first preview: press_key call {call:.1?}");
        }
    }
    let (n, us, max, items) = take(1);
    println!("  [{mode:?}] real app, {SWITCHES} theme previews: {n} commits, {:.2} ms per switch, biggest commit {max:.2} ms, {} mount items per switch", us / SWITCHES as f64, items / SWITCHES as u64);
    let row_after = bg(&app, "row-5");
    println!("  [{mode:?}] row-5 ground before {row_before:x?} after {row_after:x?}");
    drop(app);
    let _ = root_dir;
}

/// 10,000 rows, every one built (no virtual list), a button that switches theme.
fn synthetic(mode: Mode) {
    proto::set_mode(mode);
    PHASE.store(0, Relaxed);
    COMMITS.lock().unwrap().clear();
    let rss0 = rss_mb();
    let t = Instant::now();
    let mut app = Headless::start(config(Root::of::<proto::ProtoRows>())).unwrap();
    until(&mut app, "synthetic rows", 120, |a| shows(a, "syn-next"));
    let built = t.elapsed();
    settle(&mut app, 3000);
    PHASE.store(usize::MAX, Relaxed);
    let rss1 = rss_mb();
    let (n, us, max, items) = take(0);
    println!("  [{mode:?}] synthetic 10,000 rows: start->shown {built:.1?}; commits {n}, {us:.1} ms, biggest {max:.1} ms, {items} mount items; RSS {rss0:.0}->{rss1:.0} MB (+{:.0} MB)", rss1 - rss0);
    let c = Catalog::load(None);
    let before = bg(&app, "syn-row-0");
    for k in 0..SWITCHES {
        PHASE.store(1, Relaxed);
        app.press("id:syn-next").unwrap();
        settle(&mut app, 1500);
        PHASE.store(usize::MAX, Relaxed);
        if k == 0 {
            let want = c.themes[1].tokens.SELECTED;
            println!("  [{mode:?}] syn-row-0 ground before {before:x?} after switch {:x?} (theme 1 SELECTED = {want:x})", bg(&app, "syn-row-0"));
        }
    }
    let (n, us, max, items) = take(1);
    println!("  [{mode:?}] synthetic, {SWITCHES} switches: {n} commits, {:.2} ms per switch, biggest commit {max:.2} ms, {} mount items per switch", us / SWITCHES as f64, items / SWITCHES as u64);
    drop(app);
}

#[test]
#[ignore]
fn tokens_cost() {
    log::set_logger(&Probe).expect("no other logger");
    log::set_max_level(log::LevelFilter::Info);
    let root = std::env::temp_dir().join(format!("log_nsh_tokens_proto_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    let path = root.join("cost1.log");
    {
        let mut out = std::io::BufWriter::new(std::fs::File::create(&path).unwrap());
        for i in 0..10_000usize {
            let level = if i % 50 == 0 { "ERROR" } else { "INFO" };
            writeln!(out, "2026-12-08 10:{:02}:{:02}.{:03} {level} api line {i} handled the request", i / 60 % 60, i % 60, i % 1000).unwrap();
        }
    }
    // SAFETY: set before any engine starts, in this binary's only engine test.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    // The one `LOG_NSH_PROTO_MODES` filter: "pal,step1,step2" by default.
    let modes: Vec<Mode> = std::env::var("LOG_NSH_PROTO_MODES")
        .unwrap_or_else(|_| "pal,step1,step2".into())
        .split(',')
        .map(|m| match m {
            "pal" => Mode::Pal,
            "step1" => Mode::Step1,
            _ => Mode::Step2,
        })
        .collect();
    let only_syn = std::env::var("LOG_NSH_PROTO_ONLY").is_ok_and(|v| v == "syn");
    println!("--- real app, 10,000-line file");
    for m in modes.iter().filter(|_| !only_syn) {
        real_app(*m, &root, &path);
    }
    println!("--- synthetic: 10,000 whole rows of 1 + 6 colored cells");
    for m in &modes {
        synthetic(*m);
    }
    let _ = std::fs::remove_dir_all(&root);
}
