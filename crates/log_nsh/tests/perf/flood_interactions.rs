//! What a user's hands meet while thousands of lines a second come (headless, `nsh-testing`, over
//! a `FakeRemote`): two files of one Live Log Space, written to every 50 ms by a thread of its own,
//! while the app is used. For each thing done it prints whether it came out right and how long it
//! took, at each rate; and which named elements were made again, went and came back, or moved
//! while nobody touched them.
//!
//! A probe, not a check: ignored, run by hand from `crates/log_nsh`. `FLOOD_RATE` (lines a second
//! in all, 5000), `FLOOD_WINDOW` (the Live Window of each file, 30000):
//!
//! ```sh
//! ../../scripts/agent-cargo.sh cargo nextest run --test perf --run-ignored all -j1 flood_interactions
//! ```
//!
//! NOT measured: drawing. Times are the engine's, with the pauses of the harness's own gestures.

use log_core::device::{self, FakeRemote, Store};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size, point};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

const FILES: [&str; 2] = ["/var/log/api/app.log", "/var/log/api/worker.log"];
const EVERY: Duration = Duration::from_millis(50);

fn texts(app: &Headless) -> Vec<String> {
    let mut v: Vec<String> = app.screen().texts().into_iter().map(str::to_string).collect();
    v.extend(app.screen().accessibility(Some("id:info")).ok().flatten().map(|i| i.name));
    v
}

fn has(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
}

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// How long until `f`, or None after `secs`.
fn until(app: &mut Headless, secs: u64, f: impl Fn(&Headless) -> bool) -> Option<f64> {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(secs) {
        if f(app) {
            return Some(t.elapsed().as_secs_f64() * 1000.0);
        }
        app.next_change(Duration::from_millis(10)).unwrap();
    }
    None
}

fn ms(t: Option<f64>) -> String {
    t.map_or("NEVER".into(), |t| format!("{t:.0} ms"))
}

/// Line `i` of the stream, of which `per_sec` come in a second.
fn line(i: usize, per_sec: usize) -> String {
    let t = i as u64 * 1000 / per_sec as u64;
    let (s, ms) = (t / 1000, t % 1000);
    let module = ["api", "db", "auth", "web", "queue"][i * 7 % 5];
    let level = if i.is_multiple_of(50) { "ERROR" } else if i.is_multiple_of(9) { "WARN" } else { "INFO" };
    format!("2026-12-08 {:02}:{:02}:{:02}.{ms:03} {level} {module} request {i} took {}ms path=/api/v1/orders\n", 10 + s / 3600, s / 60 % 60, s % 60, i % 97)
}

/// How many lines the second file is behind (`FLOOD_LAG`, 0): by time its lines come in among older ones
/// (`LOG_NSH_LIVE_ROW_ORDER=time`).
fn lag() -> usize {
    std::env::var("FLOOD_LAG").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(0) / 2 * 2
}

/// The thread that writes to the files.
struct Flood {
    stop: Arc<AtomicBool>,
    sent: Arc<AtomicUsize>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Flood {
    fn start(fake: Arc<FakeRemote>, from: usize, rate: usize) -> Self {
        let (stop, sent) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicUsize::new(from)));
        let (s, n) = (stop.clone(), sent.clone());
        let thread = std::thread::spawn(move || {
            let begun = Instant::now();
            while !s.load(Relaxed) && rate > 0 {
                std::thread::sleep(EVERY);
                let due = from + (begun.elapsed().as_secs_f64() * rate as f64) as usize;
                let mut out = [String::new(), String::new()];
                for i in n.load(Relaxed)..due {
                    out[i % 2].push_str(&line(i - i % 2 * lag(), rate.max(1)));
                }
                n.store(due.max(n.load(Relaxed)), Relaxed);
                for (f, text) in FILES.iter().zip(out) {
                    if !text.is_empty() {
                        fake.grow(f, &text);
                    }
                }
            }
        });
        Flood { stop, sent, thread: Some(thread) }
    }
}

