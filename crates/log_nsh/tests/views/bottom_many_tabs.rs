//! The Bottom View with very many tabs (headless, `nsh-testing`; tickets bottom-view-many-tabs/01–04): a group left
//! folds to its name, the open one scrolls its tabs in its box with its buttons whole, the open tab comes into sight,
//! "All tabs" lists what does not fit, a double click presses nothing that slid under the pointer, and the Bookmarks
//! lists no longer pile up.

use nsh_core::element::Root;
use nsh_core::geometry::{Point, Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::{DragOptions, Headless};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn settle(app: &mut Headless) {
    app.wait(Duration::from_millis(200)).unwrap();
}

fn press(app: &mut Headless, id: &str) {
    app.press(&format!("id:{id}")).unwrap();
    // A group opened: past the time its double click is waited for.
    app.wait(Duration::from_millis(if id.starts_with("bv-tab") { 600 } else { 200 })).unwrap();
}

fn labels(app: &Headless) -> Vec<String> {
    app.menu().unwrap_or_default().into_iter().map(|e| e.label).collect()
}

/// Left and right edge of `id` in the window.
fn edges(app: &Headless, id: &str) -> (f32, f32) {
    let b = app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} not laid out")).bounds;
    (b.origin.x.0, b.origin.x.0 + b.size.width.0)
}

/// `id` is wholly between the edges of `of`.
fn whole_in(app: &Headless, id: &str, of: &str) {
    let ((l, r), (from, to)) = (edges(app, id), edges(app, of));
    assert!(r - l > 4.0 && l >= from - 0.5 && r <= to + 0.5, "{id} ({l}..{r}) is not whole in {of} ({from}..{to})");
}

/// The boxes `ids` follow one another in the row, none over the next, none squashed.
fn in_line(app: &Headless, ids: &[&str]) {
    let mut end = f32::MIN;
    for id in ids {
        let (l, r) = edges(app, id);
        assert!(l >= end - 0.5 && r - l > 20.0, "{id} ({l}..{r}) starts before {end}, or is squashed");
        end = r;
    }
}

