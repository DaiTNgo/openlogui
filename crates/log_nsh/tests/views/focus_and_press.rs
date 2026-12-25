//! What the keyboard focus and a press look like (ticket ui-behaviors/04): a ring in `primary`, and a stronger hover
//! ground. Looked at in the Widget Book, where every control of `kit/` stands.

use log_core::color_math::contrast_ratio;
use log_nsh::kit::themes::Catalog;
use nsh_core::color::Rgba;
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, InputModality, Os};
use nsh_core::prelude::AdaptiveColor;
use nsh_core::tailwind::state::{FOCUSED, HOVERED, PRESSED};
use nsh_core::{EventKind, EventPayload, MountBatch, MountItem, NodeId, Outline};
use nsh_engine::{Engine, EngineConfig};
use nsh_testing::{Headless, Screen};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn book() -> EngineConfig {
    on_a_mac(Root::of::<log_nsh::kit::WidgetBook>())
}

fn on_a_mac(root: Root) -> EngineConfig {
    let mut config = EngineConfig::new(root);
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1200.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    config
}

/// `0xRRGGBBAA` of a color in one appearance.
fn rgba(c: AdaptiveColor, dark: bool) -> u32 {
    u32::from(Rgba::from(if dark { c.dark } else { c.light }))
}

// ---- the color ----------------------------------------------------------------------------------------------

/// WCAG 1.4.11 and 2.4.13: 3:1 against every ground a control stands on, in each built-in Theme and variant.
#[test]
fn the_focus_color_is_seen_on_every_ground() {
    let mut low = Vec::new();
    let mut seen = 0;
    for family in Catalog::load(None).families() {
        for v in family.light.iter().chain(&family.dark) {
            let color = |name: &str| rgba(v.tokens().color(name).unwrap_or_else(|| panic!("{}: no {name}", v.name)), v.dark) >> 8;
            for ground in ["background", "sidebar", "muted", "primary-row", "primary-soft", "selected"] {
                seen += 1;
                let ratio = contrast_ratio(color("primary"), color(ground));
                if ratio < 3.0 {
                    low.push(format!("{} on {ground}: {ratio:.2}", v.name));
                }
            }
        }
    }
    assert!(seen >= 6 * 7, "the themes were not read: {seen}");
    assert!(low.is_empty(), "{low:?}");
}

// ---- only the kit's look ------------------------------------------------------------------------------------

/// What stands in the brackets that open at the start of `rest`.
fn in_brackets(rest: &str) -> &str {
    let mut depth = 0;
    for (i, c) in rest.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return &rest[1..i];
                }
            }
            _ => {}
        }
    }
    rest
}

/// The `focus_visible` styles of `code` that change the ground, as a typed style or as a class.
fn focus_grounds(code: &str) -> usize {
    let call = ".focus_visible";
    code.match_indices(call).filter(|(at, _)| in_brackets(&code[at + call.len()..]).contains(".bg(")).count() + code.matches("focus-visible:bg-").count()
}

