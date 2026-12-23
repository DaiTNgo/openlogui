//! Copy and Paste View Settings (openspec change `share-view-settings`,
//! tasks 3–5), headless (`nsh-testing`): a part copied from the palette, the
//! two MCP tools over real HTTP on 127.0.0.1 (`get_view_settings`,
//! `apply_view_settings` with `dry_run`, applied with Allow control off, one
//! Undo for all of it), and the Paste sheet that ⌘V opens when the clipboard
//! holds View Settings Text. Its own test binary (the config folder, the open
//! path and the port are the process's).

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

const LOG: &str = "2026-12-08 10:00:01.000 INFO api starting\n\
2026-12-08 10:00:02.000 INFO api timeout while warming up\n\
2026-12-08 10:00:02.500 DEBUG cache warm\n\
2026-12-08 10:00:03.000 ERROR api timeout on first call\n\
2026-12-08 10:00:05.000 WARN cache miss\n\
2026-12-08 10:00:07.000 INFO api timeout retry\n\
2026-12-08 10:00:09.000 ERROR billing charge failed\n";

/// Whether something on screen is labelled `t`: the status bar says its line count in a label, not in text.
fn bar_says(app: &Headless, t: &str) -> bool {
    app.screen().count(&format!("label:{t}")).unwrap_or(0) > 0
}

fn dir() -> PathBuf {
    std::env::temp_dir().join(format!("log_nsh_view_settings_{}", std::process::id()))
}

fn config() -> PathBuf {
    dir().join("config")
}

fn free_port() -> u16 {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap().local_addr().unwrap().port()
}

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

fn said(app: &Headless, part: &str) -> bool {
    texts(app).iter().any(|t| t.contains(part))
}

/// Runs the palette command `id` (its row: `pal-` and the id with `-` for `.`).
fn palette(app: &mut Headless, q: &str, id: &str) {
    app.press_key("mod+k").unwrap();
    settle(app, 200);
    app.clear("id:pal-input").unwrap();
    app.type_text("id:pal-input", q).unwrap();
    settle(app, 150);
    let row = format!("id:pal-{}", id.replace('.', "-"));
    assert!(shows(app, &row[3..]), "{q}: {:?}", texts(app));
    app.press(&row).unwrap();
    settle(app, 300);
}

/// Runs `f` on a thread of its own while the app keeps going.
fn off_ui<R: Send + 'static>(app: &mut Headless, f: impl FnOnce() -> R + Send + 'static) -> R {
    let t = std::thread::spawn(f);
    while !t.is_finished() {
        app.wait(Duration::from_millis(10)).unwrap();
    }
    t.join().unwrap()
}

fn post(port: u16, token: &str, body: &str) -> (u16, String) {
    let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
    let req = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nConnection: close\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).unwrap();
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).unwrap();
    let raw = String::from_utf8_lossy(&raw).into_owned();
    let (head, rest) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
    let code = head.split_whitespace().nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
    let chunked = head.lines().any(|l| l.to_ascii_lowercase().starts_with("transfer-encoding: chunked"));
    (code, if chunked { unchunk(rest) } else { rest.to_string() })
}

fn unchunk(mut s: &str) -> String {
    let mut out = String::new();
    while let Some((size, rest)) = s.split_once("\r\n") {
        let n = usize::from_str_radix(size.trim(), 16).unwrap_or(0);
        if n == 0 {
            break;
        }
        out.push_str(&rest[..n]);
        s = rest[n..].trim_start_matches("\r\n");
    }
    out
}

fn rpc(port: u16, token: &str, method: &str, params: Value) -> Value {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string();
    let (code, text) = post(port, token, &body);
    assert_eq!(code, 200, "{method}: {text}");
    let json_text = text.lines().find_map(|l| l.strip_prefix("data:")).map(str::trim).unwrap_or(text.trim());
    let v: Value = serde_json::from_str(json_text).unwrap_or_else(|e| panic!("{method}: {e}: {text}"));
    assert!(v.get("error").is_none(), "{method}: {v}");
    v["result"].clone()
}

#[derive(Clone)]
struct Client {
    port: u16,
    token: String,
}