impl Drop for Flood {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The rows' MESSAGE cells in sight, top to bottom: number, text, top.
fn rows(app: &Headless) -> Vec<(usize, String, f32)> {
    let Some(grid) = app.screen().layout("id:grid").ok().flatten().map(|l| l.bounds) else { return Vec::new() };
    let (top, end) = (grid.origin.y.0, grid.origin.y.0 + grid.size.height.0);
    let mut v: Vec<(usize, String, f32)> = app
        .screen()
        .layout_nodes()
        .into_iter()
        .filter_map(|n| {
            let id: usize = n.test_id.as_deref()?.strip_prefix("msg-")?.parse().ok()?;
            let y = n.bounds.origin.y.0;
            (y >= top && y + n.bounds.size.height.0 <= end).then_some((id, y))
        })
        .filter_map(|(id, y)| Some((id, app.screen().match_texts(&format!("id:msg-{id}")).ok()?.into_iter().next()?, y)))
        .collect();
    v.sort_by(|a, b| a.2.total_cmp(&b.2));
    v
}

/// The number `request N` of a line.
fn number(t: &str) -> Option<usize> {
    t.split_once("request ")?.1.split(' ').next()?.parse().ok()
}

/// The parts of the screen that follow the lines, or count them: they are to change.
fn of_a_row(id: &str) -> bool {
    id.rsplit('-').next().is_some_and(|n| n.parse::<usize>().is_ok()) || ["live-top", "live-load-more", "hbar-room"].iter().any(|p| id.starts_with(p))
}

/// Watches every named element for `secs`, at each change of the screen, nobody touching anything.
fn watch(app: &mut Headless, what: &str, secs: u64) {
    #[derive(Default)]
    struct Seen {
        node: Option<nsh_core::NodeId>,
        at: Option<(f32, f32, f32, f32)>,
        again: usize,
        gone: usize,
        moved: usize,
        far: f32,
        here: bool,
    }
    let mut seen: HashMap<String, Seen> = HashMap::new();
    let (mut looks, t) = (0usize, Instant::now());
    let mut frames = 0usize;
    while t.elapsed() < Duration::from_secs(secs) {
        let before = app.applied();
        app.next_change(Duration::from_millis(30)).unwrap();
        if app.applied() == before && looks > 0 {
            continue;
        }
        frames += 1;
        let mut now: HashMap<String, (nsh_core::NodeId, (f32, f32, f32, f32))> = HashMap::new();
        for n in app.screen().layout_nodes() {
            let Some(id) = n.test_id.as_deref() else { continue };
            if n.hidden || of_a_row(id) {
                continue;
            }
            let b = n.bounds;
            now.entry(id.to_string()).or_insert((n.id, (b.origin.x.0, b.origin.y.0, b.size.width.0, b.size.height.0)));
        }
        for (id, s) in seen.iter_mut() {
            if s.here && !now.contains_key(id) {
                s.gone += 1;
                s.here = false;
            }
        }
        for (id, (node, at)) in now {
            let first = looks == 0;
            let s = seen.entry(id).or_default();
            if s.node.is_some_and(|n| n != node) {
                s.again += 1;
            } else if s.node.is_none() && !first {
                s.gone += 1;
            }
            if let Some(was) = s.at {
                let d = (was.0 - at.0).abs().max((was.1 - at.1).abs());
                if d > 0.5 {
                    s.moved += 1;
                    s.far = s.far.max(d);
                }
            }
            (s.node, s.at, s.here) = (Some(node), Some(at), true);
        }
        looks += 1;
    }
    let mut bad: Vec<(&String, &Seen)> = seen.iter().filter(|(_, s)| s.again + s.gone + s.moved > 0).collect();
    bad.sort_by_key(|(id, s)| (std::cmp::Reverse(s.again + s.gone + s.moved), id.to_string()));
    println!("  WATCH {what}: {} named elements, {frames} frames in {secs} s, {} not still", seen.len(), bad.len());
    for (id, s) in bad.iter().take(25) {
        println!("    {id:<34} made again {:>3}  came/went {:>3}  moved {:>3} (up to {:.0} px)", s.again, s.gone, s.moved, s.far);
    }
}

fn quantiles(mut v: Vec<f64>) -> String {
    v.sort_by(f64::total_cmp);
    if v.is_empty() {
        return "-".into();
    }
    let q = |p: f64| v[((v.len() - 1) as f64 * p) as usize];
    format!("p50 {:.1}  p95 {:.1}  p99 {:.1}  worst {:.1} ms ({} asked)", q(0.5), q(0.95), q(0.99), v[v.len() - 1], v.len())
}

/// How long the UI thread takes to answer, asked all the time for `secs`: what a key pressed at that moment waits.
fn answers(app: &mut Headless, secs: u64) -> String {
    let (t, mut v) = (Instant::now(), Vec::new());
    while t.elapsed() < Duration::from_secs(secs) {
        let one = Instant::now();
        app.work_counts().unwrap();
        v.push(one.elapsed().as_secs_f64() * 1000.0);
        app.next_change(Duration::from_millis(3)).unwrap();
    }
    quantiles(v)
}

fn say(what: &str, how: impl std::fmt::Display) {
    println!("  {what:<44} {how}");
}

/// Scrolls the grid up `n` rows from the end: Follow goes off.
fn scroll_up(app: &mut Headless, n: f32) {
    to_end(app);
    app.wheel("id:grid", point(Points(0.0), Points(-log_nsh::view::ROW_H * n))).unwrap();
    until(app, 5, |a| shows(a, "live-follow"));
    settle(app, 300);
}

fn to_end(app: &mut Headless) {
    if shows(app, "live-follow") {
        app.press("id:live-follow").unwrap();
        settle(app, 500);
    }
}

fn typed(app: &mut Headless, id: &str, text: &str) -> String {
    for c in text.chars() {
        app.type_text(&format!("id:{id}"), &c.to_string()).unwrap();
        settle(app, 60);
    }
    app.screen().input_field_text(&format!("id:{id}")).ok().flatten().unwrap_or("(field gone)").to_string()
}

/// The app on a Live Log Space of the two files, full to its Live Window, and the stream.
fn start(rate: usize, window: usize) -> (Headless, Flood, std::path::PathBuf) {
    println!("\n===== {rate} lines a second, Live Window {window} a file =====");
    let root = std::env::temp_dir().join(format!("log_nsh_flood_ui_{rate}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    // SAFETY: set before the engine starts; every test here holds `serial()`.
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", agent)).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    let mut store = Store::load();
    let mut p2 = store.devices().into_iter().find(|d| d.name == "prod-2").unwrap();
    p2.default_logs = "/var/log/api/".into();
    store.put("prod-2", &p2).unwrap();
    std::fs::write(root.join("cfg/settings.tsv"), format!("liveWindow\t{window}\nfullRead\t{}\n", window * 4)).unwrap();

    let fake = FakeRemote::new();
    let per_sec = rate.max(1000);
    let seed = window * 2;
    for (k, f) in FILES.iter().enumerate() {
        fake.put(f, &(0..seed - k * lag()).filter(|i| i % 2 == k).map(|i| line(i, per_sec)).collect::<String>());
    }
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);
    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1800.0), height: Points(1000.0) };
    config.environment.window = config.viewport;
    let mut started = Headless::start(config).unwrap();
    let app = &mut started;
    settle(app, 600);
    app.press_key("mod+o").unwrap();
    settle(app, 200);
    app.type_text("id:pk-input", "prod-2").unwrap();
    assert!(until(app, 5, |a| has(a, "app.log, worker.log")).is_some(), "{:?}", texts(app));
    app.press("id:pk-follow").unwrap();
    assert!(until(app, 20, |a| !rows(a).is_empty() && has(a, "Live · prod-2")).is_some(), "{:?}", texts(app));
    settle(app, 1500);
    let flood = Flood::start(fake.clone(), seed, rate);
    settle(app, 2500);
    (started, flood, root)
}

