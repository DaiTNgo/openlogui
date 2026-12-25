//! No text lies over another, runs out of its box or is cut without "…", on the
//! main screens at the least window width, at 960 and at 1280 pt
//! (`.scratch/responsive-and-hints`, ticket 06), at the default Data Font Size and
//! at a large one (`.scratch/data-font-size`, ticket 05). It reads every text's laid-out
//! box, so a new row that does not give way fails here.
//!
//! With larger text (coding-guides-review 02, WCAG 1.4.4) the same walk also asks that no text is
//! taller than its box: at [`LARGE`] everything, at 200% the heights only.
//!
//! [`KNOWN`] names what is accepted, with why. It may only get shorter: an
//! entry that is no longer seen fails too.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::{Headless, LayoutNode};
use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

/// `kind`, a part of the text's place (its test ids, inner first), and why it stays.
const KNOWN: &[(&str, &str, &str)] = &[];

/// Parts drawn over others on purpose: a text in one is not compared with a text outside it.
const LAYERS: [&str; 9] = ["overlay", "picker", "palette", "dialog", "menu", "popover", "-list", "ruler-lens", "gap-label"];

const WIDTHS: [f32; 3] = [720.0, 960.0, 1280.0];
/// How much of a text may be outside before it counts, for rounding.
const SLACK: f32 = 1.5;
/// The same for its height: a line box has empty room above and below its letters.
const SLACK_H: f32 = 3.0;
/// The largest text size at which every main screen must be whole: that of the systems' own sliders.
const LARGE: f32 = 1.5;
/// The kinds of [`faults`] about the height.
const HEIGHTS: [&str; 2] = ["cut below", "far taller than its box"];
/// A height too, to the point: asked at the usual text size only, whatever the Data Font Size.
const TALLER: &str = "taller than its box";

type Rect = (f32, f32, f32, f32);

fn rect(n: &LayoutNode) -> Rect {
    let b = &n.bounds;
    (b.origin.x.0, b.origin.y.0, b.origin.x.0 + b.size.width.0, b.origin.y.0 + b.size.height.0)
}

fn both(a: Rect, b: Rect) -> Rect {
    (a.0.max(b.0), a.1.max(b.1), a.2.min(b.2), a.3.min(b.3))
}

/// What is wrong with the texts on screen: kind, how many points, the text and its place.
fn faults(app: &Headless) -> Vec<(&'static str, f32, String, String)> {
    let nodes = app.screen().layout_nodes();
    let by_id: HashMap<_, _> = nodes.iter().map(|n| (n.id, n)).collect();
    let ids = |n: &LayoutNode| {
        let (mut v, mut c) = (Vec::new(), by_id.get(&n.id).copied());
        while let Some(x) = c {
            v.extend(x.test_id.as_ref().map(|t| t.to_string()));
            c = by_id.get(&x.parent).copied();
        }
        v
    };
    let words = |n: &LayoutNode| n.text.as_ref().map(|t| t.text.text.chars().take(60).collect::<String>().replace('\n', " ")).unwrap_or_default();
    let mut out = Vec::new();
    let mut seen = Vec::new();
    for n in &nodes {
        if n.hidden || words(n).trim().is_empty() {
            continue;
        }
        let me = rect(n);
        let place = ids(n);
        let (mut left, mut scrolls, mut cut_by, mut tall_by) = (me, false, 0.0_f32, 0.0_f32);
        let (mut low, mut tall) = (0.0_f32, 0.0_f32);
        let mut p = by_id.get(&n.parent).copied();
        while let Some(x) = p {
            let b = rect(x);
            // What a scroll view hides can be scrolled to.
            scrolls |= x.scroll.is_some();
            // Heights only: a row half scrolled out of sight is not too tall for its box.
            if !scrolls {
                tall_by = tall_by.max((me.3 - me.1) - (b.3 - b.1));
            }
            if x.clips && !scrolls && me.0 < b.2 && me.3 > b.1 && me.1 < b.3 {
                cut_by = cut_by.max(me.2 - b.2);
                low = low.max(me.3 - b.3).max(b.1 - me.1);
            } else if !scrolls && b.3 - b.1 > 2.0 {
                // Not a rule or an anchor of no height, which only places what hangs from it.
                tall = tall.max((me.3 - me.1) - (b.3 - b.1));
            }
            if x.clips || x.scroll.is_some() {
                left = both(left, b);
            }
            p = by_id.get(&x.parent).copied();
        }
        if left.2 - left.0 < 1.0 || left.3 - left.1 < 1.0 {
            continue;
        }
        let at = place.iter().take(4).cloned().collect::<Vec<_>>().join("<");
        if cut_by > SLACK {
            out.push(("cut", cut_by, words(n), at.clone()));
        }
        if low > SLACK_H {
            out.push((HEIGHTS[0], low, words(n), at.clone()));
        }
        if tall > 2.0 * SLACK_H {
            out.push((HEIGHTS[1], tall, words(n), at.clone()));
        }
        // A Time Gap's label lies on the line between two rows.
        if tall_by > SLACK && !place.iter().any(|t| t.contains("gap-label")) {
            out.push((TALLER, tall_by, words(n), at.clone()));
        }
        if let Some(x) = by_id.get(&n.parent).filter(|x| !x.clips && x.scroll.is_none()) {
            let past = me.2 - rect(x).2;
            if past > SLACK {
                out.push(("past its box", past, words(n), at.clone()));
            }
        }
        let layer = place.iter().find(|t| LAYERS.iter().any(|l| t.contains(l))).cloned();
        seen.push((n, left, at, layer));
    }
    for (i, (a, ra, pa, la)) in seen.iter().enumerate() {
        for (b, rb, pb, lb) in &seen[i + 1..] {
            let c = both(*ra, *rb);
            if la == lb && c.2 - c.0 > 2.0 && c.3 - c.1 > 4.0 {
                out.push(("over", c.2 - c.0, format!("{} / {}", words(a), words(b)), format!("{pa} / {pb}")));
            }
        }
    }
    out
}