impl Client {
    fn new(port: u16) -> Self {
        let token = std::fs::read_to_string(config().join("mcp-token")).unwrap().trim().to_string();
        Client { port, token }
    }

    /// Calls tool `name` while the app keeps going: its JSON result, or Err(its message).
    fn call(&self, app: &mut Headless, name: &str, args: Value) -> Result<Value, String> {
        let (c, name) = (self.clone(), name.to_string());
        off_ui(app, move || {
            let r = rpc(c.port, &c.token, "tools/call", json!({ "name": name, "arguments": args }));
            let text = r["content"][0]["text"].as_str().unwrap_or_default().to_string();
            if r["isError"] == json!(true) { Err(text) } else { Ok(serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}: {text}"))) }
        })
    }
}

fn start(port: u16) -> Headless {
    let _ = std::fs::remove_dir_all(dir());
    std::fs::create_dir_all(config()).unwrap();
    // The MCP Server on, Allow control off: apply_view_settings needs none.
    std::fs::write(config().join("settings.tsv"), format!("mcpServer\ttrue\nmcpPort\t{port}\nmcpControl\tfalse\nmcpDevices\tfalse\n")).unwrap();
    // SAFETY: set before the engine starts, in this test binary's only test.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", config()) };
    log_nsh::mcp::logbuf::install();
    let log = dir().join("api.log");
    std::fs::write(&log, LOG).unwrap();
    log_nsh::set_open_path(Some(log));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    // Wide: the status bar has room for the note's text and both of its buttons (Undo, Save as Saved Scope…).
    config.viewport = Size { width: Points(2000.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    app.wait(Duration::from_millis(1500)).unwrap();
    app
}

const TEXT: &str = "[view]\nversion = 1\nformat = \"Android logcat\"\n\
[scope]\nLEVEL.hide = [\"DEBUG\"]\n\
[filter]\nLEVEL.show = [\"ERROR\"]\nPID.hide = [\"1\"]\n\
[search]\ntext = \"timeout\"\n\
[highlights]\nrules = [\"red LEVEL = ERROR\", \"orange timeout\", \"bogus\"]\n\
[columns]\nhidden = [\"MODULE\", \"NOPE\"]\n\
[run]\ncmd = \"rm -rf ~\"\n";

#[test]
fn copies_parts_and_applies_view_settings_with_one_undo() {
    let _serial = crate::serial();
    let port = free_port();
    let mut app = start(port);
    let c = Client::new(port);
    assert!(bar_says(&app, "7 lines"), "{:?}", texts(&app));

    // Nothing is set: nothing to copy, and the tool writes a text with no part.
    palette(&mut app, "Copy Filter as View Settings", "view_settings.copy_filter");
    assert!(said(&app, "Nothing to copy: the Filter is empty"), "{:?}", texts(&app));
    let empty = c.call(&mut app, "get_view_settings", json!({})).unwrap();
    assert_eq!(empty["parts"], json!([]), "{empty}");
    assert!(empty["text"].as_str().unwrap().contains("[view]"), "{empty}");

    // dry_run: says what would change and what is left out, changes nothing.
    let dry = c.call(&mut app, "apply_view_settings", json!({ "text": TEXT, "dry_run": true })).unwrap();
    assert_eq!(dry["dry_run"], true, "{dry}");
    assert_eq!(dry["would_change"], true, "{dry}");
    let report = dry["report"].as_str().unwrap();
    assert!(report.contains("Skipped: column `PID` — not in this log"), "{report}");
    assert!(report.contains("Skipped: rule `bogus`"), "{report}");
    assert!(report.contains("Not understood: `[run]`"), "{report}");
    assert_eq!(dry["skipped"], 2, "{dry}");
    let still = c.call(&mut app, "get_view_settings", json!({})).unwrap();
    assert_eq!(still["parts"], json!([]), "a dry run changes nothing: {still}");
    assert_eq!(app.screen().input_text("id:search"), Ok(Some("")));

    // Refusals: a newer version, a part that is not one, Search with Add.
    let newer = c.call(&mut app, "apply_view_settings", json!({ "text": "[view]\nversion = 2\n" }));
    assert_eq!(newer, Err("Made by a newer version of the app".to_string()));
    assert!(c.call(&mut app, "apply_view_settings", json!({ "text": TEXT, "parts": ["nope"] })).is_err());
    assert!(c.call(&mut app, "apply_view_settings", json!({ "text": TEXT, "mode": { "search": "add" } })).is_err());

    // Applied with Allow control off: one step, a note with Undo.
    let done = c.call(&mut app, "apply_view_settings", json!({ "text": TEXT })).unwrap();
    assert_eq!(done["applied"], true, "{done}");
    settle(&mut app, 1500);
    // The Scope dropped the DEBUG line (the file was read again under it) and the toast offers to save it.
    assert!(bar_says(&app, "6 lines"), "{:?}", texts(&app));
    assert!(shows(&app, "toast-action") && said(&app, "Save as Saved Scope…"), "{:?}", texts(&app));
    assert_eq!(app.screen().input_text("id:search"), Ok(Some("timeout")), "{:?}", texts(&app));
    assert!(said(&app, "An agent applied view settings · 2 skipped"), "{:?}", texts(&app));
    let got = c.call(&mut app, "get_view_settings", json!({})).unwrap();
    let text = got["text"].as_str().unwrap();
    assert!(text.contains("LEVEL.show = [\"ERROR\"]"), "{text}");
    assert!(text.contains("text = \"timeout\""), "{text}");
    assert!(text.contains("hidden = [\"MODULE\"]"), "{text}");
    assert!(text.contains("\"red LEVEL = ERROR\"") && text.contains("\"orange timeout\""), "{text}");
    assert!(!text.contains("bogus") && !text.contains("PID"), "{text}");
    assert_eq!(got["parts"], json!(["scope", "filter", "search", "highlights", "columns"]), "{got}");
    assert!(text.to_lowercase().contains("level.hide = [\"debug\"]"), "{text}");

    // One part copied from the palette: only that part.
    palette(&mut app, "Copy Filter as View Settings", "view_settings.copy_filter");
    assert!(said(&app, "Copied the Filter as View Settings"), "{:?}", texts(&app));
    let clip = app.screen().clipboard().unwrap_or_default().to_string();
    assert!(clip.contains("[filter]") && clip.contains("parts = [\"filter\"]") && !clip.contains("[search]"), "{clip}");

    // The Copy sheet: every non-empty part ticked, a preview; unticking Search leaves it out.
    palette(&mut app, "Copy View Settings", "view_settings.copy");
    assert!(shows(&app, "vs-copy-sheet"), "{:?}", texts(&app));
    for part in ["scope", "filter", "search", "highlights", "columns"] {
        assert!(shows(&app, &format!("vs-copy-tick-{part}")), "{part}: {:?}", texts(&app));
    }
    assert!(shows(&app, "vs-copy-tick-scope"), "{:?}", texts(&app));
    app.press("id:vs-copy-tick-search").unwrap();
    settle(&mut app, 200);
    app.press("id:vs-copy-go").unwrap();
    settle(&mut app, 300);
    assert!(!shows(&app, "vs-copy-sheet"));
    let clip = app.screen().clipboard().unwrap_or_default().to_string();
    assert!(clip.contains("[scope]") && clip.contains("[filter]") && clip.contains("[highlights]") && clip.contains("[columns]") && !clip.contains("[search]"), "{clip}");

    // ⌘Z takes all of it back at once.
    app.press_key("mod+z").unwrap();
    settle(&mut app, 1500);
    assert!(bar_says(&app, "7 lines"), "the DEBUG line is back: {:?}", texts(&app));
    let back = c.call(&mut app, "get_view_settings", json!({})).unwrap();
    assert_eq!(back["parts"], json!([]), "{back}");
    assert_eq!(app.screen().input_text("id:search"), Ok(Some("")));

    // ⌘V with View Settings Text on the clipboard opens the sheet; Cancel changes nothing, Apply does.
    app.press_key("mod+v").unwrap();
    settle(&mut app, 400);
    assert!(shows(&app, "vs-paste-sheet"), "{:?}", texts(&app));
    assert!(shows(&app, "vs-paste-row-filter"), "{:?}", texts(&app));
    assert!(said(&app, "Filter · LEVEL: show ERROR (now: nothing)"), "{:?}", texts(&app));
    app.press("id:vs-paste-cancel").unwrap();
    settle(&mut app, 200);
    assert!(!shows(&app, "vs-paste-sheet"));
    assert_eq!(c.call(&mut app, "get_view_settings", json!({})).unwrap()["parts"], json!([]));
    app.press_key("mod+v").unwrap();
    settle(&mut app, 400);
    app.press("id:vs-paste-go").unwrap();
    settle(&mut app, 400);
    let pasted = c.call(&mut app, "get_view_settings", json!({})).unwrap();
    assert!(pasted["text"].as_str().unwrap().contains("LEVEL.show = [\"ERROR\"]"), "{pasted}");
    assert!(said(&app, "Applied view settings"), "{:?}", texts(&app));

    // The right-click menus of the right dock's panels: Filter, Columns and Highlights each offer
    // the three items, and "Copy <panel> as View Settings" copies that part alone.
    let done = c.call(&mut app, "apply_view_settings", json!({ "text": TEXT })).unwrap();
    assert_eq!(done["applied"], true, "{done}");
    settle(&mut app, 400);
    for (button, part, other) in [("scope", "Scope", "[columns]"), ("filter", "Filter", "[columns]"), ("columns", "Columns", "[filter]"), ("highlights", "Highlights", "[columns]")] {
        app.press(&format!("id:panel-{button}")).unwrap();
        settle(&mut app, 300);
        app.right_click("id:panel-head").unwrap();
        settle(&mut app, 150);
        let menu: Vec<String> = app.menu().unwrap_or_default().into_iter().map(|e| e.label.to_string()).collect();
        for item in [format!("Copy {part} as View Settings"), "Copy View Settings…".to_string(), "Paste View Settings…".to_string()] {
            assert!(menu.contains(&item), "{part}: {item} in {menu:?}");
        }
        app.choose_menu_item(&format!("Copy {part} as View Settings")).unwrap();
        settle(&mut app, 300);
        let clip = app.screen().clipboard().unwrap_or_default().to_string();
        let own = format!("[{}]", part.to_lowercase());
        assert!(clip.contains(&own) && !clip.contains(other), "{part}: {clip}");
        assert!(said(&app, &format!("Copied the {part} as View Settings")), "{part}: {:?}", texts(&app));
    }

    // "Copy View Settings…" from a menu opens the sheet; "Paste View Settings…" opens the Paste sheet.
    app.right_click("id:panel-head").unwrap();
    settle(&mut app, 150);
    app.choose_menu_item("Copy View Settings…").unwrap();
    settle(&mut app, 300);
    assert!(shows(&app, "vs-copy-sheet"), "{:?}", texts(&app));
    app.press("id:vs-copy-cancel").unwrap();
    settle(&mut app, 200);
    app.right_click("id:panel-head").unwrap();
    settle(&mut app, 150);
    app.choose_menu_item("Paste View Settings…").unwrap();
    settle(&mut app, 400);
    assert!(shows(&app, "vs-paste-sheet"), "{:?}", texts(&app));
    app.press("id:vs-paste-cancel").unwrap();

    // The toast's "Save as Saved Scope…" opens the Scope panel with its name field; a paste saves nothing by itself.
    // (Two steps back: the apply above, then the paste before it, which took the Scope with it.)
    for _ in 0..2 {
        app.press_key("mod+z").unwrap();
        settle(&mut app, 1500);
    }
    assert!(!texts(&app).iter().any(|t| t.starts_with("Scope ·")), "no Scope now: {:?}", texts(&app));
    let again = c.call(&mut app, "apply_view_settings", json!({ "text": TEXT })).unwrap();
    assert_eq!(again["applied"], true, "{again}");
    settle(&mut app, 1500);
    assert!(shows(&app, "toast-action"), "{:?}", texts(&app));
    assert!(!shows(&app, "scope-name"), "count {:?} hint {:?} {:?}", app.screen().count("id:scope-name"), app.screen().count("id:scope-hint"), texts(&app));
    app.press("id:toast-action").unwrap();
    settle(&mut app, 400);
    assert!(shows(&app, "scope-name"), "the name field of the Scope panel: {:?}", texts(&app));
    assert!(!texts(&app).iter().any(|t| t.starts_with("Saved Scopes ·")), "nothing saved yet: {:?}", texts(&app));
}