fn window() -> usize {
    std::env::var("FLOOD_WINDOW").ok().and_then(|v| v.parse().ok()).unwrap_or(30_000)
}

fn rate() -> usize {
    std::env::var("FLOOD_RATE").ok().and_then(|v| v.parse().ok()).unwrap_or(5000)
}

/// The lines the status bar counts.
fn held(app: &Headless) -> usize {
    let t = app.screen().accessibility(Some("id:info")).ok().flatten().map(|i| i.name).unwrap_or_default();
    t.split(" line").next().unwrap_or("").chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0)
}

fn scene(f: impl FnOnce(&mut Headless, &Flood)) {
    let _serial = crate::serial();
    let (mut app, flood, root) = start(rate(), window());
    f(&mut app, &flood);
    drop(flood);
    let _ = std::fs::remove_dir_all(&root);
}

/// The UI thread, nothing else running beside it.
#[test]
#[ignore]
fn flood_answers() {
    scene(|app, flood| {
        say("UI thread answers, following", answers(app, 6));
        scroll_up(app, 60.0);
        say("UI thread answers, scrolled up", answers(app, 6));
        to_end(app);
        typed(app, "search", "took 13ms");
        settle(app, 1000);
        say("UI thread answers, Search on, following", answers(app, 6));
    });
}