struct Walk {
    app: Headless,
    width: f32,
    /// By kind and place: the worst case.
    found: BTreeMap<(&'static str, String), String>,
}

impl Walk {
    fn settle(&mut self, ms: u64) {
        self.app.wait(Duration::from_millis(ms)).unwrap();
    }

    fn shows(&self, id: &str) -> bool {
        self.app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
    }

    fn press(&mut self, id: &str) {
        self.app.press(&format!("id:{id}")).unwrap_or_else(|e| panic!("{id} at {}: {e}", self.width));
        self.settle(300);
    }

    fn look(&mut self, screen: &str) {
        for (kind, n, text, place) in faults(&self.app) {
            self.found.entry((kind, place)).or_insert_with(|| format!("{screen} at {}: “{text}” by {n:.0}", self.width));
        }
    }

    fn resize(&mut self, width: f32) {
        self.width = width;
        self.app.set_viewport(Size { width: Points(width), height: Points(860.0) }).unwrap();
        self.settle(400);
    }
}

#[test]
fn texts_fit_on_the_main_screens_at_every_width() {
    whole_at_the_usual_size(None);
}

#[test]
fn texts_fit_with_a_large_data_font() {
    whole_at_the_usual_size(Some(24));
}

fn whole_at_the_usual_size(data_font_size: Option<u32>) {
    let mut found = walk(1.0, &WIDTHS, data_font_size);
    found.retain(|(kind, _), _| !HEIGHTS.contains(kind));
    let known = |kind: &str, place: &str| KNOWN.iter().position(|(k, p, _)| *k == kind && place.contains(p));
    let new: Vec<String> = found.iter().filter(|((k, p), _)| known(k, p).is_none()).map(|((k, p), said)| format!("{k} [{p}] {said}")).collect();
    assert!(new.is_empty(), "{} texts do not fit; let the name shrink (`flex_shrink(1.0).min_w(px(0.0)).truncate()`) or wrap:\n{}", new.len(), new.join("\n"));
    let gone: Vec<_> = KNOWN.iter().filter(|(k, p, _)| !found.keys().any(|(kind, place)| kind == k && place.contains(p))).collect();
    assert!(gone.is_empty(), "fixed: take these out of KNOWN: {gone:?}");
}

#[test]
fn texts_fit_at_the_largest_text_size() {
    let found = walk(LARGE, &[1280.0, 1600.0], None);
    let new: Vec<String> = found.iter().filter(|((k, _), _)| *k != TALLER).map(|((k, p), said)| format!("{k} [{p}] {said}")).collect();
    assert!(new.is_empty(), "{} texts do not fit at {LARGE}; a height that holds text goes through `size::text_h`:\n{}", new.len(), new.join("\n"));
}

#[test]
fn no_text_is_cut_in_height_at_twice_the_size() {
    let found = walk(2.0, &[1600.0], None);
    let new: Vec<String> = found.iter().filter(|((k, _), _)| HEIGHTS.contains(k)).map(|((k, p), said)| format!("{k} [{p}] {said}")).collect();
    assert!(new.is_empty(), "{} texts are cut at 2.0; a height that holds text goes through `size::text_h`:\n{}", new.len(), new.join("\n"));
}

/// The main screens at each of `widths` with the system's text size `scale` and the Data Font Size: what does not fit.
fn walk(scale: f32, widths: &[f32], data_font_size: Option<u32>) -> BTreeMap<(&'static str, String), String> {
    let _serial = crate::serial();
    let name = data_font_size.unwrap_or(12);
    let root = std::env::temp_dir().join(format!("log_nsh_text_fits_{}_{scale}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    // A long name, and lines with a Time Gap, a stack trace and a long MODULE.
    let log = root.join("payments-gateway-production-eu-west-1-2026-12-08.log");
    let mut text = String::new();
    for i in 0..40 {
        text += &format!("2026-12-08 10:{:02}:01.000 {} com.example.payments.gateway.Checkout request {i} took {} ms\n", i, ["INFO", "WARN", "ERROR"][i % 3], i * 37);
    }
    std::fs::write(&log, text).unwrap();
    if let Some(size) = data_font_size {
        std::fs::write(root.join("cfg/settings.tsv"), format!("dataFontSize\t{size}\n")).unwrap();
    }
    // SAFETY: set before the engine starts, behind `serial`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(Some(log));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, font_scale: scale, ..Environment::default() };
    config.viewport = Size { width: Points(1280.0), height: Points(860.0) };
    config.environment.window = config.viewport;
    let mut s = Walk { app: Headless::start(config).unwrap(), width: 1280.0, found: BTreeMap::new() };
    s.settle(1500);
    s.app.type_text("id:search", "took").unwrap();
    s.press("cell-level-1");
    // A Bookmark, so that its card and lines are looked at.
    s.press("gutter-2");
    s.app.press_key("b").unwrap();
    s.settle(300);
    s.press("bottom-view");

    for &width in widths {
        s.resize(width);
        // The Bottom View on its Bookmarks tab: without it the tabs below are not there to look at.
        s.app.press_key("mod+shift+b").unwrap();
        s.settle(300);
        assert!(s.shows("bm-1-line-2"), "no Bookmark line to look at, at {width}");
        s.look("bookmarks");
        for tab in ["bv-tab-insp", "bv-tab-bm", "bv-tab-fp", "bv-tab-term", "bv-tab-pat"] {
            if s.shows(tab) {
                s.press(tab);
                s.look(tab);
            }
        }
        if s.shows("dock-right") {
            s.press("dock-right");
        }
        for tab in ["panel-highlights", "panel-columns", "panel-scope", "panel-filter"] {
            if s.shows(tab) {
                s.press(tab);
                s.look(tab);
            }
        }
        for dock in ["dock-devices", "dock-commands", "dock-spaces"] {
            s.press(dock);
            s.look(dock);
        }
        s.press("settings");
        for page in ["look", "log", "files", "devices", "agents", "keys", "formats", "plugins"] {
            let id = format!("set-page-{page}");
            assert!(s.shows(&id), "no page {page}");
            s.press(&id);
            s.look(&id);
        }
        s.press("close-tab-page-settings");
        s.app.press_key("mod+o").unwrap();
        s.settle(400);
        s.look("picker");
        s.app.press_key("escape").unwrap();
        s.settle(300);
    }

    let _ = std::fs::remove_dir_all(&root);
    s.found
}
