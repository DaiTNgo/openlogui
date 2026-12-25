//! When the overview ruler is made again (headless, `nsh-testing`, over a
//! `FakeRemote`): a Live batch that changes no stretch's step of darkness
//! makes none of its Level marks or Match ticks again, and a Search makes only
//! the Match ticks again (`log_nsh::diagnostics::probe`). The ruler has a stretch per 2 px
//! of its height, so the file holds many rows to a stretch: a few more rows
//! leave every stretch in the step it was in (spec `overview-ruler`, "Chỉ vẽ
//! lại làn đã đổi"). Its own test binary: the config
//! folder and the fake are per process.

use log_core::remote::server::{AuthMethod, Server, ServerStore};
use log_core::device::{self, FakeRemote, Store};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

fn texts(app: &Headless) -> Vec<String> {
    let mut v: Vec<String> = app.screen().texts().into_iter().map(str::to_string).collect();
    // The status bar says its line count in a label, not in text.
    v.extend(app.screen().accessibility(Some("id:info")).ok().flatten().map(|i| i.name));
    v
}

fn has(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
}

/// Whether the status bar says `n` lines (it groups the thousands with a space of its own).
fn lines_shown(app: &Headless, n: usize) -> bool {
    let want = n.to_string();
    texts(app).iter().any(|t| t.strip_suffix(" lines").is_some_and(|d| d.chars().filter(|c| c.is_ascii_digit()).collect::<String>() == want && !d.is_empty()))
}

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// Waits up to 3 s for `f`.
fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..60 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

/// Rows in the file, many to a stretch of the ruler (it has one per 2 px).
const ROWS: usize = 2400;

/// Line `i`: the first an error, the rest INFO. However the file grows, the
/// first stretch holds the error and no other stretch holds one.
fn line(i: usize) -> String {
    let level = if i == 0 { "ERROR" } else { "INFO" };
    format!("2026-12-08 10:{:02}:{:02}.000 {level} api line {i}\n", i / 60 % 60, i % 60)
}

fn seed(root: &PathBuf) {
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", agent)).unwrap();
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    assert!(Store::load().devices().iter().any(|d| d.name == "prod-2"));
}