/// Scrolled up, nothing touched: the line at the top should stay. Each time it is another one: how far
/// it went, whether older lines left the Live Window just then, whether Follow came back by itself.
#[test]
#[ignore]
fn flood_reading() {
    scene(|app, _| {
        for up in [60.0f32, 3000.0] {
            for _ in 0..2 {
                scroll_up(app, up);
                let (mut top, mut len) = (rows(app).first().and_then(|r| number(&r.1)), held(app));
                let (t, mut trims, mut at_trim, mut other, mut far, mut back) = (Instant::now(), 0, 0, 0, Vec::new(), None);
                while t.elapsed() < Duration::from_secs(9) {
                    app.next_change(Duration::from_millis(30)).unwrap();
                    let (now, n) = (rows(app).first().and_then(|r| number(&r.1)), held(app));
                    let trimmed = n < len;
                    trims += usize::from(trimmed);
                    if now.is_some() && now != top {
                        if trimmed { at_trim += 1 } else { other += 1 }
                        far.push(now.unwrap_or(0) as i64 - top.unwrap_or(0) as i64);
                        top = now;
                    }
                    len = n;
                    if !shows(app, "live-follow") {
                        back = Some(t.elapsed().as_secs_f64());
                        break;
                    }
                }
                say(&format!("reading, {up} rows up"), format!("older lines left {trims} times; the top line changed {at_trim} times then, {other} times else, by {far:?} lines; Follow came back {}", back.map_or("never".into(), |b| format!("after {b:.1} s"))));
            }
        }
    });
}

/// Does `act` on a line in sight (its row number may change before it lands: tried again, and counted).
fn on_line(app: &mut Headless, at: usize, act: impl Fn(&mut Headless, usize) -> Result<(), String>) -> Option<Option<usize>> {
    for _ in 0..5 {
        let r = rows(app).get(at)?.clone();
        if act(app, r.0).is_ok() {
            return Some(number(&r.1));
        }
    }
    None
}

fn tally(what: &str, wrong: Vec<String>, of: usize) {
    say(what, if wrong.is_empty() { format!("right, {of} of {of}") } else { format!("WRONG {} of {of}: {}", wrong.len(), wrong.join("; ")) });
}

/// What the mouse does: selections held a while, menus, clicks.
#[test]
#[ignore]
fn flood_hands() {
    scene(|app, _| {
        const N: usize = 5;
        let copied = |app: &mut Headless| {
            app.set_clipboard(None);
            app.press_key("mod+c").unwrap();
            settle(app, 150);
            app.screen().clipboard().unwrap_or_default().to_string()
        };
        let (mut held_wrong, mut still, mut text, mut menu) = (vec![], vec![], vec![], vec![]);
        for _ in 0..N {
            scroll_up(app, 60.0);
            let v = rows(app);
            if v.len() < 12 { held_wrong.push("few rows".into()); continue }
            let want: Vec<Option<usize>> = v[4..=9].iter().map(|r| number(&r.1)).collect();
            let by = point(Points(0.0), Points(v[9].2 - v[4].2));
            // Held 1.5 s, let go, copied.
            if let Err(e) = app.drag_and_hold(&format!("id:gutter-{}", v[4].0), by, Default::default()) {
                held_wrong.push(e.chars().take(60).collect());
                continue;
            }
            settle(app, 1500);
            app.drop_held().unwrap();
            settle(app, 100);
            let got: Vec<Option<usize>> = copied(app).lines().map(number).collect();
            if got != want { held_wrong.push(format!("{} lines {:?}..{:?}, wanted {:?}..{:?}", got.len(), got.first(), got.last(), want[0], want[5])) }
            // Those selected stay so while nothing is touched.
            settle(app, 1500);
            let later: Vec<Option<usize>> = copied(app).lines().map(number).collect();
            if later != got { still.push(format!("{} lines {:?}..{:?}, was {:?}..{:?}", later.len(), later.first(), later.last(), got.first(), got.last())) }
            app.press_key("escape").unwrap();
            // Text in a cell.
            scroll_up(app, 60.0);
            if on_line(app, 6, |a, r| a.drag(&format!("id:msg-{r}"), point(Points(-1000.0), Points(0.0)), Default::default())).is_none() {
                text.push("no row".into());
            } else {
                let at_once = copied(app);
                settle(app, 1500);
                let later = copied(app);
                if at_once.is_empty() || at_once != later { text.push(format!("at once {at_once:?}, later {later:?}")) }
            }
            app.press_key("escape").unwrap();
            // A line's menu, open 1.5 s.
            scroll_up(app, 60.0);
            match on_line(app, 8, |a, r| a.right_click(&format!("id:msg-{r}"))) {
                None => menu.push("no row".into()),
                Some(want) => {
                    settle(app, 1500);
                    let open = app.menu().is_some();
                    app.set_clipboard(None);
                    let chosen = app.choose_menu_item("Copy line  ⌘C");
                    settle(app, 150);
                    let got = number(app.screen().clipboard().unwrap_or_default());
                    if !open || chosen.is_err() || got != want { menu.push(format!("open {open}, {got:?} for {want:?}")) }
                }
            }
        }
        tally("lines dragged over in the gutter, held 1.5 s", held_wrong, N);
        tally("lines selected, 1.5 s later", still, N);
        tally("text selected in a cell, 1.5 s later", text, N);
        tally("a line's menu open 1.5 s, Copy line", menu, N);
        for (what, follow) in [("a click on a line, scrolled up", false), ("a click on a line, following", true)] {
            let mut wrong = Vec::new();
            for k in 0..8 {
                if follow { to_end(app) } else { scroll_up(app, 60.0) }
                let Some(want) = on_line(app, 5 + k, |a, r| a.press(&format!("id:msg-{r}"))) else { wrong.push("no row".to_string()); continue };
                settle(app, 300);
                if !shows(app, "inspector-text") {
                    app.press_key("mod+i").unwrap();
                    settle(app, 300);
                }
                let got = app.screen().match_texts("id:inspector-text").ok().and_then(|t| number(&t.join(" ")));
                if got != want { wrong.push(format!("{got:?} for {want:?}")) }
            }
            tally(what, wrong, 8);
        }
    });
}