/// The app on a small log, `tabs` as its `bottom_tabs.tsv`, the Bottom View shown.
fn start(name: &str, tabs: &str, wide: f32) -> (Headless, PathBuf) {
    let root = std::env::temp_dir().join(format!("log_nsh_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let cfg = root.join("cfg");
    std::fs::create_dir_all(&cfg).unwrap();
    if !tabs.is_empty() {
        std::fs::write(cfg.join("bottom_tabs.tsv"), tabs).unwrap();
    }
    let log = root.join("api.log");
    std::fs::write(&log, (1..=6).map(|i| format!("2026-12-08 10:00:{i:02}.000 INFO api step {i}\n")).collect::<String>()).unwrap();
    // SAFETY: set before the engine starts; `serial()` keeps other tests out.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", &cfg) };
    (open(&log, wide), root)
}

fn open(log: &Path, wide: f32) -> Headless {
    log_nsh::set_open_path(Some(log.to_path_buf()));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(wide), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    app.wait(Duration::from_millis(1500)).unwrap();
    press(&mut app, "bottom-view");
    app
}

const MANY: &str = "lists\t8 9 10 11 12 13 14 15 16 17 18 19 20\nlist\t20\nname\t9\tCheckout errors\n";
const BOXES: [&str; 4] = ["bv-group-fp", "bv-group-bm", "bv-group-pat", "bv-group-insp"];

#[test]
fn a_group_left_folds_and_the_open_one_scrolls_in_its_box() {
    let _serial = crate::serial();
    let (mut app, root) = start("many_tabs", MANY, 1300.0);

    // The Focus Tab open: Bookmarks is its name only, and everything is whole.
    in_line(&app, &BOXES);
    for id in BOXES.iter().chain(&["focus-tab-1", "new-focus-tab", "fp-place", "bv-tab-bm"]) {
        whole_in(&app, id, "bv-row-0");
    }
    assert!(!shows(&app, "fp-bookmarks-20") && !shows(&app, "bv-all-bm") && !shows(&app, "bv-all-fp"), "folded; two tabs at most need no list");
    assert!(app.screen().count("label:Bookmarks: 13 lists, Bookmarks 20 open").unwrap() > 0, "the tab says the rest");
    // Its right click: the places, no Rename.
    app.right_click("id:bv-tab-bm").unwrap();
    settle(&mut app);
    assert_eq!(labels(&app), vec!["Split Left", "Split Right", "Open in new window"]);
    app.close_menu().unwrap();

    // Opened: on the list that was open last, whole though it is the last of 13; its buttons and the other groups too.
    press(&mut app, "bv-tab-bm");
    in_line(&app, &BOXES);
    for id in BOXES.iter().chain(&["bv-all-bm", "new-bookmarks", "bm-place", "bv-tab-fp"]) {
        whole_in(&app, id, "bv-row-0");
    }
    whole_in(&app, "fp-bookmarks-20", "bv-strip-bm");
    assert!(edges(&app, "fp-bookmarks-20").1 <= edges(&app, "bv-all-bm").0 + 0.5, "no button over a tab");

    // Another tab of the group, in sight: nothing moves.
    let before = (edges(&app, "fp-bookmarks-19"), edges(&app, "bv-group-insp"));
    press(&mut app, "fp-bookmarks-19");
    assert_eq!((edges(&app, "fp-bookmarks-19"), edges(&app, "bv-group-insp")), before, "switching inside a group moves nothing");

    // "All tabs": every list in order with its count here, the open one ticked; a pick far away comes into sight.
    press(&mut app, "bv-all-bm");
    let menu = app.menu().unwrap();
    assert_eq!(menu.len(), 13);
    assert_eq!((menu[0].label.as_str(), menu[1].label.as_str()), ("Bookmarks 8   0", "Checkout errors   0"));
    assert_eq!(menu.iter().filter(|e| e.checked == Some(true)).map(|e| e.label.as_str()).collect::<Vec<_>>(), ["Bookmarks 19   0"]);
    app.choose_menu_item("Checkout errors   0").unwrap();
    settle(&mut app);
    whole_in(&app, "fp-bookmarks-9", "bv-strip-bm");

    // A mouse wheel turned down scrolls the tabs sideways, and that stays.
    let x = edges(&app, "fp-bookmarks-9").0;
    app.wheel("id:bv-strip-bm", Point { x: Points(0.0), y: Points(90.0) }).unwrap();
    settle(&mut app);
    let scrolled = edges(&app, "fp-bookmarks-9").0;
    assert!(scrolled < x - 40.0, "scrolled: {x} → {scrolled}");
    assert!((x - scrolled - 90.0).abs() < 1.0, "as far as the wheel, no further: {x} → {scrolled}");
    app.wait(Duration::from_millis(600)).unwrap();
    assert_eq!(edges(&app, "fp-bookmarks-9").0, scrolled, "a hand scroll stays");
    // Turned far past the end: the last tab is at the edge, nothing after it.
    app.wheel("id:bv-strip-bm", Point { x: Points(0.0), y: Points(5000.0) }).unwrap();
    settle(&mut app);
    let ends = |app: &Headless, id: &str| (edges(app, id).1 - edges(app, "bv-strip-bm").1).abs() < 1.0;
    assert!(ends(&app, "fp-bookmarks-20"), "{:?} in {:?}", edges(&app, "fp-bookmarks-20"), edges(&app, "bv-strip-bm"));

    // List 9 has a name of its own, so + makes a list, and it is whole.
    press(&mut app, "new-bookmarks");
    whole_in(&app, "fp-bookmarks-21", "bv-strip-bm");

    // Left again: folded, and the Focus Tab is back whole.
    press(&mut app, "bv-tab-fp");
    assert!(!shows(&app, "fp-bookmarks-21") && shows(&app, "bv-tab-bm"));
    whole_in(&app, "focus-tab-1", "bv-row-0");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn closed_tabs_leave_no_gap() {
    let _serial = crate::serial();
    let (mut app, root) = start("no_gap", MANY, 1300.0);
    press(&mut app, "bv-tab-bm");
    // From the last tab on, the pointer at rest: the one before slides to its place and shows its ×.
    app.hover("id:fp-bookmarks-20").unwrap();
    settle(&mut app);
    let at = edges(&app, "bm-list-20-close");
    for n in (13..=20).rev() {
        let close = format!("bm-list-{n}-close");
        assert!(shows(&app, &close), "{close} shows with the pointer at rest");
        assert!((edges(&app, &close).0 - at.0).abs() < 6.0, "{close} is where the last × was: {:?} for {at:?}", edges(&app, &close));
        press(&mut app, &close);
        let (tab, strip) = (edges(&app, &format!("fp-bookmarks-{}", n - 1)), edges(&app, "bv-strip-bm"));
        assert!((tab.1 - strip.1).abs() < 1.0, "{n} closed, nothing empty after the last tab: {tab:?} in {strip:?}");
    }
    // Down to two: all fit, the box is as wide as its tabs, and the "All tabs" button goes.
    for n in (10..=12).rev() {
        app.hover(&format!("id:fp-bookmarks-{n}")).unwrap();
        settle(&mut app);
        press(&mut app, &format!("bm-list-{n}-close"));
    }
    let (first, last, strip) = (edges(&app, "fp-bookmarks-8"), edges(&app, "fp-bookmarks-9"), edges(&app, "bv-strip-bm"));
    assert!((first.0 - strip.0).abs() < 1.0 && (last.1 - strip.1).abs() < 1.0, "{first:?} {last:?} in {strip:?}");
    assert!(!shows(&app, "bv-all-bm"));

    // Another tab closed than the open one, that one out of sight: the tabs stay as scrolled by hand.
    let _ = std::fs::remove_dir_all(&root);
    drop(app);
    let (mut app, root) = start("no_jump", MANY, 1300.0);
    press(&mut app, "bv-tab-bm");
    app.wheel("id:bv-strip-bm", Point { x: Points(0.0), y: Points(-5000.0) }).unwrap();
    settle(&mut app);
    let first = edges(&app, "fp-bookmarks-8");
    app.hover("id:fp-bookmarks-9").unwrap();
    settle(&mut app);
    press(&mut app, "bm-list-9-close");
    assert_eq!(edges(&app, "fp-bookmarks-8"), first, "no jump to the open tab");
    assert!(shows(&app, "bm-list-10-close"), "the next one slid under the pointer");
    let _ = std::fs::remove_dir_all(&root);
}

/// The list whose tab is at `x` across the window, among those from 8 to 20.
fn list_at(app: &Headless, x: f32) -> u32 {
    let here = |n: &u32| shows(app, &format!("fp-bookmarks-{n}")) && { let (l, r) = edges(app, &format!("fp-bookmarks-{n}")); l <= x && x < r };
    (8..=20).find(here).unwrap_or_else(|| panic!("no tab at {x}"))
}

/// Closes list `n`, the pointer at rest on its ×: the tab under the pointer then shows its own, no other does.
fn close_and_look(app: &mut Headless, n: u32) {
    app.hover(&format!("id:fp-bookmarks-{n}")).unwrap();
    settle(app);
    let (l, r) = edges(app, &format!("fp-bookmarks-{n}"));
    press(app, &format!("bm-list-{n}-close"));
    let under = list_at(app, (l + r) / 2.0);
    let with_x: Vec<u32> = (8..=20).filter(|n| shows(app, &format!("bm-list-{n}-close"))).collect();
    assert_eq!(with_x, [under], "{n} closed: × on the tab under the pointer");
}

#[test]
fn the_close_box_is_on_the_tab_under_the_pointer() {
    let _serial = crate::serial();
    let (mut app, root) = start("x_under", MANY, 1300.0);
    // The open list has a Bookmark: closed, the list that takes it opens, far away.
    press(&mut app, "bv-tab-bm");
    app.press("id:gutter-1").unwrap();
    app.press_key("b").unwrap();
    settle(&mut app);
    close_and_look(&mut app, 20);
    whole_in(&app, "fp-bookmarks-8", "bv-strip-bm");
    // Near the end, not at it: the tabs slide by a part of a tab.
    app.wheel("id:bv-strip-bm", Point { x: Points(0.0), y: Points(5000.0) }).unwrap();
    settle(&mut app);
    app.wheel("id:bv-strip-bm", Point { x: Points(0.0), y: Points(-50.0) }).unwrap();
    settle(&mut app);
    close_and_look(&mut app, 18);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_strip_moves_only_to_show_a_tab_asked_for() {
    let _serial = crate::serial();
    let (mut app, root) = start("strip_moves", MANY, 1500.0);
    let to_start = |app: &mut Headless| {
        app.wheel("id:bv-strip-bm", Point { x: Points(0.0), y: Points(-5000.0) }).unwrap();
        settle(app);
        assert!((edges(app, "fp-bookmarks-8").0 - edges(app, "bv-strip-bm").0).abs() < 1.0);
    };
    app.right_click("id:bv-tab-insp").unwrap();
    settle(&mut app);
    app.choose_menu_item("Split Right").unwrap();
    settle(&mut app);
    press(&mut app, "bv-tab-bm");

    // The open list, scrolled away, picked again: back in sight.
    to_start(&mut app);
    press(&mut app, "bv-all-bm");
    app.choose_menu_item("Bookmarks 20   0").unwrap();
    settle(&mut app);
    whole_in(&app, "fp-bookmarks-20", "bv-strip-bm");

    // Work in the other column: this one's buttons go, its strip gets wider, and the tabs stay as scrolled.
    to_start(&mut app);
    let (first, strip) = (edges(&app, "fp-bookmarks-8").0, edges(&app, "bv-strip-bm"));
    press(&mut app, "bv-tab-insp");
    assert!(edges(&app, "bv-strip-bm").1 > strip.1 + 20.0, "the strip got wider");
    assert_eq!(edges(&app, "fp-bookmarks-8").0, first, "no jump to the open tab");
    // Scrolled to the end and back at work here, the buttons take their room: the open tab stays whole.
    app.wheel("id:bv-strip-bm", Point { x: Points(0.0), y: Points(5000.0) }).unwrap();
    settle(&mut app);
    press(&mut app, "fp-bookmarks-20");
    whole_in(&app, "fp-bookmarks-20", "bv-strip-bm");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_double_click_on_a_cut_tab_does_not_close_it() {
    let _serial = crate::serial();
    let (mut app, root) = start("cut_tab", MANY, 1300.0);
    press(&mut app, "bv-tab-bm");
    // One tab wholly in sight takes both clicks; a cut one slides, so its second click presses nothing.
    app.press("id:fp-bookmarks-19").unwrap();
    app.wait(Duration::from_millis(60)).unwrap();
    assert!(!shows(&app, "bv-shield"));
    app.wheel("id:bv-strip-bm", Point { x: Points(0.0), y: Points(-80.0) }).unwrap();
    settle(&mut app);
    let (tab, strip) = (edges(&app, "fp-bookmarks-20"), edges(&app, "bv-strip-bm"));
    assert!(tab.0 < strip.1 - 8.0 && tab.1 > strip.1 + 1.0, "cut at the right: {tab:?} in {strip:?}");
    app.press_at("id:fp-bookmarks-20", Point { x: Points(6.0), y: Points(10.0) }).unwrap();
    app.wait(Duration::from_millis(60)).unwrap();
    assert!(shows(&app, "bv-shield"), "a bare spot takes the second click");
    app.wait(Duration::from_millis(600)).unwrap();
    whole_in(&app, "fp-bookmarks-20", "bv-strip-bm");
    assert!(!shows(&app, "bv-shield"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_double_click_on_a_folded_group_presses_nothing_more() {
    let _serial = crate::serial();
    let (mut app, root) = start("double_click", MANY, 1300.0);
    app.press("id:bv-tab-bm").unwrap();
    app.wait(Duration::from_millis(60)).unwrap();
    assert!(shows(&app, "bv-shield"), "a bare spot under the pointer");
    whole_in(&app, "bv-shield", "bv-tabs-0");
    app.press("id:bv-shield").unwrap();
    app.wait(Duration::from_millis(600)).unwrap();
    assert!(!shows(&app, "bv-shield") && shows(&app, "fp-bookmarks-20") && !shows(&app, "fp-bookmarks-20-rename"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn columns_fold_apart_and_a_narrow_one_scrolls_its_row() {
    let _serial = crate::serial();
    let (mut app, root) = start("fold_columns", MANY, 1500.0);
    // [Focus, Bookmarks, Patterns] [Inspector]
    app.right_click("id:bv-tab-insp").unwrap();
    settle(&mut app);
    app.choose_menu_item("Split Right").unwrap();
    settle(&mut app);
    press(&mut app, "bv-tab-bm");
    press(&mut app, "bv-tab-insp");
    assert!(shows(&app, "fp-bookmarks-20"), "opening in another column folds nothing here");

    // The first column at its least: nothing over anything, the open tab whole, the rest reached by a scroll.
    app.drag("id:col-splitter-0", Point { x: Points(-3000.0), y: Points(0.0) }, DragOptions::default()).unwrap();
    settle(&mut app);
    press(&mut app, "fp-bookmarks-20");
    in_line(&app, &["bv-group-fp", "bv-group-bm", "bv-group-pat"]);
    whole_in(&app, "fp-bookmarks-20", "bv-row-0");
    let row = edges(&app, "bv-row-0");
    let all = edges(&app, "bv-group-fp").0..edges(&app, "bv-group-pat").1;
    assert!(all.end - all.start > row.1 - row.0, "the row is wider than its column: {all:?} in {row:?}");
    // The far group, once scrolled to.
    app.scroll("id:bv-row-0", Points(all.end - all.start - (row.1 - row.0))).unwrap();
    settle(&mut app);
    whole_in(&app, "bv-group-pat", "bv-row-0");
    // Dragged in the scrolled row, a group lands where the boxes slid to.
    let from = edges(&app, "bv-tab-pat");
    let to = edges(&app, "bv-group-bm").0.max(row.0) + 12.0;
    let mut hold = DragOptions::default();
    hold.hold = Some(Duration::from_millis(250));
    app.drag_and_hold("id:bv-tab-pat", Point { x: Points(to - (from.0 + from.1) / 2.0), y: Points(0.0) }, hold).unwrap();
    settle(&mut app);
    assert!(edges(&app, "bv-group-pat").0 < edges(&app, "bv-group-bm").0, "the boxes slid while held");
    app.drop_held().unwrap();
    settle(&mut app);
    in_line(&app, &["bv-group-fp", "bv-group-pat", "bv-group-bm"]);
    press(&mut app, "bv-tab-pat");
    assert!(shows(&app, "bv-tab-bm") && !shows(&app, "fp-bookmarks-20"));
    whole_in(&app, "bv-tab-pat", "bv-row-0");
    let _ = std::fs::remove_dir_all(&root);
}

fn kept(root: &Path) -> String {
    log_core::files::config_file::flush();
    std::fs::read_to_string(root.join("cfg/bottom_tabs.tsv")).unwrap_or_default()
}

/// Item `label` of the right-click menu of tab `id`.
fn pick(app: &mut Headless, id: &str, label: &str) {
    app.right_click(&format!("id:{id}")).unwrap();
    settle(app);
    app.choose_menu_item(label).unwrap();
    settle(app);
}

#[test]
fn unused_lists_do_not_pile_up() {
    let _serial = crate::serial();
    let (mut app, root) = start("unused_lists", "", 1300.0);
    press(&mut app, "bv-tab-bm");
    for _ in 0..5 {
        press(&mut app, "new-bookmarks");
    }
    assert!(kept(&root).starts_with("lists\t1\n") || kept(&root).is_empty(), "+ on an unused list makes no other: {}", kept(&root));

    // List 1 gets a Bookmark, 2 a name, 3 a Bookmark, 4 nothing.
    let bookmark = |app: &mut Headless, line: u32| {
        app.press(&format!("id:gutter-{line}")).unwrap();
        app.press_key("b").unwrap();
        settle(app);
    };
    bookmark(&mut app, 1);
    press(&mut app, "new-bookmarks");
    pick(&mut app, "fp-bookmarks-2", "Rename…");
    app.clear("id:fp-bookmarks-2-rename").unwrap();
    app.type_text("id:fp-bookmarks-2-rename", "todo").unwrap();
    app.submit("id:fp-bookmarks-2-rename").unwrap();
    settle(&mut app);
    press(&mut app, "new-bookmarks");
    bookmark(&mut app, 3);
    press(&mut app, "new-bookmarks");
    assert!(kept(&root).starts_with("lists\t1 2 3 4\nlist\t4\n"), "{}", kept(&root));

    // Close unused lists: 4 only (2 has a name). One ⌘Z.
    pick(&mut app, "fp-bookmarks", "Close unused lists");
    assert!(kept(&root).starts_with("lists\t1 2 3\nlist\t3\nname\t2\ttodo"), "{}", kept(&root));
    app.press_key("mod+z").unwrap();
    settle(&mut app);
    assert!(kept(&root).starts_with("lists\t1 2 3 4\nlist\t4\nname\t2\ttodo"), "{}", kept(&root));

    // Close other lists, from list 3: it keeps all the Bookmarks. One ⌘Z.
    pick(&mut app, "fp-bookmarks-3", "Close other lists");
    assert_eq!(kept(&root), "lists\t3\nlist\t3\n");
    assert!(shows(&app, "bm-card-1") && shows(&app, "bm-card-2"), "both Bookmarks are in it");
    app.press_key("mod+z").unwrap();
    settle(&mut app);
    assert!(kept(&root).starts_with("lists\t1 2 3 4\nlist\t4\nname\t2\ttodo"), "{}", kept(&root));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_list_another_log_space_uses_is_not_unused() {
    let _serial = crate::serial();
    let (mut app, root) = start("used_elsewhere", "lists\t1 2 3\nlist\t3\n", 1300.0);
    // A Bookmark of api.log in list 3, saved with its Log Space.
    press(&mut app, "bv-tab-bm");
    app.press("id:gutter-1").unwrap();
    app.press_key("b").unwrap();
    app.wait(Duration::from_millis(1500)).unwrap();
    drop(app);

    // Another file: list 3 is empty here and has no name, but api.log's Bookmark is in it.
    let other = root.join("web.log");
    std::fs::write(&other, "2026-12-08 10:00:01.000 INFO web starting\n").unwrap();
    let mut app = open(&other, 1300.0);
    assert!(shows(&app, "bm-empty"), "nothing of web.log is in list 3");
    pick(&mut app, "fp-bookmarks-3", "Close unused lists");
    assert_eq!(kept(&root), "lists\t3\nlist\t3\n", "1 and 2 closed, 3 kept");
    // + makes a list beside it, for the same reason.
    press(&mut app, "new-bookmarks");
    assert!(kept(&root).starts_with("lists\t3 4\n"), "{}", kept(&root));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_start_on_a_far_list_shows_it_whole() {
    let _serial = crate::serial();
    let (mut app, root) = start("far_start", MANY, 1300.0);
    press(&mut app, "bv-tab-bm");
    drop(app);
    let app = open(&root.join("api.log"), 1300.0);
    whole_in(&app, "fp-bookmarks-20", "bv-strip-bm");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_rename_ends_when_its_group_is_left() {
    let _serial = crate::serial();
    let (mut app, root) = start("rename_left", MANY, 1300.0);
    press(&mut app, "bv-tab-bm");
    pick(&mut app, "fp-bookmarks-20", "Rename…");
    app.type_text("id:fp-bookmarks-20-rename", " typed").unwrap();
    press(&mut app, "bv-tab-fp");
    press(&mut app, "bv-tab-bm");
    assert!(shows(&app, "fp-bookmarks-20") && !shows(&app, "fp-bookmarks-20-rename"), "the field does not come back");
    assert!(!kept(&root).contains("typed"), "as Esc: {}", kept(&root));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_lists_close_from_the_palette() {
    let _serial = crate::serial();
    let (mut app, root) = start("lists_palette", MANY, 1300.0);
    press(&mut app, "bv-tab-bm");
    let run = |app: &mut Headless, q: &str, id: &str| {
        app.press_key("mod+k").unwrap();
        settle(app);
        app.clear("id:pal-input").unwrap();
        app.type_text("id:pal-input", q).unwrap();
        settle(app);
        press(app, &format!("pal-{id}"));
    };
    run(&mut app, "close unused lists", "bookmark-close_unused_lists");
    assert_eq!(kept(&root), "lists\t9\nlist\t9\nname\t9\tCheckout errors\n");
    app.press_key("mod+z").unwrap();
    settle(&mut app);
    run(&mut app, "close other lists", "bookmark-close_other_lists");
    assert_eq!(kept(&root), "lists\t20\nlist\t20\n", "the open one stays");
    let _ = std::fs::remove_dir_all(&root);
}

/// Focus Tabs made until some are cut off: the number of the last, open one.
fn many_focus_tabs(app: &mut Headless) -> u32 {
    let mut last = 1;
    while !shows(app, "bv-all-fp") {
        press(app, "new-focus-tab");
        last += 1;
        assert!(last < 30, "they never fill the row");
    }
    last
}

/// Back from the Find field: the three folded groups, then place, copy, +, "All tabs".
const ALL_TABS_BEFORE_FIND: usize = 7;

#[test]
fn all_tabs_opens_from_the_keyboard() {
    let _serial = crate::serial();
    let (mut app, root) = start("all_tabs_key", "", 1300.0);
    let last = many_focus_tabs(&mut app);
    app.type_text("id:fp-find", "step").unwrap();
    for _ in 0..ALL_TABS_BEFORE_FIND {
        app.press_key("shift+tab").unwrap();
    }
    app.press_key("space").unwrap();
    settle(&mut app);
    let menu = labels(&app);
    assert_eq!(menu.len(), last as usize, "{menu:?}");
    assert_eq!((menu[0].as_str(), menu[last as usize - 1].clone()), ("Focus Tab 1", format!("Focus Tab {last}   step")));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_funnel_does_not_cut_the_open_tab() {
    let _serial = crate::serial();
    let (mut app, root) = start("funnel", "", 1300.0);
    let last = many_focus_tabs(&mut app);
    let tab = format!("focus-tab-{last}");
    // The open tab is at the right edge: the funnel makes it wider.
    app.type_text("id:fp-find", "step").unwrap();
    let before = edges(&app, &tab);
    press(&mut app, "fp-find-filter");
    let after = edges(&app, &tab);
    assert!(after.1 - after.0 > before.1 - before.0 + 4.0, "the funnel shows: {before:?} {after:?}");
    whole_in(&app, &tab, "bv-strip-fp");
    let _ = std::fs::remove_dir_all(&root);
}