#[test]
fn the_ruler_is_made_again_only_when_its_marks_change() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_ruler_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // SAFETY: set before the engine starts, in this test binary's only test.
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    seed(&root);
    let fake = FakeRemote::new();
    const APP: &str = "/var/log/api/app.log";
    // Many rows to a stretch: every stretch holds a Match, and a few rows more change no step.
    fake.put(APP, &(0..ROWS).map(line).collect::<String>());
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);

    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(1000.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);

    app.press_key("mod+o").unwrap();
    settle(&mut app, 150);
    app.clear("id:pk-input").unwrap();
    app.type_text("id:pk-input", &format!("prod-2:{APP}")).unwrap();
    until(&mut app, "typed file", |a| has(a, "app.log") && has(a, "the newest lines"));
    app.press("id:pk-follow").unwrap();
    until(&mut app, "following", |a| lines_shown(a, ROWS) && shows(a, &format!("row-{}", ROWS - 1)));
    settle(&mut app, 400);
    assert_eq!(app.screen().count("id:ruler").unwrap(), 1);

    // A Search makes the Match ticks again, not the Level marks. (The Search bar
    // takes room from the list, so the ruler is shorter and has fewer stretches:
    // opened and settled first, as the height is not what is tested.)
    app.press_key("mod+j").unwrap();
    settle(&mut app, 600);
    log_nsh::diagnostics::probe::take();
    app.clear("id:search").unwrap();
    app.type_text("id:search", "line").unwrap();
    until(&mut app, "the Matches", |a| a.screen().count("id:ruler-match").unwrap_or(0) > 50);
    settle(&mut app, 400);
    let ticks = app.screen().count("id:ruler-match").unwrap();
    let c = log_nsh::diagnostics::probe::take();
    assert!(c.ruler_match_builds >= 1, "Search: Match ticks made {} times", c.ruler_match_builds);
    assert_eq!(c.ruler_mark_builds, 0, "Search: Error / Warn marks made again");
    if shows(&app, "live-follow") {
        app.press("id:live-follow").unwrap();
    }
    until(&mut app, "following again", |a| shows(a, "live-following") && shows(a, &format!("row-{}", ROWS - 1)));
    settle(&mut app, 400);

    // Batches that add no error: the Level lane is not made again. The Match
    // lane may be, up to twice: the stretches' edges move with the row count
    // (a stretch of five rows holds six now and then, a step darker), once when
    // the total changes and once when Search's rows follow it.
    for batch in 0..3 {
        let from = ROWS + batch * 3;
        log_nsh::diagnostics::probe::take();
        fake.grow(APP, &(from..from + 3).map(line).collect::<String>());
        until(&mut app, "the batch shown", |a| lines_shown(a, from + 3) && shows(a, &format!("row-{}", from + 2)));
        settle(&mut app, 600);
        let c = log_nsh::diagnostics::probe::take();
        assert!(!c.main_rows.is_empty(), "batch {batch}: the new rows were drawn");
        assert_eq!(c.ruler_mark_builds, 0, "batch {batch}: Level marks made again ({} marks)", c.ruler_marks);
        assert!(c.ruler_match_builds <= 2, "batch {batch}: Match ticks made {} times ({} ticks)", c.ruler_match_builds, c.ruler_matches);
        assert_eq!(app.screen().count("id:ruler-match").unwrap(), ticks);
    }

    // A batch that changes nothing on them makes no Highlight lane, Marker lane or press area.
    fake.grow(APP, "2026-12-08 10:59:58.000 INFO api line one more\n");
    until(&mut app, "one more line", |a| lines_shown(a, ROWS + 10));
    settle(&mut app, 1200);
    log_nsh::diagnostics::probe::take();
    fake.grow(APP, "2026-12-08 10:59:58.500 INFO api line and one more\n");
    until(&mut app, "and one more", |a| lines_shown(a, ROWS + 11));
    settle(&mut app, 1200);
    let c = log_nsh::diagnostics::probe::take();
    assert_eq!(c.ruler_mark_builds, 0, "no new error: marks made again");
    assert_eq!(c.ruler_highlight_builds, 0, "no pinned rule: the Highlight lane made again");
    assert_eq!(c.ruler_marker_builds, 0, "no Marker: the Marker lane made again");
    assert_eq!(c.ruler_hit_builds, 0, "no Marker: the press areas made again");

    // A batch with an error at its end marks the last stretch: the Level marks are made again, once.
    log_nsh::diagnostics::probe::take();
    fake.grow(APP, "2026-12-08 10:59:59.000 ERROR api line boom\n");
    until(&mut app, "the error shown", |a| lines_shown(a, ROWS + 12));
    settle(&mut app, 600);
    let c = log_nsh::diagnostics::probe::take();
    assert_eq!(c.ruler_mark_builds, 1, "a new error: marks made {} times", c.ruler_mark_builds);
    assert_eq!(c.ruler_marks, 2, "the first stretch's error and the last's");
    assert!(c.ruler_match_builds <= 2, "a new error: Match ticks made {} times", c.ruler_match_builds);

    // Errors in batches that follow each other: the lane waits, and the last
    // batch still lands on it when the lines stop.
    settle(&mut app, 1200);
    log_nsh::diagnostics::probe::take();
    let quiet: usize = 400;
    for k in 0..6 {
        let text: String = (0..quiet).map(|i| if i == quiet - 1 { format!("2026-12-08 11:00:{k:02}.000 ERROR api line boom {k}\n") } else { line(ROWS + i) }).collect();
        fake.grow(APP, &text);
        settle(&mut app, 100);
    }
    let end = ROWS + 12 + 6 * quiet;
    until(&mut app, "the burst shown", |a| lines_shown(a, end));
    settle(&mut app, 1500);
    // The first line's error, the one above, and each batch's last line.
    assert_eq!(app.screen().count("id:ruler-level").unwrap(), 8, "the last batch landed");
    let c = log_nsh::diagnostics::probe::take();
    assert!((1..=4).contains(&c.ruler_mark_builds), "six batches: marks made {} times", c.ruler_mark_builds);
    settle(&mut app, 1500);
    assert_eq!(log_nsh::diagnostics::probe::take().ruler_mark_builds, 0, "nothing left waiting");

    // A rule pinned to the ruler, no Filter: a batch counts about its own rows into the Highlight
    // lane (up to a block of 64 again), not every row held.
    app.press("id:panel-highlights").unwrap();
    until(&mut app, "hl-new", |a| shows(a, "hl-new"));
    app.press("id:hl-new").unwrap();
    app.clear("id:hl-new-input").unwrap();
    app.type_text("id:hl-new-input", "LEVEL = ERROR").unwrap();
    settle(&mut app, 100);
    app.press("id:hl-add").unwrap();
    settle(&mut app, 600);
    let pin = (1..=20).map(|i| format!("id:hl-pin-{i}")).find(|id| app.screen().count(id).unwrap_or(0) > 0).expect("a pin button");
    log_nsh::diagnostics::probe::take();
    app.press(&pin).unwrap();
    settle(&mut app, 1500);
    assert!(log_nsh::diagnostics::probe::take().ruler_highlight_builds >= 1, "pinned: the Highlight lane is drawn");
    log_nsh::diagnostics::probe::take_runs();
    log_nsh::diagnostics::probe::take_spans();
    fake.grow(APP, &(0..3).map(|i| line(ROWS + i)).collect::<String>());
    until(&mut app, "the batch under a pinned rule", |a| lines_shown(a, end + 3));
    settle(&mut app, 600);
    let read = log_nsh::diagnostics::probe::take_runs().lane_hit_rows;
    assert!((3..=200).contains(&read), "a batch of 3 rows on {end}: the Highlight lane read {read}");
    let full = log_nsh::diagnostics::probe::take_spans().iter().filter(|s| s.0 == "ruler.count_pinned").count();
    assert_eq!(full, 0, "every row counted again");
    let _ = std::fs::remove_dir_all(&root);
}