/// What the keyboard does: the Palette, the Search, a column's find field.
#[test]
#[ignore]
fn flood_keys() {
    scene(|app, _| {
    // ---- The Palette.
    let mut v = Vec::new();
    for _ in 0..8 {
        let t = Instant::now();
        app.press_key("mod+shift+p").unwrap();
        until(app, 5, |a| shows(a, "pal-input"));
        v.push(t.elapsed().as_secs_f64() * 1000.0);
        app.press_key("escape").unwrap();
        until(app, 5, |a| !shows(a, "pal-input"));
        settle(app, 100);
    }
    say("the Palette opens", quantiles(v));
    app.press_key("mod+shift+p").unwrap();
    settle(app, 300);
    let got = typed(app, "pal-input", "bookmark");
    say("typed in the Palette", if got == "bookmark" { "right".into() } else { format!("WRONG {got:?}") });
    watch(app, "the Palette open", 3);
    app.press_key("escape").unwrap();
    settle(app, 200);

    // ---- Search, typed a key at a time.
    to_end(app);
    let got = typed(app, "search", "took 13ms");
    let t = until(app, 10, |a| texts(a).iter().any(|t| t.contains(" match") || t.contains(" of ") && t.starts_with(|c: char| c.is_ascii_digit())));
    say("Search typed key by key", format!("{}, Matches after {}", if got == "took 13ms" { "right".into() } else { format!("WRONG {got:?}") }, ms(t)));
    say("UI thread answers, Search on, following", answers(app, 4));
    scroll_up(app, 200.0);
    app.press_key("mod+g").unwrap();
    settle(app, 500);
    app.clear("id:search").unwrap();
    settle(app, 500);

    if !shows(app, "fcol-module") {
        app.press("id:panel-filter").unwrap();
    }
    if until(app, 3, |a| shows(a, "fcol-module")).is_none() {
        app.press("id:panel-filter").unwrap();
        until(app, 3, |a| shows(a, "fcol-module"));
    }
    if app.press("id:fcol-module").is_err() {
        let ids: Vec<String> = app.screen().layout_nodes().into_iter().filter_map(|n| n.test_id).filter(|i| i.starts_with('f') && !i.starts_with("fp-")).map(|i| i.to_string()).collect();
        say("no MODULE in the Filter panel", format!("{ids:?}"));
        return;
    }
    say("a column's find field shows", ms(until(app, 5, |a| shows(a, "ffind-module"))));
    let got = typed(app, "ffind-module", "auth");
    say("typed in a column's find field", if got == "auth" { "right".into() } else { format!("WRONG {got:?}") });
    app.clear("id:ffind-module").unwrap();
    settle(app, 300);
    watch(app, "Filter panel, MODULE open, following", 4);
    });
}