#[test]
fn no_focus_is_drawn_as_a_ground() {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    assert_eq!(focus_grounds("v.focus_visible(|s| s.bg(theme().accent)).bg(c)"), 1);
    assert_eq!(focus_grounds("v.focus_visible(focus_ring).bg(c)"), 0);
    assert_eq!(focus_grounds(r#"v.class("focus-visible:bg-accent")"#), 1);
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    walk(&src, &mut files);
    assert!(files.len() > 100, "the sources were not read: {}", files.len());
    let book = src.join("kit/book");
    let hits: Vec<_> = files.iter().filter(|p| !p.starts_with(&book)).filter(|p| focus_grounds(&std::fs::read_to_string(p).unwrap()) > 0).collect();
    assert!(hits.is_empty(), "use `.focus_visible(crate::kit::focus_ring)`: {hits:?}");
}

// ---- a press ------------------------------------------------------------------------------------------------

/// Holds the states of the control `id`, as a platform reports them, and gives the ground it has then.
fn ground_in(app: &mut Headless, id: &str, states: u16) -> Option<u32> {
    let sel = format!("id:{id}");
    let node = app.screen().id(&sel).unwrap();
    app.engine().control().set_states(node, states);
    app.wait(Duration::from_millis(50)).unwrap();
    app.screen().view_style(&sel).unwrap().expect("the control shows").background_color
}

#[test]
fn a_press_changes_the_ground_and_a_disabled_control_keeps_it() {
    let _serial = crate::serial();
    let mut app = Headless::start(book()).unwrap();
    app.wait(Duration::from_millis(300)).unwrap();
    for (group, pressed, still) in [
        // An icon button, action buttons, a filled one; then those that are off.
        ("buttons", &["i1", "s4", "l1", "bp-a"][..], &["o1", "o2", "o3", "o6"][..]),
        // A row, the chosen one, one of two lines; then one that is off, one not pressed itself, one only shown.
        ("rows", &["r-row-1", "r-row-0", "r-two"][..], &["r-off", "r-pass", "r-inert"][..]),
    ] {
        app.press(&format!("id:book-nav-{group}")).unwrap();
        app.wait(Duration::from_millis(50)).unwrap();
        for id in pressed {
            let rest = ground_in(&mut app, id, 0);
            let hover = ground_in(&mut app, id, HOVERED);
            let held = ground_in(&mut app, id, HOVERED | PRESSED);
            assert!(held.is_some() && held != rest && held != hover, "{id}: {rest:08x?}, under the pointer {hover:08x?}, pressed {held:08x?}");
            assert_eq!(ground_in(&mut app, id, 0), rest, "{id} is let go");
        }
        for id in still {
            let rest = ground_in(&mut app, id, HOVERED);
            assert_eq!(ground_in(&mut app, id, HOVERED | PRESSED), rest, "{id} is not pressed");
            ground_in(&mut app, id, 0);
        }
    }
}

// ---- the ring -----------------------------------------------------------------------------------------------

/// An app on an engine whose batches are read here: `Screen` does not say the outlines.
struct Rings {
    engine: Engine,
    /// The next batch, waited for this long.
    next: Box<dyn Fn(Duration) -> Option<MountBatch>>,
    screen: Screen,
    outlines: HashMap<NodeId, Outline>,
}

impl Rings {
    fn start(config: EngineConfig) -> Self {
        let (engine, batches) = nsh_testing::start(config).unwrap();
        let mut me = Rings { engine, next: Box::new(move |wait| batches.recv_timeout(wait).ok()), screen: Screen::default(), outlines: HashMap::new() };
        me.settle(500);
        me
    }

    fn settle(&mut self, ms: u64) {
        let end = Instant::now() + Duration::from_millis(ms);
        while let Some(batch) = (self.next)(end.saturating_duration_since(Instant::now())) {
            for item in &batch.items {
                if let MountItem::ViewStyle { id, style } = item {
                    self.outlines.insert(*id, style.outline);
                }
            }
            self.screen.apply(&batch);
        }
    }

    fn node(&self, id: &str) -> NodeId {
        self.screen.id(&format!("id:{id}")).unwrap()
    }

    /// The width, the offset and the color of the outline drawn on `id`; None: none.
    fn ring(&self, id: &str) -> Option<(f32, f32, u32)> {
        self.outlines.get(&self.node(id)).filter(|o| o.width.0 > 0.0).map(|o| (o.width.0, o.offset.0, o.color.0))
    }

    /// The control that has the focus and the press of `id`: itself, or the view around it (`nsh_base::Tab` has no
    /// test id, so a tab of the tab bar is named by the box inside).
    fn control(&self, id: &str, outer: bool) -> NodeId {
        let node = self.node(id);
        if outer { self.screen.layout_nodes().iter().find(|n| n.id == node).expect("it is laid out").parent } else { node }
    }

    fn press(&mut self, id: &str) {
        self.engine.control().dispatch_event(self.node(id), EventKind::Press, EventPayload::None);
        self.settle(300);
    }

    fn ground(&self, id: &str) -> Option<u32> {
        self.screen.view_style(&format!("id:{id}")).unwrap().expect("it shows").background_color
    }

    /// `id` with the keyboard focus has the ring inside its edge, a press changes its ground, and nothing moves.
    fn looks(&mut self, id: &str, outer: bool, primary: u32) {
        let node = self.control(id, outer);
        let (at, rest) = (self.at(id), self.ground(id));
        assert_eq!(self.ring(id), None, "{id} has no focus yet");
        self.engine.control().set_input_modality(InputModality::Keyboard);
        self.engine.control().set_states(node, FOCUSED);
        self.settle(100);
        assert_eq!(self.ring(id), Some((2.0, -2.0, primary)), "{id}");
        assert_eq!((self.at(id), self.ground(id)), (at, rest), "{id}: the focus moves nothing and leaves the ground");
        self.engine.control().set_states(node, HOVERED);
        self.settle(100);
        let hover = self.ground(id);
        self.engine.control().set_states(node, HOVERED | PRESSED);
        self.settle(100);
        let held = self.ground(id);
        assert!(held.is_some() && held != rest && held != hover, "{id}: {rest:08x?}, under the pointer {hover:08x?}, pressed {held:08x?}");
        assert_eq!(self.at(id), at, "{id}: the press moved it");
        self.engine.control().set_states(node, 0);
        self.settle(100);
        assert_eq!((self.ring(id), self.ground(id)), (None, rest), "{id} is let go");
    }

    fn at(&self, id: &str) -> [f32; 4] {
        let b = self.screen.layout(&format!("id:{id}")).unwrap().expect("it is laid out").bounds;
        [b.origin.x.0, b.origin.y.0, b.size.width.0, b.size.height.0]
    }
}

#[test]
fn the_keyboard_focus_is_a_ring_and_moves_nothing() {
    let _serial = crate::serial();
    let mut app = Rings::start(book());
    let catalog = Catalog::load(None);
    let light = catalog.families()[0].pick(false).tokens();
    let (primary, page) = (rgba(light.color("primary").unwrap(), false), rgba(light.color("background").unwrap(), false));
    for (group, cases) in [
        // 1 pt outside the button: the box of an edged one has 1 pt more around the part with the focus.
        ("buttons", &[("i1", 1.0, primary), ("s4", 2.0, primary), ("bp-a", 2.0, primary)][..]),
        // In the clipped box of a filled split button, in the color of its label.
        ("button-parts", &[("n10", -3.0, page), ("n8", -3.0, primary)][..]),
        ("rows", &[("r-row-0", -2.0, primary), ("r-row-1", -2.0, primary)][..]),
    ] {
        app.engine.control().dispatch_event(app.node(&format!("book-nav-{group}")), EventKind::Press, EventPayload::None);
        app.settle(200);
        for &(id, offset, color) in cases {
            let before: Vec<_> = cases.iter().map(|c| app.at(c.0)).collect();
            assert_eq!(app.ring(id), None, "{id} has no focus yet");
            let (control, node) = (app.engine.control(), app.node(id));
            // A press gives the focus without the ring; the keyboard shows it.
            control.set_input_modality(InputModality::Pointer);
            control.set_states(node, FOCUSED);
            app.settle(100);
            assert_eq!(app.ring(id), None, "{id} has the focus from a press");
            control.set_states(node, 0);
            control.set_input_modality(InputModality::Keyboard);
            control.set_states(node, FOCUSED);
            app.settle(100);
            assert_eq!(app.ring(id), Some((2.0, offset, color)), "{id}");
            assert_eq!(cases.iter().map(|c| app.at(c.0)).collect::<Vec<_>>(), before, "{id}: the focus moved something");
            control.set_states(node, 0);
            app.settle(100);
            assert_eq!(app.ring(id), None, "{id} lost the focus");
        }
    }
}

#[test]
fn tabs_and_the_rows_of_the_keymap_page_have_both_looks() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_focus_and_press_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    let log = root.join("api.log");
    std::fs::write(&log, "2026-12-08 10:00:01.000 INFO api starting\n").unwrap();
    // SAFETY: set before the engine starts, under `serial()`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(Some(log));
    let mut app = Rings::start(on_a_mac(Root::of::<log_nsh::App>()));
    app.settle(1500);
    let primary = rgba(Catalog::load(None).families()[0].pick(false).tokens().color("primary").unwrap(), false);

    if app.screen.count("id:bv-tab-insp").unwrap() == 0 {
        app.press("bottom-view");
    }
    // The tab bar's, then the Bottom View's: the open group's tab, and a folded group.
    app.looks("tab-1", true, primary);
    for id in ["focus-tab-1", "bv-tab-insp"] {
        app.looks(id, false, primary);
    }

    app.press("settings");
    app.looks("tab-page-settings", true, primary);
    app.looks("tab-1", true, primary);
    app.press("set-page-keys");
    app.looks("key-app.settings", false, primary);
    // Waiting for its Shortcut, it has the chosen ground: the press lies over that.
    app.press("key-app.settings");
    app.looks("key-app.settings", false, primary);
    let _ = std::fs::remove_dir_all(&root);
}