/// The Filter and each part of the app, nobody touching anything.
#[test]
#[ignore]
fn flood_panels() {
    scene(|app, _| {
    app.press("id:panel-filter").ok();
    until(app, 5, |a| shows(a, "fcol-level"));
    app.press("id:fcol-level").unwrap();
    until(app, 5, |a| shows(a, "fval-level-error"));
    watch(app, "Filter panel, LEVEL open, following", 4);
    let focus = |a: &Headless| -> Vec<Option<usize>> {
        a.screen().layout_nodes().into_iter().filter_map(|n| n.test_id.filter(|i| i.starts_with("fp-msg-"))).filter_map(|i| Some(number(a.screen().match_texts(&format!("id:{i}")).ok()?.first()?))).collect()
    };
    app.press("id:fval-level-error").unwrap();
    let done = until(app, 10, |a| { let v = focus(a); !v.is_empty() && v.iter().all(|n| n.is_some_and(|n| n % 50 == 0)) });
    say("Filter LEVEL = ERROR, Focus shows them", ms(done));
    // Does the Focus ever go empty (a trim starts the Filter again)?
    let (t, mut looks, mut empty, mut least, mut most) = (Instant::now(), 0, 0, usize::MAX, 0);
    while t.elapsed() < Duration::from_secs(8) {
        app.next_change(Duration::from_millis(20)).unwrap();
        let n = focus(app).len();
        looks += 1;
        empty += usize::from(n == 0);
        (least, most) = (least.min(n), most.max(n));
    }
    say("Focus rows in sight, 8 s", format!("{looks} looks, empty in {empty}, {least} to {most} rows"));
    watch(app, "Filter on, following", 4);
    // ---- Nobody touches anything, one part of the app after another.
    for (id, what) in [("panel-scope", "Scope panel"), ("panel-highlights", "Highlights panel"), ("panel-columns", "Columns panel"), ("bv-tab-fp", "Focus Tab"), ("bv-tab-pat", "Patterns"), ("bv-tab-bm", "Bookmarks"), ("bv-tab-insp", "Inspector")] {
        if app.press(&format!("id:{id}")).is_err() {
            say(what, "(no such button)");
            continue;
        }
        settle(app, 900);
        to_end(app);
        watch(app, &format!("{what}, following"), 3);
    }

    });
}

/// The Follow button, held down 100 ms as a hand does, and at once.
#[test]
#[ignore]
fn flood_follow_button() {
    scene(|app, _| {
        for hold in [16u64, 50, 80] {
            let (mut took, mut errs, mut held_for) = (0, 0, Vec::new());
            for k in 0..12u64 {
                scroll_up(app, 60.0);
                settle(app, k * 13);
                let t = Instant::now();
                match app.drag("id:live-follow", point(Points(0.0), Points(0.0)), nsh_testing::DragOptions::default().hold(Duration::from_millis(hold))) {
                    Ok(()) => {
                        held_for.push(t.elapsed().as_secs_f64() * 1000.0);
                        took += usize::from(until(app, 1, |a| !shows(a, "live-follow")).is_some());
                    }
                    Err(_) => errs += 1,
                }
            }
            say(&format!("Follow pressed for {hold} ms"), format!("went to the end {took} of 12 ({errs} not started); down for {}", quantiles(held_for)));
        }
    });
}

/// A drag over gutters alone: what is selected right after it began, before it is let go, after; and
/// after a text selection, after a click on a line, after a line's menu.
#[test]
#[ignore]
fn flood_drag() {
    scene(|app, _| {
        for before in std::env::var("FLOOD_BEFORE").unwrap_or("nothing;a click;text;a menu".into()).split(';') {
            for _ in 0..3 {
                scroll_up(app, 60.0);
                match before {
                    "a click" => drop(on_line(app, 6, |a, r| a.press(&format!("id:msg-{r}")))),
                    "text" => drop(on_line(app, 6, |a, r| a.drag(&format!("id:msg-{r}"), point(Points(-1000.0), Points(0.0)), Default::default()))),
                    "text then a menu" => {
                        on_line(app, 6, |a, r| a.drag(&format!("id:msg-{r}"), point(Points(-1000.0), Points(0.0)), Default::default()));
                        settle(app, 1500);
                        app.press_key("escape").unwrap();
                        scroll_up(app, 60.0);
                        on_line(app, 8, |a, r| a.right_click(&format!("id:msg-{r}")));
                        settle(app, 1500);
                        let _ = app.choose_menu_item("Copy line  ⌘C");
                        scroll_up(app, 60.0);
                    }
                    "a menu" | "a menu, no Escape" => {
                        on_line(app, 6, |a, r| a.right_click(&format!("id:msg-{r}")));
                        let _ = app.choose_menu_item("Copy line  ⌘C");
                    }
                    _ => {}
                }
                if !["a menu, no Escape", "text then a menu"].contains(&before) {
                    app.press_key("escape").unwrap();
                }
                settle(app, 300);
                let v = rows(app);
                if v.len() < 12 {
                    let all: Vec<String> = app.screen().layout_nodes().into_iter().filter_map(|n| Some(format!("{}@{:.0}", n.test_id.filter(|i| i.starts_with("msg-"))?, n.bounds.origin.y.0))).collect();
                    say(&format!("drag after {before}"), format!("only {} rows in sight; {} lines; grid {:?}; cells {:?}", v.len(), held(app), app.screen().layout("id:grid").ok().flatten().map(|l| l.bounds), &all[..all.len().min(8)]));
                    continue;
                }
                let want: Vec<_> = v[4..=9].iter().map(|r| number(&r.1)).collect();
                let look = |app: &mut Headless| {
                    app.set_clipboard(None);
                    app.press_key("mod+c").unwrap();
                    settle(app, 100);
                    let g: Vec<_> = app.screen().clipboard().unwrap_or_default().lines().map(number).collect();
                    if g == want { "right".to_string() } else { format!("{} lines from {:?}", g.len(), g.first()) }
                };
                let (t, len) = (Instant::now(), held(app));
                let r = app.drag_and_hold(&format!("id:gutter-{}", v[4].0), point(Points(0.0), Points(v[9].2 - v[4].2)), Default::default());
                let took = t.elapsed().as_millis();
                settle(app, 200);
                let early = look(app);
                settle(app, 1000);
                let late = look(app);
                let dropped = app.drop_held().is_ok();
                settle(app, 100);
                let after = look(app);
                say(&format!("drag after {before}"), format!("{:?} in {took} ms; wanted {:?}..; 0.2 s: {early}; 1.2 s: {late}; let go ({dropped}): {after}; lines {len} -> {}", r.is_ok(), want[0], held(app)));
                app.press_key("escape").unwrap();
            }
        }
    });
}

/// How far behind the newest line sent the newest line shown is, following.
#[test]
#[ignore]
fn flood_lag() {
    scene(|app, flood| {
        let (mut behind, t) = (Vec::new(), Instant::now());
        while t.elapsed() < Duration::from_secs(8) {
            app.next_change(Duration::from_millis(20)).unwrap();
            if let Some(n) = rows(app).iter().filter_map(|r| number(&r.1)).max() {
                behind.push(flood.sent.load(Relaxed).saturating_sub(n) as f64 * 1000.0 / rate() as f64);
            }
        }
        say("the newest line shown is behind by", quantiles(behind));
        flood.stop.store(true, Relaxed);
        let last = Instant::now();
        settle(app, 60);
        let n = flood.sent.load(Relaxed) - 1;
        until(app, 10, |a| rows(a).iter().any(|r| number(&r.1) == Some(n)));
        say("caught up after the stream stops", format!("{:.0} ms, Follow {}", last.elapsed().as_secs_f64() * 1000.0, if shows(app, "live-follow") { "off" } else { "on" }));
    });
}

/// The Focus (LEVEL = ERROR) scrolled up 20 rows, nothing touched: does its top line stay.
#[test]
#[ignore]
fn flood_focus_reading() {
    scene(|app, _| {
        app.press("id:panel-filter").ok();
        until(app, 5, |a| shows(a, "fcol-level"));
        app.press("id:fcol-level").unwrap();
        until(app, 5, |a| shows(a, "fval-level-error"));
        app.press("id:fval-level-error").unwrap();
        settle(app, 1500);
        let top = |a: &Headless| -> (usize, Option<usize>) {
            let Some(b) = a.screen().layout("id:fp-list").ok().flatten().map(|l| l.bounds) else { return (0, None) };
            let mut v: Vec<(f32, usize)> = a.screen().layout_nodes().into_iter().filter(|n| n.bounds.origin.y.0 >= b.origin.y.0 && n.bounds.origin.y.0 < b.origin.y.0 + b.size.height.0).filter_map(|n| Some((n.bounds.origin.y.0, n.test_id.filter(|i| i.starts_with("fp-msg-"))?))).filter_map(|(y, i)| Some((y, number(a.screen().match_texts(&format!("id:{i}")).ok()?.first()?)?))).collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            (v.len(), v.first().map(|x| x.1))
        };
        app.wheel("id:fp-list", point(Points(0.0), Points(-log_nsh::view::ROW_H * 20.0))).unwrap();
        settle(app, 300);
        let (mut was, mut len, t) = (top(app).1, held(app), Instant::now());
        let (mut trims, mut empty, mut changes) = (0, 0, Vec::new());
        while t.elapsed() < Duration::from_secs(20) {
            app.next_change(Duration::from_millis(20)).unwrap();
            let ((n, now), l) = (top(app), held(app));
            trims += usize::from(l < len);
            len = l;
            empty += usize::from(n == 0);
            if now.is_some() && now != was {
                changes.push(format!("{:.1} s: {:?} -> {:?}", t.elapsed().as_secs_f64(), was, now));
                was = now;
            }
        }
        say("the Focus scrolled up 20 rows, 20 s", format!("older lines left {trims} times; empty in {empty} looks; the top line changed {} times: {}", changes.len(), changes.iter().take(6).cloned().collect::<Vec<_>>().join(", ")));
    });
}

/// Following, nothing touched: when Follow goes off by itself, and what happened just then.
#[test]
#[ignore]
fn flood_follow_stays() {
    scene(|app, _| {
        let (mut offs, mut trims, t) = (Vec::new(), 0, Instant::now());
        let mut len = held(app);
        while t.elapsed() < Duration::from_secs(40) {
            app.next_change(Duration::from_millis(20)).unwrap();
            let l = held(app);
            let trimmed = l < len;
            trims += usize::from(trimmed);
            if shows(app, "live-follow") {
                offs.push(format!("{:.1} s (lines {len} -> {l}, top row {:?})", t.elapsed().as_secs_f64(), rows(app).first().map(|r| r.0)));
                for _ in 0..20 {
                    let _ = app.press("id:live-follow");
                    settle(app, 200);
                    if !shows(app, "live-follow") { break }
                }
            }
            len = held(app);
        }
        say("Follow by itself, 40 s", format!("older lines left {trims} times; went off {} times: {}", offs.len(), offs.join(", ")));
    });
}

/// Text selected in a cell, its row then scrolled out of sight, Escape, lines selected in the
/// gutter: what copy gives, and what the clipboard says at each step.
#[test]
#[ignore]
fn flood_stale_text() {
    scene(|app, _| {
        for far in [0.0f32, 60.0, 3000.0] {
            for escape in [true, false] {
                scroll_up(app, 60.0);
                let copy = |a: &mut Headless| { a.set_clipboard(None); a.press_key("mod+c").unwrap(); settle(a, 120); a.screen().clipboard().unwrap_or_default().chars().take(70).collect::<String>() };
                let sel = on_line(app, 6, |a, r| a.drag(&format!("id:msg-{r}"), point(Points(-1000.0), Points(0.0)), Default::default()));
                let one = copy(app);
                if far > 0.0 { app.wheel("id:grid", point(Points(0.0), Points(-log_nsh::view::ROW_H * far))).unwrap(); settle(app, 400); }
                if escape { app.press_key("escape").unwrap(); settle(app, 200); }
                let two = copy(app);
                let v = rows(app);
                let want = number(&v[4].1);
                let ok = app.drag(&format!("id:gutter-{}", v[4].0), point(Points(0.0), Points(v[9].2 - v[4].2)), Default::default()).is_ok();
                settle(app, 200);
                let three = copy(app);
                say(&format!("scrolled {far} rows, Escape {escape}"), format!("text of {sel:?}: {one:?}; then {two:?}; lines from {want:?} dragged ({ok}): {three:?}"));
                app.press_key("escape").unwrap();
                app.press_key("escape").unwrap();
            }
        }
    });
}
